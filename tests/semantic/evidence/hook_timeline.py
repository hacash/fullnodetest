"""Check receiver entry order, typed ABI values and branch lifetimes."""

from collections import Counter, defaultdict
from copy import deepcopy
from dataclasses import dataclass, field
from hashlib import sha256, sha3_256, new
import json
from pathlib import Path
import re
import sys

import frames
import receiver_cases as rc
import witnesses
from contracts_scope import image
from journals import contents, journal, source, tsv


def proof(raw):
    """Decode a registration and rebuild the committed leaf and script root."""
    r = rc.Reader(bytes.fromhex(raw))
    assert r.number(2) == 46
    witness = r.take(r.number(2))
    libs = r.take(21*r.number(1))
    assert r.number(1) == 0
    lock = r.take(r.number(2))
    root = sha3_256(b'p2sh_leaf_' + bytes([len(libs)//21]) + libs + b'\x00' + lock).digest()
    for _ in range(r.number(1)):
        bit, sibling = r.number(1), r.take(32)
        assert bit in (0,1) and sibling != root
        pair = root+sibling if bit else sibling+root
        root = sha3_256(b'p2sh_branch_' + pair).digest()
    assert r.number(2) == 0
    r.finished()
    return ('05'+new('ripemd160',root).hexdigest(), witness,
            [libs[i:i+21].hex() for i in range(0,len(libs),21)], lock)


def byte_string(b):
    return 'Bytes('+str(list(b))+')'


def address(a):
    assert len(a) == 42
    return f'Address(Address(Fixed<21>(0x){a}))'


def tup(*items):
    return 'Tuple(TupleItem { items: ['+', '.join(items)+'] })'


def hac(n):
    return byte_string(bytes([248,1,n]))


def get_id(c, account):
    if isinstance(account,int):
        return c.a(account)
    return account


def abi(selector, other, payload, witness=None, action=None):
    if selector == 'W':
        assert len(payload) in (1,2)
        return [tup(byte_string(witness),f'U16({action})',address(other),
                    *payload,*(['Nil'] if len(payload)==1 else []))]
    if selector == 50:
        return ['Nil']
    return [tup(address(other),*payload)]


def root_of(images, account, selector):
    parents = images[account][0]
    for a in (account, *parents):
        if selector in images[a][2]:
            return a
    return None


@dataclass
class Frame:
    fid: int
    code: bytes
    start: int = -1
    args: list = field(default_factory=list)
    stop: int = -1
    result: str = '!'
    sites: list = field(default_factory=list)
    call: object = None

    def native(self, op, fn=None):
        return [s for s in self.sites if s['op']==op and
                (fn is None or self.code[s['pc']+1] == fn)]


def last(site):
    return site['after'][-1] if site['after'] else '!'


def labels(log, site):
    idx = site['frame']
    op, code = site['op'], log.f[idx].code
    return (op, code[site['pc']+1] if op in (0,6,7,8,9) else None)


class Log:
    """Index the real event stream. Keep interrupted and resumed frames distinct."""

    def __init__(self, c, opening, data, signed):
        self.c, self.data, self.signed = c, data, signed
        self.wire = ''.join(signed['actions'])
        self.images = {k[2:]:image(v) for k,v in opening.items() if k.startswith('c9')}
        self.proofs = [proof(raw) for raw in signed['actions'] if raw.startswith('002e')]
        self.f = {}
        self.events = data['events']
        self.sites = []
        self.count = Counter()
        self.guards = []
        self.routes = []
        self.nonunique = []
        self.bound = {}
        self.by_code = defaultdict(set)
        for owner, (_,_,hooks,methods) in self.images.items():
            for sig, code in hooks.items():
                self.by_code[code].add((owner, sig))
            for sig, info in methods.items():
                self.by_code[info[2]].add((owner, 'f'+str(sig)))
        for a,_,_,lock in self.proofs:
            self.by_code[lock].add((a,'W'))
        pending = {}
        for pos,e in enumerate(self.events):
            kind, fid = e[:2]
            if kind=='prepare':
                assert fid == len(self.f)
                frame = self.f[fid] = Frame(fid,bytes.fromhex(e[2]))
                if pos and self.events[pos-1][0]=='yield' and 18<=self.events[pos-1][3]<=28:
                    frame.call = self.sites[-1]
            elif kind=='enter':
                frame = self.f[fid]
                if frame.start < 0:
                    assert e[2]==0
                    frame.start,frame.args = pos,e[3]
                else:
                    s = pending.pop(fid)
                    s.update(resume=pos,after=e[3])
            elif kind=='yield':
                _,_,pc,opcode,stack = e
                frame = self.f[fid]
                assert frame.code[pc]==opcode and fid not in pending
                site = dict(frame=fid,op=opcode,pc=pc,pos=pos,before=stack,
                            after=None,resume=None,handler=None)
                self.sites.append(site)
                frame.sites.append(site)
                pending[fid] = site
            elif kind=='handler':
                s = self.sites[-1]
                assert s['pos']==pos-1 and labels(self,s)==divmod(fid,256)
                s['handler'] = e
            else:
                assert kind in ('return','error')
                frame = self.f[fid]
                frame.stop = pos
                frame.result = e[3] if kind=='return' else '!'
        assert len(self.f) == data['frames']
        self.roots = [f for f in self.f.values() if f.call is None]
        self.slots = iter(self.roots)
        self.count.update(frames=len(self.f),sites=len(self.sites),proofs=len(self.proofs))
        self.count['action'] = sum(s['op']==0 for s in self.sites)
        self.count['resumed'] = sum(s['op']==0 and s['resume'] is not None for s in self.sites)
        self.count['handlers'] = sum(s['handler'] is not None for s in self.sites)
        self.count['registration'] = sum(labels(self,s) in {(9,1),(9,2)} for s in self.sites)
        self.count['registered'] = sum(labels(self,s) in {(9,1),(9,2)} and s['resume'] is not None
                                       for s in self.sites)

    def native(self,op,fn=None):
        return [s for s in self.sites if s['op']==op and
                (fn is None or labels(self,s)[1]==fn)]

    def calls(self,op,fn=None):
        return [last(s) for s in self.native(op,fn)]

    def take(self):
        f = next(self.slots,None)
        assert f is not None and f.start >= 0
        return f

    def identify(self,f,selector,owner,provider=None):
        if selector == 'W':
            root, _, _, body = next(q for q in self.proofs if q[0]==owner)
            assert owner == root
        else:
            root = root_of(self.images,owner,selector)
            assert root is not None and root == (provider or owner), (selector,owner,root)
            body = self.images[root][2][selector]
        assert f.code == body, (f.fid,selector,owner,root)
        self.bound[f.fid]=(owner,selector,root)
        if len(self.by_code[body])>1:
            self.nonunique.append(f.fid)
        self.count['lock' if selector=='W' else 'deferred' if selector==50
                   else 'permit' if selector<65 else 'payable'] += 1

    def entry(self,selector,owner,other=None,payload=None,result='Nil',action=14,provider=None):
        f = self.take()
        owner,other = get_id(self.c,owner),get_id(self.c,other)
        self.identify(f,selector,owner,get_id(self.c,provider))
        wit = None
        if selector == 'W':
            wit = next(q[1] for q in self.proofs if q[0]==owner)
        args = abi(selector,other,payload,wit,action)
        assert f.args == args, (f.fid,selector,f.args,args)
        assert f.result == result, (f.fid,selector,f.result,result)
        self.routes.append((f.fid,str(selector),owner,other,self.bound[f.fid][2]))
        return f

    def main(self,result='Nil'):
        f = self.take()
        assert f.args==[] and f.result==result, (f.fid,f.args,f.result,result)
        assert '002c00000000'+len(f.code).to_bytes(2,'big').hex()+f.code.hex() in self.wire
        self.routes.append((f.fid,'M',self.c.p,None,None))
        self.count['main'] += 1
        return f

    def library(self,caller):
        if caller.args==[]:
            return self.signed['addresses']
        owner,role,provider = self.bound[caller.fid]
        if role=='W':
            return next(q[2] for q in self.proofs if q[0]==owner)
        return self.images[provider][1]

    def methods(self):
        """Check the exact selector, target body, argument and caller continuation."""
        for f in self.f.values():
            s = f.call
            if s is None:
                continue
            caller = self.f[s['frame']]
            pc = s['pc']
            # Ordinary callees sit between one call and its possible resumption.
            assert f.start > s['pos'] and f.args == s['before'][-1:]
            if s['resume'] is not None:
                assert s['pos'] < f.stop < s['resume'] and last(s) == f.result
            raw = caller.code[pc:]
            if s['op'] == 19:
                sig = int.from_bytes(raw[3:7],'big')
                libs = self.library(caller)
                dest = libs[raw[2]]
            elif s['op'] in (18,20,21):
                sig = int.from_bytes(raw[2:6],'big')
                dest = self.library(caller)[raw[1]]
            else:
                assert s['op']==25
                sig = int.from_bytes(raw[1:5],'big')
                dest = self.bound[caller.fid][0]
            assert self.images[dest][3][sig][2] == f.code, (dest,sig)
            self.bound[f.fid]=(dest,'method',dest)
            self.routes.append((f.fid,'call'+str(sig),dest,None,None))
            self.count['ordinary'] += 1
            if len(self.by_code[f.code])>1:
                self.nonunique.append(f.fid)

    def complete(self):
        assert next(self.slots,None) is None
        self.methods()
        # ACTVIEW consumes a byte vector and ACTENV has no operand.
        for point in self.native(6)+self.native(7):
            if point['handler'] is None:
                assert point['resume'] is None
                continue
            _,kind,payload,out = point['handler']
            stack = point['before'].copy()
            if point['op']==6:
                assert stack.pop()=='Bytes('+payload+')'
            else:
                assert payload==''
            assert out['gas']==0 and out['op']=='None'
            stack.append(frames.typed(frames.INTERFACE[str(kind)]['return'],out['value']))
            assert stack==point['after']
        assert self.count['ordinary']+len(self.roots)==len(self.f)


def transfer(log, site, src, dst, digit, kind=14, mode='ok', unit=248):
    src,dst = get_id(log.c,src),get_id(log.c,dst)
    payload = ('' if kind==1 else src) + dst + f'{unit:02x}01{digit:02x}'
    assert labels(log,site)==(0,kind) and site['before'][-1] == 'Bytes('+payload+')'
    if mode=='denied':
        assert site['handler'] is None and site['after'] is None
        return
    _,what,raw,out = site['handler']
    assert (what,raw) == (kind,payload)
    if mode=='missing-signature':
        assert 'signature verification failed' in out['error'] and site['after'] is None
        return
    body = ('Some(Transfer(ResolvedTransfer { from: Address(Fixed<21>(0x)'+src+'), '
            'to: Address(Fixed<21>(0x)'+dst+'), asset: Hac(Amount { unit: '+str(unit)+', dist: 1, '
            'byte: ['+str(digit)+'] }), action_kind: '+str(kind)+' }))')
    assert out == {'gas':0,'op':body,'value':''}, out
    assert site['after'] == (site['before'][:-1] if mode=='ok' else None)


TRUE, FALSE, NIL = 'Bool(true)', 'Bool(false)', 'Nil'



def exit_path(z, code=None, owner=None, nested=False):
    outer = z.data['exit']
    if code is None:
        assert outer is None, outer
        return
    owner = get_id(z.c,owner)
    entry = 'Main' if owner is None else 'P2sh' if owner.startswith('05') else 'Abst'
    expected = [(code,entry,owner,int(nested))]
    if nested:
        expected.append((604,'Main',None,0))
    actual = [(e['code'],e['entry'],e['contract'],e['depth']) for e in outer['chain']]
    assert actual == expected and outer['code']==expected[-1][0], (actual,expected)
    z.guards.append('/'.join(str(a[0]) for a in actual))


def scripts(c):
    return [key[2:] for key in c.initial if key.startswith('0b05')]


def hac_action(n, sender, receiver, digit):
    return f'{n:04x}'+('' if n==1 else sender)+('' if n==13 else receiver)+f'f801{digit:02x}'


def surrounds(z, site, *entries):
    """Handler precedes callbacks, which finish before execution resumes."""
    if not entries:
        return
    assert site['handler'] is not None and site['pos']+1 < entries[0].start
    assert all(0<=f.stop<g.start for f,g in zip(entries,entries[1:]))
    if site['resume'] is not None:
        assert 0<=entries[-1].stop < site['resume']
    else:
        # Once interrupted, no further yield belonging to this caller can occur.
        f = z.f[site['frame']]
        assert f.sites[-1] is site
    z.count['surrounded'] += 1


def hook(logs):
    """Independent transcription of the HOOK ledger, in execution order."""
    c = logs[0].c
    n,p,u = c.n,c.p,rc.who(c,'I')
    a,b = c.a(),c.a(2)
    assert len(logs)==1+(n==18)
    offset = {3:0,4:1,5:2,6:2,7:3,9:3,14:1,15:2,16:3,27:3,28:3}
    diamonds = [f'U32({1 if n==6 else 2})',
                byte_string(b'WTYUWW' if n==6 else b'WTYUWWWTYUWT')]
    assets = [[hac(3)],[f'U64({3 if n==14 else 65537})'],diamonds,['U64(1025)','U64(3)']]
    for j,z in enumerate(logs):
        regs = n in (10,13,14,15,16,17,18,20,21,22,24,29,31,35,40,41,42,43)
        assert len(z.proofs)==(2 if n==19 else int(regs and not j))
        s = scripts(c)[0] if scripts(c) else None
        hook_wire(z,j,s)
        if regs and not j:
            r,w,libs,_ = z.proofs[0]
            assert w == (b'\xbb' if n==24 else b'\xaa'*{21:1280,22:1281}.get(n,1))
            if n!=22:
                assert (r==s)==(n!=20)
            assert libs==([a] if n in (41,42,43) else [])
        o = offset.get(n,0)
        args = assets[o]
        if n in (32,33,34,36,37,38,39,48,49):
            z.main(NIL if n in (33,38,48) else '!')
        actions = z.native(0)
        assert len(actions)==(2 if n in (32,33,34,37) else int(n in (35,36,38,39,48,49)))
        if n in (3,4,5,7,9,27,28):
            z.entry(55+o,1,2,args)
            if n==9:
                assert root_of(z.images,b,68) is None
            else:
                z.entry(65+o,2,1,args,{27:TRUE,28:'U8(1)'}.get(n,NIL))
            if n==3:
                assert z.wire == '000e1516f80103' and z.signed['addresses']==[p,a,b]
                assert z.calls(7,2)==[f'Address({p})']*2
                assert z.calls(6,3)==['U64(600000000)','U64(300000000)']*2
                assert [s['before'][-1] for s in z.native(6,3)]==[f'Bytes({x}01)' for x in (a,b)]*2
                assert [s['before'][-2:] for s in z.native(150)]==[['U8(107)','U8(1)']]
        elif n==6:
            z.entry(67,2,p,args)
        elif n==8:
            assert root_of(z.images,a,55) is None
        elif n in (10,14,15,16):
            dst = next(v for v in rc.scripts(c) if v!=s) if n==16 else b
            z.entry('W',s,dst,args,action={10:14,14:12,15:6,16:19}[n])
            if n in (14,15):
                z.entry(65+o,2,s,args)
            elif n==10:
                assert b not in z.images
        elif n in (11,12,17):
            assert hac_action(14,a if n==12 else s,a if n==12 else b,3) in z.wire
            if n==17:
                assert z.signed['actions'][1].startswith('002e')
        elif n==13:
            for kind,d in [(13,3),(14,2)]:
                z.entry('W',s,p,[hac(d)],action=kind)
        elif n==18:
            if j==0:
                z.entry('W',s,p,[hac(1)],action=13)
        elif n==19:
            (x,w,_,l1),(y,v,_,l2) = z.proofs
            assert x==y and w==v==b'\xaa' and l1!=l2
            assert [raw[-70:-68] for raw in z.signed['actions'][:2]]==['01','00']
        elif n==20:
            assert s in z.wire and r!=s
        elif n==21:
            names = sorted(bytes.fromhex(k[2:]) for k in c.initial if k.startswith('0d'))
            assert len(names)==200
            z.entry('W',s,p,['U32(200)',byte_string(b''.join(names))],action=8)
        elif n==23:
            # This registration is nested in the signed conditional, not top level.
            assert proof(z.wire[z.wire.index('002e0001aa'):])[0]==s
        elif n in (24,29,35,40,41,42,43):
            ret = {24:TRUE,29:tup('U8(0)',FALSE),35:'!',40:TRUE,41:NIL,42:'!',43:'!'}[n]
            z.entry('W',s,p,[hac(1 if n==24 else 3)],ret,13)
            if n==35:
                transfer(z,actions[0],p,u,1,1,'denied')
            if n==40:
                assert z.calls(6,10)==['U8(1)']
                assert z.native(6,10)[0]['before'][-1]==f'Bytes(02{p}{u})'
            if n in (41,42,43):
                assert z.calls(19)==['U8(7)' if n==41 else '!']
                assert len(z.native(150))==(n==43)
        elif n in (25,26):
            z.entry(55,1,2,args,FALSE if n==25 else TRUE)
            if n==25:
                z.entry(65,2,1,args,'U128(0)')
                z.entry(55,2,1,[hac(1)],'Address('+'00'*21+')')
                z.entry(65,1,2,[hac(1)],'Bytes()')
        elif n in (30,31,51,52):
            for d in ((3,2) if n in (31,51) else (3,)):
                if n==31:
                    z.entry('W',s,2,[hac(d)])
                z.entry(65,2,s if n==31 else p,[hac(d)],
                        NIL if n==52 else TRUE if d==3 else FALSE)
            if n==31:
                assert z.calls(151)==[NIL,NIL]
                assert [v['before'][-2:] for v in z.native(150)]==[
                    ['U8(107)',f'U8({d})'] for d in (3,2)]
            if n in (51,52):
                assert z.calls(9,1)==[NIL]*(2 if n==51 else 1)
                z.entry(50,2,result=TRUE if n==52 else NIL)
        elif n in (32,33,48,49,50):
            if n==32:
                transfer(z,actions[0],p,u,1,1)
            act = actions[n==32] if n!=50 else None
            if act:
                transfer(z,act,a,b,3,mode='failed' if n in (32,49) else 'ok')
            permit = z.entry(55,1,2,args)
            payable = z.entry(65,2,1,args,{32:TRUE,49:'!'}.get(n,NIL))
            if act:
                surrounds(z,act,permit,payable)
            if n==33:
                transfer(z,actions[1],b,u,2)
                surrounds(z,actions[1],z.entry(55,2,u,[hac(2)]))
                assert z.calls(151)==['U8(1)']
            if n in (48,49):
                assert z.calls(9,23)==[NIL,NIL] and z.calls(9,26)==[TRUE]
                assert z.calls(9,55)==(['U8(3)'] if n==48 else [])
                assert z.calls(9,38)==([] if n==48 else ['!'])
            if n==50:
                assert z.calls(9,1)==[NIL,NIL]
                z.entry(50,2)
                z.entry(50,1)
                assert z.calls(8,1)==[f'Address({b})',f'Address({a})']
        elif n in (34,37):
            transfer(z,actions[0],p,b,3,1,'failed')
            y = z.entry(65,2,p,args,'!')
            surrounds(z,actions[0],y)
            assert actions[1]['frame']==y.fid
            transfer(z,actions[1],b if n==34 else a,u,1,14,'denied')
        elif n==36:
            transfer(z,actions[0],p,b,3,1,'denied')
            assert z.f[actions[0]['frame']].call is not None
        elif n in (38,39):
            transfer(z,actions[0],u,b,3,mode='ok' if n==38 else 'missing-signature')
            assert all((u in z.signed[k])==(n==38) for k in ['required','supplied'])
            if n==38:
                surrounds(z,actions[0],z.entry(65,2,u,args))
                assert z.calls(7,2)==[f'Address({p})'] and z.calls(6,9)==[TRUE]
                assert z.native(6,9)[0]['before'][-1]==f'Bytes({u})'
        elif n in (44,45,46,47):
            z.entry(65,2 if n<46 else 3,p,args,{44:'!',46:TRUE}.get(n,NIL),
                    provider={46:1,47:2}.get(n))
            if n==44:
                assert z.calls(25)==z.calls(21)==['!']
            if n==47:
                assert z.native(150)[0]['before'][-2:]==['U8(107)','U8(7)']
        else:
            assert n in (1,2,22)
        failure = {8:(321,1),9:(321,2),10:(102,2),28:(0,2),29:(509,s),30:(0,2),
                   34:(223,2,True),35:(223,s),36:(223,),37:(223,2,True),39:(604,),
                   42:(329,s),43:(551,s),44:(325,2),49:(712,2,True),52:(0,2)}
        exit_path(z,*failure.get(n,()))
        z.complete()



# One group per Main, slash for a new regular transaction. A trailing plus
# marks a voluntary truthy return. An interrupted caller is marked by a dash.
CALLBACK = {
    1:'S1 A2 S2',2:'S1 A2 S1-',3:'S1 A2;S1-;S2',4:'S1 X2 S2',
    5:'S1 A2 S4',6:'S1 A2 S2-',7:'S1 A2/S1',8:'S1 A2/S1-',9:'S1 A2/S1-',
    10:'S1 A2',11:'A2 S1',12:'S3 B2',13:'A3 B2',14:'S3 B2-',15:'A2 S1+;S1 A2',
    16:'A1 A2 A3-',17:'A1 A2 A3',18:'A1 S2 A3',19:'A1 S2-',20:'A1 S2-',
    21:'A1;A2-',22:'A1;@A2-',23:'A1 S2-',24:'S1 A2',
    **{i:'A1 S2 A3' for i in range(25,33)},
    33:'A1;S2 A3;S4 A5',34:'A1;S2;A3+;A5',35:'A1;S2;A3+;S4-',
    36:'A1;A7;A6-',37:'A1;A7;S4 A5',38:'A1;A7;A7',39:'A1;S2 A3;S4 A5',
    40:'A1;S2;A3+;S4 A5',41:'A1;S2;S4-',42:'A1;S2;A5',
    43:'A1 A2;S3 A4',44:'A1 A2;S3 A4+;S5',45:'A1 A2;S3;A4;S5',
    46:'A1 A2;S3 A4',47:'A1 A2;S3+;S5',48:'A1 A2;S3 A4 S5-',
    49:'A1 A2;S3 A4 S5',50:'A1 A2;S3 S5-',
    51:'S1 S2',52:'S1 S2',53:'S1 S2'
}

DRAINS = {
    10:'AB',11:'BA',12:'AB',13:'BA',15:'AB',
    17:'AAA',18:'ABA',24:'BAB',
    **{i:'ABA' for i in range(25,43)},
    30:'AB',32:'AB',35:'',36:'',38:'AA',41:'',
    43:'AB',44:'B',45:'B',46:'AB',47:'B',49:'AB'
}


def expected_failure(z, j, a, b):
    n = z.c.n
    if n in (8,9) and j:
        exit_path(z,604)
        return
    faults = {14:653,16:653,19:653,20:653,21:653,22:653,23:653,
              26:706,27:711,28:711,30:0,31:0,32:653,35:704,36:653,38:711,
              41:704,46:0,48:653,50:560,55:408,59:401,62:401,64:401,65:717}
    if n in faults:
        owner = a if n in (16,21,26,27,28,31,36,38,59,62,64,65) else b
        exit_path(z,faults[n],{55:21,23:None}.get(n,owner),
                  n in (14,16,19,20,21,35,36,41,48,50,55,65))
    else:
        exit_path(z)


def e_terms(z,j):
    terms = re.findall(r'E\(([\d,]+)\)',z.c.cost)
    cnt = z.count
    got = (cnt['main'],cnt['lock'],cnt['permit']+cnt['payable']+int(z.c.n==55),
           cnt['deferred'],cnt['action'],z.c.local[j][3]//40)
    expected = tuple(map(int,terms[j].split(',')))
    assert got==expected, (got,expected)


def scripted(z, j, plan, a, b, s):
    n = z.c.n
    provider = 2 if 10<=n<=15 else None
    for group in plan.split(';'):
        direct = group.startswith('@')
        interrupted = group.endswith('-')
        legs = group.strip('@+-').split(' ')
        if not direct:
            m = z.main('!' if interrupted else TRUE if group.endswith('+') else NIL)
            assert len(m.native(0)) == len(legs)
        for k,(role,digit) in enumerate(legs):
            fail = interrupted and k==len(legs)-1 and n!=23
            d = int(digit)
            src,dst = {'A':(a,b),'B':(b,a),'X':(a,s),'S':(s,b)}[role]
            if direct:
                assert hac_action(14,z.c.a(a),z.c.a(b),d) in z.wire
            else:
                site = m.native(0)[k]
                transfer(z,site,src,dst,d,mode='failed' if fail else 'ok')
            # No lock can be selected without a registration for this T.
            if fail and j and n in (8,9):
                assert not z.proofs
                continue
            fails_first = fail and n in (2,3,6,14,16,21,36)
            if role=='S':
                sender = z.entry('W',s,dst,[hac(d)],
                                 TRUE if fails_first else FALSE if n<=9 else NIL)
            else:
                sender = z.entry(55,src,dst,[hac(d)],'!' if fails_first else NIL,provider=provider)
            group_frames = [sender]
            if not fails_first and dst!=s:
                group_frames.append(z.entry(65,dst,src,[hac(d)],'!' if fail else NIL,provider=provider))
            if not direct:
                surrounds(z,site,*group_frames)
    drain = DRAINS.get(n,'')
    for k,role in enumerate(drain):
        ret = FALSE if n==31 and k==0 else NIL
        if k==len(drain)-1:
            if n in (26,27,28,32,38):
                ret = '!'
            if n in (30,31,46):
                ret = TRUE
        z.entry(50,a if role=='A' else b,result=ret,provider=provider)


def callback(logs):
    c = logs[0].c
    n = c.n
    plans = CALLBACK.get(n,'').split('/')
    assert len(logs)==len(plans)
    for j,(plan,z) in enumerate(zip(plans,logs)):
        a,b = (3,4) if 10<=n<=15 else (1,1) if 51<=n<=53 else (1,2)
        s = scripts(c)[0] if n<=56 else None
        if n<=56:
            if 51<=n<=53:
                roots = [r for r,_,_,_ in z.proofs]
                assert len(roots)==128+(n!=51) and len(set(roots))==128+(n==52)
                assert roots[0]==s and (n!=53 or roots[-1]==s)
                assert z.signed['actions'][128].startswith('002c')
            else:
                assert len(z.proofs)==int('S' in plan and not (j and n!=7) or n>=25)
            if z.proofs:
                assert z.proofs[0][:2]==(s,b'\xaa')
            if n<=53:
                scripted(z,j,plan,a,b,s)
                callback_values(z,j,a,b)
            else:
                load_then_retry(z,s)
            e_terms(z,j)
        else:
            batch(z)
        expected_failure(z,j,a,b)
        z.complete()


def load_then_retry(z,s):
    n = z.c.n
    p = 9 if n==56 else 10
    first = z.main(TRUE)
    assert len(first.native(0))==p
    for i,site in enumerate(first.native(0)):
        src,dst = 2*i+1,2*i+2
        transfer(z,site,src,dst,1)
        surrounds(z,site,z.entry(55,src,dst,[hac(1)]),z.entry(65,dst,src,[hac(1)]))
    retry = z.main('!' if n==55 else NIL)
    legs = {54:[(2,2)],55:[(21,2)],56:[(19,1),(20,2),(2,3)]}[n]
    assert len(retry.native(0))==len(legs)
    for site,(dst,d) in zip(retry.native(0),legs):
        transfer(z,site,s,dst,d,mode='failed' if n==55 else 'ok')
        bodies = [z.entry('W',s,dst,[hac(d)])]
        if n!=55:
            bodies.append(z.entry(65,dst,s,[hac(d)]))
        surrounds(z,site,*bodies)
    if n!=55:
        z.entry(50,2)
    assert z.calls(9,1)==[NIL]*(1 if n==55 else 2)


def batch(z):
    m = re.fullmatch(r'(Batch|Direct)\((\d+),(\d+)\)',z.c.row['sequence'])
    direct = m[1]=='Direct'
    pairs,kinds = int(m[2]),int(m[3])
    fault = kinds>128
    if not direct:
        first = z.main('!' if fault else NIL)
        assert len(first.native(0))==pairs
    assert not z.proofs
    for i in range(pairs):
        x,y = 2*i+1,2*i+2
        if direct:
            assert z.signed['actions'][i]==hac_action(14,z.c.a(x),z.c.a(y),1)
        else:
            site = first.native(0)[i]
            transfer(z,site,x,y,1,mode='failed' if fault else 'ok')
        permit = z.entry(55,x,y,[hac(1)],'!' if fault else NIL)
        count = 0 if i else kinds
        raw = '28090142'+''.join(f'2201{j:02x}0915090142' for j in range(1,count+1))+'ef'
        assert permit.code.hex()==raw
        if fault:
            surrounds(z,site,permit)
            break
        payable = z.entry(65,y,x,[hac(1)])
        assert payable.code.hex()=='28090142ef'
        if not direct:
            surrounds(z,site,permit,payable)
    creates = z.native(9,21)
    assert [q['before'][-1] for q in creates]==[f'Bytes({j:02x})' for j in range(1,kinds+1)]
    assert z.calls(9,21)==['Handle(Handle(..))']*min(kinds,128)+['!']*fault
    assert z.calls(9,1)==[NIL]*(129 if fault else 2*pairs+kinds)
    if fault:
        assert z.c.local[0][0]==4564
        return
    # All D bodies in these fixtures are identical. The owner sequence is
    # conditional on LIFO dispatch. Only a terminal error exposes the owner.
    queue = list(range(2*pairs,1,-1))+[1]*(kinds+1)
    before = 49*(not direct)*(pairs+1)+198*pairs+34*kinds
    settled = min(len(queue),(18009-before)//81)
    exhausted = settled < len(queue)
    for owner in queue[:settled+exhausted]:
        assert z.entry(50,owner).code==b'\xef'
    assert z.c.local[0][0]==before+81*settled+exhausted
    z.count['anonymous_drain'] += settled+exhausted
    z.guards.append(f'base_count={settled}')





def bytes8(xs):
    return [f'U8({x})' if x else NIL for x in xs]


def callback_values(z,j,a,b):
    n = z.c.n
    stores = [s['before'][-1] for s in z.native(150)]
    if n<=9:
        if n not in (5,6):
            reads = [0]+[1]*(z.count['lock']-1) if z.count['lock'] else []
            assert z.calls(115)==bytes8(reads) and z.calls(114)==bytes8(i+1 for i in reads)
        history = {1:[1,3,5],2:[1,3],3:[1,3,5],4:[1,3],5:[1,3,7],6:[1,3]}
        expected = history.get(n,[1,3]) if not j else [4] if n==7 else []
        assert stores==bytes8(expected)
        reads = {5:[0,0,1,3,3],6:[0,0,1,3],4:[0,1]}
        prior = reads.get(n,([3 if j else 0]+expected[:-1]) if expected else [])
        assert z.calls(151)==bytes8(prior)
    elif n<=15:
        hits = {10:[1,2,12,31,22],11:[2,2,21,32,21],12:[3,32,2,31,22],
                13:[3,3,32,32,42,32],14:[3,32],15:[2,2,21,1,2,12,31,22]}
        global_reads = {13:[0,1,2,3,4,3],14:[0,1],15:[0,1,2,0,1,2,3,2]}
        local_reads = {10:[0,0,1,1,2],11:[0,0,1,2,1],12:[0,1,0,1,2],
                       13:[0,0,1,1,2,2],14:[0,1],15:[0,0,1,0,0,1,1,2]}
        assert stores==bytes8(hits[n])
        assert z.calls(113)==bytes8(global_reads.get(n,[0,1,2,3,2]))
        assert z.calls(115)==bytes8(local_reads[n])
        regs = [NIL,'!'] if n==14 else [NIL]*(4 if n==15 else 2)
        assert z.calls(9,1)==regs
    elif n<=24:
        seq = {16:'222',17:'221',18:'221',19:'22',20:'11',
               21:'22',22:'11',23:'11',24:'211'}[n]
        assert ''.join(str(labels(z,s)[1]) for s in z.native(9) if labels(z,s)[1]<=2)==seq
        assert z.count['registered']==len(seq)-int(n in (16,19,20,21,22,23))
        if n in (17,18,24):
            assert z.calls(9,26)=={17:[FALSE,TRUE,TRUE],18:[TRUE,FALSE,TRUE,TRUE],
                                    24:[FALSE,FALSE,TRUE]}[n]
        if n==18:
            assert z.calls(8,1)==[f'Address({z.c.a(i)})' for i in [a,b,a]]
        if n==23:
            assert z.calls(20)==['!']
    elif n<=42:
        create = {33:'xzyzy',34:'xzyy',35:'xzyz',36:'xx',37:'xxzy',38:'xxx',
                  39:'xzyzy',40:'xzyzy',41:'xzz'}.get(n,'xzy')
        assert [s['before'][-1] for s in z.native(9,21)]==[f'Bytes({ord(i):02x})' for i in create]
        assert z.calls(9,21)==['Handle(Handle(..))']*(len(create)-int(n in (35,41)))+['!']*(n in (35,41))
        order = {27:'yz!',28:'yz!',30:'yz',32:'yz',35:'',36:'',38:'x!',41:''}.get(n,'yzx')
        assert z.calls(9,28)==[f'Bytes({ord(i):02x})' if i!='!' else '!' for i in order]
        final = {25:[6,7,9],29:[6,7,9],31:[6,7,4],34:[9,7,4],
                 35:[],36:[],38:[2],41:[],42:[9,7,4]}.get(n,[6,7] if n<=32 else [9,8,4])
        assert stores==bytes8(final)
        assert z.calls(9,41)==stores+['!']*(n==26)
        assert z.calls(9,55)==['U8(4)']*(n==26)
        assert z.calls(9,60)==['U8(4)']*(n in (27,28,29))
        assert len(z.native(9,22))==int(n in (28,29))
        assert z.count['registration']-z.count['registered']==int(n in (32,36))
    elif n<=50:
        moves = [q for q in z.sites if q['op'] in (157,156)]
        order = {43:'cd cdd',44:'cd cdcd',45:'cd cdc',46:'cd cdd',47:'cd ccdcd',
                 48:'cd ccddc',49:'cd ccddcd',50:'cd ccdc'}[n].replace(' ','')
        assert ''.join('c' if q['op']==157 else 'd' for q in moves)==order
        assert sum(q['resume'] is None for q in moves)==int(n==50)



def stamp(logs):
    c = logs[0].c
    row = rc.aux(c,'stamps')
    s,t = rc.ordered_scripts(c.initial,c.a(),2)
    one = row['layout']=='ONE'
    assert len(logs)==(1 if one else 2)
    assert len(c.blocks)==1+int(row['layout']=='CUT')
    second = s if row['payer']=='S' else t
    hit = one and row['first']=='KEEP' and (s==second or row['guard']=='GLOBAL')
    assert row['second_seen']==('hit' if hit else 'new')
    route = row['second_route']
    assert (route=='memory fault')==(hit and row['guard']=='ONCE')
    assert (route=='lock refuses')==(hit and row['relay']!='DROP' and row['guard']!='ONCE')
    for j,z in enumerate(logs):
        stages = [0,1] if one else [j]
        payer = [s,second]
        assert [q[:3] for q in z.proofs]==[(x,b'\xaa',[c.a(2)]) for x in
                                            dict.fromkeys(payer[k] for k in stages)]
        pending = False
        stopped = False
        for k in stages:
            src = payer[k]
            repeated = hit and k==1
            fault = repeated and row['guard']=='ONCE'
            lock_refusal = k==1 and route=='lock refuses'
            y = {0:TRUE if row['first']=='PAY' else NIL,
                 1:{'receiver refuses':TRUE,'receiver fault':'U8(1)'}.get(route,NIL)}[k]
            miss = bool(fault or lock_refusal or y!=NIL)
            main = z.main('!' if miss else TRUE if k==0 and row['first']=='MAIN' else NIL)
            site, = main.native(0)
            transfer(z,site,src,1,k+1,mode='failed' if miss else 'ok')
            helper_return = '!' if fault else TRUE if repeated else FALSE
            relay = row['relay']
            status = '!' if fault or relay=='TAIL' else NIL if relay=='DROP' else helper_return
            lock = z.entry('W',src,1,[hac(k+1)],status)
            assert [last(u) for u in lock.native(7,2)]==[f'Address({c.p})']
            helper = z.f[lock.fid+1]
            assert helper.call and helper.call['op']==(18 if relay=='TAIL' else 19)
            assert helper.call['frame']==lock.fid and helper.result==helper_return
            guard = row['guard']
            if guard in ('GLOBAL','KEYED'):
                if guard=='KEYED':
                    assert [last(u) for u in helper.native(8,1)]==[f'Address({src})']
                expected = 'Bytes(6b'+(src if guard=='KEYED' else '')+')'
                read, = helper.native(113)
                assert read['before'][-1]==expected and last(read)==('U8(1)' if repeated else NIL)
                assert len(helper.native(112))==1-repeated
            elif guard=='LOCAL':
                assert [last(q) for q in helper.native(9,81)]==[FALSE if repeated else TRUE]
            else:
                assert guard=='ONCE'
                q, = helper.native(116)
                assert (q['resume'] is None)==fault
            bodies = [helper] if relay=='TAIL' else [lock]
            if not fault and not lock_refusal:
                payable = z.entry(65,1,src,[hac(k+1)],y)
                bodies.append(payable)
                assert [last(q) for q in payable.native(9,81)]==[FALSE if pending else TRUE]
                assert len(payable.native(9,1))==int(not pending)
                if not miss and (k==1 or row['first']=='KEEP'):
                    pending = True
            surrounds(z,site,*bodies)
            if k==0 and row['first']=='GROUP':
                z.main(TRUE)
            if k==1:
                stopped = route in ('memory fault','receiver fault')
        if pending and not stopped:
            z.entry(50,1,result=TRUE if 1 in stages and route=='cleanup refuses'
                    else FALSE if row['signal']=='late' else NIL)
        failure = {'memory fault':(428,second,True),'receiver fault':(0,1,True),
                   'cleanup refuses':(0,1)}
        exit_path(z,*failure.get(route,()) if 1 in stages else ())
        z.complete()
    for count,name in [('payable','attempted_payable'),('registered','created_callbacks'),
                       ('deferred','entered_deferred')]:
        assert sum(z.count[count] for z in logs)==int(row[name])



def relay(logs):
    z, = logs
    c = z.c
    r = rc.aux(c,'relay')
    stage,body,stop = (r[k] for k in ('stage','body','stop'))
    p = c.p
    b,l,u,a = [c.a(i) for i in range(1,5)]
    s, = scripts(c)
    assert z.signed['addresses']==[p,l,b]
    assert [q[:3] for q in z.proofs]==[(s,b'\xaa',[l])]
    assert z.images[a][0]==(u,l,b) and z.images[u][1]==(l,) and z.images[l][1]==(b,)
    assert not z.images[u][0] and not z.images[l][0]
    main_probe = stage in ('ROOT','TAIL','AFTER')
    active = stage in ('LOCK','HOOK')
    assert int(r['active_before_entry'])==int(active)
    assert int(r['depth'])==(0 if stage=='ROOT' else 2 if stage in ('HOOK','FINAL') else 1)
    assert r['table']==('T' if stage=='ROOT' else 'L')
    assert r['code']==('-' if stage=='ROOT' else 'L')
    assert r['this']=={'ROOT':'-','TAIL':'-','AFTER':'L','LOCK':'-','HOOK':'A','FINAL':'A'}[stage]
    assert r['context']=={'ROOT':'P','TAIL':'P','AFTER':'L','LOCK':'S','HOOK':'A','FINAL':'A'}[stage]
    assert r['entry']==('Main' if main_probe else 'P2sh' if stage=='LOCK' else 'Abst')
    failures = {'ActDisabled':223,'CallInAbst':325,'CallOtherInMain':326,
                'CallLocInView':327,'CallInPure':328,'CallOtherInP2sh':329,'late refusal':0}
    fault = stop in failures and stop!='late refusal'
    probe_return = '!' if fault else TRUE if body=='STOP' else FALSE
    ret = NIL if r['policy']=='ignore' else probe_return
    fail = active and ret not in (NIL,FALSE)
    m = z.main('!' if fail or stage=='TAIL' else ret if main_probe else NIL)
    act = m.native(0)[0]
    transfer(z,act,s,a,2,mode='failed' if fail else 'ok')
    w = z.entry('W',s,a,[hac(2)],ret if stage=='LOCK' else NIL)
    leg = [w]
    selected = {'ROOT':m,'TAIL':m,'AFTER':m,'LOCK':w}
    if stage!='LOCK' or not fail:
        y = z.entry(65,a,s,[hac(2)],ret if stage=='HOOK' else NIL,provider=u)
        assert [q['before'] for q in y.native(9,1)] and len(y.native(9,1))==1
        assert y.native(150)[0]['before'][-2:]==['U8(107)','U8(1)']
        selected['HOOK'] = y
        leg.append(y)
    surrounds(z,act,*leg)
    if (not fail and (not main_probe or ret in (NIL,FALSE))):
        final = z.entry(50,a,result=ret if stage=='FINAL' else NIL,provider=u)
        assert final.native(150)[0]['before'][-2:]==['U8(122)','U8(2)']
        selected['FINAL'] = final
        if stage!='TAIL':
            assert 0<=m.stop<final.start
    assert len(z.native(0))==1+int(body=='SEND')
    entry = selected[stage]
    entered = entry
    if stage!='ROOT':
        call = (entry.native(18) if stage=='TAIL' else entry.native(19))[0]
        pc = call['pc']
        if stage=='TAIL':
            assert entry.code[pc:].hex()=='120100000001' and call['resume'] is None
        else:
            bits = {'Edit':4,'View':12,'Pure':20}[r['effect']]+int(stage!='AFTER')
            raw = f'13{bits:02x}{int(stage=="AFTER"):02x}00000001'
            assert entry.code[pc:pc+7].hex()==raw
        entered, = [f for f in z.f.values() if f.call is call]
        assert entered.call is call and entered.args==[NIL]
        assert entered.code==z.images[l][3][1][2]
    assert entered.result==probe_return
    if body=='SEND':
        site, = entered.native(0,1)
        transfer(z,site,p,rc.who(c,'I'),3,1,'ok' if stage=='ROOT' else 'denied',240)
        assert (site['handler'] is not None)==bool(int(r['action1']))
    elif body=='HEIGHT':
        site, = entered.native(7,1)
        assert last(site)==('!' if fault else 'U64(900000)')
        assert bool(site['handler'])!=fault
    elif body in ('XE','XV','UE'):
        site, = entered.native(19)
        pc = site['pc']
        op = {'XE':4,'XV':12,'UE':5}[body]
        raw = f'13{op:02x}{2 if stage=="ROOT" else 0:02x}00000002'
        assert entered.code[pc:pc+7].hex()==raw
        assert site['before']==[NIL] and last(site)==('!' if fault else FALSE)
        if not fault:
            ping, = [f for f in z.f.values() if f.call is site]
            assert ping.call is site and ping.result==FALSE and ping.code==z.images[b][3][2][2]
    else:
        assert body in ('PASS','STOP')
    assert sum(q.call is not None for q in z.f.values())==int(stage!='ROOT')+int(
        body in ('XE','XV','UE') and not fault)
    for field in ('lock','payable','registered','deferred'):
        assert z.count[field]==int(r[field]), (field,r[field])
    if stop in failures:
        exit_path(z,failures[stop],None if main_probe else s if stage=='LOCK' else a,active)
    else:
        exit_path(z)
    z.complete()



def consent(logs):
    z, = logs
    c = z.c
    r = rc.aux(c,'consent')
    u,v = rc.who(c,'I'),rc.who(c,'N')
    s, = scripts(c)
    voter = dict(U=u,V=v)
    supplied = {voter[name] for name in r['supplied_voters'] if name in voter}
    required = {voter[name] for name in r['H']+r['E'] if name in voter}
    site = r['site']
    decision = r['first_decision']
    assert set(z.signed['supplied'])=={c.p,*supplied}
    if decision=='overlap':
        assert z.signed['required'] is None
        assert (set(r['H']) & set(r['E']))-{'∅'}
    else:
        assert set(z.signed['required'])=={c.p,*required}
        assert (supplied==required)==(decision!='wrong set')
    assert [q[:3] for q in z.proofs]==([(s,b'\xaa',[])] if site=='LOCK' else [])
    if r['route']=='static':
        assert not z.events and not z.f
        exit_path(z)
        z.complete()
        return
    count = len(supplied)
    assert int(r['eligible_count'])==count
    t = int(r['t'])
    verified = count>=t
    missing = decision=='payer missing'
    pay = decision.startswith('receiver')
    query = []
    m = z.main(TRUE if decision=='Main refuses' else NIL if decision=='receiver accepts' else '!')
    if site=='MAIN':
        query.append(m)
    if decision!='Main refuses':
        payer = s if site=='LOCK' else u
        leg = []
        act, = z.native(0)
        transfer(z,act,payer,1,3,mode='missing-signature' if missing else
                 'ok' if decision=='receiver accepts' else 'failed')
        if site=='LOCK':
            w = z.entry('W',s,1,[hac(3)],NIL if verified else TRUE)
            query.append(w)
            leg.append(w)
        if pay:
            y = z.entry(65,1,payer,[hac(3)],NIL if verified else TRUE)
            query.append(y)
            leg.append(y)
            assert y.native(150)[0]['before'][-2:]==['U8(107)',f'U8({count})']
            assert y.native(6,10)[0]['pos']<y.native(150)[0]['pos']<y.native(6,11)[0]['pos']
        surrounds(z,act,*leg)
    else:
        assert not z.native(0)
    assert int(r['attempted_write'])==len(z.native(150))==int(pay)
    assert len(z.native(6))==4*len(query)
    assert r['observed_count']==(str(count) if query else '-')
    for f in query:
        assert [labels(z,x)[1] for x in f.native(6)]==[9,9,10,11]
        assert [q['before'][-1] for q in f.native(6)]==[
            f'Bytes({u})',f'Bytes({v})',f'Bytes(02{u}{v})',f'Bytes(02{u}{v}{t:02x})']
        assert [last(q) for q in f.native(6)]==[
            TRUE if u in supplied else FALSE, TRUE if v in supplied else FALSE,
            f'U8({count})',TRUE if verified else FALSE]
    if site=='MAIN' and m.native(0):
        assert m.native(6,11)[0]['pos']<m.native(0)[0]['pos']
    exit_path(z,604 if missing else None)
    z.complete()



def hook_wire(z,j,s):
    """Recover each source and destination before testing the entry tuples."""
    c = z.c
    n,a,b,f = c.n,c.a(),c.a(2),rc.who(c,'O')
    assert int(z.signed['kind'])==(2 if n<=2 else 3)
    select = '0019010102'
    fallback = '0001'+f+'f80101'
    diam = '02'+b'WTYUWWWTYUWT'.hex()
    h = '000e'+a+b+'f80103'
    x = '0013'+a+b+'240103'
    s = s or ''
    from_s = '000d'+s+'f80103'
    to_b = '0001'+b+'f80103'
    to_c = '0001'+c.a(3)+'f80103'
    raw = [q for q in z.signed['actions'] if not q.startswith('002e')]
    if n in (32,33,34,36,37,38,39,48,49):
        root = z.roots[0]
        main = '002c00000000'+len(root.code).to_bytes(2,'big').hex()+root.code.hex()
        if n==32:
            assert raw==[select+main+fallback]
        elif n==38:
            assert raw==['04140001'+rc.who(c,'I'),main]
        else:
            assert raw==[main]
    elif n==16:
        dest, = [v for v in rc.scripts(c) if v!=s]
        assert raw==['0013'+s+dest+'240103']
    elif n==21:
        names = ''.join(sorted(k[2:] for k in c.initial if k.startswith('0d')))
        assert raw==['0008'+s+'c8'+names]
    elif n==23:
        assert raw==[select+fallback+'002e0001aa00000001ef000000']
    elif n==1:
        assert raw==['0001'+rc.scripts(c)[0]+'f80103']
    else:
        plan = {2:to_b,3:'000e1516f80103',4:'000c'+a+b+'0000000000010001',
                5:'0006'+a+b+diam,6:'0005'+b'WTYUWW'.hex()+b,
                7:x,8:h,9:x,10:'000e'+s+b+'f80103',11:'000e'+s+b+'f80103',
                12:'000e'+a+a+'f80103',13:[from_s,'000e'+s+c.p+'f80102'],
                14:'000c'+s+b+'0000000000000003',15:'0006'+s+b+diam,
                17:'000e'+s+b+'f80103',18:'000d'+s+f'f8010{j+1}',
                19:fallback,20:'000d'+s+'f80101',22:fallback,24:'000d'+s+'f80101',
                25:[h,'000e'+b+a+'f80101'],26:h,27:x,28:x,29:from_s,30:[fallback,to_b],
                31:select+'000e'+s+b+'f80103'+'000e'+s+b+'f80102',35:from_s,
                40:from_s,41:from_s,42:from_s,43:from_s,44:to_b,45:to_b,46:to_c,
                47:to_c,50:[h,fallback],51:select+to_b+'0001'+b+'f80102',52:to_b}[n]
        if n in (8,9,11,12,24,26,27,28,29,40,46,52):
            plan = select+plan+fallback
        assert raw==(plan if isinstance(plan,list) else [plan])
    if n==2:
        assert 65 in z.images[b][2]
    if n==11:
        assert rc.balance(c.initial,s)==2*rc.HAC and 65 not in z.images[b][2]
    if n==12:
        assert {55,65}<=z.images[a][2].keys()



CHECK = {'HOOK':hook,'CBK':callback,'LCK':stamp,'RLY':relay,'SIG':consent}
VOLUME = {'HOOK':52,'CBK':65,'LCK':112,'RLY':82,'SIG':52}
COUNTS = ('proofs frames sites main lock permit payable deferred ordinary action surrounded '
          'resumed registration registered handlers anonymous_drain').split()


def observer(j, name, prefix, keys):
    selected = {prefix+k for k in keys}
    found = {}
    for line,row,raw in journal(source(j,'semantic_'+name),only=selected):
        assert row['id'] in selected and row['status']=='MATCH' and not row['blocks']
        k = row['id'][len(prefix):]
        assert k not in found
        found[k] = (line,sha256(raw).hexdigest(),row['notes'])
    assert found.keys()==keys
    return found


class Tables:
    """Compare compressed TSV rows by candidate and ordinal, independent of scheduling."""
    def __init__(self, folder, keys):
        self.rows = {}
        encoded = {k.encode() for k in keys}
        for name,fields in frames.FIELDS.items():
            part = defaultdict(list)
            path = folder/(name+'.tsv.zst')
            assert path.is_file()
            with contents(path) as stream:
                assert next(stream).decode().split()==('id block tx '+fields).split()
                for raw in stream:
                    k,i,t,_ = raw.split(b'\t',3)
                    if k in encoded:
                        part[k.decode(),int(i),int(t)].append(raw)
            self.rows[name] = part
        self.meta = {}
        with (folder/'cases.tsv').open() as stream:
            header = next(stream).strip().split('\t')
            for line in stream:
                r = dict(zip(header,line.rstrip('\n').split('\t'),strict=True))
                if r['id'] in keys:
                    assert r['id'] not in self.meta
                    self.meta[r['id']] = r
        assert self.meta.keys()==keys

    def check(self,k,i,j,tx):
        output = defaultdict(list)

        def bind(name):
            def collect(*values):
                text = '\t'.join(str(v) if v is not None else '-' for v in values)
                output[name].append((text+'\n').encode())
            return collect
        ref = k,i,j
        frames.transaction(tx,ref,Counter(),{name:bind(name) for name in frames.FIELDS})
        for name in frames.FIELDS:
            assert output[name]==self.rows[name].pop(ref,[]), (ref,name)

    def finish(self,k,indices):
        for name,part in self.rows.items():
            assert not any(key==k and index in indices for key,index,_ in part), (k,name)


def collect(c,frec,wrec,tables):
    k = c.key
    _,digest,fnotes = frec
    _,_,wnotes = wrec
    info = tables.meta[k]
    assert digest==info['digest']
    assert info['meter']==('RECEIVER' if c.local else '-') and int(info['vectors'])==len(c.local)
    assert len(fnotes)==len(wnotes)==len(c.record['blocks'])
    totals = Counter()
    logs = []
    fallback = rc.who(c,'O')
    retained = 0
    for i,b in zip(c.offsets,c.blocks,strict=True):
        assert fnotes[i].startswith('FRAME ') and wnotes[i].startswith('OBSERVED ')
        trace = json.loads(fnotes[i][6:])
        seen = json.loads(wnotes[i][9:])
        assert trace['hash']==b['hash'] and trace['result']==seen['outcome']==b['outcome']
        balances = []
        sink = {name:lambda *v:None for name in ('events','writes','checkpoints','transactions')}
        sink['balances'] = lambda *v: balances.append(v)
        counts = witnesses.observe(k,i,b,seen,sink)
        totals.update(counts)
        attempts = trace['attempts']
        signed = seen['input']['txs']
        assert len(attempts)==counts['attempts']<=len(signed)
        assert not attempts[0]['events'] and not attempts[0]['frames']
        for j,tx in enumerate(attempts):
            tables.check(k,i,j,tx)
            if j:
                assert signed[j]['main']==c.p
                logs.append(Log(c,dict(b['publication']['opening']),tx,signed[j]))
        for _,_,_,_,_,addr,symbol,_,delta,_,fate in balances:
            if addr==fallback and symbol=='HAC' and fate=='frozen':
                retained += delta
    tables.finish(k,c.offsets)
    assert retained==(rc.balance(c.end,fallback)-rc.balance(c.initial,fallback))*rc.ZHU
    assert retained%rc.ZHU==0
    if not c.local:
        assert c.topic=='SIG' and not c.ok and all(not z.events and sum(z.data['cost'])==0 for z in logs)
    else:
        assert [z.data['cost'] for z in logs]==[list(v[:3]) for v in c.local]
    return logs, totals, retained//rc.ZHU


def plan_text(z):
    c = z.c
    symbols = {c.p:'P',rc.who(c,'O'):'F'}
    if c.topic in ('HOOK','RLY','SIG'):
        symbols[rc.who(c,'I')] = 'D' if c.topic=='RLY' else 'U'
    symbols.update({c.a(i):'C'+str(i) for i in range(1,22)})
    symbols.update({q[0]:'W'+str(i) for i,q in enumerate(z.proofs,1)})
    if c.topic=='CBK' and c.n==53:
        symbols[z.proofs[0][0]]='W1'
    routes = []
    for fid,role,owner,other,provider in sorted(z.routes):
        if provider is not None and role=='50' and z.count['anonymous_drain']:
            continue
        entry = role+'@'+symbols[owner]
        if other:
            entry += '('+symbols.get(other,other)+')'
        if provider and provider!=owner:
            entry += '<'+symbols[provider]
        routes.append(entry)
    if z.count['anonymous_drain']:
        routes.append('50@?*'+str(z.count['anonymous_drain']))
    return ' '.join(routes) or '-'


def timeline(z):
    def describe(f):
        if f.call:
            typ = 'call'
        elif f.fid in z.bound:
            typ = str(z.bound[f.fid][1])
        else:
            typ = 'M'
        return typ+('?' if f.fid in z.nonunique else '')+'='+f.result
    # Run length preserves anonymous END repetitions without naming their owners.
    groups = []
    for f in z.f.values():
        label = describe(f)
        if groups and label==groups[-1][0]:
            groups[-1][1] += 1
        else:
            groups.append([label,1])
    return ' '.join(k+('*'+str(n) if n>1 else '') for k,n in groups) or '-'


def attest(c, logs, base, counts, fallback, frec, wrec):
    CHECK[c.topic](logs)
    aggregate = sum((z.count for z in logs), Counter())
    assert aggregate['frames']==sum(aggregate[q] for q in ('main','lock','permit','payable',
                                                         'deferred','ordinary'))
    return dict(id=c.key, auxiliary=c.observe.partition(',')[0] if c.topic in ('SIG','LCK','RLY') else '-',
                positions=base['positions'], decision=base['decision'], scope=base['scope'],
                attempts=len(logs), **{key:aggregate[key] for key in COUNTS},
                shared_body=sum(len(z.nonunique) for z in logs),
                failure=base['failure'], exits='/'.join(','.join(z.guards) or '-' for z in logs),
                trace='/'.join(timeline(z) for z in logs),
                route_plan='/'.join(plan_text(z) for z in logs),
                argv_sha256=sha256(json.dumps([[f.args for f in z.f.values()] for z in logs],
                                               separators=(',',':')).encode()).hexdigest(),
                selections=base['selections'], fallback_zhu=fallback,
                **{key:counts[key] for key in ('frozen','unpublished','reverted')},
                frames_sha256=frec[1], witness_sha256=wrec[1])


def audit(j,checks,out):
    rows = {k:v for k,v in rc.catalog().items() if k.split('-')[0] in CHECK}
    assert Counter(k.split('-')[0] for k in rows)==VOLUME
    keys = set(rows)
    f = observer(j,'frames','FRAMES.',keys)
    w = observer(j,'witnesses','WITNESS.',keys)
    tables = Tables(checks/'frames',keys)
    found = {}
    controls = Counter()
    for line,record,_ in journal(source(j,'semantic_receivers'),only=keys):
        k = record['id']
        try:
            assert k not in found and record['status']=='MATCH'
            c = rc.Case(record,rows[k])
            base = rc.result(c,line)
            logs,counts,fallback = collect(c,f[k],w[k],tables)
            found[k] = attest(c,logs,base,counts,fallback,f[k],w[k])
            controls.update(negative(c,logs))
        except Exception as err:
            raise ValueError((k,line)) from err
    assert found.keys()==keys
    assert controls==Counter(TESTS.keys())
    tsv(out,[found[k] for k in sorted(keys)])
    print('Hook timeline',len(found),dict(VOLUME))
    print('Observed', {key:sum(v[key] for v in found.values())
                        for key in ['attempts',*COUNTS,'shared_body']})
    print('Negative controls rejected',len(controls))



# Dataset controls alter evidence in memory after the genuine transaction
# and witness pass. This exercises the scenario assertions themselves, without
# relying on changed digests or on parsing an invalid file.
TESTS = {
    'hook-order':'HOOK-003', 'balance-view':'HOOK-003', 'counterparty':'HOOK-003',
    'amount-width':'HOOK-004', 'lock-kind':'HOOK-013', 'witness':'HOOK-014',
    'truthy-result':'HOOK-025', 'rollback-read':'HOOK-031', 'nested-action':'HOOK-034',
    'failure-owner':'HOOK-037', 'payload':'HOOK-038', 'owner-order':'HOOK-050',
    'lock-memory':'CBK-003', 'duplicate-call':'CBK-016', 'host-reply':'HOOK-003', 'intent-kind':'CBK-033',
    'restore-count':'CBK-040', 'drain-body':'CBK-059', 'context':'LCK-031',
    'probe-status':'RLY-001', 'voter-result':'SIG-052'
}


def alter(z,name):
    if name=='hook-order':
        z.roots.reverse()
        z.slots = iter(z.roots)
    elif name=='balance-view':
        z.native(6,3)[0]['after'][-1]='U64(900000000)'
    elif name=='host-reply':
        z.native(6,3)[0]['handler'][3]['value']='0000000000000001'
    elif name=='counterparty':
        z.f[0].args = z.f[1].args
    elif name=='amount-width':
        q = z.f[0].args
        q[0] = q[0].replace('U64(','U32(')
    elif name=='lock-kind':
        q = z.f[0].args
        q[0] = q[0].replace('U16(13)','U16(14)')
    elif name=='witness':
        a,w,libs,code = z.proofs[0]
        z.proofs[0] = a,w+b'\x00',libs,code
    elif name=='truthy-result':
        z.f[0].result = TRUE
    elif name=='rollback-read':
        z.native(151)[1]['after'][-1]='U8(3)'
    elif name=='nested-action':
        z.native(0)[1]['handler']=z.native(0)[0]['handler']
    elif name=='failure-owner':
        z.data['exit']['chain'][0]['contract']=z.c.a()
    elif name=='payload':
        z.native(0)[0]['handler'][2]+='00'
    elif name=='owner-order':
        z.native(8,1)[0]['after'][-1]=f'Address({z.c.a()})'
    elif name=='lock-memory':
        z.native(115)[2]['after'][-1]='U8(2)'
    elif name=='duplicate-call':
        z.count['registered']+=1
    elif name=='intent-kind':
        z.native(9,28)[0]['after'][-1]='Bytes(78)'
    elif name=='restore-count':
        z.native(9,21)[-1]['before'][-1]='Bytes(7a)'
    elif name=='drain-body':
        z.roots[-1].code = b'\x24\xef'
    elif name=='context':
        z.native(8,1)[1]['after'][-1]=last(z.native(8,1)[0])
    elif name=='probe-status':
        z.f[0].result = TRUE
    else:
        assert name=='voter-result'
        z.native(6,9)[-1]['after'][-1]=FALSE


def negative(c,logs):
    for name,key in TESTS.items():
        if c.key!=key:
            continue
        replicas = [Log(c,c.initial,deepcopy(z.data),deepcopy(z.signed)) for z in logs]
        assert len(replicas)==1
        alter(replicas[0],name)
        try:
            CHECK[c.topic](replicas)
        except AssertionError:
            yield name
        else:
            raise AssertionError(('undetected data change',name))


if __name__=='__main__':
    if len(sys.argv)!=4:
        raise SystemExit('Usage: hook_timeline.py JOURNALS CHECKS OUT.tsv')
    audit(*map(Path,sys.argv[1:]))

