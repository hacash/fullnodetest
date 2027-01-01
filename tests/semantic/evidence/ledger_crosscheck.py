"""Audit whole-tree inputs and settlement order against the frozen ledger rows."""

from collections import Counter
from copy import deepcopy
import csv
from hashlib import sha256
import json
from pathlib import Path
import re
import sys

from journals import by_id, journal, source, tsv
import ledger_cases as lc
from receiver_cases import contract
from witnesses import decode_events
from hook_timeline import Log, TRUE, FALSE, NIL, hac
from types import SimpleNamespace

A,B,C,M = (lc.ROLES[r] for r in "ABCM")
HAC = lc.HAC
# These failures precede the transaction identifier check. The next group
# performs that check but fails before recording an identifier.
EARLY = {
    'AST': {23,25,26,27,31,43,44}, 'BLK': {24,25}, 'GAS': {2,3},
    'ERA': {2,4,9,14,16,27,33,34}, 'PAY': {2,18}, 'TEX': {2,37,42,43},
    'TX': {2,10,11,13,18,21,22,25,26,27,29,31,32,36,39,40,43,44,
           47,48,49,50,51,52,53,54,56,58,59,67},
}
READ_ONLY = {
    'BLK': {28,29}, 'ERA': {6,13,51}, 'GAS': {7}, 'TX': {15,16,65,66,70,71,72}
}
# Last transaction suppressed after an earlier refusal in a three-item block.
SKIP = {'BLK-032','TEX-003','PAY-007','ERA-042'}
SEEN = {'TX-065':[900000], 'TX-066':[899999], 'TX-069':[63448],
        'TX-070':[63448,63449], 'TX-071':[63447], 'TX-072':[63448],
        'BLK-028':[900000], 'BLK-029':[63448], 'ERA-006':[33033],
        'ERA-013':[199999], 'ERA-051':[1600000]}


def stages(k,b,w,trace):
    topic,num = k.split('-')
    num = int(num)
    opening = b['publication']
    assert b['outcome']==w['outcome']==trace['result']
    assert b['hash']==trace['hash']==w['input']['hash']
    txs = w['input']['txs']
    count = len(txs)-int(k in SKIP)
    assert len(trace['attempts'])==count
    success = b['outcome']=='ACCEPT'
    expected = ['save','commit']*(count-1)+['save','commit' if success else 'undo']
    boundaries = []
    ids = []
    old = []
    actor = -1
    after = False
    author = []
    for ev in w['events']:
        if ev[0] in ('save','commit','undo') and ev[1]==0:
            boundaries.append(ev[0])
            if ev[0]=='save':
                actor += 1
                ids.append('')
                after = False
            else:
                assert ev[2] is True
                after = True
        elif ev[0] in ('read','write','delete') and ev[1].startswith('0a') and len(ev[1])==66:
            assert not after and actor>=1 and ev[1]=='0a'+txs[actor]['id']
            assert ev[0] in ('read','write')
            ids[actor] += ev[0][0]
            if ev[0]=='read' and ev[2] is not None:
                old.append(int(ev[2],16))
            if ev[0]=='write':
                assert int(ev[2],16)==b['height']
        elif ev[0]=='write' and ev[1]=='0b'+M and topic=='BLK':
            author.append(('post' if after else actor,lc.holding({ev[1]:ev[2]},M)))
    assert expected==boundaries
    assert old==SEEN.get(k,[])
    assert ids[0]=='' and ids[1:-1]==['rw']*max(0,count-2)
    if count>1:
        phase = '' if num in EARLY[topic] else 'r' if num in READ_ONLY.get(topic,()) else 'rw'
        assert ids[-1]==phase
    if success:
        assert opening['status']=='COMMIT_REOPEN' and opening['after']!=opening['before']
        assert len(b['gas'])==len(txs)
        if 'changes' in b:
            actual = {key[2:]:int(value,16) for key,_,value in b['changes']
                      if key.startswith('0a') and len(key)==66}
            assert actual=={tx['id']:b['height'] for tx in txs[1:]}
    else:
        assert opening['status']=='UNCHANGED' and opening['before']==opening['after']
        assert 'receipts' not in b and 'changes' not in b and 'gas' not in b
    assert [e for e in w['events'] if e[0]=='freeze']==[['freeze',True]]*success
    if topic=='BLK' and 25<=num<=36:
        unit = 10**246
        fee = {26:11,27:11,31:20,33:30}.get(num,0)
        found = [(0,8*HAC)]
        if num in (30,32):
            found.append((2 if num==30 else 1,0))
        if num==31:
            found.extend([(1,801*unit),(2,unit),(2,0)])
        if fee:
            found.append(('post',(800 if num!=31 else 0)*unit+fee*unit//10))
        if num in (34,35):
            found.append(('post',8*HAC+(10**225 if num==35 else 0)))
        if num==36:
            found = [(0,lc.N*10**225),('post',lc.N*10**225)]
        assert author==found,(author,found)
    return dict(regular=count-1, unattempted=len(txs)-count,
                committed=count-1+int(success), undone=int(not success),
                id_trace=','.join(ids[1:]) or '-', prior_ids=','.join(map(str,old)) or '-')


def split(text):
    level, start = 0,0
    for i,v in enumerate(text):
        if v in '([{':
            level+=1
        elif v in ')]}':
            level-=1
        elif v==',' and level==0:
            yield text[start:i]
            start=i+1
    assert level==0
    yield text[start:]


def schedule(n,seq):
    """Expand the frozen notation, including branches that never execute."""
    q = re.sub('^h (type 2 )?', '', seq)
    q = {22:'F3,Q4',37:'prior,S11[S22[W,R],Q3]',
         38:'budget,S11[R,P2]',39:'budget,S11[R,P2]'}.get(n,q)
    if n==37:
        assert seq=='h same tx U,S11[S22[W,R],Q3]'
    if n==22:
        assert seq=='h same block separate tx P2 then tx F3,Q4'
    def expand(s):
        if s.startswith('I('):
            children = []
            for item in split(s[2:-1]):
                inner = expand(item)
                if not item.startswith('S'):
                    inner = 'S11',[inner]
                children.append(inner)
            return 'I',children
        if s.startswith('S'):
            terms = s[4:-1]
            match = re.fullmatch('P1 repeated ([0-9]+) times',terms)
            if match:
                return s[:3],[('P1',[])]*int(match[1])
            return s[:3],[expand(x) for x in split(terms)] if terms else []
        if s.startswith(('W⁴','W⁵')):
            inner = expand(s[3:-1])
            for _ in range(4 if s.startswith('W⁴') else 5):
                inner = 'S11',[inner]
            return inner
        return s,[]
    return [expand(s) for s in split(q)]


def raw(n,node):
    name,children = node
    if name=='I' or name.startswith('S'):
        head = '001a' if name=='I' else '00190'+name[1]+'0'+name[2]+f'{len(children):02x}'
        return head+''.join(raw(n,k) for k in children)
    if re.fullmatch('[PQLF][1-4]',name):
        who,d = name
        amount = 'f8010'+d
        return {'P':'0001'+B+amount,'Q':'0001'+C+amount,
                'L':'000e'+B+C+amount,'F':'0413'+B+amount+'00'*12}[who]
    d = contract(lc.ROLES['W'],n)
    if name=='U' and n==43:
        return '0029f90101'+d+'000000010000000001410000000000022bee00000000'
    return {'T':'041200000dbba000000dbba0', 'X':'041200000dbba100000dbba0',
            'R':'041200000dbba10000000000','E(C)':'04140001'+C,
            'F(2,5)':'0413'+B+'f80102'+'00'*7+'05'+'00'*4,
            'K{0}':'04110100000000', 'K{7}':'04110100000007','K{}':'041100',
            'EnvHeight':'0701','M(integer 1)':'002c00000000000225ee',
            'M(Bool true)':'002c0000000000022aee','M(Bool false)':'002c0000000000022bee',
            'J':'0001'+d+'f80102','U':'0001'+d+'f80102','W':'0001'+d+'f80102',
            'prior':'0001'+contract(lc.ROLES['W'],800)+'f00101',
            'budget':'002c000000000004fd00'+f'{56-n:02x}'+'ef'}[name]



class Walk:
    """Fold only these AST schedules. Keep work on rollback and drop the child's emitted events."""
    def __init__(self,n):
        self.n = n
        self.credit = 2 if n==21 else 0
        self.log = []
        self.edges = 0
        self.events = []

    def child(self,path,entry):
        if self.n==38 and self.edges==1:
            return 'budget'
        self.edges+=1
        start,amount = len(self.events),self.credit
        v = self.visit(path,entry)
        if v!='ok':
            self.credit = amount
            del self.events[start:]
        return v

    def visit(self,path,entry):
        tag,seq = entry
        self.log.append(path+'='+tag)
        if tag.startswith('S'):
            lo,hi = map(int,tag[1:])
            if not lo<=hi<=len(seq)<=200:
                return 'fault'
            mask = 0
            for i,item in enumerate(seq):
                if mask.bit_count()==hi:
                    break
                v = self.child(path+'.'+str(i),item)
                if v=='ok':
                    mask |= 1<<i
                elif v!='revert':
                    return v
            if mask.bit_count()<lo:
                return 'revert'
            self.events.append((path,3,2,f'{len(seq):02x}'+mask.to_bytes((len(seq)+7)//8,'little').hex()))
        elif tag=='I':
            result = self.child(path+'.0',seq[0])
            if result not in ('ok','revert'):
                return result
            chosen = 1 if result=='ok' else 2
            result = self.child(f'{path}.{chosen}',seq[chosen])
            if result!='ok':
                return result
            self.events.append((path,3,1,'01' if chosen==1 else '00'))
        elif tag in ('K{}','X','M(integer 1)'):
            return 'fault'
        elif tag in ('K{7}','R','M(Bool true)','F(2,5)'):
            return 'revert'
        elif tag.startswith('F'):
            if self.n==40:
                return 'io'
            if self.credit<int(tag[1]):
                return 'revert'
        elif tag in ('U','W','J'):
            if self.n in (34,35):
                return 'revert' if self.n==34 else 'fault'
            assert self.n in (36,37,42)
        elif tag=='prior':
            self.events.append((path,2,1,A+contract(lc.ROLES['W'],800)+'01f0010101'))
        elif tag[0] in 'PQL':
            d = int(tag[1])
            if tag[0]=='P':
                self.credit+=d
            if tag[0]=='L':
                assert self.credit>=d
                self.credit-=d
            src = B if tag[0]=='L' else A
            dst = B if tag[0]=='P' else C
            op = '0e' if src==B else '01'
            self.events.append((path,2,1,src+dst+f'01f801{d:02x}'+op))
        else:
            assert tag in ('T','K{0}','budget','M(Bool false)')
        return 'ok'


def ast_trace(n,b,w,f,description):
    supplied = w['input']['txs']
    tx = supplied[-1]
    seq = schedule(n,description['sequence'])
    assert tx['actions']==[raw(n,node) for node in seq]
    assert tx['kind']==(2 if n==44 else 3)
    assert tx['gas_tier']==(0 if n==44 else 1 if n in (38,39) else 72)
    assert tx['main']==A and lc.raw_amount(tx['fee'])==lc.ZHU
    state = dict(b['publication']['opening'])
    if n==21:
        assert lc.holding(state,B)==2*HAC and lc.holding(state,B,'SAT')==4
    if n==22:
        assert supplied[1]['actions']==[raw(n,('P2',[]))]
    walk = Walk(n)
    if n==22:
        walk.credit = 2
    outcome = 'prepare' if n in EARLY['AST'] else 'ok'
    for pos,entry in enumerate(seq):
        if outcome=='ok':
            outcome = walk.visit(str(pos),entry)
    if n==42:
        assert outcome=='ok'
        outcome = 'late'
    assert (outcome=='ok')==(b['outcome']=='ACCEPT')
    if n==41:
        assert walk.edges==2
    elif n not in (22,29):
        assert walk.edges==int(re.search(r'\bG(\d+)',description['cost'])[1])
    if outcome=='ok':
        emitted = []

        def event(_,slot,idx,path,ns,code,ver,body):
            if slot==1 and ns!=1:
                assert ver==1
                emitted.append((path,ns,code,body))
        decode_events(b['receipts'],event,[b['hash']])
        assert emitted==walk.events,(emitted,walk.events)
        paid = 40*walk.edges+sum(f['attempts'][-1]['cost'])
        assert b['gas'][1]==[paid,paid]
    # Consult the observable balance reads at the outer overlay, including
    # reads by discarded branches. Nested cached reads can be invisible.
    expected = {1:'B0B2',2:'B0B0C0',3:'B0',4:'B0',7:'B0',8:'B0',10:'B0B2C0',
                11:'B0B0C0',12:'B0',13:'B0C0',15:'B0B3',17:'B0C0',18:'B0',
                21:'B2C0',22:'B0B2',24:'B0',30:'B0',32:'C0',33:'B0',34:'C0',
                36:'C0',37:'C0',39:'B0',40:'B!',41:'C0',42:'B0'}.get(n,'')
    seen = ''
    for op,*values in w['events']:
        if op=='read' and values[0] in ('0b'+B,'0b'+C):
            k,v = values
            seen+='B' if k[2:]==B else 'C'
            if n==40:
                assert v and len(v)==2
                seen+='!'
            else:
                value = lc.holding({k:v},k[2:])
                assert value%HAC==0
                seen+=str(value//HAC)
    assert seen==expected,(seen,expected)
    observed = f['attempts'][-1]
    log = Log(SimpleNamespace(p=A),state,observed,tx)
    if n in (3,14,16,32,33,41):
        log.main('U8(1)' if n in (3,14,16) else FALSE if n==33 else TRUE)
    if n in (38,39):
        log.main()
        left = 147-sum(observed['cost'])
        assert left==79+(n-38) and left-40*walk.edges==(39 if n==38 else 0)
    old = contract(lc.ROLES['W'],800)
    d = contract(lc.ROLES['W'],n)
    if n==37:
        log.entry(65,old,A,['Bytes([240, 1, 1])'],'U8(0)')
    if n in (34,35,36,37,42):
        log.entry(65,d,A,[hac(2)],{34:TRUE,35:'U8(1)'}.get(n,'U8(0)'))
    if n in (36,37,42):
        assert log.calls(9,1)==[NIL]*(1+(n==37))
        puts = [s['before'][-2:] for s in log.native(112)]
        assert puts==[['Bytes(78)',f'U8({p})'] for p in {36:[7],37:[3,7],42:[]}[n]]
    if n==36:
        assert log.native(144)[0]['before'][-2:]==['Bytes(6c)','Bytes(01020304050607)']
        assert observed['cost'][2]==8
    if n==37:
        log.entry(50,old,result='U8(0)')
        assert log.calls(113)==['U8(3)']
    if n==42:
        log.entry(50,d,result=TRUE)
        assert observed['exit']['chain'][-1]['contract']==d
    log.complete()
    return dict(ast_edges=walk.edges,ast_inputs=' '.join(walk.log) or '-',
                ast_effect=outcome,outer_reads=seen or '-')



def data(folder,results,name,prefix):
    out = {}
    for _,r,raw in journal(source(folder,'semantic_'+name),only={prefix+k for k in results}):
        k = r['id'][len(prefix):]
        assert k not in out and r['status']=='MATCH'
        if prefix=='WITNESS.':
            assert sha256(raw).hexdigest()==results[k]['witness_sha256']
        out[k] = r['notes']
    assert out.keys()==results.keys()
    return out


def controls(k,b,w,f,description):
    if k not in ('AST-004','AST-010','AST-037','BLK-031','TX-070'):
        return 0
    trial = deepcopy(w)
    if k=='AST-004':
        a = trial['input']['txs'][-1]['actions']
        a[0] = a[0][:-2]+'05'
    if k=='AST-010':
        e = [x for x in trial['events'] if x[:2]==['read','0b'+B]]
        e[1][2] = None
    if k=='AST-037':
        f = deepcopy(f)
        read = next(e for e in f['attempts'][-1]['events'] if
                    e[0]=='enter' and e[1]==2 and e[-1][-1]=='U8(3)')
        read[-1][-1] = 'U8(7)'
    if k=='BLK-031':
        writes = [i for i,x in enumerate(trial['events']) if x[:2]==['write','0b'+M]]
        a,z = writes[-2:]
        trial['events'][a],trial['events'][z] = trial['events'][z],trial['events'][a]
    if k=='TX-070':
        e = [x for x in trial['events'] if x[0]=='read' and x[1].startswith('0a')]
        e[-1][2] = e[0][2]
    try:
        if k.startswith('AST-'):
            ast_trace(int(k[-3:]),b,trial,f,description)
        else:
            stages(k,b,trial,f)
    except AssertionError:
        return 1
    raise AssertionError(('undetected mutation',k))


def audit(folder,checks,out):
    with (checks/'ledger-cases.tsv').open() as stream:
        table = {r['id']:r for r in csv.DictReader(stream,delimiter='\t')}
    catalog = {k:v for k,v in by_id('catalog/cases').items() if k.split('-')[0] in lc.TOPICS}
    assert len(catalog)==337 and table.keys()==catalog.keys()
    witnesses = data(folder,table,'witnesses','WITNESS.')
    frames = data(folder,table,'frames','FRAMES.')
    verified = {}
    for name in ('semantic_ledger','semantic_sweeps'):
        for _,r,raw_line in journal(source(folder,name),only=table):
            k = r['id']
            entry = table[k]
            assert k not in verified and sha256(raw_line).hexdigest()==entry['record_sha256']
            description = catalog[k]
            assert sha256('\t'.join(description.values()).encode()).hexdigest()==entry['row_sha256']
            kind = entry['scope']
            is_local = k in lc.LOCAL
            if is_local:
                assert entry['focal']=='-'
                i = 0
            else:
                i = int(entry['focal'])
                if k in ('PAY-048','PAY-049'):
                    assert i==0
                else:
                    assert [n for n in r['notes'] if n.startswith('FOCAL ')]==[f'FOCAL {i}']
            b = r['blocks'][i]
            wn,fn = witnesses[k][i],frames[k][i]
            row = dict(id=k,scope=kind,anchor='healthy-sibling' if is_local else str(i),
                       observed=b['outcome'],regular='-',unattempted='-',committed='-',
                       undone='-',id_trace='-',prior_ids='-',ast_edges='-',ast_inputs='-',
                       ast_effect='-',outer_reads='-',negative=0)
            try:
                if kind=='ADMISSION':
                    assert b['outcome']=='REJECT' and fn==wn=='ADMISSION '+json.dumps(b['stage'])
                    assert b['publication']['before']==b['publication']['after']
                else:
                    assert wn.startswith('OBSERVED ') and fn.startswith('FRAME ')
                    w,f = json.loads(wn[9:]),json.loads(fn[6:])
                    if is_local:
                        assert b['outcome']=='ACCEPT'
                    else:
                        row.update(stages(k,b,w,f))
                    if k.startswith('AST-'):
                        row.update(ast_trace(int(k[-3:]),b,w,f,description))
                    row['negative'] = controls(k,b,w,f,description)
            except Exception as exc:
                raise ValueError(k) from exc
            verified[k] = row
    assert verified.keys()==catalog.keys()
    assert sum(v['negative'] for v in verified.values())==5
    tsv(out,[verified[k] for k in sorted(verified)])
    print('Ledger cross-check',len(verified),Counter(v['scope'] for v in verified.values()))
    print('Regular transaction attempts',sum(v['regular'] for v in verified.values() if v['regular']!='-'))
    print('Rejected data controls',sum(v['negative'] for v in verified.values()))


if __name__=='__main__':
    if len(sys.argv)!=4:
        raise SystemExit('usage: ledger_crosscheck.py JOURNALS CHECKS OUTPUT.tsv')
    audit(*map(Path,sys.argv[1:]))

