"""Translate frozen receiver decisions to failure paths, then open the observations."""

from collections import Counter, defaultdict
from copy import deepcopy
from dataclasses import dataclass, replace
from functools import lru_cache
from hashlib import sha256
import json
from pathlib import Path
import re
import sys

import frames
from hook_timeline import proof, root_of, abi, hac, byte_string
from contracts_scope import image
from receiver_cases import contract, balance
from journals import ROOT, by_id, contents, journal, source, tsv, receiver, model_blocks
from assurance import rows, unique, digest

TOPICS = set("""HOOK INT CBK SIG SET LIF RLY DRN BND LCK MND TAG GRT ORD PEN TRI
                LMR DMC HFL SGX LIV PIV TIL RSP RID OBS""".split())
# Main and P2sh are entry kinds. The others identify reserved selectors.
M,K,D,G,P,Y,PA,YA = 'Main','P2sh','Deferred','Change','PermitHAC','PayableHAC','PermitAsset','PayableAsset'
SELECTOR = {G:1,D:50,P:55,Y:65,PA:58,YA:68}
TRUE,ONE = 'Bool(true)','U8(1)'
# Numeric encodings come from the machine interface, not individual diagnostics.
CODES = {name:int(n) for name,n in re.findall(r'^    (\w+) = (\d+),',
         (ROOT.parent/'hvm/wire/src/rt/error.rs').read_text(),re.M)}
assert CODES['OutOfGas']==401 and CODES['ActCallError']==604
NAMES = {code:name for name,code in CODES.items()}
HOST = CODES['ActCallError']
GAS = CODES['OutOfGas']


@lru_cache(None)
def matrix(name):
    return by_id('hvm/'+name)


def aux(row, name):
    ref = row['observe'].split(',')[0].split('>')[0]
    r = matrix(name)[ref]
    assert r['decision']=='REJECT', (ref,r)
    return r


@dataclass(frozen=True)
class Stop:
    stage: str
    role: str = '-'   # entry kind or reserved selector
    code: int = 0     # before ACTION wrapping
    returned: str = '-'
    host: int = 0     # pending caller's ACTION
    op: str = '-'     # decisive inner operation when specified
    label: str = '-'  # independent secondary discriminator
    order: str = '-'  # selected root sequence or deferred count
    nonce: int = 0    # deterministic deployment ordinal of the failing contract
    slot: str = '-'   # symbolic queue slot when all programs are identical
    votes: str = '-'  # root statuses when predicted from branch macros
    literal: tuple = ()

    @property
    def outer(self):
        if self.stage=='model-depth':
            return HOST
        if self.host:
            return CODES['ActCallRevert'] if self.revert else HOST
        return self.code

    @property
    def entry(self):
        return 'Abst' if self.role in SELECTOR else self.role

    @property
    def revert(self):
        return self.returned==TRUE and self.role not in (D,G)

    @property
    def chain(self):
        if self.role=='-':
            return '-'
        inner = f'{self.entry}.{int(bool(self.host))}.{self.code}'
        return inner + (f'>Main.0.{self.outer}' if self.host else '')


def fault(role,name,*,op='-',host=0,stage='',label='-',order='-'):
    return Stop(stage or name,role,CODES[name],host=host,op=op,label=label,order=order)


def vote(role=D,*,value=TRUE,host=0,order='-',stage=''):
    return Stop(stage or role+'.status',role,returned=value,host=host,order=order)


def host_fault(stage,kind,order='-'):
    # The host operation was entered, but no nested VM exit precedes Main.
    return fault(M,'ActCallError',op='ACTION',stage=stage,label=str(kind),order=order)


def cuts(width,pattern,offset):
    """Regular tx position and unattempted suffix inside the failing block."""
    assert len(pattern)==width-1 and 0<=offset<width
    cut = lambda c:c in '1C'
    assert set(pattern)<=set('01CJ')
    left = max((i+1 for i,c in enumerate(pattern[:offset]) if cut(c)),default=0)
    right = next((i+1 for i,c in enumerate(pattern) if i>=offset and cut(c)),width)
    return offset-left+1, right-offset-1


def layout(t,n,r):
    seq,path = r['sequence'],r['path']
    if t=='HOOK' and n==37:
        return None,None
    if t=='HOOK' and n==18 or t=='CBK' and n==8:
        return 2,0
    if t=='LIF':
        # The cost expression stops with the failing request. The action
        # list can include later signed siblings at this same height.
        count = len(r['cost'].split(' // ')[-1].split(' / '))
        width = len(seq.split(' // ')[-1].split(' / '))
        assert 0<count<=width
        return count,width-count
    if t=='SET':
        _,_,plan,_,pattern = seq.split()
        return cuts(4,pattern,plan.index(path[-1]))
    if t=='MND':
        return cuts(3,seq[-2:],2)
    if t=='TAG':
        return cuts(2,re.search('cut ([01])',seq)[1],int('stop J' in path))
    if t=='LCK':
        return (2,0) if seq.endswith('TWO') else (1,0)
    if t=='SGX':
        order,pattern,_ = seq.split(' ',2)
        return cuts(3,pattern,order.index('C'))
    if t=='HFL':
        order,pattern = seq.split()
        at,role = re.match(r'At step (\d) (.)',path).groups()
        assert order[int(at)-1]==role
        return cuts(3,pattern,int(at)-1)
    if t=='RID':
        return cuts(2,'C' if ' // ' in seq else 'J',int('stop I.' not in path))
    if t=='RSP':
        return cuts(2,seq[-1],int(' / ' in path))
    return 1,0


def hook(n):
    # The manually described transfers distinguish planning failures, direct
    # entries and an inner fault during a suspended Main ACTION.
    plain = {2:'minimum-version',12:'non-key-self',17:'missing-proof',18:'missing-proof',
             19:'duplicate-proof',20:'missing-proof',22:'witness-length',23:'top-in-tree'}
    if n in plain:
        return Stop(plain[n],order='none')
    return {
        8:fault(P,'CallNotExist',order='none'),9:fault(YA,'CallNotExist',order='p'),
        10:fault(Y,'NotFindContract',order='K'),28:vote(YA,value=ONE,order='py'),
        29:fault(K,'CastBeFnRetvFail',order='K'),30:vote(Y,order='Y'),
        34:fault(Y,'ActDisabled',host=1,op='ACTION',order='MY'),
        35:fault(K,'ActDisabled',op='ACTION',order='K'),
        36:fault(M,'ActDisabled',op='ACTION',order='M'),
        37:Stop('model-depth',code=CODES['OutOfCallDepth']),
        39:host_fault('missing-signer',14,'M'),
        42:fault(K,'CallOtherInP2sh',order='K'),
        43:fault(K,'StorageError',op='SPUT',order='K'),
        44:fault(Y,'CallInAbst',order='Y'),
        49:fault(Y,'IntentNotOwner',host=14,order='MPY'),
        52:vote(order='YD')
    }[n]


def intent(n,r):
    if n==35:
        return vote(order='YDD')
    # INT names the actual failing operation. On INT-039 the first
    # symbolic error belongs to the callee and the next to the caller.
    names = [s for s in re.findall(r'\b[A-Z][A-Za-z0-9]+\b',r['path']) if s in CODES]
    assert len(names)==1+(n==39)
    role = {28:Y,29:Y,34:D,36:D,38:P,39:Y,41:K}.get(n,M)
    op = {18:'GPUT',20:'MONCE',21:'MTAKE',23:'MPATCH',24:'MPATCH',
          25:'MTAKE',28:'NTCTL',29:'NTCTL',30:'NTCTL',36:'NTCTL',39:'ACTION',45:'LOG1'}.get(n,'-')
    order = {28:'Y',29:'Y',30:'YM',34:'YD',36:'YD',38:'P',39:'MY',41:'K',45:'MM'}
    return fault(role,names[0],op=op,host=1 if n==39 else 0,order=order.get(n,'-'),
                 label={28:'duplicate',29:'unbound',30:'authority',36:'authority'}.get(n,'-'))


def callback(n):
    if n in (8,9):
        return host_fault('missing-proof',14,'M')
    if n in (52,53):
        return Stop('proof-capacity',order='MKYKY')
    if n in (30,31,46):
        return vote(order='D'+str(3 if n==31 else 2))
    if n in (59,62,64):
        # One extra body reaches END and only its entry base is unpaid.
        return fault(D,'OutOfGas',stage='compute',op='base',order={59:'D144',62:'D145',64:'D141'}[n])
    if n in (26,27,28,32,38):
        return fault(D,{26:'IntentMissingKey',32:'DeferredError'}.get(n,'IntentNotFound'),
                     op='NTCTL',order='D2' if n in (32,38) else 'D3',label='authority' if n==32 else '-')
    if n==55:
        return fault(Y,'OutOfLoadContract',host=14,op='load')
    if n==65:
        return fault(P,'IntentCreationLimit',host=14,op='NTCTL')
    if n in (35,41):
        return fault(Y,'IntentAlreadyOpen',host=14,op='NTCTL')
    if n==50:
        return fault(Y,'StorageKeyExists',host=14,op='SNEW')
    assert n in (14,16,19,20,21,22,23,36,48)
    role = P if n in (14,16,21,36) else M if n==23 else Y
    why = 'authority' if n==23 else 'foreign' if n==19 else 'duplicate'
    return fault(role,'DeferredError',host=0 if n in (22,23) else 14,op='NTCTL',label=why)


def life(n):
    if n in (4,5,6,9,35,36,43,47,48,50):
        return vote(order={4:'D2',5:'D1',6:'D1',9:'D1',35:'D3',36:'D3',43:'D3',
                           47:'D2',48:'D3',50:'D3'}[n])
    if n in (31,32,33,34,41,42):
        return vote(G)
    if n==19:
        # LIF-R01. X has not changed the original lock. Its first letter
        # exceeds the zero cap. Main forwards the action's revert.
        return vote(K,host=14,order='MK')
    if n in (26,27,28,51,52):
        return vote(M)
    if n in (20,22):
        return fault(Y,'IntentAlreadyOpen',op='NTCTL',host=14)
    if n==53:
        return host_fault('missing-proof',14,'M')
    if n==54:
        return Stop('duplicate-proof',order='MKY')
    definite = {18:'selection-minimum',49:'selection-minimum',55:'single-top',
                56:'single-in-tree',57:'top-in-tree',58:'edge-gas',60:'stored-target'}
    return Stop(definite[n],order='none' if n>=55 else '-')


def structured(t,n,r):
    path = r['path']
    if t=='SIG':
        if path.startswith('payer missing'):
            return host_fault('missing-signer',14,'M')
        return Stop('signer-overlap' if path.startswith('overlap') else 'signer-set',order='none')
    if t=='SET':
        d = aux(r,'settlement')
        assert path.endswith('stop '+d['stop'])
        # Old Change and Deferred cannot revert. W's hard status
        # is an integer and escapes the host transfer through Main.
        return {'update':vote(G,order='C'),'cleanup':vote(order='MKyD'),
                'permit':vote(PA,value=ONE,host=19,order='Mp')}[d['mode']]
    if t=='RLY':
        a = aux(r,'relay')
        role = {'LOCK':K,'HOOK':Y,'FINAL':D}.get(a['stage'],M)
        order = 'MK' if role==K else 'MKYD' if role==D else 'MKY'
        if a['stop']=='late refusal':
            return vote(order=order)
        assert a['stop'] in path
        return fault(role,a['stop'],host=14 if role in (K,Y) else 0,order=order,
                     op={'HEIGHT':'ACTENV','SEND':'ACTION','XV':'CALL','XE':'CALL','UE':'CALL'}[a['body']],
                     label={'XV':'12','XE':'4','UE':'5'}.get(a['body'],'-'))
    if t=='LCK':
        a = aux(r,'stamps')
        stop = a['second_route']
        if stop=='memory fault':
            return fault(K,'MemoryKeyExists',op='MONCE',host=14)
        if stop=='receiver fault':
            return vote(Y,value=ONE,host=14)
        assert stop=='cleanup refuses'
        return vote(order='D1')
    if t=='BND':
        box = aux(r,'bindings')['stop']
        if box=='Veto2':
            return vote(order='D2')
        name = {'EmptyStack':'IntentEmptyStack','BindDepth':'IntentBindDepth'}.get(box,'DeferredError')
        flag = ('foreign' if box.startswith('Foreign') else 'unbound' if box=='Unbound2'
                else 'duplicate' if box.startswith('Duplicate') else '-')
        return fault(Y,name,host=1,op='NTCTL',label=flag,order='MMY')
    if t=='TAG':
        why = aux(r,'tickets')['stop']
        if why=='B foreign':
            return fault(Y,'IntentNotOwner',host=14,op='NTCTL')
        if why=='A Deferred':
            return vote(order='D2')
        assert why=='J Permit'
        return vote(P,host=14,value=ONE,order='MP')
    if t=='ORD':
        d = aux(r,'order-edges')
        if d['result']=='duplicate':
            return fault(Y,'DeferredError',label='duplicate',op='NTCTL',order='YY')
        assert d['result']=='late'
        return vote(order='D'+str(len(d['drain'])))
    if t=='TRI':
        d = aux(r,'triple-edges')
        if d['result']=='revision':
            return Stop('stale-revision',code=CODES['ContractError'],order='none')
        assert 'D true' in path
        return vote(order='D1')
    if t=='MND':
        assert ' then true.' in path
        return vote(order='MPD')
    if t=='PEN':
        assert 'returns true' in path
        return vote(order='MPD')
    assert t=='GRT' and 'Deferred true' in path
    return vote(order='MKMKYD')


def metered(t,n,r):
    if t=='DRN':
        paid,done,op = re.search(r'At cleanup C=(\d+)\. Finish (\d+)\. First unpaid \S+ (\w+)',r['path']).groups()
        p,k,pad = map(int,re.match(r'p=(\d+), n=(\d+), pad=(\d+)',r['pre']).groups())
        b = 198*p+34*k
        twice = 'keep' not in r['sequence']
        main = 'again' in r['sequence']
        c = pad+100+b*(1+twice)+49*(p+1)*(1+main)
        count,surplus = divmod(18009-c,81)
        assert (c,count,'base' if surplus else 'END')==(int(paid),int(done),op)
        assert count<2*p+k
        return fault(D,'OutOfGas',op=op,stage='compute',order='D'+str(count+1))
    lock = t=='LMR'
    a = aux(r,'lock-meter' if lock else 'drain-meter')
    stage,op = a['stop'].split('.')
    assert a['stop'] in r['path']
    if stage=='edge':
        return Stop('edge-gas',order='MKYKY')
    if lock:
        role = {'K':K,'Y':Y,'D':D}[stage[0]]
        order = 'M'
        for i in ('1','2'):
            order += 'K'
            if stage=='K'+i:
                break
            if i+'t' in a['K']:
                continue
            if stage=='Y'+i and op=='load':
                break
            order += 'Y'
            if stage=='Y'+i:
                break
        if stage=='D':
            order += 'D'
    else:
        role = {'A':PA,'A2':PA,'B':YA,'M':M,'DA':D,'DB':D}[stage]
        # A host X enters Main before the first two hooks, while a retry
        # Y is always a direct transfer. The Pad itself is also Main.
        order = 'M'+('M' if a['profile'].startswith('host') else '')
        if a['booked']!='-' and op!='load':
            order += 'p'+('y' if stage!='A' else '')+('p' if 'Y' in a['booked'] else '')
        order += 'D'*len(a['entered'].strip('-'))
    if a['limit']=='LOGIC':
        return vote(order=order)
    instruction = {'defer':'NTCTL','action':'ACTION','push':'PBUF','put':'SPUT',
                   'new':'SNEW','end':'END'}.get(op,op)
    family = {'TX':'transaction-gas','R':'resource','S':'storage'}[a['limit']]
    return fault(role,'OutOfGas',stage=family,op=instruction,order=order)


def cash(t,n,r):
    path = r['path']
    if t=='HFL':
        if 'BODY.' in path:
            return vote(P,order='P')
        if 'RESERVE.' in path:
            return Stop('reserve',order='none')
        if 'FEE.' in path:
            return Stop('fee',order='MYD')
        assert 'FUND.' in path
        return Stop('deposit' if 'deposit' in path else 'forward',
                    order='M' if 'Paid Pad' in path else 'P' if 'Paid draw' in path else 'none')
    if t=='LIV':
        phases = path.split('. Votes')[0].split('>')
        order = ''.join('M' if x[0] in 'ZMF' else 'Y' if x[0]=='Y' else '' for x in phases)
        if path.endswith('S11.short'):
            return Stop('selection-minimum',order=order)
        if path.endswith('T.debit'):
            return Stop('delivery',order=order)
        assert path.endswith('D.true')
        return vote(order=order+'D')
    if t=='PIV':
        order = ''.join(re.findall(r'([KYD])[A-Z]\(\d+\)',r['observe']))
        if path.endswith('outer.min'):
            return Stop('selection-minimum',order=order)
        assert path.endswith('.status')
        return vote(order=order if order.endswith('D') else order+'D')
    if t in ('SGX','RID','RSP'):
        if 'reserve' in path:
            return Stop('reserve',order='none')
        if 'W.lookup' in path:
            return Stop('missing-proof',order='none')
        assert 'D.status' in path
        return vote(order={'SGX':'KYD','RID':'YD','RSP':'KYKD'}[t])
    if t=='TIL':
        stop = path.split('stop ')[1]
        if stop=='D.status':
            return vote(order='YD')
        at_y = stop.startswith('Y')
        return fault(Y if at_y else D,'ActCallError',stage='message',op='ACTVIEW',
                     order='Y' if at_y else 'YD',label=stop)
    assert t=='OBS'
    reason = path.split('Stop ')[1]
    at = 'NIMAB'.index(reason[0])+1
    if at<=2:
        return fault(M,'ActCallError',op='ACTVIEW',stage='title',label=reason,order='M'*at)
    return vote(M,order='M'*at)


def schedule(t,n,r,s):
    """Expand the macros in each decisive transaction, including lost branches."""
    drain = 'D'*int(s.order[1:]) if re.fullmatch(r'D[0-9]+',s.order) else ''
    if t=='INT' and s.order=='-':
        # INT-013 binds x again in the second Main (review/revisions.tsv).
        return 'MM' if n==13 else 'M'
    if t=='CBK':
        pair = 'PY'
        pfx = 'MPY'
        base = 'MPYPY'
        if n in (26,27,28,30,31,32):
            return 'MPYKYPY'+drain
        if n in (59,62,64):
            p = int(re.search(r'[(]([0-9]+),',r['sequence'])[1])
            return ('M' if n!=62 else '')+pair*p+drain
        return {14:'MKYP',16:'MPYPYP',19:'MPYKY',20:'MPYKY',21:'MPYMP',22:'MPYPY',
                23:'MPYKY',35:pfx+'MKYMPYMKY',36:pfx+'MPYMP',38:pfx+'MPYMPYDD',
                41:pfx+'MKYMKY',46:base+'MKYPYDD',48:base+'MKYPYKY',50:base+'MKYKY',
                55:'M'+pair*10+'MK',65:'MP'}.get(n,s.order)
    if t=='LIF':
        if s.role==G:
            return 'C'
        t6 = 'MKY'+'MKYKY'*2
        t4 = 'MKY'+'MKYK'*2+'MK'+'MKY'
        t2 = 'MKY'+'MK'*4
        if n in (4,5,6,9):
            return ('MKY' if n==9 else 'MKYKYKY')+drain
        if n in (35,36,43,47,48,50):
            return (t4 if n==47 else t6)+drain
        if n in (27,28,51,52):
            return 'M'
        return {18:t2,49:t2,20:'MKYMKYKY',22:'MKYKY'+'MK'*2+'MKY',26:t6+'M'}.get(n,s.order)
    if t=='LCK':
        return ('MKY' if r['sequence'].endswith('ONE') else '')+{K:'MK',Y:'MKY',D:'MKYD'}[s.role]
    if t=='TAG' and s.order!='MP':
        first = {'keep':'','permit':'MP','payable':'MPY','group':'MPYM','main':'MPY'}
        return first[r['sequence'].split()[2][:-1]]+'MPY'+drain
    if t=='DRN':
        p = int(re.match(r'p=([0-9]+)',r['pre'])[1])
        mode = r['sequence'].split(',')[1].split()[1]
        return 'MM'+'PY'*p+'M'+{'again':'M'+'PY'*p,'direct':'PY'*p,'keep':''}[mode]+drain
    if t=='BND' and drain:
        return 'MMY'+drain
    if t=='TRI' and drain:
        return 'MKY'*(2 if r['sequence']=='Retry' else 1)+drain
    if t=='ORD' and drain:
        return 'YY'+drain
    return s.order


def queue(r):
    """DRN-R04 / CBK-R08. Pop registration keys until the first unpaid item."""
    drn = r['id'].startswith('DRN-')
    if drn:
        p,n,pad = map(int,re.findall(r'\d+',r['pre']))
        mode = r['sequence'].split(',')[1].split()[1]
    else:
        p,n = map(int,re.findall(r'\d+',r['sequence']))
        pad = 0
        mode = 'keep' if 'Batch' in r['sequence'] else 'raw'
    sweeps = 1+int(mode in ('direct','again'))
    batch = int(mode!='raw')+int(mode=='again')
    c = (pad+100 if drn else 0)+sweeps*(198*p+34*n)+batch*49*(p+1)
    resource = sweeps*(16*p+34*n)+batch*6*p
    count,rem = divmod(18009-c,81)
    keys = ['X1∅']+[f'X1#{j+1}' for j in range(n)]+['Y1∅']
    for j in range(2,p+1):
        keys.extend([f'X{j}∅',f'Y{j}∅'])
    assert 0<=count<len(keys)==2*p+n
    slot = keys[-1-count]
    nonce = 2*int(re.match(r'.(\d+)',slot)[1])-int(slot[0]=='X')
    paid = c+81*count+int(rem>0)
    op = 'base' if rem else 'END'
    if drn:
        info = aux(r,'drain')
        assert slot+' '+op==info['first_unpaid'] and info['first_unpaid'] in r['path']
        assert (paid,resource)==(int(info['paid_c']),int(info['paid_r_plus_load']))
    else:
        assert f'C{paid} resource {resource}+L{p}' in r['cost']
    return nonce,slot,count+1,op,paid,resource,p


def contract_target(t,n,r,s):
    # World binds the four-byte deployment nonce to P. The failing receiver
    # can inherit its code, including the two LIF venues sharing R.
    if s.role not in SELECTOR:
        return 0,'-'
    if t=='DRN' or t=='CBK' and n in (59,62,64):
        nonce,slot,entered,op,*_ = queue(r)
        assert s.order.count('D')==entered and s.op==op
        return nonce,slot
    if t=='CBK':
        # B.Permit in 014. A/P on the later attempts, B/Y for S payments.
        # Trip captures x,y in A, z in B. The failed retry of Load adds Z.
        if n in (14,55):
            # 014 deploys two shared providers before A and B.
            return (4 if n==14 else 21),'-'
        in_a = n in (16,21,26,27,28,31,36,38,65)
        return (1 if in_a else 2),'-'
    if t=='DMC':
        stage = aux(r,'drain-meter')['stop'].split('.')[0]
        return (1 if stage in ('DA','A','A2') else 2),'-'
    if t=='HOOK':
        return (1 if n==8 else 2),'-'
    if t=='INT':
        return 3,'-'
    if t=='LIF':
        return (6 if n in (20,34) else 5),'-'
    if t=='SET':
        return (1 if s.role==G else 2),'-'
    if t=='TAG':
        # In J, B is the paying escrow. The veto in T comes from A.
        return (1 if s.role==D else 2),'-'
    assert t in {'ORD','BND','TRI','RLY','PEN','MND','HFL','LCK','GRT','SGX','LIV',
                 'PIV','RID','RSP','TIL','LMR'}
    return {'BND':2,'TRI':3,'RLY':4}.get(t,1),'-'


def itinerary(n):
    if n in (4,5,6,9):
        return {4:'bac',5:'bca',6:'cba',9:'a'}[n]
    if n in (18,49):
        return 'acbdb'      # T2. Both inner attempts fail at their first lock.
    if n==47:
        return 'acbbcdb'    # T4
    if n in (26,35,36,43,48,50):
        return 'acbbc'      # T6
    return {19:'a',20:'abb',22:'abbca',54:'a'}.get(n,'')


def waveform(t,n,r,s):
    """Statuses at prepared roots only. ! means there is no return at that root."""
    if s.order=='none':
        return '-'
    if t=='LIV':
        ballot = re.search('Votes ([^,]+)',r['path'])[1]
        return {'-/-':'N','Gate/Gate':'NTT','Gate/Y8':'NT!T',
                'Gate/Keep':'NTNFT','Keep/-':'NFFT'}[ballot]
    if t=='PIV':
        return ''.join('F' if v=='in' else 'T' for v in re.findall(
            r'[KYD][A-Z][(]\d+[)]=(lo|hi|in)',r['observe']))
    if t=='OBS':
        return 'F'*(len(s.order)-1)+('!' if s.op=='ACTVIEW' else 'T')
    if t in ('TIL','RID','SGX','RSP'):
        return 'F'*(len(s.order)-1)+('!' if s.op=='ACTVIEW' else 'T')
    if t=='TAG':
        if s.role==P:
            return '!U'
        pulse = r['sequence'].split()[2].rstrip(',')
        first = {'keep':'','permit':'!T','payable':'!NT','main':'TNN','group':'NNNT'}
        return first[pulse]+('!N!' if s.role==Y else 'NNNNT')
    if t=='LMR':
        p = aux(r,'lock-meter')['profile']
        result = []
        amount = 0
        for sym in s.order:
            amount += sym=='K'
            yes = (sym=='K' and p=='LOCK' and amount==1 or
                   sym=='Y' and (p=='PAY' and amount==1 or p in ('RESCUE','UNUSED') and amount==2) or
                   sym=='D' and p=='LATE')
            result.append('N' if sym=='M' else 'T' if yes else 'F')
        if s.code==GAS and s.op not in ('base','load'):
            result[-1] = '!'
        return ''.join(result)
    if t=='DMC':
        data = aux(r,'drain-meter')
        mode,kind = data['profile'].split('-')
        result = list('N'*len(s.order))
        if kind in ('retry','cancel') and 'y' in s.order:
            result[s.order.index('y')] = 'T'
        if mode=='host' and (kind in ('retry','cancel') or data['stop'].startswith('M.')):
            result[1] = '!'
        if s.returned==TRUE:
            result[-1] = 'T'
        elif s.op not in ('base','load','ACTION'):
            result[-1] = '!'
        return ''.join(result)
    if t=='DRN':
        result = list('N'*len(s.order))
        result[0] = 'F'
        result[s.order.index('M',2)] = 'F' if 'keep' in r['sequence'] else 'T'
        if s.op=='END':
            result[-1]='!'
        return ''.join(result)
    if t=='CBK':
        if n in (59,62,64):
            return 'N'*len(s.order)
        if n==55:
            return 'T'+'N'*20+'!N'
        if n==65:
            return '!!'
    if t=='LIF':
        if n in (4,5,6,9):
            return 'N'+'FN'*len(itinerary(n))+'N'*(s.order.count('D')-1)+'T'
        if s.role==G or s.order=='M' and s.role==M and s.returned==TRUE:
            return 'T'
        t6 = 'NFN'+'TFNFN'+'NFNFN'
        if n in (35,36,43,48,50):
            return t6+'NNT'
        return {18:'NFN'+'!T'*4,49:'NFN'+'!T'*4,19:'!T',20:'NFN!FNF!',
                22:'NFNFN!T!T!F!',26:t6+'T',47:'NFN'+'!FNT'*2+'!T'+'NFNNT',54:'NFN'}.get(n,'-')
    return '-'


def prediction(row):
    topic,num = row['id'].split('-')
    n = int(num)
    if topic=='HOOK':
        s = hook(n)
    elif topic=='INT':
        s = intent(n,row)
    elif topic=='CBK':
        s = callback(n)
    elif topic=='LIF':
        s = life(n)
    elif topic in ('LMR','DMC','DRN'):
        s = metered(topic,n,row)
    elif topic in ('LIV','PIV','SGX','RID','RSP','TIL','HFL','OBS'):
        s = cash(topic,n,row)
    else:
        s = structured(topic,n,row)
    if topic=='INT' and s.op=='-' and s.returned=='-':
        s = replace(s,op={10:'RET',38:'CALLEXTVIEW',41:'CALLEXT'}.get(n,'NTCTL'))
    if topic=='HOOK' and n in (8,9,10,29,42,44,49):
        s = replace(s,op={29:'RET',42:'CALL',44:'CALLEXTVIEW',49:'NTCTL'}.get(n,'resolve'))
    s = replace(s,order=schedule(topic,n,row,s))
    nonce,slot = contract_target(topic,n,row,s)
    votes = waveform(topic,n,row,s)
    assert votes=='-' or len(votes)==len(s.order)
    # Recover the narrower literal-name projection independently. HOOK-034
    # explicitly states that the depth diagnostic is absent.
    words = re.findall(r'\b\w+\b',' '.join(row[c] for c in ('path','why','observe')))
    names = [name for name in dict.fromkeys(words) if name in CODES]
    if row['id']=='HOOK-034':
        assert 'no OutOfCallDepth' in row['observe']
        names.remove('OutOfCallDepth')
    assert all(CODES[name] in (s.code,s.outer) for name in names)
    return replace(s,nonce=nonce,slot=slot,votes=votes,literal=tuple(names)),layout(topic,n,row)


def predictions():
    catalog = {k:v for k,v in by_id('catalog/cases').items()
               if k.split('-')[0] in TOPICS and v['decision']=='REJECT'}
    assert len(catalog)==822 and {k.split('-')[0] for k in catalog}==TOPICS
    out = {}
    for k,v in catalog.items():
        try:
            out[k] = prediction(v)
        except Exception as exc:
            raise ValueError(k) from exc
    return catalog,out


# Everything above this line is derived before opening any result or diagnostic.
ABBREV = {M:'M',K:'K',D:'D',G:'C',P:'P',Y:'Y',PA:'p',YA:'y'}
RESERVED = {num:ABBREV[name] for name,num in SELECTOR.items()}
NO_EXIT = {'stored-target','missing-proof','proof-capacity','witness-length','duplicate-proof','stale-revision'}
EARLY = {'top-in-tree','single-in-tree','single-top','signer-set','signer-overlap'}


@dataclass
class Root:
    fid: int
    labels: set
    candidates: dict
    code: bytes
    args: list
    result: str
    start: int
    stop: int


def executable(witness,b,attempts):
    # Commit in the candidate overlay can make earlier transactions' edits
    # visible. Only retain contract images still present at the decisive tx.
    world = {k[2:]:v for k,v in b['publication']['opening'] if k.startswith('c9')}
    current = 0
    for e in witness['events']:
        if e[:2]==['save',0]:
            current+=1
            if current==attempts:
                break
        if e[0] in ('write','delete') and e[1].startswith('c9'):
            if e[0]=='delete':
                del world[e[1][2:]]
            else:
                world[e[1][2:]]=e[2]
    assert current==attempts
    return {k:image(v) for k,v in world.items()}


def roots(b,w,t):
    # Ordinary calls have a pending invocation at their caller. Synchronous
    # re-entry under ACTION is a new entry, even when the caller is suspended.
    tx = w['input']['txs'][len(t['attempts'])-1]
    raw = ''.join(tx['actions'])
    log = t['attempts'][-1]
    ev = log['events']
    if not log['frames']:
        assert not ev
        return [],{},{}
    scripts = defaultdict(set)
    for act in tx['actions']:
        if act.startswith('002e'):
            key,_,_,buf = proof(act)
            scripts[buf].add(key)
    owners = executable(w,b,len(t['attempts']))
    catalogue = defaultdict(lambda:defaultdict(set))
    for who in owners:
        for selector,symbol in RESERVED.items():
            provider = root_of(owners,who,selector)
            if provider:
                catalogue[owners[provider][2][selector]][symbol].add(who)

    entries = []
    bodies,stack,completed = {},{},{}
    for i,e in enumerate(ev):
        kind,f = e[:2]
        if kind=='prepare':
            bodies[f] = bytes.fromhex(e[2])
            if i and ev[i-1][0]=='yield' and 18<=ev[i-1][3]<=28:
                continue
            entries.append((i,f))
        elif kind=='enter' and f not in stack:
            assert e[2]==0
            stack[f] = e[3]
        elif kind=='return':
            completed[f] = (i,e[3])
    assert len(bodies)==log['frames']
    seq = []
    for start,f in entries:
        code,argv = bodies[f],stack[f]
        if not argv:
            # ContractMainCall without arguments, using raw bytecode.
            assert '002c00000000'+f'{len(code):04x}'+code.hex() in raw
            candidates = {'M':{None}}
        elif argv[0].startswith('Tuple(TupleItem { items: [Bytes('):
            assert code in scripts
            candidates = {'K':scripts[code]}
        else:
            assert len(argv)==1
            allowed = 'PYpy' if argv[0].startswith('Tuple(') else 'DC'
            candidates = {symbol:addresses for symbol,addresses in catalogue[code].items() if symbol in allowed}
            assert candidates,(f,code.hex()[:100],argv[0][:100])
        end,result = completed.get(f,(-1,'!'))
        seq.append(Root(f,set(candidates),candidates,code,argv,result,start,end))
    return seq,bodies,owners


def order(s,seq):
    assert s.order!='-'
    assert all(z.args==['Nil'] for z,sym in zip(seq,s.order) if sym=='D')
    expected = '' if s.order=='none' else s.order
    assert len(seq)==len(expected) and all(letter in x.labels for x,letter in zip(seq,expected)),(
        expected,pattern(seq))


def pattern(seq):
    return ''.join(next(iter(x.labels)) if len(x.labels)==1 else '['+''.join(sorted(x.labels))+']' for x in seq) or 'none'


def boundary(s):
    if s.stage=='model-depth':
        return 'CONTROL'
    if s.role=='-':
        return 'NO_EXIT' if s.stage in NO_EXIT else 'NO_VM_FAILURE'
    return 'REVERT_TO_FAULT' if s.revert else 'FAULT'


def decoded(s,error,ref):
    m = re.fullmatch(r'Error \{ kind: Fault, code: (\d+), origin: (\d+), msg: "(.*)", extra_class: .*',error)
    assert m,error
    code,origin = map(int,m.groups()[:2])
    message = json.loads('"'+m[3]+'"')
    assert (code,origin)==(s.outer,5 if s.outer else {'duplicate-proof':15,'edge-gas':17}.get(s.stage,0))
    assert int(ref['code'])==code and int(ref['origin'])==origin
    if s.stage=='stale-revision':
        assert message.startswith('ItrErr(ContractError,')
    elif code:
        assert message.startswith(f'{NAMES[code]}({code}):')
        if s.code and s.code!=code:
            assert f'{NAMES[s.code]}({s.code}):' in message
    assert ref['cause']==m[3] and ref['boundary']==boundary(s)
    assert ref['kind']==('-' if s.role=='-' else 'Revert' if s.revert else 'Fault')
    assert ref['returned']==('-' if s.host else s.returned)
    assert ref['frames']==s.chain
    assert ref['wrap']==(f'{s.host}:{s.code}>{s.outer}' if s.host else '-')
    return message


def trace(s,b,w,t,tx,suffix,ref):
    assert t['hash']==b['hash']==w['input']['hash']
    assert t['result']==b['outcome']==w['outcome']=='REJECT'
    assert not {'child','gas','changes','receipts'}.intersection(b)
    pub = b['publication']
    assert pub['status']=='UNCHANGED' and pub['before']==pub['after']
    attempts = t['attempts']
    inputs = w['input']['txs']
    assert len(attempts)==tx+1 and tx>=1 and len(inputs)==tx+1+suffix
    assert len(inputs)==int(b['wire'][150:158],16)
    assert all(not a['error'] and not a['exit'] for a in attempts[:-1])
    assert (int(ref['attempted']),int(ref['tx']),int(ref['unattempted']))==(tx+1,tx,suffix)
    events = w['events']
    actions = [e for e in events if e[0] in {'save','undo','commit'} and e[1]==0]
    assert actions==[['save',0],['commit',0,True]]*tx+[['save',0],['undo',0,True]]
    start = max(i for i,e in enumerate(events) if e==['save',0])
    last = events[start+1:]
    assert last[-1]==['undo',0,True]
    mark = '0a'+inputs[tx]['id']
    ids = [e[0] for e in last if e[1]==mark]
    assert ids==([] if s.stage in EARLY else ['read','write']),ids
    unattempted = {'0a'+z['id'] for z in inputs[tx+1:]}
    assert all(e[1] not in unattempted for e in events if e[0]=='write')
    return inputs[tx],last


def typed(s,a,error,seq):
    """Require the actual inner status even if the outer caller discards it."""
    if s.stage not in NO_EXIT and s.role=='-':
        assert a['error'] is None and a['exit'] is None
        return '-'
    assert a['error'].replace('kind: Revert','kind: Fault',1)==error
    out = a['exit']
    if s.role=='-':
        assert out is None and a['error']==error
        return '-'
    kind = 'Revert' if s.revert else 'Fault'
    assert a['error'].startswith('Error { kind: '+kind+',')
    assert (out['kind'],out['code'])==(kind,s.outer)
    assert (out['returned'] or '-')==('-' if s.host else s.returned)
    stack = out['chain']
    assert len(stack)==1+bool(s.host)
    assert all(e['kind']==kind for e in stack)
    assert '>'.join(f"{e['entry']}.{e['depth']}.{e['code']}" for e in stack)==s.chain
    if s.host:
        assert stack[1]['contract'] is None
        host = re.fullmatch(r'Some\(HostFailure \{ kind: (\d+), code: (\d+), origin: (\d+), class: None, revert: (\w+) \}\)',out['host'])
        assert host and tuple(map(int,host.groups()[:3]))==(s.host,s.code,5 if s.code else 0)
        assert host[4]==str(s.revert).lower()
    actor = stack[0]['contract']
    assert (actor is None)==(s.role==M)
    if s.returned!='-':
        assert seq[-1].result==s.returned and seq[-1].stop==len(a['events'])-1
    if s.op in ('load','resolve'):
        assert not stack[0]['frames']
    else:
        terminal = seq[-1]
        if s.role==M and 'M' not in terminal.labels:
            # ACTION may fail on resumption after both hooks returned.
            terminal = next(z for z in reversed(seq) if 'M' in z.labels and z.stop<0)
        symbol = ABBREV[s.role]
        assert actor in terminal.candidates.get(symbol,set()),(symbol,actor,terminal.candidates)
    return actor or '-'


# Use instruction boundaries, including variable buffers, to decode next-pc
# errors. Bytes inside a literal are never treated as separate opcodes.
WIDTH = {int(byte,16):int(size) for byte,size in re.findall(
         r'^\s+\w+\s+= 0x([0-9a-f]+):\s*(\d+),',
         (ROOT.parent/'hvm/wire/src/rt/bytecode/mod.rs').read_text(),re.M)}


def operand_end(code,pc):
    op = code[pc]
    end = pc+1+WIDTH[op]
    if frames.OPS[op] in ('PBUF','PBUFL'):
        end += int.from_bytes(code[pc+1:end],'big')
    assert end<=len(code)
    return end


def last_instruction(code,end):
    pc = 0
    while pc<end:
        start = pc
        pc = operand_end(code,pc)
    assert pc==end and pc
    return start


def endpoint(s,a,seq,bodies,k):
    sink = {field:lambda *_:None for field in frames.FIELDS}
    sites = frames.transaction(a,(k,0,0),Counter(),sink)
    if s.role=='-':
        return '-',sites
    pending = [p for p in sites if p['after'] is None]
    if s.host:
        callers = [p for p in pending if p['name']=='ACTION' and p['frame']==a_main(seq)]
        caller, = callers
        assert caller['kind']==s.host
        outer, = a['exit']['chain'][1]['frames']
        assert outer[2]==caller['pc']+2
    if s.op in ('resolve','load'):
        return s.op,sites
    # A returned value is validated after RET, but a base failure happens
    # after the preceding body terminated. Neither is an opcode fault.
    ev,f,pc,*rest = a['events'][-1]
    if s.returned!='-' or s.op=='RET' and s.code!=GAS:
        assert ev=='return' and f==seq[-1].fid
        assert frames.OPS[bodies[f][pc-1]]=='RET'
        if s.stage=='CastBeFnRetvFail':
            assert rest[0].startswith('Tuple(' if s.role==K else 'Handle(')
        return f'{f}@{pc-1}.status',sites
    if s.op=='base':
        assert ev=='return' and f==seq[-1].fid and not a['exit']['chain'][0]['frames']
        return f'{f}.base',sites
    if ev=='error':
        pc = last_instruction(bodies[f],pc)
        op = frames.OPS[bodies[f][pc]]
    else:
        # The last unresolved site can be an earlier Main ACTION when
        # permission was checked before two successful synchronous hooks.
        p = pending[-1]
        f,pc,op = p['frame'],p['pc'],p['name']
        if s.op=='CALL' and s.label.isdecimal():
            assert bodies[f][pc+1]==int(s.label)
        if s.stage=='ActDisabled':
            assert p['handler'] is None
        if s.op=='ACTION' and s.label.isdecimal():
            assert p['kind']==int(s.label)
            if s.stage=='missing-signer':
                assert 'error' in p['handler']
            else:
                # A successful handler can plan the transfer before lookup.
                assert s.stage=='missing-proof'
                assert p['handler']['op'].startswith('Some(Transfer(')
    assert s.op==op,(s.op,op)
    assert a['exit']['chain'][0]['frames'][0][2]==operand_end(bodies[f],pc)
    return f'{f}@{pc}.{op}',sites


def a_main(seq):
    return next(z.fid for z in reversed(seq) if 'M' in z.labels)


def shortage(s,r,tx,ev,msg):
    # Prices are per paid unit in zhu. RESERVE buys the entire selected
    # budget. In HFL the deferral of the vault credit matters for C.
    topic = r['id'].split('-')[0]
    reserve = {57:6527,58:6984,99:111911}[tx['gas_tier']]*500
    if topic=='HFL':
        path = r['path']
        opening = int(re.search(r'P=(\d+) before reserve',path)[1])
        if s.stage=='reserve':
            left,need = opening,reserve
            assert f'Need reserve {need}' in path
        else:
            n,d = map(int,re.search(r'(?:After reserve|after refund) (\d+), need (\d+)',path).groups())
            draw = 3000000 if 'Paid draw' in path else 0
            left,need = n+draw,d+draw
            assert need=={'deposit':3000000,'fee':10000,'forward':3000001}[s.stage]
            if s.stage!='fee':
                assert n==opening-reserve
    elif topic=='LIV':
        left,need = int(re.search(r'available y=(\d+)',r['pre'])[1]),12
        opening = left+reserve
    else:
        assert topic in ('RID','RSP') and s.stage=='reserve'
        left = reserve+int(re.search(r'y2=(-?\d+)',r['observe'])[1])
        opening,need = left,reserve
    a,u,b,v = map(int,re.search(r'balance (\d+):(\d+) is insufficient, at least (\d+):(\d+)',msg).groups())
    assert left<need and a*10**u==left*10**240 and b*10**v==need*10**240
    main = tx['main']
    reads = [balance({e[1]:e[2]},main) for e in ev if e[:2]==['read','0b'+main]]
    assert reads[0]==opening and reads[-1]==left
    return f'zhu={left}/{need}'


def signer(s,r,tx,msg):
    u,v,extras = re.fullmatch(r'U mode (.), V mode (.), supplied M plus (.+)',r['pre']).groups()
    supplied = 1+len(extras.strip('∅'))
    required = 1+(u!='N')+(v!='N')
    assert len(tx['supplied'])==supplied
    if s.stage=='signer-overlap':
        assert 'X' in u+v and tx['required'] is None
        assert msg.startswith('RequiredSigners address ') and msg.endswith(' overlaps intrinsic req_sign')
        return 'overlap'
    declared = tx['required']
    assert 'X' not in u+v and len(declared)==required and set(declared)!=set(tx['supplied'])
    if supplied==required:
        assert msg.startswith('undeclared Type3 signer ')
    else:
        assert msg==f'Type3 SignW2 length {supplied} != deterministic signer count {required}'
    return f'signers={supplied}/{required}'


def proofs(k,s,tx,msg):
    entries = [(i,*proof(act)[:2]) for i,act in enumerate(tx['actions']) if act.startswith('002e')]
    keys = [t[1] for t in entries]
    if s.stage=='proof-capacity':
        assert msg=='p2sh_set overflow (>=128)' and len(keys)==129 and len(set(keys[:128]))==128
        assert (len(set(keys))==129 if k=='CBK-052' else keys[-1]==keys[0])
    elif s.stage=='witness-length':
        assert entries[0][2]==b'\xaa'*1281 and msg=='p2sh witness bytes too long'
    elif s.stage=='duplicate-proof':
        assert len(keys)==2 and keys[0]==keys[1]
        assert msg.startswith('p2sh unlock already registered for ')
    else:
        assert re.search(r"p2sh '\w+' not found$",msg)
        if k=='HOOK-017':
            assert entries[0][0]==1 and tx['actions'][0][4:46]==keys[0]
        elif k=='HOOK-020':
            assert entries[0][0]==0 and tx['actions'][1][4:46]!=keys[0]
        else:
            assert not entries
    return f'proofs={len(keys)}/{len(set(keys))}'


def protocol(s,r,tx,ev,msg):
    k = r['id']
    if s.stage in ('reserve','forward','fee','deposit','delivery'):
        return shortage(s,r,tx,ev,msg)
    if s.stage in ('signer-overlap','signer-set'):
        return signer(s,r,tx,msg)
    if s.stage in ('duplicate-proof','missing-proof','proof-capacity','witness-length'):
        return proofs(k,s,tx,msg)
    if s.stage=='stale-revision':
        requested = {'Fix':2,'U':1}[r['sequence']]
        want = int(re.search(r' L(\d) ',r['pre'])[1])+1
        assert tx['actions'][0].startswith('0029') and requested!=want
        assert f'contract revision mismatch: requested new_revision {requested} but next revision must be {want}' in msg
        return f'revision={requested}/{want}'
    if s.stage=='selection-minimum':
        assert msg=='action ast select must succeed at least 1 but only 0'
        # The selecting child failed after entering VM. This is distinct
        # from a propagated VM exit even if all the statuses were true.
        assert any(act.startswith('00190101') for act in tx['actions'])
        return 'selection=0/1'
    if s.stage=='edge-gas':
        assert msg=='gas has run out'
        if k=='LIF-058':
            assert tx['gas_tier']==1
        return 'edge'
    if s.stage=='minimum-version':
        assert tx['kind']==2 and 'type 2 too low for vm entry, requires at least 3' in msg
    elif s.stage=='non-key-self':
        assert 'non-privkey address cannot transfer HAC to self' in msg
    elif s.stage=='single-top':
        assert 'action 41 can only combine with guard actions' in msg
    elif s.stage in ('single-in-tree','top-in-tree'):
        n = 41 if s.stage=='single-in-tree' else 46
        assert f'action {n} with scope' in msg and msg.endswith('not allowed from AST')
    else:
        assert s.stage=='stored-target'
        assert 'abstcall 50: call target function 0x00000001 not found' in msg
    return s.stage


def discriminator(s,r,tx,ev,msg,sites):
    if s.role=='-' or s.stage=='missing-proof':
        return protocol(s,r,tx,ev,msg)
    if s.returned!='-':
        label = {M:'main call',K:'p2sh transfer authorize'}.get(s.role,'.'+s.role)
        assert label in msg and msg.endswith('return error code 1')
        return s.returned
    if s.stage in ('title','message'):
        kind,raw,reason = {
            'N.missing':(0x611,b'BSZNWT','diamond BSZNWT not found'),
            'I.range':(0x612,b'WTYUIA\x02','diamond WTYUIA inscripts number overflow'),
            'D.0622':(0x622,b'','transaction must contain exactly one message'),
            'D.0621.2':(0x621,b'\x02','transaction message index 2 out of range'),
            'Y2.0621.1':(0x621,b'\x01','transaction message index 1 out of range')
        }[s.label]
        p = sites[-1]
        assert (p['kind'],p['input'])==(kind,raw.hex()) and p['after'] is None
        assert reason in p['handler']['error'] and msg.endswith(reason)
        return f'{kind:04x}({raw.hex()})'
    if s.stage=='DeferredError':
        why = {'duplicate':'duplicate deferred cleanup hook registration',
               'foreign':'is not owned by contract','authority':'defer_auth mismatch',
               'unbound':'defer_current requires bound intent'}[s.label]
        assert why in msg
        return s.label
    if s.stage=='missing-signer':
        signer = sites[-1]['input'][:42]
        assert signer not in tx['supplied'] and signer not in tx['required']
        assert signer in msg and msg.endswith('signature verification failed')
        return 'payer-absent'
    if s.stage=='CallNotExist':
        assert f'abst call {s.role} not found' in msg
    elif s.stage=='NotFindContract':
        assert 'cannot find contract edition' in msg
    return '-'


def identity(s,actor,tx,sites,seq):
    if s.nonce:
        assert s.role in SELECTOR and actor==contract(tx['main'],s.nonce)
        if s.host:
            # Source/destination already committed by the suspended transfer.
            p, = [z for z in sites if z['frame']==a_main(seq) and z['op']==0 and z['kind']==s.host and
                    z['after'] is None and z['handler'] is not None and 'op' in z['handler']]
            direction = 'from' if s.role in (P,PA) else 'to'
            assert direction+': Address(Fixed<21>(0x)'+actor in p['handler']['op']
    elif s.role==K:
        # If two locks have identical code, a code match alone cannot
        # distinguish them. Check the unresolved caller's booked source.
        if s.host:
            p, = [z for z in sites if z['frame']==a_main(seq) and z['op']==0 and z['kind']==s.host and z['after'] is None]
            assert 'from: Address(Fixed<21>(0x)'+actor in p['handler']['op']
        else:
            keys = [proof(z)[0] for z in tx['actions'] if z.startswith('002e')]
            assert keys==[actor]
    else:
        assert actor=='-'


def meter(s,r,a,tx,b,msg):
    k = r['id']
    if s.stage=='compute':
        _,_,_,_,paid,res,pairs = queue(r)
        editions = [len(v)//2 for key,v in b['publication']['opening'] if key.startswith('c9')]
        assert len(editions)==2*pairs
        loads = sum(32+(size+63)//64 for size in editions)
        assert a['cost']==[paid,res+loads,0]
        demand = [paid+80] if s.op=='base' else [paid+1,paid+80]
        assert all(n>18009 for n in demand)
        assert [int(n) for n in re.findall(r'compute gas limit exceeded: used (\d+) > limit 18009',msg)]==demand
        return 'C'+','.join(map(str,demand))
    if not k.startswith(('LMR-','DMC-')):
        return '-'
    lock = k.startswith('LMR-')
    data = aux(r,'lock-meter' if lock else 'drain-meter')
    n = int(re.search(r'n=(\d+)',r['observe'])[1])
    assert int(data['lo'])<=n<=int(data['hi'])
    assert tx['gas_tier']==int(data['m'])
    cap = int(data['budget'])
    c,res,st,j = (int(data[z]) for z in ('C','R0','S','J'))
    res += n
    assert a['cost']==[c,res,st] and res<=6100 and st<=111911 and c+res+st+j<=cap
    if data['limit']=='LOGIC':
        assert s.role==D and s.returned==TRUE
        return 'paid-vote'
    if lock:
        dc,dr,ds,dj = map(int,data['request'].split('/'))
        unwind = int(data['unwind'].replace('-','0'))
    else:
        # DMC-R01, R04 and R05. A successful hook pair adds the surcharge
        # at ACTION. On refusal, only its ordinary host increment applies.
        d = data['stop']
        p = int(data['profile'][-4:]) if d=='DA.new' else 0
        dc,dr,ds = {
            'A.load':(0,40,0),'M.push':(1,2,0),
            'M.action':(48,4 if data['profile'].endswith('cancel') else 427,0),
            'A2.defer':(16,8,0),'B.defer':(16,8,0),'DA.base':(80,0,0),
            'DA.end':(1,0,0),'DA.put':(128,0,64),'DA.new':(64,0,1024+21*p)
        }[d]
        dj = 0
        unwind = 0 if d=='DA.base' or data['bases'].endswith('~') else 48 if d.startswith('M.') else 80
    # Restore the first unpaid request before computing any shortfall.
    # The attempted entry base may already be in the paid vector.
    total = c+res+st+j-unwind
    over = total+dc+dr+ds+dj-cap
    if lock:
        assert int(data['tx_short'])==int(over>0)
        if data['unwind']!='-':
            entry_base = 64 if s.role==K else 80
            assert unwind==(entry_base if total+entry_base<=cap else 0)
    elif data['stop'].startswith('DA.') and data['stop']!='DA.base':
        assert (total+80>cap)==('>DA.base.TX' in data['misses'])
    # Only the first shortage has an independent diagnostic in these
    # fixtures. Label the unwind and competing TX check as calculations.
    suffix = f' unwind_C={unwind} TX_short={int(over>0)}'
    if s.stage=='resource':
        assert res+dr>6100 and f'resource gas limit exceeded: used {res+dr} > limit 6100' in msg
        return f'R{res+dr}'+suffix
    if s.stage=='storage':
        assert st+ds>111911 and f'storage gas limit exceeded: used {st+ds} > limit 111911' in msg
        return f'S{st+ds}'+suffix
    assert s.stage in ('transaction-gas','edge-gas') and msg.endswith('gas has run out')
    assert res+dr<=6100 and st+ds<=111911 and over>0
    return f'TX+{over}'+suffix


RETURNS = {'N':'Nil','T':TRUE,'F':'Bool(false)','U':ONE,'!':'!'}


def results_of_roots(s,seq):
    assert s.votes!='-'
    assert [q.result for q in seq]==[RETURNS[c] for c in s.votes]


def gates(r,s,seq,tx,w,sites):
    """Use typed arguments to distinguish earlier branches with shared code."""
    n = int(r['id'].split('-')[1])
    t = r['id'].split('-')[0]
    main = tx['main']
    owner = lambda i:contract(main,i)
    symbols = list(zip(s.order,seq))
    gates = []
    if s.votes!='-':
        results_of_roots(s,seq)
        gates.append('statuses')
    if t in ('LIV','PIV'):
        if t=='LIV':
            values = list(map(int,re.findall(r'=(\d+)',r['path'])))
        else:
            values = list(map(int,re.findall(r'[KYD][A-Z][(](\d+)[)]',r['observe'])))
        queries = [p for p in sites if p.get('kind')==0x603]
        for p,x in zip(queries,values,strict=True):
            assert p['input']==main+'01' and p['handler']['value']==f'{x:016x}'
            assert p['after'][-1]==f'U64({x})'
        gates.append('live-HAC')
    if t=='OBS':
        # The bit mask chooses the inquiry or comparison operand. Track
        # every returned value on the way to the first failed check.
        mask = re.search('mask ([01]{5})',r['pre'])[1]
        assert len(seq)==mask.index('1')+1
        miner = w['input']['txs'][0]['main']
        name = b'WTYUIA'.hex()
        inquiries = [(0x611,b'BSZNWT'.hex() if mask[0]=='1' else name,'02'),
                     (0x612,name+('02' if mask[1]=='1' else '01'),'6263'),
                     (0x702,'',main),(0x703,'',miner),(0x705,'','01')]
        hosts = [p for p in sites if p.get('kind')]
        for p,(kind,raw,value) in zip(hosts,inquiries[:len(seq)],strict=True):
            assert (p['kind'],p['input'])==(kind,raw)
            if 'error' in p['handler']:
                assert p is hosts[-1] and s.stage=='title'
            else:
                assert p['handler']['value']==value and p['after'] is not None
        if len(seq)>=3:
            assert seq[2].code[4:25].hex()==(miner if mask[2]=='1' else main)
        if len(seq)>=4:
            assert seq[3].code[4:25].hex()==(main if mask[3]=='1' else miner)
        gates.append('title-inputs')
    if t in ('LMR','PIV','LIF') and 'K' in s.order:
        regs = [proof(z) for z in tx['actions'] if z.startswith('002e')]
        script,witness,_,_ = regs[0]
        assert witness==b'\xaa'
        if t=='PIV':
            labels = re.findall(r'K([A-Z])[(]',r['observe'])
            amounts = dict(A='f30106',B='f30102',R='f30102',F='f30104',G='f30108',T='f30108',N='f40101')
            jobs = [(13,main,byte_string(bytes.fromhex(amounts[z]))) if z in 'ABR' else
                    (14,owner(1),byte_string(bytes.fromhex(amounts[z]))) for z in labels]
        elif t=='LMR':
            jobs = [(14,owner(1),hac(i+1)) for i in range(s.order.count('K'))]
        else:
            jobs = [(14,owner(5 if z in 'ac' else 6),hac('abcd'.index(z)+1)) for z in itinerary(n)]
        assert len(jobs)==s.order.count('K')
        at = 0
        for symbol,f in symbols:
            if symbol=='K':
                action,dest,payload = jobs[at]
                at+=1
                assert script in f.candidates['K']
                assert f.args==abi('W',dest,[payload],witness,action)
            elif symbol=='Y':
                assert action==14 and dest in f.candidates['Y']
                assert f.args==abi(65,script,[payload])
        gates.append('itinerary-ABI')
    if t=='LIV':
        for symbol,f in symbols:
            if symbol=='Y':
                amount = 'f10106' if 'Y60=' in r['path'] else 'f00108'
                assert f.args==abi(65,main,[byte_string(bytes.fromhex(amount))])
                assert owner(1) in f.candidates['Y']
        gates.append('payment-ABI')
    if t=='DMC':
        for i,(symbol,f) in enumerate(symbols):
            if symbol in 'py':
                permit = symbol=='p'
                target,peer = (owner(1),owner(2)) if permit else (owner(2),owner(1))
                if permit and 'p' in s.order[:i]:
                    # The redirected peer is ordinary E. Its signed address
                    # occurs after the second transfer kind and sender.
                    body = tx['actions'][-1].split('0013'+target)[-1]
                    peer = body[:42]
                    assert peer.startswith('00') and peer!=main
                sel = 58 if permit else 68
                assert target in f.candidates[symbol]
                assert f.args==abi(sel,peer,['U64(1025)','U64(1)'])
        gates.append('asset-ABI')
    if t=='DRN' or t=='CBK' and n in (55,59,62,64,65):
        pairs = queue(r)[-1] if t=='DRN' or n in (59,62,64) else 10 if n==55 else 1
        index = 0
        for symbol,f in symbols:
            if symbol in 'PY':
                left = owner(2*index+1)
                right = owner(2*index+2)
                sender = symbol=='P'
                assert (left if sender else right) in f.candidates[symbol]
                assert f.args==abi(55 if sender else 65,right if sender else left,[hac(1)])
                if not sender:
                    index = (index+1)%pairs
        gates.append('pair-ABI')
    return ','.join(gates) or '-'


def check_mutant(call,*args):
    try:
        call(*args)
    except AssertionError:
        return 1
    raise AssertionError(f'unexpected agreement in {call.__name__}')


def controls(s,b,w,t,idx,suffix,ref,seq,tx,ev,sites,r,msg):
    """Mutate local copies only. Leave the original disposition untouched."""
    n = check_mutant(trace,s,b,w,t,idx,suffix+1,ref)
    a = t['attempts'][-1]
    if seq:
        n += check_mutant(order,s,seq[:-1])
    if s.votes!='-' and len(seq)>1:
        # Preserve the decisive exit and perturb an earlier body only.
        i = next((i for i,f in enumerate(seq[:-1]) if f.result in ('Bool(false)',TRUE)),0)
        trial = list(seq)
        trial[i] = replace(seq[i],result=TRUE if seq[i].result!=TRUE else 'Bool(false)')
        n += check_mutant(results_of_roots,s,trial)
    if s.role=='-':
        # The same code and stage are insufficient to distinguish the
        # protocol cause, e.g. insufficient funds vs a selection shortfall.
        wrong = 'gas has run out' if s.stage!='edge-gas' else 'selection failed'
        if s.stage in ('reserve','forward','fee','deposit','delivery'):
            wrong = re.sub(r'at least \d+:\d+', 'at least 0:0',msg)
        n += check_mutant(protocol,s,r,tx,ev,wrong)
    else:
        altered = deepcopy(a['exit'])
        if s.host:
            # Keep the outer exit code 604 or 1 unchanged.
            altered['chain'][0]['code'] += 1
        else:
            altered['chain'][0]['depth'] += 1
        n += check_mutant(typed,s,{**a,'exit':altered},b['error'],seq)
        if s.returned!='-':
            # The opposite type represents one and can give the same
            # outer diagnostic, including a hard status on Deferred.
            other = ONE if s.returned==TRUE else TRUE
            n += check_mutant(typed,s,a,b['error'],seq[:-1]+[replace(seq[-1],result=other)])
        if s.nonce:
            n += check_mutant(identity,s,contract(tx['main'],s.nonce+1),tx,sites,seq)
        if s.stage in ('title','message'):
            n += check_mutant(discriminator,s,r,tx,ev,msg,sites[:-1]+[{**sites[-1],'input':'00'}])
        elif s.stage=='DeferredError':
            n += check_mutant(discriminator,s,r,tx,ev,'DeferredError(653): ',sites)
        if s.stage in ('compute','storage','resource'):
            n += check_mutant(meter,s,r,a,tx,b,re.sub(r'used \d+', 'used 1',msg))
    return n


def read_model(j,checks):
    # The strict block is present in both the primary and the supplement.
    # The sole model depth outcome belongs to the latter's separate notes.
    k = 'EDITION.HOOK-037'
    item, = [z for z in rows(checks/'supplements.tsv') if z['observation']==k
             and z['evidence']=='HOST_MODEL' and z['ordinal']=='0']
    assert item['case_id']=='HOOK-037' and item['packet']=='model'
    (index,record,raw), = journal(source(j,'semantic_editions'),only={k})
    assert record['status']=='MATCH' and int(item['line'])==index
    assert item['line_sha256']==sha256(raw).hexdigest()
    m = model_blocks(record)[0]
    assert m['hash']==item['block_hash']
    assert m['outcome']==item['observed']=='REJECT'
    assert m['publication']['before']==m['publication']['after']
    assert m['kind']==14 and m['policy']=='EditOnly' and m['reentry_level']==1
    assert m['frames']==m['action_sites']==2
    return m,record['blocks'][1]


def mirror(s,ref,primary,w,t,model):
    m,strict = model
    assert primary['hash']==strict['hash']==m['hash']
    assert primary['wire']==strict['wire']==m['wire']
    assert primary['error']==strict['error']
    msg = decoded(s,m['error'],ref)
    assert ref['attempted']=='0' and ref['tx']==ref['unattempted']=='-'
    assert ref['control']=='EDITION.HOOK-037'
    assert f'OutOfCallDepth({s.code})' in msg and 'depth 2 exceeded limit 1' in msg
    # Under production host policy the same payment is denied in Y
    # before reaching a third entry. Its different cause is obligatory.
    assert 'ActDisabled(223)' in primary['error'] and 'OutOfCallDepth' not in primary['error']
    assert w['outcome']==t['result']=='REJECT' and w['input']['hash']==t['hash']==primary['hash']
    seq,bodies,_ = roots(primary,w,t)
    expected = fault(Y,'ActDisabled',host=1,op='ACTION',order='MY')
    order(expected,seq)
    a = t['attempts'][-1]
    assert len(t['attempts'])==2
    actor = typed(expected,a,primary['error'],seq)
    endpoint(expected,a,seq,bodies,'HOOK-037')
    assert actor==contract(w['input']['txs'][1]['main'],2)
    n = check_mutant(decoded,s,primary['error'],ref)
    n += check_mutant(typed,replace(expected,code=s.code),a,primary['error'],seq)
    return n


def observation(j,name,prefix,marks,marker):
    keys = {prefix+k for k in marks}
    out = {}
    for i,z,raw in journal(source(j,'semantic_'+name),only=keys):
        assert z['status']=='MATCH' and not z['blocks']
        k = z['id'].removeprefix(prefix)
        assert k not in out
        note = z['notes'][marks[k]]
        assert note.startswith(marker)
        out[k] = (i,sha256(raw).hexdigest(),len(z['notes']),json.loads(note[len(marker):]))
    assert out.keys()==marks.keys()
    return out


def witness_table(path,keys):
    assert path.is_file()
    out = {}
    with contents(path) as lines:
        hdr = next(lines).decode().split()
        for raw in lines:
            row = dict(zip(hdr,raw.decode().rstrip('\n').split('\t'),strict=True))
            if row['id'] in keys:
                assert row['id'] not in out
                out[row['id']] = row
    assert out.keys()==keys
    return out


def field_match(k,row,ref,item,record,i,line,fd,wd,fm,wm):
    fi,fh,nf,t = fd
    wi,_,nw,w = wd
    assert record['status']==ref['status']==item['status']=='MATCH'
    assert ref['decision']==item['expected']==item['actual']==row['decision']=='REJECT'
    assert row['basis']==item['basis'] and row['reach']==item['reach'] and row['rule']==item['rule']
    assert ref['evidence']==item['evidence'] and ref['focal']==item['focal']
    assert ref['journal']==item['journal']==fm['source'] and wm['original']=='receivers'
    assert int(ref['line'])==int(item['line'])==int(fm['source_line'])==int(wm['original_line'])==i
    assert ref['sha256']==item['line_sha256']==sha256(line).hexdigest()
    assert fm['digest']==fh and fi==int(fm['line']) and wi==int(wm['observer_line'])
    assert nf==nw==len(record['blocks'])
    assert wm['status']=='MATCH'
    pos = receiver.focal(k,row,record)
    if k=='HOOK-037':
        assert not pos and item['evidence']=='HOST_MODEL' and item['focal']=='-'
        return record['blocks'][1],w,t
    assert pos==[int(item['focal'])] and item['evidence']=='STRICT_EXECUTION'
    b = record['blocks'][pos[0]]
    assert item['stage']=='execute' and item['code']==ref['code'] and ref['control']=='-'
    assert item['block_hash']==b['hash'] and int(item['height'])==b['height']
    assert item['before']==item['after']==b['publication']['after']
    return b,w,t


def verify(r,plan,ref,item,b,w,t,model):
    k = r['id']
    s,(idx,suffix) = plan
    terms = ','.join(f'{name}({CODES[name]})' for name in s.literal) or '-'
    if not s.literal:
        prior = 'DOMAIN'
    elif all(CODES[name]==s.outer for name in s.literal):
        prior = 'DIRECT'
    else:
        prior = 'CONTROL_WRAPPED' if model else 'WRAPPED'
    assert ref['frozen_terms']==terms and ref['comparison']==prior
    if model:
        altered = mirror(s,ref,b,w,t,model)
        signed = actual = loc = actor = limit = '-'
        ambiguity = frames_seen = branch = '-'
        detail = 'model-407,strict-223'
        comparison = 'MODEL_DEPTH'
    else:
        msg = decoded(s,b['error'],ref)
        tx,ev = trace(s,b,w,t,idx,suffix,ref)
        seq,bodies,_ = roots(b,w,t)
        order(s,seq)
        actual = pattern(seq)
        ambiguity = sum(len(z.labels)>1 or any(len(keys)>1 for keys in z.candidates.values()) for z in seq)
        a = t['attempts'][-1]
        frames_seen = a['frames']
        signed = tx['id']
        actor = typed(s,a,b['error'],seq)
        loc,sites = endpoint(s,a,seq,bodies,k)
        identity(s,actor,tx,sites,seq)
        detail = discriminator(s,r,tx,ev,msg,sites)
        branch = gates(r,s,seq,tx,w,sites)
        limit = meter(s,r,a,tx,b,msg)
        altered = controls(s,b,w,t,idx,suffix,ref,seq,tx,ev,sites,r,msg)
        comparison = 'VM_SITE' if s.role!='-' else 'PROTOCOL_PATH'
    return dict(id=k,rule=r['rule'],row_sha256=digest(r),decision=r['decision'],observed=item['actual'],
                status=item['status'],evidence=item['evidence'],expected_cause=s.stage,
                expected_site=s.role,expected_op='RET' if s.returned!='-' else s.op,
                expected_value=s.returned,expected_code=s.code,
                expected_boundary=boundary(s),via_action=s.host or '-',expected_slot=idx or '-',
                expected_skipped=suffix if suffix is not None else '-',expected_order=s.order,
                expected_nonce=s.nonce or '-',queue_inferred=s.slot,expected_label=s.label,
                expected_votes=s.votes,branch_checks=branch,observed_order=actual,
                ambiguous_bodies=ambiguity,observed_actor=actor,
                observed_frames=frames_seen,observed_chain=ref['frames'],observed_location=loc,
                observed_detail=detail,meter_check=limit,signed_id=signed,comparison=comparison,
                prior_comparison=prior,frozen_terms=terms,control=ref['control'],code=ref['code'],
                observed_primary=ref['cause'],path=r['path'],focal=item['focal'],
                block_hash=b['hash'],sha256=item['line_sha256'],altered_rejected=altered)


def audit(j,checks,out):
    catalog,plans = predictions()
    # verification/assurance.tsv names the domain. Its existence is optional
    # during the initial build, when receiver-cases.tsv identifies it instead.
    domain = ROOT/'verification/assurance.tsv'
    if domain.is_file():
        fixed = {z['id']:z for z in rows(domain) if z['domain']=='receivers' and z['observed']=='REJECT'}
        assert fixed.keys()==catalog.keys()
        assert all(fixed[k]['row_sha256']==digest(v) for k,v in catalog.items())
    rc = unique(checks/'receiver-cases.tsv')
    results = unique(checks/'results.tsv')
    refused = unique(checks/'refusals.tsv')
    assert {k for k in rc if results[k]['actual']=='REJECT'}==plans.keys()
    assert {k for k in refused if k in rc}==plans.keys()
    model = read_model(j,checks)
    # Focal indices come from the schedule only. Check them against raw
    # records once loaded. Index 1 is the paired strict control for HOOK-037.
    marks = {k:1 if k=='HOOK-037' else int(results[k]['focal']) for k in plans}
    fr = observation(j,'frames','FRAMES.',marks,'FRAME ')
    wh = observation(j,'witnesses','WITNESS.',marks,'OBSERVED ')
    fm = unique(checks/'frames/cases.tsv')
    wm = witness_table(checks/'witnesses/cases.tsv.zst',plans.keys())
    src = source(j,'semantic_receivers')
    checked = {}
    for i,z,raw in journal(src,only=plans.keys()):
        k = z['id']
        try:
            assert k not in checked and results[k]['journal']==src.name
            assert int(rc[k]['line'])==i and rc[k]['decision']=='REJECT'
            b,w,t = field_match(k,catalog[k],refused[k],results[k],z,i,raw,fr[k],wh[k],fm[k],wm[k])
            checked[k] = verify(catalog[k],plans[k],refused[k],results[k],b,w,t,
                                model if k=='HOOK-037' else None)
        except Exception as exc:
            raise ValueError(k) from exc
    assert checked.keys()==plans.keys()
    data = [checked[k] for k in sorted(checked)]
    for field in ('comparison','prior_comparison','expected_boundary'):
        print(field,dict(Counter(x[field] for x in data)))
    print('Verified rejections',len(data))
    print('Rejected modified inputs',sum(r['altered_rejected'] for r in data))
    tsv(out,data)


if __name__=='__main__':
    audit(*map(Path,sys.argv[1:]))

