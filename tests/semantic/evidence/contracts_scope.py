"""Replay deployment links, named dispatch controls and residual HVM scope."""
from collections import Counter, defaultdict
from dataclasses import dataclass
from functools import lru_cache
from hashlib import sha256
import json
from pathlib import Path
import re
import sys

import accounting
import contract_traces
import witnesses
from contract_traces import (C, F, P, LOCAL, ZHU, FRAME, SITE, amount, close, editions, status,
                             transaction_traces)
from journals import block, by_id, contracts, journal, source, tsv
from revision import split_image

SHARED = set('CLM RCL DBL RDR EDT HND MAP PRV'.split())
GRAPHS = dict(EVO='evolution', RQA='quota', UPR='upgrade')
CONTROL = {'IR-015':'The primary expects 205. The original exit fails earlier at the jump destination with 206.',
           'IR-036':'The second kernel succeeds with actual charge 19. Reservation retention at 20 remains open.',
           'CODE-052':'The same-version in-transaction digest replacement is a disposable ledger mutation.',
           'IR-034':'The separate signed KERNEL record reaches all three margins. Guest cycles come from a local replay.',
           'IR-035':'The separate signed KERNEL record reaches all three margins. Guest cycles come from a local replay.'}


@dataclass
class Record:
    line: int
    data: dict
    sha: str

    @property
    def key(self):
        return self.data['id']

    @property
    def seq(self):
        return self.data['blocks']


def load(path, keys=None):
    seen = {}
    for line, r, raw in journal(path, only=keys):
        k = r['id']
        assert k not in seen
        seen[k] = Record(line, r, sha256(raw).hexdigest())
    if keys is not None:
        assert seen.keys() == set(keys)
    return seen


def opening(b):
    return dict(b['publication']['opening'])


def delta(a,b):
    return {key for key in a.keys() | b.keys() if a.get(key) != b.get(key)}


def bind(prior,following):
    assert prior['outcome'] == 'ACCEPT'
    assert following['wire'][22:86] == prior['hash']
    assert prior['height']+1 == following['height']
    assert prior['child'] == following['parent']
    assert prior['publication']['after'] == following['publication']['before']
    assert close(prior) == opening(following)


@lru_cache(maxsize=None)
def table(name):
    return by_id('hvm/'+name)


def shared_id(topic,row):
    if topic == 'RCL':
        # A w-prefix pads Main and keeps the ordinary rereading worker.
        return ('hold' if row['pre'].startswith('hold') else 'read') + (
            '.new' if '-new-' in row['pre'] else '.old')
    if topic == 'RDR':
        return ''
    if topic in ('HND','DBL','EDT'):
        return row['features'].split('|')[0]
    name, keys = {
        'MAP':('status-space',('filler','prior','strategy')),
        'PRV':('provider-switch',('parents','rate_sources','vote')),
        'CLM':('claims',('policy',)),
    }[topic]
    spec = table(name)[row['observe'].split(',')[0]]
    return '.'.join(spec[x] for x in keys)


def graph_id(topic,row):
    name = GRAPHS[topic]
    edge = table(name+'-edges')[row['observe'].split(',')[0]]
    label = edge['source']
    assert label in row['pre']
    nodes = table(name+'-nodes')
    start, = [k for k,n in nodes.items() if n['profile']==nodes[label]['profile'] and n['start']=='1']
    return start,label


def validate_origin(r):
    assert r.data['status'] == 'MATCH'
    topic = r.key.split('.')[1]
    for b in r.seq:
        block(b,Counter(),full=True)
    first = r.seq[0]
    assert first['outcome'] == 'ACCEPT' and not editions(opening(first))
    end = close(first)
    ed = editions(end)
    n = dict(CLM=2, RCL=6, PRV=4, EDT=2, HND=2, DBL=2, RDR=2, MAP=3)[topic]
    expected = {C[i]:0 for i in range(1,n+1)}
    if topic == 'RCL' and r.key.endswith('.new'):
        expected[C[1]] = 1
    assert ed == expected, (r.key,ed)
    assert amount(opening(first),P) == 100_000_000_000*ZHU
    assert len(first['gas']) == n+1+(3 if topic == 'PRV' else 1 if topic == 'CLM' else expected[C[1]])
    if topic == 'RCL':
        assert len(r.seq) == 3
        for denial in r.seq[1:]:
            bind(first,denial)
            assert denial['outcome']=='REJECT'
            assert 'not an instance inherit member' in denial['error'] or (
                'inherited dependency ' in denial['error'] and 'must be update-locked' in denial['error'])
        for addr in C[4:7]:
            assert status(end['ce'+addr]) == {'01':'U8(4)'}
    elif topic == 'CLM':
        assert amount(end,P,1025)==6
        assert end['112401'].startswith('24010600'+P)
        assert not any(key.startswith('ce') for key in end)
    elif topic == 'PRV':
        for i in (1,2,3):
            assert status(end['ce'+C[i]]) == {'76':f'U8({70+i})'}
    elif topic == 'MAP':
        prior = int(r.key.split('.')[3])
        assert len(r.seq) == 1+prior
        assert first['height'] == 899999-prior
        if prior:
            pay = r.seq[1]
            assert pay['outcome']=='ACCEPT' and pay['height']==899999
            assert pay['wire'][22:86] == first['hash']
            script, = delta(end,opening(pay))
            assert script.startswith('0b05') and amount(opening(pay),script[2:])==900_000_000*ZHU
            end = close(pay)
            cells = status(end['ce'+C[3]])
            assert cells['71']==cells['64']=='U8(1)'
            assert amount(end,C[3])==100_000_000*ZHU
            assert amount(end,script[2:])==800_000_000*ZHU
    if topic not in ('MAP','RCL'):
        assert len(r.seq) == 1


def rootseq(k, row, base, i, main, extra):
    topic = k.split('-')[0]
    if topic in SHARED:
        name = ('ORIGIN.'+topic+'.'+shared_id(topic,row)).rstrip('.')
        origin = extra[name]
        if topic=='RCL':
            return origin, [origin.seq[0]], base.seq[i:i+1]
        return origin, origin.seq, base.seq[:i+1]
    if topic in GRAPHS:
        first, node = graph_id(topic,row)
        origin = main[first]
        assert len(origin.seq) == 1
        trail = [] if node == first else main[node].seq
        if topic in ('RQA','UPR'):
            trail = base.seq[:i]
        else:
            assert not i
        return origin, origin.seq, trail+[base.seq[i]]
    # Skip unrelated controls in the same case by matching the actual
    # predecessor block hash, including the separately funded parents.
    seq = [base.seq[i]]
    index = i
    while index:
        prev = next((j for j in range(index-1,-1,-1)
                     if base.seq[j].get('hash')==seq[0]['wire'][22:86]
                     and base.seq[j]['outcome']=='ACCEPT'),None)
        if prev is None:
            break
        seq.insert(0,base.seq[prev])
        index = prev
    if len(seq)==1:
        return base, [], seq
    return base, seq[:1], seq[1:]


@lru_cache(maxsize=None)
def image(raw):
    head, hooks, funcs = split_image(bytes.fromhex(raw))
    reader = accounting.Reader(head)
    reader.take(10)

    def group():
        return tuple(reader.take(21).hex() for _ in range(reader.number(1)))

    parents, libraries = group(), group()
    reader.finished()
    methods = {}
    for f in funcs:
        skip = 9+((f[8] & 15)+1)//2
        sig = int.from_bytes(f[:4],'big')
        assert sig not in methods
        methods[sig] = (bool(f[7]&0x80),f[8]>>4,f[skip+3:])
    return parents,libraries,{h[0]:h[7:] for h in hooks},methods


def recall_origin(origin,base,trail,ed):
    old = close(origin.seq[0])
    new = origin.key.endswith('.new')
    assert ed[C[1]] == int(new)
    raw = old['c9'+C[1]]
    par,libs,hooks,functions = image(raw)
    assert not par and not libs and set(hooks)=={1}
    assert functions[2][2] == bytes([0x19 if new else 0x18,0,0,0,3,0xee])
    assert len(raw)//2 == (515 if new else 500)
    if new:
        wire = origin.seq[0]['wire']
        assert ('0029f601e1'+C[1]+'0000000100000000000002') in wire
        assert 8 in functions and '000000020000000021200000061800000003ee' in wire
    if base.data['status'] != 'BLOCKED':
        assert len(ed) == 6
        return
    assert len(ed) == 8 and len(base.seq) == 7
    seeded = opening(trail[0])
    assert image(seeded['c9'+C[3]])[1] == (C[1],)
    revised = any('D/E parents [U],' in n for n in base.data['notes'])
    for i,addr in enumerate(C[7:9]):
        a,b = base.seq[i],base.seq[i+2]
        assert a['outcome']==b['outcome']=='REJECT'
        if revised:
            assert 'inherited dependency ' in a['error'] and 'must be update-locked' in a['error']
        else:
            assert 'not an instance inherit member' in a['error']
        assert a['error']==origin.seq[i+1]['error']
        assert 'must be update-locked' in b['error']
        assert a['wire'][178:] == origin.seq[i+1]['wire'][178:]
        assert seeded['c9'+addr] in a['wire']
        assert image(seeded['c9'+addr])[:2] == ((C[3],),(C[2],))
        assert status(seeded['ce'+addr]) == {'01':'U8(4)'}
    deploy,control,focal = base.seq[4:]
    legal = close(deploy)
    assert sorted(editions(legal).values()) == [0]*8
    assert not image(legal['c9'+C[1]])[2]
    assert image(legal['c9'+C[1]])[3][2] == functions[2]
    for a in C[7:9]:
        parents = (C[3],) if revised else (C[3], C[1])
        assert image(legal['c9'+a])[:2] == (parents,(C[2],))
    assert delta(legal,opening(control)) == {'0b'+P}
    assert control['wire'][178:] == focal['wire'][178:]
    assert control['outcome'] == focal['outcome']
    assert control.get('gas') == focal.get('gas')
    if control['outcome']=='REJECT':
        assert control['error'] == focal['error']
    for a in C[4:9]:
        assert close(control).get('ce'+a) == close(focal).get('ce'+a)


def graph_position(topic,row,state,node):
    d = table(GRAPHS[topic]+'-nodes')[node]
    ed = editions(state)
    if topic=='EVO':
        assert ed[C[4]]==int(d['A_rev']) and ed[C[3]]==int(d['L_rev'])
        fields = {k:d['A_'+k] for k in 'kam'}
        addr = C[4]
    elif topic=='UPR':
        assert ed[C[2]] == int(d['edition']!='A0')
        fields = {k:d[k] for k in 'khm'}
        addr = C[2]
    else:
        addr = C[2]
        fields = {k:d[k] for k in 'kghe'}
        assert amount(state,addr) == int(d['A_HAC'])*10**248
    assert status(state.get('ce'+addr)) == {
        k.encode().hex():f'U8({v})' for k,v in fields.items() if v!='-'}


@lru_cache(maxsize=3)
def graph_edges(topic):
    return {(d['source'],d['op']):d for d in table(GRAPHS[topic]+'-edges').values()}


def check_graph(topic,row,trail,main):
    first,node = graph_id(topic,row)
    g = GRAPHS[topic]
    direct = table(g+'-nodes')[node]['witness']
    actual = direct if topic=='EVO' else row['pre'].split('via ')[1].split('.')[0]
    src = first
    prefix = [x for x in actual.split(',') if x not in ('start','-')]
    for op,b in zip(prefix,trail[:-1],strict=True):
        graph_position(topic,row,opening(b),src)
        edge = graph_edges(topic)[src,op]
        assert b['outcome']==edge['decision']=='ACCEPT'
        src = edge['target']
        graph_position(topic,row,close(b),src)
    assert src == node
    graph_position(topic,row,opening(trail[-1]),node)
    edge = table(g+'-edges')[row['observe'].split(',')[0]]
    assert edge['source']==node and edge['decision']==trail[-1]['outcome']
    graph_position(topic,row,close(trail[-1]),edge['target'])
    if node == first:
        return '-'
    other = main[node].seq
    if actual==direct:
        assert other == trail[:-1]
        return node
    # Two labels can lead to the same service state while heights, IDs,
    # fees, balances or the miner's positions differ.
    canonical = close(other[-1])
    current = opening(trail[-1])
    graph_position(topic,row,canonical,node)
    assert all(canonical.get(k)==current.get(k) for k in canonical.keys() | current.keys()
               if k.startswith(('c9','ca','cd','ce')))
    assert topic=='RQA'
    return node+' (alternate order)'


@lru_cache(maxsize=1)
def smelts():
    path = Path(__file__).resolve().parents[1]/'contracts'/'env_mint.tsv'
    items = {}
    for line in path.read_text().splitlines()[1:]:
        serial,record = line.split('\t')
        assert int(serial)==len(items)+1==int(record[12:18],16)
        items[int(serial)] = record
    assert len(items)==161
    return items


def environment_opening(k,state,wire):
    n = int(k[-3:])
    assert amount(state,P)==100*accounting.MEI
    issued = {8:9,16:7,18:1000,20:7,21:7,22:7,36:9,37:9,38:10,39:10,40:10,41:7,42:10}
    gems = {16:3,23:5,24:1,25:51,26:2,27:160,28:26,29:161,30:129,31:41}
    assert ('112401' in state)==(n in issued)
    assert ('02' in state)==(n in gems)
    if n not in issued and n not in gems:
        return
    counts = accounting.difference({accounting.MINT:(None,bytes.fromhex(state[accounting.MINT.hex()]))},
                                   accounting.MINT,accounting.MINT_WIDTH)
    assert counts[0]==gems.get(n,0)
    assert counts[6:8]==([1,80_000_000_000] if n in issued else [0,0])
    if n in issued:
        supply = issued[n]
        r = accounting.Reader(bytes.fromhex(state['112401']))
        assert (r.folded(),r.folded(),r.number(1),r.take(21).hex())==(1025,supply,2,F)
        assert r.take(r.number(1))==b'X' and r.take(r.number(1))==b'TokenX'
        r.finished()
        actors = {F:supply}
        if n in (36,37):
            # The two locks have distinct code and therefore distinct addresses.
            to = '0029eb4686eff99aadb3cdcf114d96975ee7feba1d'
            sender, = re.findall('0013(05[0-9a-f]{40})'+to+'240104',wire)
            actors = {sender:9}
        if n in (38,39,40,42):
            actors = {C[3]:9,C[2]:1}
        assert {a[2:]:amount(state,a[2:],1025) for a in state if a.startswith('0b')
                and amount(state,a[2:],1025)}==actors
    if n not in gems:
        return
    owners = defaultdict(list)
    smelt = smelts()
    assert state['02']==smelt[gems[n]]
    for i in range(1,gems[n]+1):
        name = smelt[i][:12]
        assert state['0e'+f'{i:06x}']==name and state['0f'+name]==smelt[i]
        who = '0029eb4686eff99aadb3cdcf114d96975ee7feba1d' if n==26 and i==2 else F
        tail = (f'{812541:010x}'+'0200016100026263') if n==26 and i==1 else '00'*6
        assert state['0d'+name]=='01'+who+tail
        owners[who].append(name)
    for a,names in owners.items():
        assert amount(state,a,'HACD')==len(names)
        assert state['10'+a]==f'{len(names)*6:08x}'+''.join(names)
    for prefix in ('0d','0e','0f','10'):
        assert sum(a.startswith(prefix) for a in state)==(len(owners) if prefix=='10' else gems[n])


def projected(topic,row,base,origin,deploy,trail):
    before = opening(trail[0])
    if topic=='ENV':
        environment_opening(base.key,before,trail[0]['wire'])
    if not deploy:
        assert not editions(before)
        return 'none', []
    prev = deploy[-1]
    assert prev['outcome']=='ACCEPT'
    assert prev['hash']==trail[0]['wire'][22:86] and prev['height']+1==trail[0]['height']
    prior = close(prev)
    keys = delta(prior,before)
    seeded = topic=='RCL' and base.data['status']=='BLOCKED'
    if topic in SHARED:
        tag = 'SEEDED' if seeded else 'ROOT'
        if topic in ('HND','EDT','DBL','RDR'):
            tag += ' '+base.key
        assert tag+' '+contracts.state_digest(before) in origin.data['notes']
    if not keys:
        bind(prev,trail[0])
        return 'exact', []
    if seeded:
        assert keys == {'0b'+P} | {t+a for a in C[7:9] for t in ('c9','ca','ce')}
    if topic=='CALL':
        assert {x[:4] for x in keys} == {'0b00','0b01','0b05'} and len(keys)==4
        assert {'0b'+P,'0b'+C[4],'0b'+C[5]} < keys
        for k in keys:
            assert amount(before,k[2:], 'SAT')==100 and amount(prior,k[2:],'SAT')==0
            assert amount(prior,k[2:])==amount(before,k[2:])
        return 'SAT', sorted(keys)
    if topic=='ENV' and any(k.startswith('11') for k in keys):
        assert {k for k in keys if not k.startswith('0b')} == {
            '112401',accounting.RECON.hex(),accounting.MINT.hex()}
        recons = {accounting.RECON:(bytes.fromhex(prior[accounting.RECON.hex()]),
                                     bytes.fromhex(before[accounting.RECON.hex()]))}
        assert accounting.difference(recons,accounting.RECON,(0,)*4)==[0,8*accounting.MEI,0,0]
        supply = int(before['112401'][4:6],16)
        assert amount(before,P)==10_000_000_000*ZHU
        group = {k[2:]:amount(before,k[2:],1025) for k in keys if k.startswith('0b') and k!='0b'+P}
        if base.key in ('ENV-036','ENV-037'):
            a, = group
            assert a.startswith('05') and group[a]==9
        elif base.key=='ENV-041':
            a, = group
            assert a.startswith('00') and group[a]==7
        else:
            assert group=={C[3]:9,C[2]:1}
        assert sum(group.values())==supply
        return 'asset opening',sorted(keys)
    actors = {P:10_000_000_000}
    if topic in ('DBL','RDR','HND'):
        actors[P] = int(re.search(r'P=(\d+)',row['pre'])[1])
    if topic in ('RQA','UPR','EVO','MAP','LNK'):
        actors[P] = 100_000_000_000
    if topic=='NUM':
        actors[P] = 11_000_000_000
    if topic=='LNK':
        actors[F] = 100_000_000_000
    if topic=='XIT':
        actors[C[2]] = 900_000_000
    if topic=='CAP':
        actors[P] = 1_000_000_000
    if topic in ('MAP','LNK','FUS','PRV','XIT'):
        for k in keys:
            if k.startswith('0b05'):
                actors[k[2:]] = 900_000_000
    if not seeded:
        assert keys == {'0b'+a for a in actors}
    for a,v in actors.items():
        assert amount(before,a)==v*ZHU
        for symbol in ('SAT','HACD',1025):
            assert amount(prior,a,symbol)==amount(before,a,symbol)
    return ('seeded D/E' if seeded else 'funded'),sorted(keys)


def focal_observations(base,witness,i):
    obs = [json.loads(m[9:]) for m in witness.data['notes']]
    assert witness.key == 'WITNESS.'+base.key and witness.data['status']=='MATCH'
    assert len(obs)==len(base.seq)
    entry = obs[i]
    target = base.seq[i]
    assert entry['input']['hash']==target['hash'] and entry['outcome']==target['outcome']
    starts = [j for j,item in enumerate(entry['events']) if item==['save',0]]
    state = opening(target)
    traces = []
    for slot,tx,(idx,cost,stop,frames) in transaction_traces(base.data,obs,i):
        txbytes = bytes.fromhex(target['wire'])[tx['start']:][:tx['length']]
        assert b''.join(bytes.fromhex(a) for a in tx['actions']) in txbytes
        right = starts[slot+1] if slot+1<len(starts) else len(entry['events'])
        events = entry['events'][starts[slot]:right]
        regs = []
        for j in range(len(frames)):
            match = FRAME.fullmatch(base.data['notes'][idx+1+j])
            assert int(match[1])==j
            sites = [SITE.fullmatch(s) for s in re.split(r' (?=\d+@)',match[6]) if s]
            regs.append(dict(length=int(match[2]), pc=int(match[3]), arg=match[4],
                             result=match[5], sites=sites))
        ending = dict(state)
        for event in events:
            if event[0] in ('commit','undo') and event[1]==0:
                assert event[2] and (event[0]=='commit')==(stop=='None')
                break
            if event[0] not in ('read','write','delete'):
                continue
            op,key = event[:2]
            if not key.startswith(('c9','ca')):
                continue
            if op=='read':
                assert ending.get(key)==event[2]
            else:
                assert op=='write'
                ending[key]=event[2]
        else:
            raise AssertionError('missing transaction checkpoint')
        editions(ending)
        traces.append(dict(slot=slot, tx=tx, frames=regs, cost=cost, stop=stop,
                           prior=state, after=ending, events=events))
        if stop=='None':
            state=ending
    if target['outcome']=='ACCEPT':
        assert not any(k.startswith(('ca','c9')) for k in delta(state,close(target)))
    return traces


def check_frame(frame,body):
    assert frame['length']==len(body)
    for site in frame['sites']:
        assert body[int(site[2])]==int(site[3],16)


def edit(raw,tr):
    r = accounting.Reader(bytes.fromhex(raw))
    assert r.number(2)==41
    price = r.amount()
    target = r.take(21).hex()
    assert not r.number(2)
    assert price == (len(r.b)-r.p)*5_000_000*ZHU
    rev = r.number(2)
    key = 'c9'+target
    before = tr['prior']
    current = bytes.fromhex(before[key])
    old = int.from_bytes(current[1:3],'big')
    label = f'{tr["slot"]}@{C.index(target)}.{old}>{rev}'
    frames = tr['frames']
    if not frames and 'CallNotExist(321)' not in tr['stop']:
        assert tr['stop']!='None' and tr['after'][key]==before[key]
        return label+' pre-hook'
    assert rev == old+1 and r.number(2)==0
    parents,libs,hooks,methods = image(before[key])
    add = [r.take(21).hex() for _ in range(r.number(1))]
    replaces = [(r.number(1),r.take(21).hex()) for _ in range(r.number(1))]
    newlibs = list(libs)
    for pos,value in replaces:
        assert pos<len(libs)
        newlibs[pos]=value
    newlibs.extend(add)
    assert len(set(newlibs))==len(newlibs)
    # Read the two method lists with the independent stored-record parser.
    _,edited_hooks,edited_funcs = split_image(bytes(12)+r.b[r.p:]+bytes(8))
    changes = {int.from_bytes(f[:4],'big') for f in edited_funcs}
    shadow = set().union(*(set(image(before['c9'+a])[3]) for a in parents))-methods.keys()
    hook = 1 if (edited_hooks or replaces or changes & (methods.keys()|shadow)) else 2
    assert edited_hooks or changes or add or replaces
    label += (' G' if hook==1 else ' J')
    if changes & shadow:
        label += '(shadow)'
    if not frames:
        assert hook not in hooks and tr['after'][key]==before[key]
        assert ('Change' if hook==1 else 'Append') in tr['stop']
        return label+' missing'
    check_frame(frames[0],hooks[hook])
    if hooks.get(3-hook)==hooks[hook]:
        label += ' same-body'
    elif 3-hook in hooks:
        alt = hooks[3-hook]
        if len(alt)==frames[0]['length'] and all(
                alt[int(s[2])]==int(s[3],16) for s in frames[0]['sites']):
            label += ' same-sites'
    if tr['stop']!='None':
        assert tr['after'][key]==before[key]
        return label+' failed'
    assert frames[0]['result'] in ('Nil','Bool(false)','U8(0)')
    # Build the exact candidate image. Old ABI bytes, declaration order
    # and all untouched methods must survive.
    _,h,f = split_image(current)
    def merged(xs,parts,n):
        by_key = {x[:n]:x for x in xs}
        by_key.update((x[:n],x) for x in parts)
        return list(by_key.values())
    h = merged(h,edited_hooks,1)
    f = merged(f,edited_funcs,4)
    data = current[:1]+rev.to_bytes(2,'big')+current[3:11+21*len(parents)]
    data += bytes([len(newlibs)])+bytes.fromhex(''.join(newlibs))
    data += bytes([len(h)])+b''.join(h)+len(f).to_bytes(2,'big')+b''.join(f)+bytes(10)
    assert tr['after'][key]==data.hex()
    return label+' installed'


# The dispatcher predicts bindings from the signed call operands and
# transaction-start records. Diagnostic frame lengths, PCs, return values
# and host sites are independent observations of the executed path.
SHORT = {18:(6,None),20:(4,0),21:(4,1),22:(5,1),23:(5,2),
         24:(0,0),25:(1,0),26:(3,0),27:(1,1),28:(1,2)}
DYNAMIC = set('CALL ENV ALS PRV FUS RNT RCL RQA UPR CLM MAP EVO HND EDT DBL RDR LNK NUM CAP CODE'.split())


def call(body,pc,effect):
    op = body[pc]
    if op==19:
        mode = body[pc+1]
        target,called = mode%8,mode//8
        slot,pos = body[pc+2],pc+3
    else:
        target,called = SHORT[op]
        slot = body[pc+1] if op<24 else 0
        pos = pc+(2 if op<24 else 1)
    tag = int.from_bytes(body[pos:pos+4],'big')
    return target,effect if called is None else called,slot,tag


def label(addr):
    return '-' if addr is None else str(C.index(addr)) if addr in C else addr


def roots(tr):
    mains, scripts = [], []
    for act in tr['tx']['actions']:
        if act.startswith('002e'):
            r = accounting.Reader(bytes.fromhex(act)[2:])
            r.take(r.number(2))
            libs = [r.take(21).hex() for _ in range(r.number(1))]
            if r.number(1)==0:
                scripts.append((libs,r.take(r.number(2))))
        if act[:4] not in ('002c','0019'):
            continue
        raw = bytes.fromhex(act)
        for hit in re.finditer(bytes.fromhex('002c00000000'),raw):
            p = hit.end()
            length = int.from_bytes(raw[p:p+2],'big')
            if length and p+2+length<=len(raw):
                mains.append(raw[p+2:p+2+length])
    return mains,scripts


def route(k,tr,approval):
    topic,n = k.split('-')
    n = int(n)
    frames = tr['frames']
    if not frames or topic not in DYNAMIC:
        return []
    deployment = any(a.startswith('0028') for a in tr['tx']['actions'])
    state = tr['after'] if deployment else tr['prior']
    mains,scripts = roots(tr)
    visited = set()
    paths = []

    def code(a):
        return image(state['c9'+a])

    def match(frame,body):
        return len(body)==frame['length'] and all(
            body[int(s[2])]==int(s[3],16) for s in frame['sites'])

    def walk(fi,body,role,effect,depth,owner,ctx,libs):
        assert fi not in visited
        visited.add(fi)
        here = frames[fi]
        check_frame(here,body)
        here['binding'] = (role,depth,effect,owner,ctx,body)
        nxt = fi+1
        action = False
        for site in here['sites']:
            pc,op = int(site[2]),int(site[3],16)
            failed = site[4]=='-'
            if op==0:
                if role!='Main' or effect or depth:
                    assert failed and 'ActDisabled' in tr['stop']
                action=True
                continue
            if op in (6,7) and effect==2:
                assert failed and 'ActDisabled' in tr['stop']
            if op==8 and effect==2:
                assert failed and 'InstDisabled' in tr['stop']
            if op==9 and body[pc+1]==0x51 and effect:
                assert failed and 'InstDisabled' in tr['stop']
            if op in (0x90,0x91,0x92,0x93,0x96) and effect:
                assert failed and 'InstDisabled' in tr['stop']
            if op not in SHORT and op!=19:
                continue
            # RNT's AFTER path has two Payable siblings before the
            # suspended Main requests its only ordinary call.
            if action:
                assert topic=='RNT' and role=='Main' and nxt==fi+1
                for index in (nxt,nxt+1):
                    assert frames[index]['arg'].startswith('Tuple(')
                    nested = code(C[3])[2][65]
                    check_frame(frames[index],nested)
                    frames[index]['binding'] = ('Abst',1,0,C[3],C[3],nested)
                    assert all(int(s[1])<int(site[1]) for s in frames[index]['sites'])
                nxt += 2
            target,called,slot,tag = call(body,pc,effect)
            ban = None
            if role=='Abst' and target==4:
                ban = 'CallInAbst'
            elif role=='Main' and depth==0 and not called and target not in (4,6):
                ban = 'CallOtherInMain'
            elif role=='Script' and not called and target not in (5,6):
                ban = 'CallOtherInP2sh'
            elif called<effect:
                ban = 'CallInPure' if effect==2 else 'CallLocInView'
            elif depth+1>=32:
                ban = 'OutOfCallDepth'
            name = ('This','Self','Upper','Super','Ext','Use','Code')[target]
            binding = f'{tr["slot"]}.{site[1]} {name}.{"EVP"[called]}'
            if ban:
                assert failed and ban in tr['stop'] and nxt==len(frames), (ban,tr['stop'])
                paths.append(binding+'!'+ban)
                continue
            if k=='CALL-031':
                assert failed and 'CastBeFnArgvFail' in tr['stop']
                assert not any(e[0]=='read' and e[1].startswith(('ca','c9')) for e in tr['events'])
                paths.append(binding+'!shape')
                continue
            anchor = ctx if target==0 else owner if target<4 else libs[slot]
            context = anchor if target==4 else ctx
            choices = [anchor] if target!=3 else []
            if target in (0,2,3,4):
                choices.extend(code(anchor)[0])
            provider = next((a for a in choices if tag in code(a)[3]),None)
            if provider is None:
                assert failed and 'CallNotExist' in tr['stop'] and nxt==len(frames)
                paths.append(binding+'!lookup')
                continue
            external,_,callee = code(provider)[3][tag]
            binding += f' {label(provider)}/{label(context)}.{tag}'
            if target==4 and called==0 and not external:
                assert failed and 'CallNotExternal' in tr['stop'] and nxt==len(frames)
                paths.append(binding+'!visibility')
                continue
            if topic=='CAP':
                # Only CAP's fixed 20/21-byte IR expression. Its generated
                # function has no host calls and is one byte shorter.
                count = 13 if n==26 else 12
                assert callee==bytes((0xee,0xf3,0,count+2,0xf9,0,0x24))+bytes([0xfe])*count+bytes([0x25])
                if not failed:
                    assert frames[nxt]['length']==len(callee)-1
                    assert not frames[nxt]['sites'] and frames[nxt]['result']=='U8(0)'
                    frames[nxt]['binding'] = (role,depth+1,called,provider,context,b'')
                    visited.add(nxt)
                    nxt+=1
                if failed:
                    gate, = [name for name in ('OutOfGas','OutOfLoadContract') if name in tr['stop']]
                paths.append(binding+('!'+gate if failed else ' IR'))
                continue
            if failed and (nxt==len(frames) or not match(frames[nxt],callee)):
                gate, = [name for name in ('OutOfGas','OutOfLoadContract','CallArgvTypeFail') if name in tr['stop']]
                paths.append(binding+'!'+gate)
                continue
            assert nxt<len(frames) and match(frames[nxt],callee), (binding,nxt)
            if target==6:
                assert failed
            paths.append(binding)
            nxt = walk(nxt,callee,role,called,depth+1,provider,context,code(provider)[1])
        return nxt

    for i,f in enumerate(frames):
        if i in visited:
            continue
        if f['arg']=='':
            while mains and not match(f,mains[0]):
                mains.pop(0)
            if mains:
                walk(i,mains.pop(0),'Main',0,0,None,'M',tr['tx']['addresses'])
            continue
        if scripts and 'items: [Bytes(' in f['arg'] and match(f,scripts[0][1]):
            refs,body = scripts[0]
            walk(i,body,'Script',0,0,None,'S',refs)
            continue
        if approval and i==0:
            m = re.fullmatch(r'\d+@(\d+)\.\d+>\d+ ([GJ]).*',approval)
            addr = C[int(m[1])]
            sig = 1 if m[2]=='G' else 2
        elif topic=='CODE' and deployment:
            addr,sig = C[1],0
        elif topic=='CALL' and n in (47,48,49,50):
            addr,sig = (C[5],56) if n==47 and i==1 else (C[4],66)
        elif topic=='ENV' and n in (38,39,40,41):
            addr,sig = (C[3],58) if n!=41 and i==1 else (C[2],68)
        elif k=='ENV-042':
            addr,sig = [(C[3],58),(C[2],68),(C[2],58),(C[2],50),(C[3],50)][i]
        elif topic=='NUM':
            addr, = editions(state)
            sig = 65
        elif topic in ('PRV','FUS','MAP','RQA','RNT','LNK','ALS'):
            addr = C[dict(PRV=4,FUS=3,MAP=3,RQA=2,RNT=4,LNK=5,ALS=2)[topic]]
            sig = 50 if f['arg']=='Nil' else 65
        elif topic=='CLM':
            addr,sig = (C[1],68) if tr['tx']['actions'][0].startswith('0011') else (
                C[2],50 if f['arg']=='Nil' else 65)
        else:
            continue
        selected = next((a for a in (addr,*code(addr)[0]) if sig in code(a)[2]),None)
        if selected and match(f,code(selected)[2][sig]):
            walk(i,code(selected)[2][sig],'Abst',0,1,selected,addr,code(selected)[1])
    return paths


def ir_route(k,row,tr):
    frames = tr['frames']
    calls = [(j,s) for j,f in enumerate(frames) for s in f['sites'] if 18<=int(s[3],16)<=28]
    if not calls:
        return []
    topic,n = k.split('-')
    n = int(n)
    signed = ''.join(tr['tx']['actions'])
    prior = tr['prior']
    results = []
    for seq,(j,s) in enumerate(calls):
        caller = frames[j]
        op = int(s[3],16)
        pc = int(s[2])
        label = f'{tr["slot"]}.{s[1]} '
        if topic in ('ENT','XIT'):
            assert len(calls)==1 and len(frames)==2 and j==0
            form = row['sequence'].split()[0]
            method = dict(DATA='002c0000000000092814010000000142ef',
                          TAIL='002c0000000000082528120100000001',
                          PASS='002c00000000000828140100000001ee')[form]
            assert method in signed
            check_frame(caller,bytes.fromhex(method[16:]))
            tail = form=='TAIL'
            assert s[4]==('-' if tail else '+')
            idx = 1 if topic=='ENT' else 2
            assert tr['tx']['addresses'][1]==C[idx]
            external,_,callee = image(prior['c9'+C[idx]])[3][1]
            assert external
            if topic=='ENT':
                assert row['sequence']==form+' with raw IR '+callee.hex()
                val = row['features'].split('|')[-1]
                typed = dict(F='Bool(false)',T='Bool(true)',U0='U8(0)',U1='U8(1)')[val]
            else:
                val,typed = [('2a','Bool(true)'),('25','U8(1)'),
                             ('220100','Bytes([0])'),('220101','Bytes([1])')][(n-35)//8 if n<60 else 3]
                head = 'f0000622016b200796eef30002f20001'
                body = head+('f10002' if n<60 else '')+'f42af901'+val+('fe2528' if n<60 else 'fe28')
                assert callee.hex()==body
            child = frames[1]
            assert child['arg']==('U8(1),Nil' if tail else 'Nil')
            assert child['result']==typed
            assert caller['result']==dict(DATA='Nil',TAIL='-',PASS=typed)[form]
            results.append(label+('Code.E 1/M.1' if tail else f'Ext.E {idx}/{idx}.1')+' IR '+form)
            continue
        assert topic=='IR'
        if 22<=n<=25:
            selector = seq+1
            assert selector==1 or (selector==2 and n==25)
            assert tr['tx']['addresses'][1]==C[2]
            assert pc==1 and op==20 and s[4]=='+'
            wire = '002c000000010009eb14010000000128ef' if n==22 else (
                '002c000000010008ee14010000000'+str(selector)+'28')
            assert wire in signed and caller['length']==len(wire)//2-8
            external,_,callee = image(prior['c9'+C[2]])[3][selector]
            assert external
            value,typed = [('2a','Bool(true)'),('2a','Bool(true)'),
                           ('25','U8(1)'),('2b','Bool(false)')][n-22]
            assert callee.hex()==('f0000a22016b20079625200790eef30002f20002f901'+value+'ed24'
                                  if selector==1 else 'eb389722016bee2b')
            assert frames[j+1]['arg']=='Nil' and frames[j+1]['result']==typed
            assert caller['result']==('Nil' if n==22 else typed)
            results.append(label+f'Ext.E 2/2.{selector} IR')
        elif 26<=n<=29:
            assert len(calls)==1 and j==0 and pc==11
            _,links,hooks,_ = image(tr['after']['c9'+C[2]])
            assert links==(C[1],)
            hook = hooks[0 if n==29 else 65]
            assert op==(21 if n==28 else 23)
            prefix = 'f0000a22016b20079625200790eef30002'
            call = s[3]+'000000000128'
            assert hook.hex()==prefix+('f900'+call+'2b' if n==29 else 'f20002f901'+call+'ed24')
            if n==28:
                assert s[4]=='-' and len(frames)==1 and 'CallInAbst' in tr['stop']
                results.append(label+'Ext.V!CallInAbst')
            else:
                assert s[4]=='+' and len(frames)==2
                callee = image(prior['c9'+C[1]])[3][1][2]
                assert callee.hex()=='eef30002f900'+('2b' if n==26 else '2a')+'24'
                assert frames[1]['arg']=='Nil'
                assert caller['result']==frames[1]['result']==('Bool(false)' if n==26 else 'Bool(true)')
                results.append(label+'Use.P 1/2.1 IR')
        else:
            assert n in (31,32,33,36) and len(calls)==(2 if n in (32,33) else 4)
            assert tr['tx']['addresses'][1]==C[1]
            methods = image(prior['c9'+C[1]])[3]
            assert methods[2][0] and methods[2][2].hex()=='f000047f017c00eef30002f9001c00000001802200'
            assert not methods[1][0] and methods[1][2].startswith(b'HCF1')
            assert s[4]==('-' if n in (32,33) else '+')
            width = 18 if n==32 else 17
            wire = '002c0000000100'+f'{9+width:02x}'+'ee14010000000222'+f'{width:02x}'+'00'*width
            assert signed.count(wire)==len(calls)//2
            if seq%2:
                assert op==28 and pc==5 and caller['arg']==f'Bytes({[0]*width})'
                results.append(label+'Self.P 1/1.1 RV64')
            else:
                assert op==20 and pc==width+2 and caller['arg']==''
                assert frames[j+1]['result']==caller['result']
                results.append(label+'Ext.E 1/1.2 IR')
    return results


def evidence_table(k,target,witness,i):
    dst = dict(writes=[])
    writers = {name:lambda *args: None for name in ('transactions','checkpoints','balances','events')}
    writers['writes'] = lambda *args: dst['writes'].append(args[3:])
    observations = json.loads(witness.data['notes'][i][9:])
    witnesses.observe(k,i,target,observations,writers)
    return dst


def storage(k,row,target,traces,table):
    """Compare diagnostic instructions to visible changes with a predicted context."""
    topic = k.split('-')[0]
    visible = {key[2:]:status(raw) for key,raw in opening(target).items() if key.startswith('ce')}
    counts = Counter()
    events = []
    grants = []
    for tr in traces:
        sites = []
        for j,frame in enumerate(tr['frames']):
            if topic in DYNAMIC:
                assert 'binding' in frame
                role,depth,effect,owner,ctx,body = frame['binding']
            else:
                # The IR programs write in C or A. After a successful
                # authorization the XIT recipient D writes its own marker.
                recipient = topic=='XIT' and row['sequence'].split()[0] in ('LOCK','PERMIT') and j==2
                role,depth,effect,ctx,body = 'IR',0,0,C[3 if recipient else 2],b''
            for s in frame['sites']:
                sites.append((int(s[1]),s,role,depth,effect,ctx,body))
        local = defaultdict(set)
        marks = Counter()
        for pos,s,role,depth,effect,ctx,body in sorted(sites):
            op = int(s[3],16)
            if role!='IR' and op in (0,6,7,8,9,10):
                pc = int(s[2])
                raw = body[pc:pc+2]
                assert len(raw)==2
                grants.append(f'{tr["slot"]}.{pos} {role[0]}{depth}{"EVP"[effect]}@{label(ctx)} {raw.hex()}{s[4]}')
            if s[4]!='+':
                continue
            if op in (144,145,146,147):
                counts['logs']+=1
            if op==150:
                cell,value = contract_traces.status_write(s[5])
                counts['sput']+=1
                assert ctx.startswith('01') and effect==0
                local[ctx].add(value)
                marks[ctx,cell,value]+=1
            if op==151 and role!='IR':
                assert ctx and effect!=2
                assert s[5]=='Nil' or s[5] in local[ctx] or s[5] in visible.get(ctx,{}).values()
                counts['sget_owner']+=1
        for addr,cell,value,fate in contract_traces.touched_status(table,tr['slot']):
            key = (addr,cell,value)
            assert marks[key]>0, (tr['slot'],key,marks)
            marks[key]-=1
            counts['overlay']+=1
            counts[fate]+=1
            counts['owner']+=1
        for s,_,_,_,key,_,_,_,after,fate,_ in table['writes']:
            if s==tr['slot'] and key.startswith('ce') and fate in ('frozen','unpublished'):
                visible[key[2:]]=status(after)
        counts['no_change_record']+=sum(marks.values())
    first,end = opening(target),close(target)
    for key in sorted(delta(first,end)):
        if key.startswith('ce'):
            old,new = status(first.get(key)),status(end.get(key))
            assert target['outcome']=='ACCEPT' and new==visible[key[2:]]
            events.extend(f'{label(key[2:])}.{cell} {old.get(cell,"absent")}>{new.get(cell,"absent")}'
                          for cell in sorted(delta(old,new)))
    counts['durable']=len(events)
    assert counts['sput']==counts['no_change_record']+counts['overlay']
    assert counts['overlay']==counts['frozen']+counts['unpublished']+counts['reverted']
    return counts,events,grants


def family_origins(folder,extra):
    links = dict(MAP='status-space', PRV='provider-switch', CLM='claims', RCL='recall-meter')
    rows = {key:(t,dict(observe=key,pre=d.get('profile','')))
            for t,name in links.items() for key,d in table(name).items()}
    counts = Counter()
    found = set()
    for line,data,_ in journal(source(folder,'semantic_contracts'),only=rows):
        src = Record(line,data,'')
        assert src.key not in found
        found.add(src.key)
        topic,row = rows[src.key]
        origin = extra['ORIGIN.'+topic+'.'+shared_id(topic,row)]
        counts[origin.key]+=1
        if topic=='RCL':
            spec = table('recall-meter')[src.key]
            assert len(src.seq)==1+(spec['lo']!=spec['hi'])
            for b in src.seq:
                projected(topic,row,src,origin,origin.seq[:1],[b])
                assert b['outcome']==spec['decision']
        else:
            spec = table(links[topic])[src.key]
            assert len(src.seq)==int(spec['blocks'])+(spec['decision']=='REJECT')
            assert src.seq[-1]['outcome']==spec['decision']
            projected(topic,row,src,origin,origin.seq,src.seq)
            for prev,nxt in zip(src.seq,src.seq[1:]):
                bind(prev,nxt)
    assert found==rows.keys()
    return counts


def limits(k,status,projection,graph,trace,updates,paths,counts,grants):
    topic = k.split('-')[0]
    flags = {}

    def add(flag,text):
        flags[flag] = text

    if k == 'IR-015' and status == 'MATCH':
        add('precedence', 'Exit to the body length fails with 206 before the terminal check for 205.')
    elif k in CONTROL:
        add('exception',CONTROL[k])
    if status=='BLOCKED':
        assert projection=='seeded D/E'
        add('inheritance','D/E require injected records. The signed control uses a locked L without revision history.')
    if projection=='SAT':
        add('SAT','Four 100 SAT positions were funded directly after deployment.')
    if projection=='asset opening':
        add('issuance','Serial 1025 and the named holdings were inserted after deployment.')
    if k in ('ENV-008','ENV-016','ENV-018','ENV-020','ENV-021','ENV-022'):
        add('issuance','The opening directly supplies asset 1025 and its holdings.')
    if k=='ENV-016' or ('ENV-023'<=k<='ENV-031' and topic=='ENV'):
        add('ownership','Mint metadata comes from the recorded smelts. Current owners and inscriptions are fixture assignments.')
    if graph.endswith('alternate order)'):
        add('order','The primary prefix reaches the same service state through a different operation order.')
    if trace['marker']=='STATIC':
        add('eligibility','Static action topology stops the signed candidate before VM entry.')
    if any('same-body' in s for s in updates):
        add('indistinguishable','Old Change and Append have identical bodies. The trace cannot distinguish the approval selector.')
    if any('same-sites' in s for s in updates):
        add('same sites','Both approval bodies fit the recorded opcodes and length. Other observations may distinguish them.')
    if any('pre-hook' in s for s in updates):
        add('admission','This edit stops before approval. It gives no evidence of the proposed hook running.')
    if any('missing' in s for s in updates):
        add('approval absent','The selected old approval is missing. No later candidate code runs for that edit.')
    if any('failed' in s for s in updates):
        add('approval stopped','The old approval starts but this transaction leaves the old record in place.')
    if any('installed' in s for s in updates) and trace['outcome']=='REJECT':
        add('staged edit','An earlier edit is visible in the candidate and disappears on whole-block rejection.')
    if any('shadow' in s for s in updates):
        add('shadow','A new local selector masks an inherited method. Approval follows Change under the old method set.')
    if any('!OutOfGas' in s or '!OutOfLoadContract' in s for s in paths):
        add('budget','Resource failure precedes a callee frame. The predicted target is a lookup candidate only.')
    if any('!CallArgvTypeFail' in s or '!visibility' in s for s in paths):
        add('entry denied','A selected method can fail access or conversion without executing its body.')
    if any('!CallInAbst' in s or '!CallOtherIn' in s or '!CallLocInView' in s or '!CallInPure' in s for s in paths):
        add('call gate','An entry or effect restriction stops the site before the proposed child can run.')
    if any('!lookup' in s for s in paths):
        add('missing selector','The lookup has no implementation in its search domain. A callee body is never entered there.')
    if topic=='ENV' and grants:
        add('host data','Host opcodes and their resumption are archived. Individual query results rely on Rust assertions.')
    if k=='ENV-042':
        add('deferred','The two deferred bodies coincide. Their context order relies on the query assertions.')
    if topic=='ALS' or k in ('CALL-036','CALL-037','CALL-038'):
        add('alias','Observed values separate copy and sharing. The archive has no object identity trace.')
    if topic in ('RNT','CLM','MAP','PRV','FUS') and any('0901+' in s for s in grants):
        add('queue','Registration returned. Exact private queue membership at each savepoint is inferred.')
    if topic in ('RCL','CAP') and paths:
        add('cache','Charges and call sites are observed. Private cache contents are inferred.')
    if k in ('IR-031','IR-032','IR-033','IR-036'):
        add('kernel','The wrapper site is visible. There is no per-instruction guest trace in the block.')
    if counts['logs']:
        add('logs','Completed log sites include attempts. Full surviving payloads are absent here.')
    if counts['no_change_record']:
        add('private write','Some SPUTs have no separate changed cell. Same values, coalescing and private rollback can coincide.')
    if counts['reverted'] or counts['unpublished']:
        add('transient','The overlay contains changed cells that never publish.')
    if trace['next_candidate']=='AUDIT_ACCOUNT':
        add('probe','The primary follow-up adds a sponsor. Exact-tip probes are separate records.')
    if trace['next_candidate'] in ('MODIFIED_BALANCE','ADDED_BALANCE','ALTERNATE_SETUP'):
        add('sibling','A later control changes the opening balance or image set.')
    if not flags:
        if any(' Code.' in s for s in paths):
            add('replacement','The replaced caller does not resume. Workspace reuse is inferred from behavior.')
        elif paths:
            add('dispatch','Owner and context are inferred from links and matched frames. Internal search visits are hidden.')
        elif projection=='funded':
            add('funding','A fixture balance adjustment follows the signed deployment.')
        else:
            add('direct','No further row-specific limitation identified in this audit.')
    return ' | '.join(flags),' '.join(flags.values())


def check(k,row,base,witness,main,extra,cases,block_stats):
    topic = k.split('-')[0]
    stat = base.data['status']
    trace = contract_traces.verify(k,base.data,witness.data,block_stats,cases)
    contract_traces.compare_fields(k,row,base.seq,trace['block'])
    counts = Counter()
    paths,edits,grants,cells,keys,trail,deploy = [],[],[],[],[],[],[]
    graph = ''
    origin = None
    projection = 'draft'
    if k not in LOCAL:
        i = trace['block']
        target = base.seq[i]
        origin,deploy,trail = rootseq(k,row,base,i,main,extra)
        projection,keys = projected(topic,row,base,origin,deploy,trail)
        for a,b in zip(trail,trail[1:]):
            bind(a,b)
        if topic in GRAPHS:
            graph = check_graph(topic,row,trail,main)
        if topic=='RCL':
            recall_origin(origin,base,trail,editions(opening(target)))
        traces = focal_observations(base,witness,i)
        for tr in traces:
            hooks = [edit(code,tr) for code in tr['tx']['actions'] if code.startswith('0029')]
            assert len(hooks)<=1
            edits.extend(hooks)
            decoded = route(k,tr,hooks[0] if hooks else '') if topic in DYNAMIC else ir_route(k,row,tr)
            actual = [int(s[1]) for frame in tr['frames'] for s in frame['sites']
                      if 18<=int(s[3],16)<=28]
            assert sorted(actual)==[int(x.split()[0].split('.')[1]) for x in decoded]
            paths.extend(decoded)
        counts,cells,grants = storage(k,row,target,traces,evidence_table(k,target,witness,i))
        assert (counts['logs'],counts['sput'],counts['overlay'],counts['frozen'])==(
            trace['log_sites'],trace['status_writes'],trace['overlay_cells'],trace['retained_cells'])
        if stat=='BLOCKED':
            assert topic=='RCL'
    scope,reason = limits(k,stat,projection,graph,trace,edits,paths,counts,grants)
    return dict(id=k,scope=scope,reason=reason,status=stat,reach=row['reach'],decision=row['decision'],
                actual=trace['outcome'],source_line=base.line,source_sha256=base.sha,
                witness_line=witness.line,witness_sha256=witness.sha,focal=trace['block'],
                origin=origin.key if deploy else '',origin_line=origin.line if deploy else '',
                origin_sha256=origin.sha if deploy else '',deployment=deploy[-1]['hash'] if deploy else '',
                adjustment=projection,keys=' '.join(keys),graph=graph,signed_prefix=max(len(trail)-1,0),
                edits=len(edits),approvals=' | '.join(edits),calls=len(paths),dispatch=' | '.join(paths),
                hosts=len(grants),extensions=' | '.join(grants),sput=counts['sput'],overlay=counts['overlay'],
                owner_checked=counts['owner'],no_change_record=counts['no_change_record'],
                reverted=counts['reverted'],unpublished=counts['unpublished'],frozen=counts['frozen'],
                durable=counts['durable'],changes=' | '.join(cells),sget_owner=counts['sget_owner'],
                logs=counts['logs'],next_candidate=trace['next_candidate'])


def run(folder,out):
    topics = set(contracts.TOPICS.split())
    cases = {k:r for k,r in by_id('catalog/cases').items() if k.split('-')[0] in topics}
    assert len(topics)==23 and len(cases)==1555
    nodes = set().union(*(set(table(g+'-nodes')) for g in GRAPHS.values()))
    main = load(source(folder,'semantic_contracts'),cases.keys()|nodes)
    extra = load(source(folder/'origin','semantic_contracts'))
    for origin in extra.values():
        validate_origin(origin)
    aux = family_origins(folder,extra)
    seen = set(aux)
    evidence = {}
    stats = Counter()
    for line,r,raw in journal(source(folder,'semantic_witnesses'),only={'WITNESS.'+k for k in cases}):
        w = Record(line,r,sha256(raw).hexdigest())
        k = w.key.removeprefix('WITNESS.')
        assert k not in evidence
        try:
            evidence[k] = check(k,cases[k],main[k],w,main,extra,cases,stats)
        except Exception as exc:
            raise RuntimeError(f'{k} at source {main[k].line} and witness {line}') from exc
        if evidence[k]['origin'].startswith('ORIGIN.'):
            seen.add(evidence[k]['origin'])
    assert seen==extra.keys()
    assert evidence.keys()==cases.keys()
    tsv(out,[evidence[k] for k in cases])
    print('Shared origins',len(extra),'auxiliary histories',sum(aux.values()))
    print('Origin outcomes',dict(Counter(b['outcome'] for o in extra.values() for b in o.seq)))
    for attr in ('status','adjustment'):
        print(attr,dict(Counter(row[attr] for row in evidence.values())))
    print('Primary', {key:sum(row[key] for row in evidence.values()) for key in
          ('signed_prefix','edits','calls','hosts','sput','overlay','owner_checked','sget_owner',
           'no_change_record','frozen','unpublished','reverted','durable','logs')})


if __name__=='__main__':
    run(Path(sys.argv[1]),Path(sys.argv[2]))
