"""Audit the signed additional siblings in review/LEDGER-MAP.md."""

from collections import Counter
from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path
import sys

import accounting as money
import frames
from journals import block, by_id, journal, source, tsv
from ledger_cases import holding
from receiver_cases import close, contract
from witnesses import decode_events

PREFIX = 'CONTROL.LH.'
H, ENV = 900000, 812542
P = '00d5c7ecc87952bf78aec99d1b3f90bed4f0a16c6c'
A = '0023bf73a0a519a100d7d0ae639f3675f2ffddd95b'
B = '002d8d17aafb5b0d68585dfa5788a42d28d6c003e2'
D = '005fbadb9700b7a37d091f65c3b901b66d33379e9e'
M = '001e723e71c170c66e57899c338cb4e4ecd60af1f3'
U = '001cbc259fce41b6ddf5d53b015287fbd34b20e6be'
Z = '00'*21
LEAF = '000100dde58eec259b60eae51ffaf8e9aea03b4ddee787f00101'
X,Y,N,S,V = (x.encode().hex() for x in ('NHMYYM','HNUMMY','WKEBKX','SSIKZM','VVSBUV'))
CENT = 10**246
UNIT = 10**8  # u238 per hundredth
KEY = '01'*16
META = '244d206402'+A+'02544b05546f6b656e'
ASSERT = 'ThrowAbort(652)'
REFS = {
    'author':'ENV-032', 'payload':'ENV-005', 'inscription':'ENV-026',
    'currencies':'PAY-026', 'relock':'CHN-019 ASSET-023',
    'stamp':'DIA-010 INS-007 INS-010 INS-011',
}


def opening(b):
    return dict(b['publication']['opening'])


def state(b):
    return close(b) if b['outcome']=='ACCEPT' else opening(b)


def linked(b, earlier, h):
    assert b['height']==h and opening(b)==state(earlier)
    if h==earlier['height']+1:
        assert earlier['outcome']=='ACCEPT' and b['parent']==earlier['child']
    if h==earlier['height']:
        assert earlier['outcome']=='REJECT' and b['parent']==earlier['parent']


def status(b, error=''):
    assert b['outcome']==('REJECT' if error else 'ACCEPT'), b.get('error')
    if error:
        assert error in b['error']
        assert b['publication']['before']==b['publication']['after']
        assert not b.keys() & {'receipts','changes','gas','child'}


def amount(cents):
    if not cents:
        return '0000'
    unit = 246
    while cents%10==0:
        unit += 1
        cents //= 10
    size = (cents.bit_length()+7)//8
    return f'{unit:02x}{size:02x}'+cents.to_bytes(size,'big').hex()


def tx(n,actions,fee=100,payer=P,sigs=1):
    return (f'02{1700000000-600+n:010x}'+payer+amount(fee)+f'{len(actions):04x}'+''.join(actions),sigs,'0000')


def vm(n,actions,payer=P,sigs=1,listed=()):
    addr = f'{21+len(listed):02x}'+payer+''.join(listed) if listed else payer
    return (f'03{1700000000-900+n:010x}'+addr+'f40101'+f'{len(actions):04x}'+''.join(actions),sigs,'6300')


def main(body):
    return '002c00000000'+f'{len(body)//2:04x}'+body


def packet(b,*sequence):
    wire = b['wire']
    assert int(wire[150:158],16)==len(sequence)+1
    cursor = 262
    for expected,sigs,tail in sequence:
        expected += f'{sigs:04x}'
        assert wire[cursor:].startswith(expected),(wire[cursor:cursor+len(expected)],expected)
        cursor += len(expected)
        for _ in range(sigs):
            assert wire[cursor:cursor+2] in ('02','03')
            assert int(wire[cursor+66:cursor+194],16)
            cursor += 194
        assert wire[cursor:cursor+4]==tail
        cursor += 4
    assert cursor==len(wire)


def balances(s,accounts,expected,unit='HAC'):
    actual = [holding(s,u,unit) for u in accounts]
    assert actual==[n*(CENT if unit=='HAC' else 1) for n in expected], (accounts,actual,expected)


def counters(b,paid,got,mint=None,sat=0):
    if b['outcome']=='REJECT':
        assert paid==got==sat==0 and not mint
        return
    delta = {bytes.fromhex(k):tuple(bytes.fromhex(x) if x else None for x in v)
             for k,*v in b['changes']}
    base = money.difference(delta,money.BASE,money.BASE_WIDTH)
    want = [0]*len(base)
    want[0],want[6],want[7],want[9] = (paid-got)*UNIT,paid*UNIT,got*UNIT,sat
    assert base==want
    if mint is not None:
        diff = money.difference(delta,money.MINT,money.MINT_WIDTH)
        assert {i:x for i,x in enumerate(diff) if x}==mint, (diff,mint)


def events(b):
    out = []
    def add(_,slot,idx,path,ns,code,ver,body):
        assert ver==1
        out.append((slot,path,ns,code,body))
    decode_events(b['receipts'],add,[b['hash']])
    return out


def under(who,hac='0000',sat=0,asset=0):
    asset_bytes = ('01244d'+(f'{asset:02x}' if asset<32 else f'20{asset:02x}')) if asset else '00'
    return '0413'+who+hac+f'{sat:016x}'+'000000'+asset_bytes


def currencies(tag,bs,ts,refs):
    points = {'collect':(1,7), 'send':(2,7), 'receipt':(3,7),
              'burn':(4,7), 'excess':(4,8),'full':(6,7),'reject':(6,8)}
    cap,q = points[tag]
    b,*checks = bs
    assert b['height']==H and len(checks)==5
    seq = [(11,A,P,4),(10,P,B,3),(12,A,B,5),(12,B,Z,q)]
    raw = ['000b'+A+'0000000000000004','000a'+B+'0000000000000003',
           '000c'+A+B+'0000000000000005','000c'+B+Z+f'{q:016x}',
           under(B,sat=2),'000e'+A+B+amount(600)]
    packet(b,tx(1,raw[:cap],sigs=2+(cap>=4)))
    balances(opening(b),[P,A,B,M],[200,600,0,0])
    balances(opening(b),[P,A,B,Z],[0,9,1,0],'SAT')
    s = opening(refs['PAY-026']['blocks'][0])
    assert sorted(holding(s,k[2:],'SAT') for k in s if k.startswith('0b') and holding(s,k[2:],'SAT'))==[1,9]
    retained = tag!='reject'
    status(b,'' if retained else 'satoshi 1 is lower than floor 2')
    actual = Counter({A:9,B:1})
    if retained:
        moves = []
        for i,(kind,src,dst,n) in enumerate(seq[:cap]):
            actual[src] -= n
            assert actual[src]>=0
            actual[dst] += n
            body = f'02{n:016x}{kind:02x}'
            moves.append((1,str(i),2,1,src+dst+body))
            if dst==Z:
                moves.append((1,str(i),1,5,src+body))
        if cap==6:
            moves.append((1,'5',2,1,A+B+'01f801060e'))
        assert [e for e in events(b) if e[1]!='-']==moves
    sat = [actual[u] for u in (P,A,B)]
    hac = [100,0,600,900] if tag=='full' else [100,600,0,900] if retained else [200,600,0,0]
    balances(state(b),[P,A,B,M],hac)
    balances(state(b),[P,A,B,Z],sat+[0],'SAT')
    counters(b,100*retained,100*retained,{},actual[Z])
    assert sum(sat)+actual[Z]==10
    for pos,(u,v) in enumerate(zip((P,A,B,Z),sat+[0])):
        probe = checks[pos]
        linked(probe,b,H+retained)
        packet(probe,tx(51+(pos==3),[under(u,sat=v+1),LEAF],1))
        status(probe,f'satoshi {v} is lower than floor {v+1}')
    good = checks[-1]
    linked(good,b,H+retained)
    packet(good,tx(53,[under(u,amount(x),v) for u,x,v in zip((P,A,B),hac,sat) if v+x]+[LEAF],1))
    status(good)
    return 'SAT-MODEL', f'P,A,B SAT={sat} burn={actual[Z]}',0


def relock(tag,bs,ts,refs):
    old,b,*checks = bs
    young,cut,full = tag=='young',tag=='cut',tag=='full'
    reopened = cut or full
    start = 890000+young
    assert old['height']==start
    status(old)
    linked(b,old,H)
    balances(opening(old),[P,A,B,M],[10001,200,300,0])
    balances(opening(b),[P,A,B,M],[10000,0,0,0])
    open_action = '0002'+KEY
    close_action = '0003'+KEY
    left,right = 'f50207d2','f5020bbb'
    packet(old,tx(0,[open_action+A+'f80102'+B+'f80103'],1,sigs=3))
    af,df = under(A,asset=60),under(D,asset=40)

    def issue(q):
        return tx(3,['0010'+META+amount(800),'0013'+A+D+'244d2028',af,under(D,asset=q)],sigs=2)

    def channel(s,second):
        x,y = (left,right) if second else ('f80102','f80103')
        h = H if second else start
        key = '0c'+KEY
        head = '00'+f'{1+second:08x}{h:010x}'+'0000000000138800'
        assert s[key]==head+A+x+'000000'+B+y+'0000000000',s[key]

    channel(opening(b),False)
    assert '11244d' not in opening(b)
    balances(opening(b),[A,D],[0,0],1101)
    plan = [tx(1,[close_action],1,sigs=3),tx(2,[open_action+A+left+B+right],1,sigs=3)]
    if not cut:
        plan.append(issue(41 if tag=='reject' else 40))
    packet(b,*plan)
    short = 'asset 1101:40 is lower than floor 1101:41'
    status(b,'' if reopened else 'balance 2:248 is insufficient, at least 2002:245' if young else short)
    channel(state(b),reopened)
    balances(state(b),[A,B,P,M],[0,0,10000-2*reopened-900*full,802*reopened+10*full])
    balances(state(b),[A,D],[60*full,40*full],1101)
    assert state(b).get('11244d')==(META if full else None)
    mint = {3:50000000,5:50000000,16:1,17:1,18:50000000000} if reopened else {}
    if full:
        mint.update({6:1,7:800*UNIT})
    counters(b,2*reopened+100*full,2*reopened+10*full,mint)
    if reopened:
        want = [(1,'0',6,3,'00000001'+A+'f80102'+left+'00'*8+B+'f80103'+right+'00'*8+f'{50000000:016x}'),
                (2,'0',6,2,'00000002')]
        if full:
            want.extend([(3,'0',7,16,''),(3,'0',1,5,P+'01f8010810'),(3,'1',2,1,A+D+'04244d202813')])
        assert [e for e in events(b) if e[1]!='-']==want
    if cut:
        later = checks.pop(0)
        linked(later,b,H+1)
        packet(later,issue(41))
        status(later,short)
    bad,again,*tail = checks
    for item in bad,again:
        linked(item,b,H+reopened)
    packet(bad,tx(10,[under(D,asset=41 if full else 1),LEAF],1))
    status(bad,short if full else 'asset 1101:0 is lower than floor 1101:1')
    x,y = ('f80102','f80103') if young else (left,right)
    packet(again,tx(11,[close_action,under(A,x),under(B,y)]+([af,df] if full else []),1,sigs=3))
    status(again)
    for u,d in [(A,2),(B,3)]:
        assert holding(state(again),u)==d*(1000 if young else 1001)*10**245
    if full:
        assert not tail
    else:
        retry, = tail
        linked(retry,again,again['height']+1)
        packet(retry,issue(40))
        status(retry)
        balances(state(retry),[A,D],[60,40],1101)
    return 'SIGNED-OPEN',f'version {1+reopened}, A/D={60*full}/{40*full}',1+cut


def reads(t):
    events = t['attempts'][1]['events']
    out = []
    for i,e in enumerate(events):
        if e[0]!='yield' or e[3] not in (6,7,8):
            continue
        _,fid,pc,op,stack = e
        if op==8:
            payload,kind = '',8
            assert events[i+1][:3]==['enter',fid,pc+2]
            v = events[i+1][-1][-1]
        else:
            assert events[i+1][0]=='handler'
            _,kind,payload,response = events[i+1]
            assert kind//256==op
            if 'error' in response:
                assert response['error'] and i+2==len(events)
                v = '!'
            else:
                v = events[i+2][-1][-1]
                assert events[i+2][:3]==['enter',fid,pc+2]
                assert frames.typed(frames.INTERFACE[str(kind)]['return'],response['value'])==v
        out.append((fid,kind,payload,v))
    return out


def u8(n):
    return f'U8({n})'


def byt(raw):
    return 'Bytes('+raw+')'


def addr(a):
    return 'Address('+a+')'


def payload(tag,bs,ts,refs):
    b,bad,good = bs
    yes = tag=='visible'
    miss = tag=='miss'
    assert b['height']==ENV
    head = ['04010141','0402000100','001901010104010143']
    body = '07042002a2eb0705200'+str(1+yes)+'a2eb'
    if yes or miss:
        body += '220101062426a2eb'
    packet(b,vm(1,head+[main(body+'ef'),('' if yes else '0019010101')+'04020002ffee','04010142']))
    status(b,'blob index 1 out of range' if miss else '')
    want = [(0,1796,'',u8(2)),(0,1797,'',u8(1+yes))]
    if yes or miss:
        want.append((0,1572,'01','!' if miss else 'U16(2)'))
    assert reads(ts[0])==want
    if not miss:
        assert [(path,body) for _,path,ns,code,body in events(b) if ns==3 and code==2]==[
            (str(i),'0101') for i in ([2] if yes else [2,4])]
        assert b['gas'][1]==[sum(ts[0]['attempts'][1]['cost'])+(40 if yes else 80)]*2
    for n,probe,w in [(1,bad,1),(2,good,0)]:
        linked(probe,b,ENV+(not miss))
        packet(probe,vm(3,[main('07042000a2eb0705200'+str(w)+'a2ebef')]))
        assert reads(ts[n])==[(0,1796,'',u8(0)),(0,1797,'',u8(0))]
        status(probe,ASSERT if w else '')
    return 'SIGNED-QUERY',f'2 messages, {1+yes} blob(s)',0


def author(tag,bs,ts,refs):
    setup,bad,b,wrong,good = bs
    caller,lib = contract(A,2),contract(A,1)
    assert tag=='rebind' and setup['height']==ENV-1
    status(setup)
    for u in (caller,lib):
        assert 'c9'+u not in opening(setup) and 'c9'+u in state(setup)
    assert [x['wire'][180:222] for x in bs]==[M,D,D,M,D]
    for n,x,w in [(1,bad,M),(2,b,D)]:
        linked(x,setup,ENV)
        program = '0801420702362215'+P+'a2eb0703362215'+w+'a2eb28150100000001422816020000000142ef'
        packet(x,vm(5,[main(program)],listed=[caller,lib]))
        status(x,ASSERT if n==1 else '')
    for n,x in [(3,wrong),(4,good)]:
        linked(x,b,ENV+1)
        packet(x,vm(6,[main('2815010000000142ef')],listed=[lib]))
        status(x,ASSERT if n==3 else '')
    assert wrong['wire'][262:]==good['wire'][262:]
    for n,contexts in [(1,[P]),(2,[P,caller,caller,P]),(3,[lib]),(4,[lib])]:
        w = M if n==3 else D
        want = []
        for fid,u in enumerate(contexts, int(n>=3)):
            want.extend([(fid,8,'',addr(u)),(fid,1794,'',addr(P)),(fid,1795,'',addr(w))])
        assert reads(ts[n])==want
    assert [(e[1],e[3]) for e in ts[2]['attempts'][1]['events'] if e[0]=='yield' and e[3]>8]==[(0,21),(1,22),(0,22)]
    for count,x in enumerate((b,good),1):
        assert holding(state(x),D)==count*(8*money.MEI+10**244)
        assert holding(state(x),M)==holding(state(setup),M)
        assert [(ns,code,body) for _,_,ns,code,body in events(x) if ns==1 and code in (2,4)]==[
            (1,4,D+'f80108'),(1,2,D+'f40101')]
    return 'SIGNED-DEPLOY', 'M,C,C,M / main M / author D',2


def title(s,x,user,h=0,entries=()):
    raw = ''.join(f'{kind:02x}{len(txt):02x}'+txt.encode().hex() for kind,txt in entries)
    assert s['0d'+x]=='01'+user+f'{h:010x}{len(entries):02x}'+raw


def names(s,user,items):
    body = ''.join(items)
    expected = (f'{len(body)//2:08x}'+body) if body else None
    assert s.get('10'+user)==expected
    assert holding(s,user,'HACD')==len(items)
    for x in items:
        assert s['0d'+x].startswith('01'+user)
        assert s['0e'+s['0f'+x][12:18]]==x


def owner(x,who):
    return (0,1556,'01'+x,byt(who))


def page(who,xs):
    return (0,1555,who+'000000000004',byt(''.join(xs)))


def inscription(tag,bs,ts,refs):
    b,bad,good = bs
    moved = tag=='present'
    assert b['height']==ENV
    extra = {'present':'','missing':'2206'+N+'06112000a2eb','overflow':'2207'+X+'02061222026263a2eb'}
    code = ('2206'+X+'06112002a2eb2206'+Y+'06112000a2eb2207'+X+'01061222026263a2eb'
            +'220701'+X+'06142215'+B+'a2eb'+extra[tag]+'ef')
    packet(b,vm(1,['0006'+A+B+'01'+X,main(code)],sigs=2))
    status(b,{'present':'','missing':'diamond WKEBKX not found',
              'overflow':'diamond NHMYYM inscripts number overflow'}[tag])
    lookups = [(0,1553,X,u8(2)),(0,1553,Y,u8(0)),(0,1554,X+'01',byt('6263')),owner(X,B)]
    if not moved:
        lookups.append((0,1553,N,'!') if tag=='missing' else (0,1554,X+'02','!'))
    assert reads(ts[0])==lookups
    aa,bb = ([],[Y,X]) if moved else ([X],[Y])
    who = B if moved else A
    for s,l,r,at in [(opening(b),[X],[Y],A),(state(b),aa,bb,who)]:
        names(s,A,l)
        names(s,B,r)
        assert '0d'+N not in s
        title(s,X,at,ENV-1,[(0,'a'),(0,'bc')])
        title(s,Y,B)
    for i,p in enumerate([bad,good],1):
        linked(p,b,ENV+moved)
        status(p,ASSERT if i==1 else '')
        observed = [owner(X,who)]
        if i==2:
            observed.extend([page(A,aa),page(B,bb),(0,1554,X+'00',byt('61')),(0,1554,X+'01',byt('6263'))])
        assert reads(ts[i])==observed
    return 'TITLE-MODEL', f'owner {"B" if moved else "A"}, B count {len(bb)}',0


def push(x):
    return '002001'+x+'000001026f6b'


def stamp_clock(x,bs,ts):
    # A fast-forward changes the detached bind, without creating intermediate blocks.
    assert len(bs)==16
    def ask(action):
        return tx(51,[action],payer=B)

    def act(code,price):
        return {34:'0022'+x+'00'+amount(price)+'01036e6577',
                36:'0024'+x+'00'+amount(price),
                33:'002101'+x+amount(price)}[code]

    linked(bs[3],bs[0],H+199)
    packet(bs[3],ask(act(34,9)))
    status(bs[3],'cooldown not met, need 200 blocks')
    for i,kind,q,cost in [(4,34,9,{12:1}),(7,36,18,{14:1,15:-1}),(11,33,900,{11:1,14:1,15:-1})]:
        for probe,price in zip(bs[i:i+2],[q-1,q]):
            linked(probe,bs[0],H+200)
            packet(probe,ask(act(kind,price)))
            status(probe,'cost expected' if price<q else '')
        end = bs[i+1]
        counters(end,100,10,{9:q*UNIT,**cost})
        balances(state(end),[B],[9800-q])
        title(state(end),x,B,0 if kind==33 else H+200,[(1,'new')] if kind==34 else [])
    linked(bs[6],bs[5],H+201)
    status(bs[6])
    assert reads(ts[6])==[(0,1554,x+'00',byt('6e6577'))]
    append = tx(52,[push(x)],payer=B)
    for i,j,h in [(9,8,201),(10,8,400),(13,12,201)]:
        linked(bs[i],bs[j],H+h)
        packet(bs[i],append)
        status(bs[i],'cooldown not met' if i==9 else '')
        if i!=9:
            counters(bs[i],100,10,{8:1,10:1,15:1})
            title(state(bs[i]),x,B,H+h,[(1,'ok')])
    clean = act(33,900)
    packet(bs[14],ask(clean),append)
    packet(bs[15],tx(53,[clean,push(x)],payer=B))
    for i in (14,15):
        linked(bs[i],bs[0],H+200)
        status(bs[i])
        title(state(bs[i]),x,B,H+200,[(1,'ok')])
        counters(bs[i],(16-i)*100,(16-i)*10,{8:1,9:900*UNIT,10:1,11:1,14:1})
        assert [code for _,_,ns,code,_ in events(bs[i]) if ns==5]==[33,32]


def stamp(tag,bs,ts,refs):
    which,trial = tag.split('.')
    parallel = which=='parallel'
    x = S if parallel else V
    full,cut,fail = trial=='full',trial=='cut',trial=='reject'
    b = bs[0]
    assert b['height']==H
    initial = opening(b)
    balances(initial,[P,A,B,M],[10000,10000,10000,0])
    names(initial,A,[X,Y,x])
    names(initial,B,[N])
    title(initial,x,A)
    assert initial['0f'+x][-68:-64]=='0009'
    if parallel:
        assert '0d'+V not in initial
        original = refs['DIA-010']['blocks'][0]
        actual = original['wire']
        # Same archived proof, unrelated timestamp, payer and block header.
        proof = actual[326:534]
        assert proof.startswith('0004'+V+'01a1f9') and proof[102:144]==U
        assert opening(original)['02']==initial['02']
        sequence = [tx(0,[proof],800)]
    else:
        sequence = []
        assert initial['02']==initial['0f'+V]
        assert initial['02'][18:28]==f'{H-5:010x}' and initial['02'][156:198]==A
    sequence.append(tx(1,['0005'+x+B],payer=A))
    correct = tx(2,[push(x)],payer=B)
    faulty = tx(2,[push(x)],payer=A,sigs=2)
    if not cut:
        sequence.append(faulty if fail else correct)
    packet(b,*sequence)
    message = 'diamond '+bytes.fromhex(x).decode()+' does not belong to address'
    status(b,message if fail else '')
    if cut:
        linked(bs[1],b,H+1)
        packet(bs[1],faulty)
        status(bs[1],message)
    keep = not fail
    minted = keep and parallel
    paid,got = 800*minted+100*keep+100*full,80*minted+100*keep+10*full
    counters(b,paid,got,{**({0:1,1:720*UNIT} if minted else {}),**({8:1,10:1,15:1} if full else {})})
    s = state(b)
    balances(s,[P,A,B,M],[10000-800*minted,10000-100*keep,10000-100*full,800*keep+got])
    assert s['0f'+x]==initial['0f'+x]
    aa,bb,who = ([X,Y],[N,x],B) if keep else ([X,Y,x],[N],A)
    names(s,A,aa)
    names(s,B,bb)
    title(s,x,who,H*full,[(1,'ok')] if full else [])
    raw = money.Reader(bytes.fromhex(s[money.MINT.hex()]))
    assert raw.number(3)==107000+(minted or not parallel)
    assert raw.number(12)==(69300000+720*(minted or not parallel))*UNIT
    if minted:
        names(s,U,[V])
        title(s,V,U)
        new = s['0f'+V]
        assert s['02']==new and new.startswith(V+'01a1f9'+f'{H:010x}'+b['hash'])
        assert new[156:204]==U+amount(800) and new[-68:-64]=='0009'
    if keep:
        track = [(1+parallel,'0',2,1,A+B+'0301'+x+'05')]
        if minted:
            track.insert(0,(1,'0',5,4,'0009'+s['02'][-64:]))
        if full:
            track.append((2+parallel,'0',5,32,''))
        assert [e for e in events(b) if e[1]!='-']==track
    for i in [1+cut,2+cut]:
        linked(bs[i],b,H+keep)
        status(bs[i],ASSERT if i==1+cut else '')
        want = [owner(x,who)]
        if i==2+cut:
            want.extend([page(A,aa),page(B,bb),(0,1553,x,u8(int(full)))])
            if full:
                want.append((0,1554,x+'00',byt('6f6b')))
        assert reads(ts[i])==want
    if full:
        stamp_clock(x,bs,ts)
    else:
        assert len(bs)==4+cut
        linked(bs[-1],b,H+keep)
        packet(bs[-1],faulty if fail else correct)
        status(bs[-1])
        title(state(bs[-1]),x,who,H+keep,[(1,'ok')])
    return ('SEPARATE-TITLES' if parallel else 'TITLE-MODEL',
            f'minted={int(minted)}, handover={int(keep)}, push={int(full)}, fees={paid}/{got} cents',int(cut))


def references(folder):
    keys = {item for v in REFS.values() for item in v.split()}
    refs,digests = {},{}
    for topic in ('contracts','ledger','assets'):
        for _,r,raw in journal(source(folder,'semantic_'+topic),only=keys):
            k = r['id']
            assert k not in refs and r['status']==('INCOMPLETE' if k=='DIA-010' else 'MATCH')
            refs[k] = r
            digests[k] = sha256(raw).hexdigest()
    assert keys==refs.keys()
    pairs = by_id('review/ledger-map','kind')
    for i in ('1553','1554','1795','1797'):
        assert pairs[i]['relation']=='QUERY' and pairs[i]['scope']=='CALL_ONLY'
    env = refs['ENV-026']['blocks'][0]
    status(env)
    assert env['height']==ENV
    for x,items in [(X,[(0,'a'),(0,'bc')]),(Y,[])]:
        user = opening(env)['0d'+x][2:44]
        names(opening(env),user,[x])
        title(opening(env),x,user,ENV-1 if items else 0,items)
    old = refs['ENV-005']['blocks'][0]
    status(old)
    assert '040101410402000100001901010104010143002c' in old['wire']
    assert '04020002ffee040101420001' in old['wire']
    author_case = refs['ENV-032']['blocks'][1]
    status(author_case)
    assert '08014207024207034228150100000001422816020000000142ef' in author_case['wire']
    old = refs['CHN-019']['blocks'][1]
    status(old)
    k = opening(old)['0c'+KEY]
    assert old['height']-int(k[10:20],16)==10000 and k[:10]=='0000000001'
    assert k[78:84]=='f80102' and k[132:138]=='f80103'
    asset = refs['ASSET-023']['blocks'][0]
    status(asset)
    assert asset['height']==H and '0010244d206402' in asset['wire']
    assert '02544b05546f6b656ef801080013' in asset['wire']
    assert any(ns==2 and c==1 and data.endswith('04244d202813')
               for _,_,ns,c,data in events(asset))
    for name,i,error in [('INS-007',0,''),('INS-010',1,'cooldown'),('INS-011',1,'')]:
        status(refs[name]['blocks'][i],error)
    mint,isolated,batch = refs['DIA-010']['blocks'][:3]
    for b in (mint,isolated,batch):
        status(b)
    assert mint['height']==H and mint['wire'][316:326]=='f801080001'
    assert state(mint)['0d'+V][2:44]==U
    assert opening(isolated)['0d'+V][2:44]!=U
    assert batch['wire'][736+12:736+64]==U+'f301300001'
    assert batch['wire'][736+64:736+110]=='0006'+U
    assert batch['wire'][736+152:736+166]=='0c'+V
    return refs,digests


def stream(folder,section,name):
    root = folder/section/'ledger_history'
    return source(root if root.is_dir() else folder,name)


def recheck(folder,rows):
    seen = {}
    for _,r,raw in journal(stream(folder,'recheck','semantic_envelopes')):
        mode,name = r['id'].split('.',1)
        if not name.startswith(PREFIX):
            continue
        k,i = name.rsplit('.',1)
        i = int(i)
        assert mode in ('Q','E') and r['status']=='MATCH' and (k,i,mode) not in seen
        b, = r['blocks']
        orig = rows[k]['blocks'][i]
        assert (b['hash']==orig['hash'])==(mode=='Q')
        for f in ('height','outcome','error'):
            assert b.get(f)==orig.get(f)
        assert b.get('gas')==(None if mode=='Q' else orig.get('gas'))
        assert b['publication'].keys()>={'before','after','status'}
        # The rebuilt block changes the accepted birth hash and life gene.
        # semantic_envelopes checks the two smelts and the receipt in full.
        birth = mode=='E' and i==0 and k in {PREFIX+'stamp.parallel.full',PREFIX+'stamp.parallel.cut'}
        if mode=='E':
            assert r['notes']==(['Recomputed birth record and receipt for 107001'] if birth else [])
        for f,v in b['publication'].items():
            assert (orig['publication'][f]!=v)==(birth and f=='after')
        seen[k,i,mode] = sha256(raw).hexdigest()
    return {k:sha256(''.join(seen[k,i,m] for i in range(len(row['blocks'])) for m in 'QE').encode()).hexdigest()
            for k,row in rows.items()}


def attempts(k,records,ref):
    ts = []
    for i,(b,n) in enumerate(zip(records,ref['notes'],strict=True)):
        assert n.startswith('FRAME ')
        t = json.loads(n[6:])
        block(b,Counter(),full=True)
        assert t['result']==b['outcome'] and t['hash']==b['hash']
        size = int(b['wire'][150:158],16)
        omitted = int(k.endswith('relock.young') and i==1)
        assert len(t['attempts'])==size-omitted
        assert t['attempts'][0]['events']==[]
        for j,a in enumerate(t['attempts']):
            frames.transaction(a,(k,i,j),Counter(),{field:lambda *args:None for field in frames.FIELDS})
            if a['frames'] and j==len(t['attempts'])-1:
                assert (a['error'] is None)==(b['outcome']=='ACCEPT')
                program = next(e[2] for e in a['events'] if e[0]=='prepare')
                assert main(program) in b['wire']
        ts.append(t)
    return ts


def controls(k,bs,ts,fn):
    candidates = {
        'payload.project':'blob-count',
        'author.rebind':'nested-identity',
        'inscription.overflow':'failed-index',
        'currencies.full':'sat-burn',
        'relock.cut':'preserved-version',
        'stamp.parallel.full':'clean-clock',
        'stamp.title.reject':'owner',
    }
    if k not in candidates:
        return '-'
    b,t = deepcopy(bs),deepcopy(ts)
    if k=='payload.project':
        ev = t[0]['attempts'][1]['events']
        next(e for e in ev if e[:2]==['handler',1797])[3]['value']='02'
    elif k=='author.rebind':
        ev = t[2]['attempts'][1]['events']
        next(e for e in ev if e[:3]==['enter',2,2])[-1][-1]=addr(P)
    elif k=='inscription.overflow':
        t[0]['attempts'][1]['events'][-1][2]=X+'01'
    elif k=='currencies.full':
        token = '000c'+B+Z+f'{7:016x}'
        b[0]['wire']=b[0]['wire'].replace(token,token[:-1]+'8')
    elif k=='relock.cut':
        line = next(x for x in b[2]['publication']['opening'] if x[0]=='0c'+KEY)
        line[1]='0000000001'+line[1][10:]
    elif k=='stamp.parallel.full':
        line = next(x for x in b[12]['changes'] if x[0]=='0d'+S)
        line[2]=line[2][:44]+f'{H+200:010x}00'
    else:
        line = next(x for x in b[0]['publication']['opening'] if x[0]=='0d'+V)
        line[1]='01'+B+line[1][44:]
    try:
        fn(b,t)
    except AssertionError:
        return candidates[k]
    raise AssertionError(('undetected mutation',k))


def audit(archive,folder,out):
    refs,anchors = references(archive)
    needed = {
        'currencies':'collect send receipt burn excess full reject',
        'relock':'full cut reject young','payload':'visible project miss',
        'inscription':'present missing overflow','author':'rebind',
        'stamp':'parallel.full parallel.reject parallel.cut title.full title.reject title.cut',
    }
    keys = {PREFIX+key+'.'+suffix for key,value in needed.items() for suffix in value.split()}
    rows,digests = {},{}
    for _,r,raw in journal(source(folder,'ledger_history')):
        k = r['id']
        assert k in keys and k not in rows and r['status']=='MATCH' and r['level']=='BLOCK'
        rows[k] = r
        digests[k] = sha256(raw).hexdigest()
    assert rows.keys()==keys
    checks = recheck(folder,rows)
    result = {}
    funcs = dict(author=author,payload=payload,inscription=inscription,currencies=currencies,
                 relock=relock,stamp=stamp)
    for _,r,raw in journal(stream(folder,'frames','semantic_frames'),only={'FRAMES.'+k for k in keys}):
        k = r['id'].removeprefix('FRAMES.')
        assert k not in result and k in keys and r['status']=='MATCH'
        suffix = k.removeprefix(PREFIX)
        group,tag = suffix.split('.',1)
        bs = rows[k]['blocks']
        ts = attempts(k,bs,r)
        def check(blocks,traces):
            return funcs[group](tag,blocks,traces,refs)
        try:
            scope,summary,i = check(bs,ts)
            negative = controls(suffix,bs,ts,check)
        except Exception as exc:
            raise ValueError(k) from exc
        result[k] = dict(id=k,scope=scope,references=REFS[group],focus=i,observed=bs[i]['outcome'],
                         detail=summary,blocks=len(bs),accepted=sum(x['outcome']=='ACCEPT' for x in bs),
                         rejected=sum(x['outcome']=='REJECT' for x in bs),
                         frames=sum(x['frames'] for t in ts for x in t['attempts']),
                         negative=negative,record_sha256=digests[k],frame_sha256=sha256(raw).hexdigest(),
                         recheck_sha256=checks[k],reference_sha256=sha256(''.join(
                             anchors[key] for key in REFS[group].split()).encode()).hexdigest())
    assert result.keys()==keys
    assert sum(x['negative']!='-' for x in result.values())==7
    tsv(out,[result[k] for k in sorted(result)])
    print('Ledger histories',len(result),Counter(x['scope'] for x in result.values()))
    print({k:sum(row[k] for row in result.values()) for k in ('blocks','accepted','rejected','frames')})
    print('Rejected data controls',sum(x['negative']!='-' for x in result.values()))


if __name__=='__main__':
    if len(sys.argv)!=4:
        raise SystemExit('usage: ledger_history.py ORIGINAL_JOURNALS EXTRA_JOURNALS OUTPUT.tsv')
    audit(*map(Path,sys.argv[1:]))
