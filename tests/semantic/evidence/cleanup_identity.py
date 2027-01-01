"""Bind signed cleanup controls to historical inputs and terminal frame owners."""

from collections import Counter
from copy import deepcopy
from dataclasses import dataclass
from hashlib import sha256
import json
from pathlib import Path
import re
import sys

import frames
import hook_timeline as h
import receiver_cases as rc
from journals import block, journal, source, tsv

LIMIT = 18009
NOW = 1700000000
PREFIX = 'CONTROL.CI.'
READ = '97ee'
DEFER = ('38eb20dc7140bc0120dc46704071080136'
         '28091ae405220100e10328091c48a2e4022aee4096ef')


@dataclass
class Plan:
    key: str
    p: str
    pairs: int
    width: int
    batch: bool

    def a(self, i):
        return rc.contract(self.p,i)

    @property
    def before(self):
        return 49*self.batch*(1+self.pairs)+198*self.pairs+34*self.width

    @property
    def bodies(self):
        return min(2*self.pairs+self.width,(LIMIT-self.before)//81+1)

    def drain(self,lo,hi):
        queue = []
        for x in range(1,self.pairs*2+1,2):
            queue.append((x,0))
            if x==1:
                queue.extend((x,k) for k in range(lo,hi+1))
            queue.append((x+1,0))
        return list(reversed(queue))

    def targets(self,lo,hi):
        return [self.a(x)+f'{k:02x}' for x,k in self.drain(lo,hi)]

    def main(self, initial):
        if self.batch:
            code = ''.join('222d'+self.a(x)+self.a(x+1)+'f80101000e'
                           for x in range(1,self.pairs*2+1,2))
            return [main(initial+code+'ef')]
        return ([main(initial+'ef')] if initial else [])+[
            '000e'+self.a(x)+self.a(x+1)+'f80101' for x in range(1,self.pairs*2+1,2)]


def main(program):
    return '002c00000000'+f'{len(program)//2:04x}'+program


def tape(targets):
    assert len(targets)<=36
    return '20dc2570'+''.join(f'20{i:02x}22{len(raw)//2:02x}'+raw+'70'
                              for i,raw in enumerate(targets,1))


def padding(cost):
    assert cost>=0
    arithmetic = '252525c642'
    repeat,tail = divmod(cost-2,133) if cost>=135 else (0,cost)
    code = f'21{repeat:04x}'+arithmetic*8+'bd0140e4d342' if repeat else ''
    groups,rest = divmod(tail,16)
    return code+arithmetic*groups+'fe'*rest


def block_pair(pub, trace):
    block(pub,Counter(),full=True)
    assert pub['hash']==trace['hash'] and pub['outcome']==trace['result']
    assert len(trace['attempts'])==int(pub['wire'][150:158],16)
    assert not trace['attempts'][0]['events']
    assert all(t['error'] is None for t in trace['attempts'][:-1])
    if 'action ast select must succeed' in pub.get('error',''):
        assert trace['result']=='REJECT' and trace['attempts'][-1]['error'] is None
    else:
        assert (trace['attempts'][-1]['error'] is None)==(trace['result']=='ACCEPT')


def assert_parent(b, parent, height):
    assert b['height']==height
    assert b['parent']==parent['child']
    assert dict(b['publication']['opening'])==rc.close(parent)


def signed_actions(q,b,serial,actions,listed=0):
    """Bind type, time, address table, fee, action bytes, signature count and tier."""
    raw = bytes.fromhex(b['wire'])
    table = [q.p]+[q.a(i) for i in range(1,listed+1)]
    addresses = (f'{20+len(table):02x}' if listed else '')+''.join(table)
    prefix = f'03{NOW-30+serial:010x}'+addresses+'f40101'+f'{len(actions):04x}'
    assert raw[131:-99].hex()==prefix+''.join(actions)+'0001'
    assert raw[75:79]==b'\x00\x00\x00\x02' and raw[-2:]==b'c\x00'
    assert raw[-99] in (2,3) and any(raw[-66:-2])
    return dict(main=q.p,addresses=table,actions=actions)


def observe(q,pair,serial,actions,listed=0):
    b,t = pair
    packet = signed_actions(q,b,serial,actions,listed)
    tx = t['attempts'][1]
    sink = {k:lambda *v:None for k in frames.FIELDS}
    frames.transaction(tx,(q.key,0,1),Counter(),sink)
    return h.Log(q,dict(b['publication']['opening']),tx,packet)


def transfer_entries(z,q,lo,hi,checking):
    code = DEFER if checking else 'ef'
    permit = '28090142'
    extended = permit+''.join(f'2201{k:02x}0915090142' for k in range(lo,hi+1))+'ef'
    caller = z.main() if q.batch or checking or z.signed['actions'][0].startswith('002c') else None
    for j in range(q.pairs):
        x,y = j*2+1,j*2+2
        sender = z.entry(55,x,y,[h.hac(1)])
        receiver = z.entry(65,y,x,[h.hac(1)])
        assert sender.code.hex()==(extended if j==0 else permit+'ef')
        assert receiver.code.hex()==permit+'ef'
        for c in map(q.a,(x,y)):
            assert z.images[c][2][50].hex()==code
            if checking:
                assert z.images[c][3][9][2].hex()==READ
        if q.batch:
            act = caller.native(0)[j]
            h.transfer(z,act,x,y,1)
            h.surrounds(z,act,sender,receiver)
    assert z.count['action']==q.batch*q.pairs
    assert z.calls(9,1)==[h.NIL]*(2*q.pairs+hi-lo+1)
    assert [s['before'][-1] for s in z.native(9,21)]==[
        f'Bytes({k:02x})' for k in range(lo,hi+1)]
    assert z.calls(9,21)==['Handle(Handle(..))']*(hi-lo+1)


def cutoff(q,original,pair,i):
    b,t = pair
    assert b['parent']==original['parent'] and b['height']==original['height']
    assert b['publication']['opening']==original['publication']['opening']
    assert b['outcome']=='REJECT'
    spare = LIMIT-q.before-81*i-1
    initial = padding(spare) if q.batch else padding(spare-49) if spare>49 else ''
    z = observe(q,pair,1,q.main(initial))
    transfer_entries(z,q,1,q.width,False)
    charge = LIMIT if q.batch or initial else LIMIT-spare
    assert z.data['cost'][0]==charge and z.data['cost'][1]<=6100
    assert f'compute gas limit exceeded: used {charge+80} > limit {LIMIT}' in b['error']
    # The residual queue is invisible. Only its current owner is attributable
    # from the error. No contract is inferred by matching identical END bytes.
    emitted = [z.take() for _ in range(i+1)]
    assert all(f.code.hex()=='ef' and f.result==h.NIL and f.args==[h.NIL] for f in emitted)
    assert next(z.slots,None) is None and not any(f.call for f in z.f.values())
    owner,_ = q.drain(1,q.width)[i]
    h.exit_path(z,401,owner)
    return owner,charge


def postcondition(q,pair,reads,n,bad):
    b,_ = pair
    code = ''
    for j,(owner,key,val) in enumerate(reads,1):
        code += f'2201{key:02x}15{owner:02x}00000009'
        code += '38' if val is None else f'20{val:02x}a2'
        code += 'eb' if j!=len(reads) else 'ee' if bad else 'a8ee'
    z = observe(q,pair,9,[main(code)],n)
    m = z.main(h.TRUE if bad else h.FALSE)
    assert [h.last(s) for s in m.native(21)]==[
        h.NIL if v is None else f'U8({v})' for _,_,v in reads]
    assert len(m.native(21))==len(reads)
    assert all(f.code.hex()==READ for f in list(z.f.values())[1:])
    if bad:
        assert b['outcome']=='REJECT' and 'main call return error code' in b['error']
        h.exit_path(z,0)
    else:
        assert b['outcome']=='ACCEPT'
        h.exit_path(z)
    assert next(z.slots,None) is None and len(z.f)==len(reads)+1
    for f,(owner,key,v) in zip(list(z.f.values())[1:],reads,strict=True):
        provider = next(x for x in (q.a(owner), *z.images[q.a(owner)][0]) if 9 in z.images[x][3])
        assert provider==q.a(1 if n==3 else owner)
        assert z.images[provider][3][9][2]==f.code
        assert f.args==[f'Bytes({key:02x})'] and f.call['op']==21
        assert f.result==h.last(f.call)==(h.NIL if v is None else f'U8({v})')


def ordered(q,pairs,lo):
    setup = pairs[0][0]
    good = pairs[4][0]
    assert len(pairs)==7 and setup['height']==899999 and setup['outcome']=='ACCEPT'
    hi = min(lo+15,q.width)
    targets = q.targets(lo,hi)
    schedule = q.drain(lo,hi)
    for j,(b,t) in enumerate(pairs[1:5]):
        assert_parent(b,setup,900000)
        match = list(targets)
        if j==0:
            match[0] = q.a(1)+'00'
        elif j==1:
            match[2*q.pairs-1] = q.a(1)+f'{hi-1 if hi!=lo else 0:02x}'
        elif j==2:
            match[-1] = q.a(1)+f'{lo:02x}'
        mismatch = next((i for i,(x,y) in enumerate(zip(match,targets)) if x!=y),None)
        assert (j==3)==(mismatch is None)==(b['outcome']=='ACCEPT')
        z = observe(q,(b,t),1,q.main(tape(match)))
        transfer_entries(z,q,lo,hi,True)
        reached = schedule if j==3 else schedule[:mismatch+1]
        for i,(owner,kind) in enumerate(reached):
            f = z.entry(50,owner,result=h.TRUE if i==mismatch else h.NIL)
            assert [h.last(v) for v in f.native(8,1)]==[f'Address({q.a(owner)})']
            assert [h.last(v) for v in f.native(9,26)]==[h.TRUE if kind else h.FALSE]
            assert [h.last(v) for v in f.native(9,28)]==([f'Bytes({kind:02x})'] if kind else [])
            assert [h.last(v) for v in f.native(113)]==[f'U8({i+1})',f'Bytes({match[i]})']
            assert [v['before'][-2:] for v in f.native(150)]==(
                [] if i==mismatch else [[f'U8({i+1})']*2])
        if j==3:
            h.exit_path(z)
        else:
            assert '.Deferred return error code 1' in b['error']
            h.exit_path(z,0,schedule[mismatch][0])
        z.complete()
    after = rc.close(good)
    reads = []
    for x in range(1,q.pairs*2+1):
        owner = q.a(x)
        assert rc.balance(after,owner)==(x%2==0)*rc.HAC
        keys = [i for i,(y,_) in enumerate(schedule,1) if x==y]
        assert rc.slots(after,owner)=={chr(i):(2,i) for i in keys}
        reads.extend((x,key,key) for key in keys)
    for bad,pair in zip((True,False),pairs[5:],strict=True):
        assert_parent(pair[0],good,900001)
        postcondition(q,pair,reads,2*q.pairs,bad)
    return len(schedule)


def lockboxes(q,b):
    raw = bytes.fromhex(b['wire'][326:])
    proofs = []
    for libs in range(2):
        length = 12 + 21*libs + int.from_bytes(raw[7+21*libs:9+21*libs],'big')
        proofs.append(raw[:length].hex())
        raw = raw[length:]
    (s,w,l,code),(z,w2,l2,other) = map(h.proof,proofs)
    assert w==w2==b'\xaa' and not l and l2==[q.a(1)]
    assert s!=z and code==other
    images = dict(b['publication']['opening'])
    host = h.image(images['c9'+q.a(1)])
    assert host[2][55]==host[2][65]==code and host[2][50].hex()==DEFER
    for i in (2,3):
        child = h.image(images['c9'+q.a(i)])
        assert child[0]==(q.a(1),) and not child[2] and not child[3]
    return s,z,proofs


def path(q,s,z,reverse):
    a,b = q.a(2),q.a(3)
    return ([(z,b,2),(s,a,3),(b,a,1),(a,b,1)] if reverse
            else [(s,a,3),(z,b,2),(a,b,1),(b,a,1)])


def tokens(q,legs):
    v = []
    for src,dst,d in legs:
        v += [src+dst+f'f801{d:02x}', dst+src+f'f801{d:02x}']
    return v+[legs[1][1]+'00',legs[0][1]+'00']


def main_gate(q,legs,decision,wrong,reenter):
    items = tokens(q,legs)
    if wrong:
        k = wrong-1
        items[k] = items[k^1][:42]+items[k][42:]
    code = '20dc7138eb'+tape(items)
    decline = {'lock':3,'payable':4}.get(decision,0)
    code += f'20dd20{reenter:02x}7020de20{decline:02x}70'
    code += ''.join('222d'+src+dst+f'f801{d:02x}000e' for src,dst,d in legs)
    return main(code+('2aee' if decision=='main' else 'ef')),items


def check_gate_trace(log,legs,decision,wrong,reenter,expected):
    q = log.c
    decline = {'lock':3,'payable':4}.get(decision,0)
    stop = reenter or decline or (wrong if wrong<=8 else 0)
    m = log.main('!' if stop else h.TRUE if decision=='main' else h.NIL)
    assert [h.last(s) for s in m.native(113)]==[h.NIL]
    assert len(m.native(0))==((stop+1)//2 if stop else 4)
    registered = set()
    for j,(src,dst,d) in enumerate(legs):
        act = m.native(0)[j]
        last = stop in (2*j+1,2*j+2)
        h.transfer(log,act,src,dst,d,mode='failed' if last else 'ok')
        visited = []
        for k,(owner,peer) in enumerate([(src,dst),(dst,src)]):
            pos = j*2+k+1
            script = owner.startswith('05')
            role = 'W' if script else 65 if k else 55
            ret = '!' if reenter==pos else h.TRUE if pos==stop else h.FALSE
            f = log.entry(role,owner,peer,[h.hac(d)],ret,provider=None if script else 1)
            visited.append(f)
            assert len(log.by_code[f.code])==4
            assert [h.last(x) for x in f.native(8,1)]==[f'Address({owner})']
            actual = owner+peer+f'f801{d:02x}'
            assert f.native(113)[0]['before'][-2:]==[f'Bytes({actual})','U8(220)']
            assert [h.last(x) for x in f.native(113)[:2]]==[f'U8({pos})',f'Bytes({expected[pos-1]})']
            assert (actual!=expected[pos-1])==(wrong==pos)
            if reenter==pos:
                denied, = f.native(0)
                h.transfer(log,denied,2,3,1,mode='denied')
            else:
                assert not f.native(0)
            if not script and reenter!=pos and wrong!=pos:
                assert [x['before'][-2:] for x in f.native(150)]==[[f'U8({pos})']*2]
                assert [h.last(x) for x in f.native(9,81)]==[h.FALSE if owner in registered else h.TRUE]
                assert len(f.native(9,1))==int(owner not in registered)
                registered.add(owner)
            else:
                assert not f.native(150) and not f.native(9,1)
            if pos==stop:
                break
        h.surrounds(log,act,*visited)
        if last:
            return visited[-1],owner
    return None,None


def check_gate(q,pairs,mode):
    assert len(pairs)==17
    setup = pairs[0][0]
    assert setup['height']==899999 and setup['outcome']=='ACCEPT'
    s,z,proofs = lockboxes(q,pairs[14][0])
    first = path(q,s,z,False)
    kept = path(q,s,z,mode!='plain')
    for pos,(b,t) in enumerate(pairs[1:15],1):
        assert_parent(b,setup,900000)
        reenter = (1,2,5)[pos-1] if pos<=3 else 0
        wrong = pos-3 if 4<=pos<=13 else 0
        active,expected = main_gate(q,kept,'plain',wrong,reenter)
        assert (b['outcome']=='ACCEPT')==(pos==14)
        if mode!='plain':
            lost,attempt = main_gate(q,first,mode,0,0)
            if mode=='group':
                lost = '0019020202'+lost+main('2aee')
            active = '0019010102'+lost+active
        observed = observe(q,(b,t),2,proofs+[active])
        if mode!='plain':
            check_gate_trace(observed,first,mode,0,0,attempt)
            if mode=='group':
                observed.main(h.TRUE)
        _,actor = check_gate_trace(observed,kept,'plain',wrong,reenter,expected)
        if reenter:
            assert 'ActDisabled(223)' in b['error']
            h.exit_path(observed,223,actor,True)
        elif 1<=wrong<=8:
            if mode=='plain':
                cause = observed.data['exit']['chain']
                assert [(e['code'],e['entry'],e['contract'],e['depth']) for e in cause]==[
                    (0,'P2sh' if actor.startswith('05') else 'Abst',actor,1),(1,'Main',None,0)]
            else:
                assert 'action ast select must succeed' in b['error']
                h.exit_path(observed)
        else:
            for i in (9,10):
                owner = kept[10-i][1]
                f = observed.entry(50,owner,result=h.TRUE if i==wrong else h.NIL,provider=1)
                assert [h.last(x) for x in f.native(8,1)]==[f'Address({owner})']
                assert [h.last(x) for x in f.native(9,26)]==[h.FALSE]
                assert [h.last(x) for x in f.native(113)]==[f'U8({i})',f'Bytes({expected[i-1]})']
                assert len(f.native(150))==int(i!=wrong)
                if wrong==i:
                    h.exit_path(observed,0,owner)
                    break
            if not wrong:
                h.exit_path(observed)
        observed.complete()
    good = pairs[14][0]
    state = rc.close(good)
    assert [rc.balance(state,x) for x in (s,z,q.a(1),q.a(2),q.a(3))]==[
        h.rc.HAC*i for i in (6,7,0,3,2)]
    owners = {q.a(2):2,q.a(3):3}
    reads = []
    for i,item in enumerate(tokens(q,kept),1):
        if item[:42] in owners:
            reads.append((owners[item[:42]],i,i))
    for owner in (1,2,3):
        assert rc.slots(state,q.a(owner))=={chr(k):(2,v) for o,k,v in reads if owner==o}
    for o,k,_ in reads.copy():
        reads.extend(((1,k,None),(5-o,k,None)))
    ballots,_ = rc.publication(good,q.p)
    assert [k for _,_,k in ballots]==([] if mode=='plain' else ['02'])
    for bad,pair in zip((True,False),pairs[15:],strict=True):
        assert_parent(pair[0],good,900001)
        postcondition(q,pair,reads,3,bad)



def expected(archive):
    rows = rc.catalog()
    keys = {f'CBK-{n:03}' for n in range(57,65)}
    originals = {}
    requests = {}
    for _,record,_ in journal(source(archive,'semantic_receivers'),only=keys):
        key = record['id']
        assert key not in originals and record['status']=='MATCH'
        c = rc.Case(record,rows[key])
        req = re.fullmatch(r'(Batch|Direct)\((\d+),(\d+)\)',c.row['sequence'])
        q = Plan(key,c.p,int(req[2]),int(req[3]),req[1]=='Batch')
        assert c.offsets==[1] and c.blocks[0]['outcome']==c.row['decision']
        originals[key] = [record['blocks'][:2]]
        requests[f'{PREFIX}BASE.{c.n:03}'] = (q,0)
        for i in range(0,q.bodies,16):
            requests[f'{PREFIX}STOP.{c.n:03}.{i:03}'] = (q,i)
        for lo in range(1,q.width+1,16):
            requests[f'{PREFIX}ORDER.{c.n:03}.{lo:03}'] = (q,lo)
    assert originals.keys()==keys
    for _,record,_ in journal(source(archive,'semantic_frames'),only={'FRAMES.'+k for k in keys}):
        key = record['id'].removeprefix('FRAMES.')
        assert record['status']=='MATCH' and len(originals[key])==1
        originals[key].append(record['notes'][:2])
    assert all(len(v)==2 for v in originals.values())
    for mode in ('plain','lock','payable','main','group'):
        requests[PREFIX+'GATE.'+mode] = (None,mode)
    return requests, originals


def packets(folder,needed):
    result = {}
    for _,row,raw in journal(source(folder,'cleanup_identity')):
        k = row['id']
        assert k in needed and k not in result and row['status']=='MATCH'
        assert row['level']=='BLOCK' and row['blocks']
        result[k] = row, sha256(raw).hexdigest()
    assert result.keys()==needed.keys()
    return result


def negative(label,fn,failures):
    try:
        fn()
    except AssertionError:
        failures.add(label)
        return
    raise AssertionError(('accepted altered evidence',label))


def validate(k,req,originals,record,trace,controls):
    q,offset = req
    category = k.split('.')[2]
    blocks = record['blocks']
    pairs = []
    for b,n in zip(blocks,trace['notes'],strict=True):
        assert n.startswith('FRAME ')
        data = json.loads(n[6:])
        block_pair(b,data)
        pairs.append((b,data))
    touched = 0
    axis = values = '-'
    if category=='BASE':
        prior,ref = originals[q.key]
        assert blocks==prior and trace['notes']==ref
        assert len(blocks)==2
        axis = 'identical-setup-and-payment'
    elif category=='STOP':
        before = originals[q.key][0][1]
        assert len(pairs)==min(16,q.bodies-offset)
        stats = [cutoff(q,before,item,idx) for idx,item in enumerate(pairs,offset)]
        assert record['notes']==[f'STOP {i} {owner} {cost}' for i,(owner,cost) in enumerate(stats,offset)]
        touched = len(stats)
        axis = f'ordinal {offset+1}-{offset+touched}'
        values = ','.join(f'C{owner}' for owner,_ in stats)
        if k==PREFIX+'STOP.058.000':
            changed = deepcopy(pairs[0])
            changed[1]['attempts'][1]['exit']['chain'][0]['contract'] = q.a(1)
            negative('terminal-owner',lambda: cutoff(q,before,changed,0),controls)
            negative('position',lambda: cutoff(q,before,pairs[0],1),controls)
    elif category=='ORDER':
        touched = ordered(q,pairs,offset)
        axis = f'kind {offset}-{min(q.width,offset+15)}'
        values = ','.join('C'+str(x)+('/'+str(z) if z else '')
                          for x,z in q.drain(offset,min(q.width,offset+15)))
        if k==PREFIX+'ORDER.057.001':
            changed = deepcopy(pairs)
            tx = changed[4][1]['attempts'][1]
            e = next(e for e in tx['events'] if e[0]=='enter' and e[-1] and e[-1][-1]=='Bytes(10)')
            e[-1][-1] = 'Bytes(0f)'
            negative('intent',lambda:ordered(q,changed,offset),controls)
            changed = pairs[:5]+list(reversed(pairs[5:]))
            negative('postcondition',lambda:ordered(q,changed,offset),controls)
    else:
        assert category=='GATE'
        q = Plan('HOOK-033..035,047,050..051 / CBK-003,010,015',rc.payer(blocks[1]),0,0,False)
        check_gate(q,pairs,offset)
        touched = 10
        axis = offset
        values = ('W1,C2,W2,C3,C2,C3,C3,C2,C3,C2' if offset=='plain'
                  else 'W2,C3,W1,C2,C3,C2,C2,C3,C2,C3')
        if offset=='payable':
            changed = deepcopy(pairs)
            e = changed[14][1]['attempts'][1]['events']
            x = next(x for x in e if x[0]=='enter' and x[-1] and x[-1][-1].startswith('Address('))
            x[-1][-1] = f'Address({q.p})'
            negative('script-context',lambda:check_gate(q,changed,offset),controls)
            changed = pairs[:1]+[pairs[2],pairs[1]]+pairs[3:]
            negative('denial-site',lambda:check_gate(q,changed,offset),controls)
    assert category=='STOP' or not record['notes']
    return dict(id=k,scope=category,reference=q.key,axis=axis,
                positions=touched,owners=values,blocks=len(blocks),
                accepted=sum(b['outcome']=='ACCEPT' for b in blocks),
                rejected=sum(b['outcome']=='REJECT' for b in blocks),
                frames=sum(tx['frames'] for _,t in pairs for tx in t['attempts']),
                block_set_sha256=sha256(''.join(b['hash'] for b in blocks).encode()).hexdigest())


def stream(folder,section,name):
    nested = folder/section/'cleanup_identity'
    return source(nested if nested.is_dir() else folder,name)


def rechecks(folder,packets):
    pair = {}
    for _,row,raw in journal(stream(folder,'recheck','semantic_envelopes')):
        tag,key = row['id'].split('.',1)
        if not key.startswith(PREFIX):
            continue
        assert tag in ('Q','E') and row['status']=='MATCH'
        k,i = key.rsplit('.',1)
        i = int(i)
        baseline = packets[k][0]['blocks'][i]
        b, = row['blocks']
        assert (tag,k,i) not in pair
        assert (b['hash']==baseline['hash'])==(tag=='Q')
        for field in ('height','outcome','error'):
            assert b.get(field)==baseline.get(field)
        assert b['publication'].keys()>=set(('status','before','after'))
        for field,value in b['publication'].items():
            assert value==baseline['publication'][field]
        assert b.get('gas')==(baseline.get('gas') if tag=='E' else None)
        pair[tag,k,i] = sha256(raw).hexdigest()
    assert len(pair)==sum(2*len(v['blocks']) for v,_ in packets.values())
    return {k:sha256(''.join(pair[tag,k,i] for i in range(len(row['blocks']))
                             for tag in ('Q','E')).encode()).hexdigest()
            for k,(row,_) in packets.items()}


def check(archive,folder,out):
    needed,src = expected(archive)
    raw = packets(folder,needed)
    qe = rechecks(folder,raw)
    rows = {}
    controls = set()
    target = {'FRAMES.'+k for k in raw}
    for _,trace,line in journal(stream(folder,'frames','semantic_frames'),only=target):
        k = trace['id'].removeprefix('FRAMES.')
        assert k in raw and k not in rows and trace['status']=='MATCH'
        try:
            record,digest = raw[k]
            entry = validate(k,needed[k],src,record,trace,controls)
            entry.update(journal_sha256=digest,frames_sha256=sha256(line).hexdigest(),
                         qe_sha256=qe[k])
            rows[k] = entry
        except Exception as exc:
            raise ValueError(k) from exc
    assert rows.keys()==raw.keys()
    assert len(controls)==6
    groups = Counter(row['scope'] for row in rows.values())
    assert groups==dict(BASE=8,STOP=74,ORDER=64,GATE=5)
    canonical = {}
    for k,row in sorted(rows.items()):
        row['same_blocks_as'] = canonical.setdefault(row['block_set_sha256'],k)
    tsv(out,[rows[k] for k in sorted(rows)])
    print('Control IDs',dict(groups),'distinct block sequences',len(canonical))
    print('Block counts', {f:sum(row[f] for row in rows.values())
                           for f in ('blocks','accepted','rejected','frames')})
    print('Checked positions', {name:sum(v['positions'] for v in rows.values() if v['scope']==name)
                                for name in ('STOP','ORDER','GATE')})
    print('Negative evidence controls rejected',sorted(controls))


if __name__=='__main__':
    if len(sys.argv)!=4:
        raise SystemExit('usage: cleanup_identity.py ORIGINAL_JOURNALS CONTROL_JOURNALS OUT.tsv')
    check(*map(Path,sys.argv[1:]))

