"""Check whole-candidate HVM traces against signed programs and frozen contracts.

    python3 -B tests/semantic/evidence/dispatch_trace.py JOURNALS CHECKS OUT.tsv
"""
from collections import Counter, defaultdict
from contextlib import ExitStack
from copy import deepcopy
from functools import lru_cache
from hashlib import sha256, sha3_256
import json
from pathlib import Path
import re
import sys

import accounting
from assurance import unique
import contracts_scope as cs
from contract_traces import C, F, M, P, LOCAL, editions, status
import frames
from journals import contents, contracts, journal, source, tsv


# Lower only the raw IR forms that have an entered frame in the frozen
# domain. This is an encoder for the predicted execution, not a validator
# for arbitrary IR or a parser for the node's prepared program.
@lru_cache(maxsize=None)
def lower(data):
    r = accounting.Reader(data)
    code = bytearray()
    blocks = []
    loops = []

    def jump(op, destinations):
        code.extend((op,0,0))
        destinations.append(len(code))

    def bind(destinations, pc=None):
        if pc is None:
            pc = len(code)
        for pos in destinations:
            code[pos-2:pos] = (pc-pos).to_bytes(2,'big',signed=True)

    def statement():
        if item():
            code.append(0x42)

    def item():
        op = r.number(1)
        if op==0xf0:  # literal bytecode
            code.extend(r.take(r.number(2)))
            return False
        if op in (0xf1,0xfa):  # lists have no implicit cleanup between items
            for _ in range(r.number(2)):
                item()
            return op==0xf1
        if op in (0xf2,0xf3):
            value = op==0xf3
            count = r.number(2)
            blocks.append((value,[]))
            for _ in range(count-int(value)):
                statement()
            if value:
                assert item()
            bind(blocks.pop()[1])
            return value
        if op==0xf9:
            value,exits = blocks[-1-r.number(1)]
            if value:
                assert item()
            jump(0xe2,exits)
            if value:
                code.append(0x42)  # unreachable statement cleanup, also inside a list
            return False
        if op==0xf4:
            assert item()
            # The wire puts the true arm first. Execution falls through
            # to the false arm, jumping over the true arm on completion.
            # In the frozen subset both arms can themselves exit.
            yes = []
            jump(0xe5,yes)
            saved = len(code)
            patch_lists = [patch for _,patch in blocks]+[p for pair in loops for p in pair]
            starts = [len(p) for p in patch_lists]
            statement()
            true_code = bytes(code[saved:])
            del code[saved:]
            pending = [p[i:] for p,i in zip(patch_lists,starts)]
            for p,i in zip(patch_lists,starts):
                del p[i:]
            statement()
            end = []
            jump(0xe2,end)
            bind(yes)
            for p,positions in zip(patch_lists,pending):
                p.extend(n+len(code)-saved for n in positions)
            code.extend(true_code)
            bind(end)
            return False
        if op==0xf6:
            top = len(code)
            assert item()
            leave,again = [],[]
            loops.append((leave,again))
            jump(0xe6,leave)
            statement()
            jump(0xe2,again)
            bind(again,top)
            bind(leave)
            loops.pop()
            return False
        if op in (0xf7,0xf8):
            jump(0xe2,loops[-1][op-0xf7])
            return False
        start = r.p-1
        if op in (0x20,0x7c):
            r.take(1)
        elif op==0x22:
            r.take(r.number(1))
        elif op in (0x14,0x15,0x17):
            r.take(5)
        elif op==0x1c:
            r.take(4)
        else:
            assert op in (0x24,0x25,0x26,0x27,0x28,0x2a,0x2b,0x38,0x5a,0x5b,0x6a,0x80,0x81,
                          0x97,0xa2,0xa4,0xb0,0xeb,0xed,0xee,0xef,0xfe), hex(op)
        raw = data[start:r.p]
        arity = 2 if op in (0xa2,0xa4,0xb0) else int(
            op in (0x14,0x15,0x17,0x1c,0x38,0x7c,0x97,0xeb,0xee))
        for _ in range(arity):
            assert item()
        code.extend(raw)
        return op not in (0x7c,0xeb,0xed,0xee,0xef,0xfe)

    while r.p<len(data):
        statement()
    assert not blocks and not loops
    return bytes(code)


def main_programs(tr):
    # Main can be top-level or under a signed selection action.
    for act in tr['tx']['actions']:
        if act[:4] not in ('002c','0019'):
            continue
        data = bytes.fromhex(act)
        for m in re.finditer(rb'\x00\x2c\x00\x00\x00([\x00\x01])',data):
            pos = m.end()
            size = int.from_bytes(data[pos:pos+2],'big')
            raw = data[pos+2:pos+2+size]
            if size and len(raw)==size:
                yield raw, bool(m[1][0])


def script_program(tr):
    proof, = [a for a in tr['tx']['actions'] if a[:4]=='002e']
    r = accounting.Reader(bytes.fromhex(proof)[2:])
    r.take(r.number(2))
    libs = [r.take(21).hex() for _ in range(r.number(1))]
    conf = r.number(1)
    assert conf in (0,1)
    return r.take(r.number(2)),bool(conf),libs


def ordinary(tr,addr,selector):
    return cs.image(tr['prior']['c9'+addr])[3][selector][2]


def special(k,tr):
    """Predict each IR frame by placement, including surrounding raw programs."""
    programs = list(main_programs(tr))
    topic,ref = k.split('-')
    n = int(ref)
    row = frames.CASES[k]
    site = row['sequence'].split()[0]

    def record(what,addr,ctx,raw,ir=True):
        return what,addr,ctx,lower(raw) if ir else raw

    def main():
        return record('Main',None,'M',*programs.pop(0))

    def lock():
        raw,ir,libs = script_program(tr)
        assert ir and not libs
        return record('Script',None,'S',raw)

    def hook(idx,sig,ir):
        addr = C[idx]
        state = tr['after'] if sig==0 else tr['prior']
        parents = cs.image(state['c9'+addr])[0]
        who = next(a for a in (addr,*parents) if sig in cs.image(state['c9'+a])[2])
        return record('Abst',who,addr,cs.image(state['c9'+who])[2][sig],ir)

    def method(idx,sig=1,ctx=None):
        return record('method',C[idx],ctx or C[idx],ordinary(tr,C[idx],sig))

    if not tr['frames']:
        return []
    if topic=='ENT':
        if site=='MAIN':
            return [main()]
        if site=='LOCK':
            return [lock()]
        if site=='PAY':
            return [hook(1,65,True)]
        if site=='FINAL':
            return [hook(1,65,False),hook(1,50,True)]
        assert site in ('DATA','TAIL')
        return [main(),method(1,ctx='M' if site=='TAIL' else C[1])]
    if topic=='XIT':
        if n<=34:
            return [main()]
        if site in ('DATA','PASS'):
            return [main(),method(2)]
        if site in ('LOCK','PERMIT'):
            extra = [hook(3,65,False)] if row['decision']=='ACCEPT' and 'primary' in row['path'] else []
            return [main(),lock() if site=='LOCK' else hook(2,55,True),*extra]
        if site in ('PARENT','PAY'):
            payable = hook(2,65,True)
            assert payable[1]==C[1 if site=='PARENT' else 2]
            return [main(),payable]
        assert site in ('RESUME','FINAL')
        deferred = site=='FINAL' or row['decision']=='ACCEPT' and 'primary' in row['path']
        return [main(),hook(2,65,False)]+([hook(2,50,site=='FINAL')] if deferred else [])
    assert topic=='IR'
    if n<=21:
        return [main()]
    if n<=25:
        return [main(),method(2)]+([main(),main(),method(2,2)] if n==25 else [])
    if n<=29:
        return [hook(2,0 if n==29 else 65,True)]+([] if n==28 else [method(1,ctx=C[2])])
    assert n in (31,32,33,36)
    pad = [main()] if n==36 else []
    return pad+[main(),method(1,2)]+([main(),method(1,2)] if n in (31,36) else [])


def shortened(value):
    # Match the representation in the disposable transaction diagnostic.
    if value.startswith('Bytes('):
        raw = bytes.fromhex(value[6:-1])
        if len(raw)>32:
            return f'Bytes[{len(raw)}]'
        value = f'Bytes({list(raw)})'
    if value.startswith('Address('):
        value = f'Address(Address(Fixed<21>(0x){value[8:-1]}))'
    return value[:110]


def alias(k):
    spec = cs.table('aliases')[frames.CASES[k]['observe'].split(',')[0]]
    if spec['outcome']=='call denied':
        return spec,{}
    groups = spec['partition'].split('/')
    handles = {x:group for group in groups for x in group}
    lists = {group:[2] for group in groups}
    for x in spec['order'].lower():
        lists[handles[x]].append(3 if x=='x' else 4)
    after = {x:lists[handles[x]] for x in 'oxy'}
    pair = bytes(num for x in 'oxy' for num in (len(after[x]),after[x][-1]))
    assert pair.hex()==spec['h']
    assert str(after['o'][-1]!=int(spec['g'])).lower()==spec['vote']
    return spec,after


def snapshot(k,original,observed,stats):
    # The earlier Rust diagnostic formats references after the operation.
    # The observer renders the value on every entry before passing control.
    initial = ','.join(map(shortened,observed))
    if k.startswith('ALS-') and 'Compo(CompoItem' in initial:
        assert len(observed)==1 and observed[0].count('list: Some([U8(2)])')==2
    if initial==original:
        return
    assert len(observed)==1
    raw = observed[0]
    if k.startswith('ALS-'):
        _,lists = alias(k)
        assert raw.count('list: Some([U8(2)])')==2
        expected = lists['x']
    elif k in ('CALL-036','CALL-037'):
        assert 'list: Some([U8(2)])' in raw
        expected = [2,3]
    else:
        assert k=='CALL-038' and 'list: Some([U8(4)])' in raw
        expected = [4,5]
    final = '['+', '.join(f'U8({x})' for x in expected)+']'
    changed = raw.replace(f'[U8({expected[0]})]',final,1)
    assert shortened(changed)==original and changed!=raw
    stats['mutable_initial']+=1


def compare_diagnostic(k,tr,actual,fb,sites,stats):
    assert actual['cost']==tr['cost'][:3]
    for j,(note,frame) in enumerate(zip(tr['frames'],fb,strict=True)):
        fid,digest,code,argv,stop,pc,result = frame
        assert fid==j and len(code)==note['length']*2 and pc==note['pc']
        assert digest==sha256(bytes.fromhex(code)).hexdigest()
        snapshot(k,note['arg'],json.loads(argv),stats)
        assert note['result']==(shortened(result) if stop=='return' else '-')
        for m in note['sites']:
            s = sites[int(m[1])]
            assert (fid,int(m[2]),int(m[3],16))==(s['frame'],s['pc'],s['op'])
            assert (m[4]=='+')==(s['after'] is not None)
            if s['op']==0x96:
                assert m[5]=='/'.join(map(shortened,s['before'][-2:][::-1]))
            elif s['op']==0x97:
                assert m[5]==(shortened(s['after'][-1]) if s['after'] else '-')
    assert len(sites)==sum(len(f['sites']) for f in tr['frames'])
    stats['frames']+=len(fb)
    stats['sites']+=len(sites)


def programs(k,tr,fb):
    predicted = []
    topic = k.split('-')[0]
    if topic in cs.DYNAMIC:
        for f in tr['frames']:
            role,depth,effect,owner,ctx,code = f['binding']
            if topic=='CAP' and not code:
                code = lower(ordinary(tr,owner,1))
            predicted.append((role,owner,ctx,code,depth,effect))
    else:
        for role,owner,ctx,code in special(k,tr):
            if role=='method':
                under_hook = k in ('IR-026','IR-027','IR-029')
                predicted.append(('Abst' if under_hook else 'Main',owner,ctx,code,
                                  2 if under_hook else 1,2 if under_hook else 0))
            else:
                predicted.append((role,owner,ctx,code,int(role=='Abst'),0))
    for j,(expected,observed) in enumerate(zip(predicted,fb,strict=True)):
        assert expected[3].hex()==observed[2],(k,j,expected[3][:22].hex(),observed[2][:44])
    return predicted


def approvals(tr,hooks,fb,stats):
    if not hooks:
        return ''
    label, = hooks
    stats['edit']+=1
    if not fb:
        assert label.endswith(('missing','pre-hook'))
        stats['no_approval_frame']+=1
        return label
    m = re.fullmatch(r'(\d+)@(\d+)\.(\d+)>(\d+) ([GJ]).*',label)
    who,old,new = C[int(m[2])],int(m[3]),int(m[4])
    expected = 1 if m[5]=='G' else 2
    key = 'c9'+who
    assert cs.editions(tr['prior'])[who]==old and new==old+1
    bodies = cs.image(tr['prior'][key])[2]
    assert fb[0][2]==bodies[expected].hex() and json.loads(fb[0][3])==['Nil']
    if 'same-body' in label:
        assert bodies[1]==bodies[2]
        stats['same_body']+=1
        certainty = 'identical'
    else:
        assert bodies[expected]!=bodies.get(3-expected)
        stats['distinct']+=1
        stats['length_tie_resolved']+=int('same-sites' in label)
        certainty = 'distinct'
    if label.endswith('installed'):
        assert cs.editions(tr['after'])[who]==new
        successor = cs.image(tr['after'][key])[2].get(expected)
        if successor!=bodies[expected]:
            stats['old_body_distinct']+=1
            certainty += '/changed'
    return label.split(' same-')[0].split(' installed')[0].split(' failed')[0]+' '+certainty


@lru_cache(maxsize=None)
def descriptors(image):
    _,_,funcs = cs.split_image(bytes.fromhex(image))
    return {int.from_bytes(f[:4],'big'):(int(f[8]>>4),[int(x,16) for x in f[9:].hex()[:f[8]&15]])
            for f in funcs}


def cast(value,ty):
    if not ty:
        return value
    name = {1:'Bool',2:'U8',3:'U16',4:'U32',5:'U64',6:'U128',
            8:'Bytes',9:'Address',13:'Tuple',14:'Compo',15:'Handle'}[ty]
    if value.startswith(name+'('):
        return value
    num = re.fullmatch(r'U(?:8|16|32|64|128)\((\d+)\)',value)
    if num and 2<=ty<=6 and int(num[1])<1<<(1<<(ty+1)):
        return f'{name}({num[1]})'
    if ty in (8,9) and re.fullmatch(r'(Address|Bytes)\([0-9a-f]{42}\)',value):
        return name+value[value.index('('):]
    return None


def convert(operand,tys):
    if len(tys)<2:
        return cast(operand,tys[0] if tys else 0)
    prefix,suffix = 'Tuple(TupleItem { items: [','] })'
    if not operand.startswith(prefix):
        return None
    assert operand.endswith(suffix)
    if tys==[14,14]:
        assert operand.count('Compo(CompoItem')==2
        return operand
    if tys==[14,2]:
        assert operand.count('Compo(CompoItem')==1 and operand.endswith('U8(5)'+suffix)
        return operand
    items = operand[len(prefix):-len(suffix)].split(', ')
    if len(items)!=len(tys):
        return None
    converted = [cast(x,ty) for x,ty in zip(items,tys)]
    if None in converted:
        return None
    return prefix+', '.join(converted)+suffix


def resolve(tr,state,entry,site):
    role,owner,ctx,code,depth,effect = entry
    mode,requested,slot,selector = cs.call(code,site['pc'],effect)
    if role=='Abst' and mode==4:
        return 'CallInAbst'
    if role=='Main' and depth==0 and not requested and mode not in (4,6):
        return 'CallOtherInMain'
    if role=='Script' and not requested and mode not in (5,6):
        return 'CallOtherInP2sh'
    if requested<effect:
        return 'CallInPure' if effect==2 else 'CallLocInView'
    if depth+1>=32:
        return 'OutOfCallDepth'
    if mode>=4:
        libraries = cs.image(state['c9'+owner])[1] if owner else (
            script_program(tr)[2] if role=='Script' else tr['tx']['addresses'])
        start = libraries[slot]
    else:
        start = ctx if mode==0 else owner
    next_ctx = start if mode==4 else ctx
    image = lambda a: cs.image(state['c9'+a])
    chain = ([] if mode==3 else [start])+(
        list(image(start)[0]) if mode in (0,2,3,4) else [])
    matches = [a for a in chain if selector in image(a)[3]]
    if not matches:
        return 'lookup'
    chosen = matches[0]
    external,_,raw = image(chosen)[3][selector]
    if mode==4 and requested==0 and not external:
        return 'visibility'
    duplicate = any(raw==image(a)[3][selector][2] for a in matches[1:])
    out,inputs = descriptors(state['c9'+chosen])[selector]
    return mode,requested,selector,start,chosen,next_ctx,raw,out,inputs,duplicate


def revision_test(tr,state,entry,s,raw,arg,stats):
    # A limited counterfactual. Keep the observed instruction and operand
    # fixed but put the records from the start of this block back in scope.
    # Do not claim the old program would ever reach this instruction.
    before = tr['opening']
    if not tr['edited']:
        return ''
    role,owner,ctx,body,depth,effect = entry
    op,_,slot,selector = cs.call(body,s['pc'],effect)
    if op>=4:
        if owner:
            prev_libs = cs.image(before['c9'+owner])[1]
            if slot>=len(prev_libs):
                stats['old_would_stop']+=1
                return ' old-slot-absent'
            anchor = cs.image(state['c9'+owner])[1][slot]
        else:
            anchor = (script_program(tr)[2] if role=='Script' else tr['tx']['addresses'])[slot]
    else:
        anchor = ctx if op==0 else owner
    if owner not in tr['edited'] and anchor not in tr['edited']:
        return ''
    former = resolve(tr,before,entry,s)
    if isinstance(former,str):
        assert former in ('visibility','lookup')
        stats['old_would_stop']+=1
        return ' old-'+former
    old_input = convert(s['before'][-1],former[8])
    if old_input is None:
        stats['old_would_stop']+=1
        return ' old-ABI-denial'
    if former[6]!=raw:
        stats['old_program_changed']+=1
        return ' program-changed'
    if old_input!=arg[-1]:
        stats['old_input_changed']+=1
        return ' ABI-changed'
    stats['old_indistinguishable']+=1
    return ' same-entry'


def calls(k,tr,actual,bindings,fb,sites,labels,stats):
    state = tr['after'] if any(code.startswith('0028') for code in tr['tx']['actions']) else tr['prior']
    rev = editions(state)
    seq = iter(labels)
    result = []
    tail = {}
    invoked = []
    events = actual['events']
    for s in sites:
        if not 18<=s['op']<=28:
            continue
        stats['calls']+=1
        j = s['frame']
        text = next(seq)
        role,owner,ctx,body,depth,effect = bindings[j]
        assert text.startswith(f'{tr["slot"]}.')
        step = resolve(tr,state,bindings[j],s)
        nxt = events[s['pos']+1] if s['pos']+1<len(events) else ['-']
        if k=='CALL-031':
            assert s['before'][-1].startswith('Tuple(') and s['before'][-1].count('U8(')==16
            step = 'shape'
        if isinstance(step,str):
            assert text.endswith('!'+step) and nxt[0]!='prepare' and s['after'] is None
            stats['gates']+=1
            result.append(text)
            continue
        mode,requested,selector,start,chosen,next_ctx,raw,out,inputs,duplicate=step
        assert f' {cs.label(chosen)}/{cs.label(next_ctx)}.{selector}' in text
        before = s['before']
        operand = convert(before[-1],inputs)
        if operand is None:
            assert text.endswith('!CallArgvTypeFail') and s['after'] is None and nxt[0]!='prepare'
            stats['argv_refused']+=1
            result.append(text)
            continue
        if text.endswith(('!OutOfLoadContract','!OutOfGas')):
            assert s['after'] is None and nxt[0]!='prepare'
            stats['cost_refused']+=1
            result.append(text)
            continue
        if text.endswith(' RV64'):
            assert nxt[0]!='prepare' and raw.startswith(b'HCF1') and mode==1 and requested==2
            if s['after'] is not None:
                assert s['after']==before[:-1]+['Bytes('+'00'*16+')']
            stats['kernel']+=1
            result.append(text)
            continue
        assert nxt[0]=='prepare'
        child = nxt[1]
        assert child>j
        program = lower(raw) if k.split('-')[0] in ('ENT','XIT','IR','CAP') else raw
        assert bindings[child]==(role,chosen,next_ctx,program,depth+1,requested)
        arg = json.loads(fb[child][3])
        if mode==6:
            assert fb[j][4]=='interrupted' and s['after'] is None and j not in tail
            assert arg==before[:-1]+[operand]
            tail[j]=child
            stats['tail']+=1
        else:
            assert arg==[operand],(operand,arg)
            invoked.append((s,child,out))
        stats['entered']+=1
        stats['inherited']+=int(start!=chosen)
        stats['borrowed']+=int(chosen!=next_ctx)
        stats['same_candidate_body']+=int(duplicate)
        stats['converted_input']+=int(operand!=before[-1])
        stats['nonzero_revision']+=int(rev[chosen]!=0)
        contrast = revision_test(tr,state,bindings[j],s,raw,arg,stats)
        result.append(text+f' v{rev[chosen]}'+(' same-body' if duplicate else '')+contrast)
    assert next(seq,None) is None
    for s,child,out in invoked:
        while child in tail:
            child = tail[child]
        last = fb[child]
        if s['after'] is not None:
            assert last[4]=='return'
            converted = cast(last[6],out)
            assert converted is not None
            rest = s['before'][:-1]
            if k in ('CALL-036','CALL-037','CALL-038') and converted.startswith('Compo('):
                x,y = (4,5) if k=='CALL-038' else (2,3)
                assert f'list: Some([U8({x})])' in rest[-1]
                updated = rest[-1].replace(f'[U8({x})]',f'[U8({x}), U8({y})]')
                assert updated==converted
                if k!='CALL-037':
                    rest[-1] = updated
                stats['alias_returns']+=1
            assert s['after']==rest+[converted]
            stats['returns']+=1
            stats['converted_output']+=int(converted!=last[6])
        elif last[4]=='return' and cast(last[6],out) is None:
            assert 'CallArgvTypeFail' in tr['stop']
            stats['return_refused']+=1
    return result


def raw_value(value):
    if value=='Nil':
        return b''
    if value.startswith('Bytes('):
        return bytes.fromhex(value[6:-1])
    if value.startswith('Address('):
        return bytes.fromhex(value[8:-1])
    if value.startswith('Compo('):
        parts = re.findall(r'Bytes\((\[.*?\])\)',value)
        assert parts
        return b''.join(bytes(json.loads(part)) for part in parts)
    ty,num = re.fullmatch(r'U(\d+)\((\d+)\)',value).groups()
    return int(num).to_bytes(int(ty)//8,'big')


def tracked_cells(k,tr,bindings,sites,visible,table,stats):
    # Track actual keys. A diagnostic can include private layers not
    # materialized by the external state observer.
    writes = Counter()
    local = defaultdict(list)
    flow = []
    roots = [j for j,f in enumerate(bindings) if f[0]=='Main' and f[4]==0]
    resets = []
    for j,right in zip(roots,roots[1:]):
        result = tr['frames'][j]['result']
        nested = any(f[0]=='Abst' and f[4]==1 and tr['frames'][i]['result']=='Bool(true)'
                     for i,f in enumerate(bindings) if j<i<right)
        if result=='Bool(true)' or (result=='-' and nested):
            assert any(raw.startswith('0019') for raw in tr['tx']['actions'])
            resets.append(right)
    live = {}
    for s in sites:
        if s['op'] not in (150,151) or s['after'] is None:
            continue
        while resets and resets[0]<=s['frame']:
            resets.pop(0)
            live.clear()
            stats['selection_resets']+=1
        _,_,who,_,_,effect = bindings[s['frame']]
        assert who.startswith('01')
        put = s['op']==150
        n = 2 if put else 1
        key = raw_value(s['before'][-n]).hex()
        previous = local[who,key]
        first = visible.get(who,{}).get(key,'Nil')
        if put:
            assert effect==0 and s['after']==s['before'][:-2]
            value = shortened(s['before'][-1])
            previous.append(value)
            live[who,key]=value
            writes[who,key,value]+=1
            stats['sput']+=1
        else:
            assert effect!=2 and s['after'][:-1]==s['before'][:-1]
            value = shortened(s['after'][-1])
            assert value==live.get((who,key),first),(key,value,first,previous)
            if previous:
                if value!=previous[-1]:
                    stats['restored_read']+=1
                elif value!=first:
                    stats['changed_read']+=1
            stats['sget']+=1
        flow.append(f'{tr["slot"]}.{cs.label(who)}.{key}{"=" if put else "?"}{value}')
    for who,key,value,fate in cs.contract_traces.touched_status(table,tr['slot']):
        assert writes[who,key,value]>0
        writes[who,key,value]-=1
        stats['overlay']+=1
    for slot,_,_,_,key,_,_,_,after,fate,_ in table['writes']:
        if slot==tr['slot'] and key.startswith('ce') and fate in ('frozen','unpublished'):
            visible[key[2:]]=status(after)
    if k.startswith('ALS-'):
        spec,_ = alias(k)
        if spec['outcome']=='call denied':
            assert not flow
        else:
            assert flow==[f'{tr["slot"]}.2.6b'+
                          f'=Bytes({list(bytes.fromhex(spec["h"]))})']
            stats['alias_stamps']+=1
    return flow


def address(ctx,tr):
    if ctx=='M':
        return tr['tx']['main']
    if ctx=='S':
        senders = [key[2:] for key in tr['prior'] if key.startswith('0b05')]
        who, = [a for a in senders if any(a in code for code in tr['tx']['actions'])]
        return who
    return ctx


def transfer(tx,kind,raw,payload):
    assert kind in (1,10,12,14,17,19)
    r = accounting.Reader(raw)
    payer = r.take(21).hex() if kind in (12,14,19) else tx['main']
    who = r.take(21).hex()
    gas = 0
    if kind in (1,14):
        unit,n = r.take(2)
        quantity = list(r.take(n))
        asset = f'Hac(Amount {{ unit: {unit}, dist: {n}, byte: {quantity} }})'
        marker = f'HAC {int.from_bytes(bytes(quantity),"big")}e{unit}'
    elif kind in (10,12):
        sat = r.number(8)
        asset = f'Sat(Uint8({sat}))'
        marker = f'SAT {sat}'
    else:
        num,count = r.folded(),r.folded()
        assert num==1025 and count>0
        asset = ('Asset(AssetAmt { serial: Fold64 { value: '+str(num)+
                 ' }, amount: Fold64 { value: '+str(count)+' } })')
        gas = (len(raw)+2)*9
        marker = f'{num} {count}'
    r.finished()
    fmt = lambda a: 'Address(Fixed<21>(0x)'+a+')'
    movement = ('Some(Transfer(ResolvedTransfer { from: '+fmt(payer)+', to: '+fmt(who)+
                ', asset: '+asset+', action_kind: '+str(kind)+' }))')
    assert payload==dict(value='',gas=gas,op=movement),str(payload)[:110]
    return cs.label(payer)+'>'+cs.label(who)+' '+marker


def view_input(tx):
    messages,blobs = [],[]
    for act in tx['actions']:
        if act[:4] in ('0401','0402'):
            r = accounting.Reader(bytes.fromhex(act)[2:])
            group,width = (messages,1) if act[:4]=='0401' else (blobs,2)
            group.append(r.take(r.number(width)))
            r.finished()
    return messages,blobs


def balance(raw):
    if raw is None:
        return {'HAC':0,'SAT':0,'HACD':0}
    r = accounting.Reader(bytes.fromhex(raw))
    amounts = r.balance()
    r.finished()
    return amounts


def deposit(k,tr,actor,serial,index):
    spec = frames.CASES[k]
    topic = k.split('-')[0]
    if topic in ('DBL','RDR','HND'):
        assert actor==P and serial==1
        budget = {56:6100,57:6527,58:6984,63:9796,64:10481,65:11215,99:111911}[tr['tx']['gas_tier']]
        assert tr['tx']['fee']=='f40101'
        amount,rem = divmod(cs.amount(tr['start'],P),cs.ZHU)
        assert rem==0
        y = amount-budget*500
        values = re.search(r'\by=([-0-9/]+)',spec['observe'])[1]
        assert y==int(values.split('/')[tr['ordinal']])
        if tr['tx']['actions'][0].startswith('0029'):
            r = accounting.Reader(bytes.fromhex(tr['tx']['actions'][0])[2:])
            price = r.amount()
            assert not price%cs.ZHU
            y -= price//cs.ZHU
        return y
    if topic=='RNT':
        d = cs.table('reentrance')[spec['observe'].split(',')[0]]
        assert serial==1
        inner = [(d['context'],d['inner_HAC'])] if d['inner_HAC']!='-' else []
        deferred = [('A',d['D_HAC'])] if d['D_HAC']!='-' else []
        retry = [('A','4')] if d['settlement']=='replace' else []
        visits = deferred+inner if d['stage']=='FINAL' else inner+retry+deferred
        assert len(visits)==int(d['balances'])
        which,num = visits[index]
        assert actor=={'A':C[4],'B':C[1]}[which]
        return int(num)*100_000_000
    if topic=='CLM':
        assert actor==C[1] and serial==1025
        code, = tr['tx']['actions']
        assert code.startswith('0011'+C[1])
        r = accounting.Reader(bytes.fromhex(code[46:]))
        assert r.folded()==serial
        return cs.amount(tr['start'],actor,serial)+r.folded()
    assert topic=='ENV'
    if k=='ENV-036':
        assert actor==address('S',tr) and serial==1025
        return 5
    if k in ('ENV-038','ENV-039','ENV-041','ENV-042'):
        b = '0029eb4686eff99aadb3cdcf114d96975ee7feba1d'
        expected = {'ENV-038':[(C[3],5),(C[2],5)]*3,
                    'ENV-039':[(C[3],9),(C[2],1)],
                    'ENV-041':[(C[2],2)],
                    'ENV-042':[(C[3],5),(C[2],3),(b,2)]*2}
        who,value = expected[k][index]
        assert who==actor and serial==1025
        return value
    assert k=='ENV-017' and actor==F and serial==1
    assert cs.amount(tr['start'],actor)==15*10**239
    return None


def atom_bytes(value):
    assert value>0
    unit = 0
    while value%10==0 and unit<255:
        unit += 1
        value //= 10
    n = (value.bit_length()+7)//8
    return bytes([unit,n])+value.to_bytes(n,'big')


def gene(record):
    name = record[:6]
    life = record[-32:]
    nibbles = [b'WTYUIAHXVMEKBSZN'.index(c) for c in name]+[x%16 for x in life[20:31]]+[0]
    visual = life[-1:]+bytes(16*a+b for a,b in zip(nibbles[::2],nibbles[1::2]))
    return int.from_bytes(record[6:9],'big').to_bytes(8,'big'),visual,life


def names(k,state):
    owners = defaultdict(list)
    for key,raw in state.items():
        if key.startswith('10'):
            owners[key[2:]] = [bytes.fromhex(raw[i:i+12]) for i in range(8,len(raw),12)]
    if k in ('ENV-023','ENV-026'):
        # The signed transfer precedes all queries. Removing a name fills
        # its slot from the end, including the last-element case.
        origin = owners[F]
        pos = 1 if k=='ENV-023' else 0
        item = origin[pos]
        origin[pos] = origin[-1]
        origin.pop()
        owners['0029eb4686eff99aadb3cdcf114d96975ee7feba1d'].append(item)
    return owners


def view(k,tr,kind,data,sequence):
    r = accounting.Reader(data)
    tx = tr['tx']
    state = tr['start']
    messages,blobs = view_input(tx)
    if kind==1793:
        return tr['height'].to_bytes(8,'big')
    if kind==1794:
        return bytes.fromhex(tx['main'])
    if kind==1795:
        return bytes.fromhex(M)
    if kind==1796:
        return bytes([len(messages)])
    if kind==1797:
        return bytes([len(blobs)])
    if kind==1569:
        return messages[r.number(1)]
    if kind==1570:
        return messages[0] if not data and len(messages)==1 else None
    if kind in (1571,1572):
        blob = blobs[r.number(1)]
        if kind==1572:
            return len(blob).to_bytes(2,'big')
        lo,hi = r.number(2),r.number(2)
        r.finished()
        return blob[lo:hi] if lo<=hi<=len(blob) else None
    if kind==1537:
        who = r.take(21).hex()
        r.finished()
        if k=='ENV-015':
            amount = (100 if sequence==0 else 99)*100_000_000-111911*500
            if sequence==2:
                assert who==F
                amount = 100_000_000
            else:
                assert who==P
            return bytes(12)+atom_bytes(amount*cs.ZHU)
        assert k=='ENV-017' and who==F
        return bytes(12)+atom_bytes(15*10**239)
    if kind in (1538,1539):
        who = r.take(21).hex()
        serial = r.folded()
        r.finished()
        if kind==1538:
            assert who==F and serial in (3,10,1026)
            return bytes(8)
        result = deposit(k,tr,who,serial,sequence)
        return None if result is None else result.to_bytes(8,'big')
    if kind==1540:
        serial = r.folded()
        r.finished()
        meta = state.get('11'+data.hex())
        if serial==1026:
            assert meta is None
            return None
        assert serial==1025 and meta
        return bytes([2])+int(1000).to_bytes(8,'big')+bytes.fromhex(F)
    if kind in (1541,1542):
        who,count = r.take(21).hex(),r.number(1)
        holdings = balance(state['0b'+who])
        holdings.update({1:holdings['HAC']//cs.ZHU,2:holdings['SAT'],3:holdings['HACD']})
        result = []
        if count>32:
            return None
        for _ in range(count):
            serial = r.folded()
            if serial not in (1,2,3) and serial<=10:
                return None
            amount = holdings.get(serial,0)
            result.append(amount==r.folded() if kind==1541 else amount.to_bytes(8,'big'))
        r.finished()
        if kind==1541:
            return bytes([int(all(result))])
        return bytes([len(result)])+b''.join(result)
    if kind in (1545,1546,1547):
        valid = set(tx['supplied'])
        if kind==1545:
            return bytes([int(data.hex() in valid)])
        group = [r.take(21).hex() for _ in range(r.number(1))]
        if any(a[:2]!='00' for a in group) or len(set(group))!=len(group):
            return None
        n = len(valid.intersection(group))
        value = n if kind==1546 else int(n>=r.number(1))
        r.finished()
        return bytes([value])
    if kind in (1553,1554):
        item = bytes.fromhex(state['0d'+r.take(6).hex()])
        raw = accounting.Reader(item[27:])
        entries = []
        for _ in range(raw.number(1)):
            assert raw.number(1)==0
            entries.append(raw.take(raw.number(1)))
        raw.finished()
        return bytes([len(entries)]) if kind==1553 else entries[r.number(1)]
    if kind==1555:
        who,page,limit = r.take(21).hex(),r.number(3),r.number(3)
        r.finished()
        items = names(k,state)[who]
        return b''.join(items[limit*page:limit*(page+1)])
    assert 1556<=kind<=1560
    asked = [r.take(6) for _ in range(r.number(1))]
    r.finished()
    if kind==1556:
        if not 1<=len(asked)<=50:
            return None
        owners = {gem:bytes.fromhex(a) for a,items in names(k,state).items() for gem in items}
        return b''.join(owners[gem] for gem in asked)
    n = {1557:25,1558:160,1559:128,1560:40}[kind]+int(k!='ENV-027')
    assert len(asked)==n
    values = []
    for i,name in enumerate(asked):
        raw = bytes.fromhex(state['0f'+name.hex()])
        assert raw[:6]==name and raw.hex()==cs.smelts()[n-i]
        columns = gene(raw)
        values.append(b''.join(columns) if kind==1557 else columns[kind-1558])
    return b''.join(values)


def extension(k,tr,s,entry,counters,stats):
    role,owner,ctx,program,depth,effect = entry
    pc = s['pc']
    op,tag = program[pc:pc+2]
    before,after = s['before'],s['after']
    kind = op*256+tag
    num = counters[kind]
    counters[kind]+=1
    stats['extensions']+=1
    if op in (0,6,7):
        assert kind==s['kind'] and frames.INTERFACE[str(kind)]['family']==s['name']
        deny = (op==0 and (role!='Main' or depth or effect)) or (op in (6,7) and effect==2)
        if deny:
            assert s['handler'] is None and after is None and 'ActDisabled' in tr['stop']
            stats['disabled']+=1
            return 'disabled'
        assert s['handler'] is not None
        stats['dispatched']+=1
        data = raw_value(before[-1]) if op!=7 else b''
        assert s['input']==data.hex()
        payload = s['handler']
        if op==0:
            if 'error' in payload:
                assert k.startswith('CAP-') and kind==17 and 'insufficient' in payload['error']
                assert after is None
                stats['handler_failed']+=1
                return 'insufficient'
            leg = transfer(tr['tx'],kind,data,payload)
            if after is not None:
                assert after==before[:-1]
            else:
                stats['transfer_stopped']+=1
            stats['transfers']+=1
            return leg
        result = view(k,tr,kind,data,num)
        if result is None:
            assert 'error' in payload and after is None
            stats['handler_failed']+=1
            return 'handler error'
        assert payload==dict(value=result.hex(),op='None',gas=0),(s['name'],kind,str(payload)[:55],result[:20])
        stats['query_bytes']+=len(result)
        if len(result)>1280:
            assert after is None and 'OutOfValueSize' in tr['stop']
            stats['oversize']+=1
            return f'{len(result)} bytes overflow'
        typed = frames.typed(frames.INTERFACE[str(kind)]['return'],result.hex())
        assert after==(before if op==7 else before[:-1])+[typed]
        stats['typed_query']+=1
        return typed if len(typed)<120 else f'{len(result)} bytes'
    assert op in (8,9,10) and s['handler'] is None
    if op==8:
        assert tag==1
        if effect==2:
            assert k=='ENV-033' and after is None and 'InstDisabled' in tr['stop']
            return 'disabled'
        value = f'Address({address(ctx,tr)})'
        assert after==before+[value]
        stats['context']+=1
        return value
    if op==10:
        expected = {'ENV-017':{0x3a:'Bool(false)',0x35:'U128(1)'},
                    'ENV-018':{0x4d:'Tuple(TupleItem { items: [U8(2), U64(1000), Address(Address(Fixed<21>(0x)'+F+'))] })',
                               0x4e:'Bool(false)'},
                    'ENV-024':{0x50:'Bool(true)'},'ENV-033':{0x6f:'U64(102)'}}[k][tag]
        assert after[-1]==expected,after[-1][:160]
        return expected
    if after is None:
        assert tag in (1,2,0x19,0x51)
        if tag==0x51:
            assert effect==1 and k=='ENV-035' and 'InstDisabled' in tr['stop']
        return 'stopped'
    assert after[:-1]==before[:-1]
    if tag in (1,2,0x17,0x19):
        assert after[-1]=='Nil'
    if tag==0x15:
        assert after[-1]=='Handle(Handle(..))'
    if tag==0x1a:
        assert after[-1] in ('Bool(false)','Bool(true)')
    if k=='ENV-035':
        assert tag==0x1a and after[-1]=='Bool(false)'
    if tag==0x51:
        assert effect==0
        if k in ('ENV-036','ENV-039'):
            assert after[-1]==('Bool(false)' if k=='ENV-036' and num==1 else 'Bool(true)')
    return after[-1]


def logs(k,bindings,sites,stats):
    rows = []
    for s in sites:
        if not 0x90<=s['op']<=0x93:
            continue
        assert s['op']==0x90
        entry = bindings[s['frame']]
        topic,data = s['before'][-2:]
        if s['after'] is not None:
            assert entry[5]==0 and s['after']==s['before'][:-2]
            stats['log_complete']+=1
        else:
            stats['log_interrupted']+=1
        who = cs.label(entry[2])
        rows.append((who,topic,data,s['after'] is not None))
    if not rows:
        return []
    family,n = k.split('-')
    n = int(n)
    if family=='CAP':
        assert 46<=n<=51
        sizes = [1200]*7 + [int(re.search(r'd=(\d+)',frames.CASES[k]['pre'])[1])]
        expect = [('M','U8(1)','Bytes('+'5a'*(size-1)+')',i<7 or n<48)
                  for i,size in enumerate(sizes)]
    elif family=='IR':
        assert 22<=n<=29
        expect = [('2','U8(1)','U8(7)',True)]
    else:
        assert family=='CALL'
        if n in (45,46):
            owners = ['5']*5+['3' if n==45 else '5']*5
            expect = [(who,'U8(7)','Bytes('+'00'*959+')',True) for who in owners]
            if n==46:
                expect.append(('5','U8(7)','U8(11)',False))
        elif n==47:
            expect = [('5','U8(7)',f'Address({C[4]})',True),('4','U8(7)',f'Address({C[5]})',True)]
        else:
            value = {1:11,2:21,3:21,4:21,5:31,6:32,7:31,8:31,20:41,21:41,
                     23:41,32:11,41:11,42:11,43:11,48:41,51:7}[n]
            who = {8:'1',48:'4',51:'S'}.get(n,'5')
            expect = [(who,'U8(7)',f'U8({value})',n!=23)]
            if n==42:
                expect.insert(0,('5','U8(7)','U8(12)',True))
    assert rows==expect,k
    return [f'{ctx}/{topic}/{data if len(data)<80 else str(len(raw_value(data)))+" bytes"}'+
            ('+' if completed else '-') for ctx,topic,data,completed in rows]


NEGATIVE = {'PRV-005','CALL-001','CALL-025','CALL-042','ALS-001','ENV-034','ENV-042',
            'HND-005','IR-001','LNK-030','CALL-045','XIT-040'}


def negative(k,tr,x,hooks,labels,fb,sites,bindings,visible,table):
    """A single deliberate corruption per named control. No journal writes."""
    if k not in NEGATIVE:
        return ''
    slot = tr['slot']
    if slot!={'HND-005':2,'LNK-030':3}.get(k,1):
        return ''
    altered = deepcopy(fb)
    points = deepcopy(sites)
    roles = list(bindings)
    if k=='PRV-005':
        assert ' J same-sites' in hooks[0]
        old_change = cs.image(tr['prior']['c9'+C[4]])[2][1].hex()
        assert len(old_change)==len(fb[0][2]) and old_change!=fb[0][2]
        altered[0] = (*fb[0][:2],old_change,*fb[0][3:])
        reason = 'Change substituted for Append'
        check = lambda: approvals(tr,hooks,altered,Counter())
    elif k=='CALL-001':
        assert roles[1][1:3]==(C[2],C[5])
        roles[1] = (*roles[1][:2],C[2],*roles[1][3:])
        reason = 'Parent substituted for inherited context'
        check = lambda: calls(k,tr,x,roles,fb,points,labels,Counter())
    elif k=='CALL-025':
        mutant = fb[1][3].replace('U8(255)','U16(255)')
        assert mutant!=fb[1][3]
        altered[1] = (*fb[1][:3],mutant,*fb[1][4:])
        reason = 'Unconverted child tuple'
        check = lambda: calls(k,tr,x,roles,altered,points,labels,Counter())
    elif k=='CALL-042':
        get, = [p for p in points if p['op']==151]
        assert get['after'][-1]=='U8(10)'
        get['after'][-1]='U8(12)'
        reason = 'Discarded value returned on retry'
        check = lambda: tracked_cells(k,tr,roles,points,visible.copy(),table,Counter())
    elif k=='ALS-001':
        assert 'list: Some([U8(2)])' in fb[2][3]
        mutated = fb[2][3].replace('[U8(2)]','[U8(2), U8(3), U8(4)]')
        altered[2] = (*fb[2][:3],mutated,*fb[2][4:])
        reason = 'Final list at frame entry'
        check = lambda: compare_diagnostic(k,tr,x,altered,points,Counter())
    elif k in ('ENV-034','ENV-042','HND-005'):
        op = {'ENV-034':7,'ENV-042':8,'HND-005':6}[k]
        point = next(s for s in points if s['op']==op)
        if k=='ENV-034':
            assert point['handler'] is None
            point['handler'] = dict(gas=0,op='None',value='00')
            reason = 'Pure query dispatched'
        elif k=='ENV-042':
            assert point['after'][-1]==f'Address({C[2]})'
            point['after'][-1]=f'Address({C[3]})'
            reason = 'Reversed deferred context'
        else:
            assert point['handler']['value']=='00'*8
            point['handler']['value']=int(550000000).to_bytes(8,'big').hex()
            point['after'][-1]='U64(550000000)'
            reason = 'Approval sees price before debit'
        check = lambda: extension(k,tr,point,roles[point['frame']],Counter(),Counter())
    elif k=='CALL-045':
        first = next(p for p in points if p['op']==0x90)
        first['before'][-1] = 'Bytes(01'+'00'*958+')'
        reason = 'Log changed at constant size'
        check = lambda: logs(k,roles,points,Counter())
    elif k=='LNK-030':
        stale = dict(tr)
        stale['prior'] = dict(tr['prior'])
        # Remove the new local method while preserving all other links.
        addr = 'c9'+C[5]
        raw = bytes.fromhex(stale['prior'][addr])
        head,hook,func = cs.split_image(raw)
        retained = [f for f in func if int.from_bytes(f[:4],'big')!=4]
        assert len(retained)+1==len(func)
        changed = head+bytes([len(hook)])+b''.join(hook)+len(retained).to_bytes(2,'big')+b''.join(retained)+bytes(10)
        stale['prior'][addr] = changed.hex()
        stale['prior']['ca'+C[5]] = (changed[1:3]+len(changed).to_bytes(4,'big')+sha3_256(changed).digest()).hex()
        assert 4 not in cs.image(changed.hex())[3]
        reason = 'Missing post-edit local override'
        check = lambda: calls(k,stale,x,roles,fb,points,labels,Counter())
    else:
        assert k in ('IR-001','XIT-040')
        i = int(k=='XIT-040')
        raw = bytearray.fromhex(fb[i][2])
        raw[3 if i==0 else 4] ^= 1
        altered[i] = (i,sha256(raw).hexdigest(),raw.hex(),*fb[i][3:])
        reason = 'Altered inherited Payable' if i else 'Altered IR exit displacement'
        check = lambda: programs(k,tr,altered)
    try:
        check()
    except AssertionError:
        return reason
    raise AssertionError(f'{k} accepted corrupt data for {reason}')


def projected_records(file,indices):
    head = next(file).decode().rstrip('\n').split('\t')
    assert head[:3]==['id','block','tx']
    for line in file:
        identity,pos,_ = line.split(b'\t',2)
        if indices.get(identity)==pos:
            fields = line.decode().rstrip('\n').split('\t')
            assert len(fields)==len(head)
            yield fields


def replay_frame(k,idx,z,tx,derived):
    # Rebuild the frame and stack tables from the observer's raw event
    # stream and compare to the corresponding archived rows in order.
    fb = []

    def emit(name,*items):
        if name=='frames':
            fb.append(items[3:])
        expected = next(derived[name])
        actual = [str(value) if value is not None else '-' for value in items]
        assert expected==actual,(k,idx,z,name)

    writes = {name:(lambda *args,name=name:emit(name,*args)) for name in derived}
    sites = frames.transaction(tx,(k,idx,z),Counter(),writes)
    return fb,sites


COLUMNS = ('frames sites calls entered inherited borrowed nonzero_revision same_candidate_body tail '
           'returns converted_input converted_output gates argv_refused cost_refused return_refused '
           'old_would_stop old_program_changed old_input_changed old_indistinguishable '
           'kernel edit no_approval_frame distinct length_tie_resolved same_body old_body_distinct '
           'mutable_initial alias_returns alias_stamps extensions disabled dispatched transfers '
           'transfer_stopped handler_failed typed_query query_bytes oversize context sput sget overlay '
           'changed_read selection_resets restored_read log_complete log_interrupted').split()


def labels(k,record,stats):
    if k in LOCAL:
        return 'Primary draft. No ordinary focal trace.'
    if k in cs.contract_traces.STATIC:
        return 'Static action eligibility precedes frame execution.'
    notes = []
    if record['status']=='BLOCKED':
        notes.append('D/E state remains seeded.')
    if k in ('IR-015','IR-036'):
        notes.append(cs.CONTROL[k])
    if stats['same_body']:
        notes.append('Old G and J agree byte for byte.')
    if stats['same_candidate_body']:
        notes.append('Several matching selectors share code.')
    if stats['old_indistinguishable']:
        notes.append('Some method bodies and inputs would agree at opening.')
    if stats['mutable_initial']:
        notes.append('Meter references reflect later list appends.')
    if stats['kernel']:
        notes.append('No instruction trace inside the guest.')
    if k=='ENV-042':
        notes.append('Returned contexts confirm K then C despite identical bodies.')
    if not stats['frames']:
        notes.append('No VM frame in the focal attempt.')
    return ' '.join(notes) or '-'


def case(k,base,witness,record,row,derived):
    meta = row['scope']
    provenance = row['frames']
    assert record.data['id']=='FRAMES.'+k and record.data['status']=='MATCH'
    assert base.key==k and witness.key=='WITNESS.'+k
    assert str(record.line)==provenance['line'] and record.sha==provenance['digest']
    assert str(base.line)==provenance['source_line']==meta['source_line']
    assert base.sha==meta['source_sha256'] and base.data['status']==meta['status']
    assert witness.sha==meta['witness_sha256'] and str(witness.line)==meta['witness_line']
    assert frames.CASES[k]['decision']==meta['decision'] and frames.CASES[k]['reach']==meta['reach']
    assert len(record.data['notes'])==len(base.seq)
    stats = Counter()
    approvals_seen,paths,queries,log,cell,controls,source_approvals,source_routes = ([] for _ in range(8))
    focal = contracts.focal(k,base.seq)
    if not focal:
        assert k in LOCAL and not meta['focal']
    else:
        target, = focal
        i, = [j for j,b in enumerate(base.seq) if b is target]
        assert str(i)==meta['focal']
        note = record.data['notes'][i]
        assert note.startswith('FRAME ')
        observed = json.loads(note[6:])
        assert observed['hash']==target['hash'] and observed['result']==meta['actual']==target['outcome']
        traces = cs.focal_observations(base,witness,i)
        db = cs.evidence_table(k,target,witness,i)
        initial = cs.opening(target)
        current = dict(initial)
        visible = {a[2:]:status(v) for a,v in current.items() if a.startswith('ce')}
        txs = observed['attempts']
        assert len(txs)==1+(len(traces) or int(k in cs.contract_traces.STATIC))
        for slot,tx in enumerate(txs):
            fb,sites = replay_frame(k,i,slot,tx,derived)
            if not slot or not traces:
                assert not fb and not sites and tx['cost']==[0,0,0]
                continue
            tr = traces[slot-1]
            assert tr['slot']==slot
            tr['height'] = target['height']
            tr['start'] = dict(current)
            tr['opening'] = initial
            tr['edited'] = {key[2:] for key in initial if key.startswith('c9') and current[key]!=initial[key]}
            assert all(tr['prior'][key]==current[key] for key in current if key.startswith(('c9','ca')))
            tr['ordinal'] = sum(len(b.get('gas',()))-1 for b in base.seq[:i])+slot-1
            compare_diagnostic(k,tr,tx,fb,sites,stats)
            hooks = [cs.edit(raw,tr) for raw in tr['tx']['actions'] if raw.startswith('0029')]
            assert len(hooks)<=1
            source_approvals.extend(hooks)
            if hooks:
                approvals_seen.append(approvals(tr,hooks,fb,stats))
            if k.split('-')[0] in cs.DYNAMIC:
                links = cs.route(k,tr,hooks[0] if hooks else '')
            else:
                links = cs.ir_route(k,frames.CASES[k],tr)
            source_routes.extend(links)
            binding = programs(k,tr,fb)
            paths.extend(calls(k,tr,tx,binding,fb,sites,links,stats))
            counts = Counter()
            for n,s in enumerate(sites):
                if s['op'] not in (0,6,7,8,9,10):
                    continue
                entry = binding[s['frame']]
                value = extension(k,tr,s,entry,counts,stats)
                instr = entry[3][s['pc']:s['pc']+2].hex()
                suffix = '+' if s['after'] is not None else '-'
                queries.append(f'{slot}.{n} {instr}@{cs.label(entry[2])}{suffix} {value}')
            log.extend(logs(k,binding,sites,stats))
            mutant = negative(k,tr,tx,hooks,links,fb,sites,binding,visible,db)
            if mutant:
                controls.append(mutant)
            cell.extend(tracked_cells(k,tr,binding,sites,visible,db,stats))
            for actor,_,_,_,key,_,_,_,after,fate,_ in db['writes']:
                if actor==slot and fate in ('frozen','unpublished'):
                    if after is None:
                        current.pop(key,None)
                    else:
                        current[key]=after
        assert ' | '.join(source_approvals)==meta['approvals']
        assert ' | '.join(source_routes)==meta['dispatch']
        for key,column in [('edit','edits'),('calls','calls'),('sput','sput'),('overlay','overlay'),
                           ('log_complete','logs')]:
            assert stats[key]==int(meta[column]),(key,stats[key],meta[column])
        assert stats['entered']+stats['kernel']+stats['gates']+stats['argv_refused']+stats['cost_refused']==stats['calls']
        assert stats['distinct']+stats['same_body']+stats['no_approval_frame']==stats['edit']
        assert stats['typed_query']+stats['handler_failed']+stats['transfers']+stats['oversize']==stats['dispatched']
    assert len(controls)==int(k in NEGATIVE)
    return dict(id=k,status=meta['status'],reach=meta['reach'],prediction=meta['decision'],
                outcome=meta['actual'],focal=meta['focal'],notes=labels(k,meta,stats),
                source_line=base.line,source_sha256=base.sha,witness_line=witness.line,witness_sha256=witness.sha,
                frame_line=record.line,frame_sha256=record.sha,negative_control=''.join(controls),
                **{name:stats[name] for name in COLUMNS},approvals=' | '.join(approvals_seen),
                routes=' | '.join(paths),extensions_seen=' | '.join(queries),cell_flow=' | '.join(cell),
                log_operands=' | '.join(log))


def run(journals,checks,out):
    topics = set(contracts.TOPICS.split())
    keys = [k for k in frames.CASES if k.split('-')[0] in topics]
    scope = unique(checks/'contracts-scope.tsv')
    directory = checks/'frames'
    index = unique(directory/'cases.tsv')
    assert len(topics)==23 and len(keys)==1555 and set(scope)==set(keys)
    assert set(scope)<=index.keys()
    indices = {k.encode():r['focal'].encode() for k,r in scope.items() if r['focal']}
    primary = cs.load(source(journals,'semantic_contracts'),set(keys))
    witnesses = cs.load(source(journals,'semantic_witnesses'),{'WITNESS.'+k for k in keys})
    seen = {}
    with ExitStack() as files:
        derived = {name:projected_records(files.enter_context(contents(directory/(name+'.tsv.zst'))),indices)
                   for name in ('frames','sites','transactions')}
        for line,entry,raw in journal(source(journals,'semantic_frames'),only={'FRAMES.'+k for k in keys}):
            record = cs.Record(line,entry,sha256(raw).hexdigest())
            k = record.key.removeprefix('FRAMES.')
            assert k not in seen
            try:
                seen[k] = case(k,primary[k],witnesses['WITNESS.'+k],record,
                               dict(scope=scope[k],frames=index[k]),derived)
            except Exception as exc:
                raise RuntimeError(f'{k} observer line {line}') from exc
        assert all(next(rows,None) is None for rows in derived.values())
    assert seen.keys()==set(keys)
    tsv(out,[seen[k] for k in keys])
    print('Contract dispatch cases',len(seen),'rejected mutations',len(NEGATIVE))
    print('Cases by status',dict(Counter(r['status'] for r in seen.values())))
    print('Observations',{col:sum(r[col] for r in seen.values()) for col in COLUMNS})


if __name__=='__main__':
    run(*(Path(x) for x in sys.argv[1:]))
