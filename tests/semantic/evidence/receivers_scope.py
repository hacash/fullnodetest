"""Trace receiver setup, custody, failure cut-offs and conditional evidence."""

from collections import Counter, defaultdict
from hashlib import sha256, sha3_256
from pathlib import Path
import json
import re
import sys

import receiver_cases as rc
import receivers_next as follow
import witnesses
from journals import block, contracts, journal, source, tsv

H = rc.H
REPLAY = {'TIL', 'RID', 'LIV', 'RSP', 'PIV', 'LMR', 'SGX'}
SHARED = {'PEN', 'ORD', 'TRI', 'GRT', 'HFL', 'LIF'}
TITLES = {'HOOK-005': 2, 'HOOK-006': 1, 'HOOK-015': 2, 'HOOK-021': 200}
SAT = {'HOOK-004': 70_000, 'HOOK-014': 9}


def opening(b):
    return dict(b['publication']['opening'])


def different(a, b):
    return sorted(k for k in set(a) | set(b) if a.get(k) != b.get(k))


def parent_hash(b):
    return b['wire'][22:86]


def width(b):
    return int(b['wire'][150:158], 16) - 1


def child(a, b):
    assert a['outcome'] == 'ACCEPT' and b['height'] == a['height'] + 1
    assert parent_hash(b) == a['hash'] and a['child'] == b['parent']
    assert a['publication']['after'] == b['publication']['before']


def planned(c):
    """Expected regular tx counts in each block, including any skipped tail."""
    t, seq = c.topic, c.row['sequence']
    if t in {'LIF', 'RID'} or c.key in {'CBK-007','CBK-008','CBK-009'}:
        return [part.count(' / ') + 1 for part in seq.split(' // ')]
    if t in {'HFL', 'SGX'}:
        order, cuts = seq.split()[:2]
        assert sorted(order) == list('ABC') and len(cuts) == 2
    elif t == 'RSP':
        cuts = seq.split()[-1]
        assert cuts in ('C','J')
    elif t in {'SET', 'MND'}:
        cuts = seq.split()[-1]
        assert len(cuts) == (3 if t == 'SET' else 2) and not set(cuts) - set('01')
        cuts = cuts.replace('1','C').replace('0','J')
    elif t == 'TAG':
        cuts = 'C' if 'cut 1' in seq else 'J'
    elif t == 'LCK':
        return {'ONE':[1], 'TWO':[2], 'CUT':[1,1]}[seq.split()[-1]]
    elif c.key in {'HOOK-018','INT-046'}:
        return [2]
    else:
        return [1]
    groups = [1]
    for cut in cuts:
        if cut == 'C':
            groups.append(1)
        else:
            assert cut == 'J'
            groups[-1] += 1
    return groups


def envelope(c):
    schedule = planned(c)
    submitted = list(map(width, c.blocks))
    assert submitted == schedule[:len(submitted)]
    assert not c.ok or submitted == schedule
    local = [len(item[1]) for item in c.meters]
    assert local[:-1] == submitted[:-1]
    assert 0 <= local[-1] <= submitted[-1]
    assert bool(local[-1]) == (c.topic != 'SIG' or c.n > 10)
    if c.ok:
        assert local == submitted
    elif local[-1]:
        assert c.meters[-1][1][-1][1] != 'None'
        assert all(exit_ == 'None' for _, exit_ in c.meters[-1][1][:-1])
    else:
        assert c.topic == 'SIG' and 'sign' in c.final['error'].lower()
    return schedule, submitted, local


def by_prefix(state, prefix):
    return {k[len(prefix):]: v for k, v in state.items() if k.startswith(prefix)}


def assets(state):
    balances = {}
    for address, raw in by_prefix(state, '0b').items():
        reader = rc.Reader(bytes.fromhex(raw))
        balances[address] = reader.balance()
        reader.finished()
    return balances


def check_titles(state, balances, n, obs):
    """Check the supplied title fixture independently of candidate deltas."""
    titles = by_prefix(state, '0d')
    names = by_prefix(state, '0e')
    smelts = by_prefix(state, '0f')
    index = by_prefix(state, '10')
    assert len(names) == len(titles) == n
    assert set(names.values()) == set(smelts) == set(titles)
    owners = defaultdict(list)
    for number in range(1, n+1):
        key = f'{number:06x}'
        name = names[key]
        assert re.fullmatch(rb'[WTYUIAHXVMEKBSZN]{6}', bytes.fromhex(name))
        assert smelts[name].startswith(name + key + f'{5*number:010x}')
        title = titles[name]
        assert title[:2] == '01'
        address = title[2:44]
        owners[address].append(name)
        if obs and number == 1:
            assert title[44:] == '00000c35000200016100026263'
        else:
            assert title[44:] == '00'*6
    assert set(index) == set(owners)
    for address, items in owners.items():
        assert index[address] == f'{6*len(items):08x}' + ''.join(items)
    assert {k: v['HACD'] for k, v in balances.items() if v['HACD']} == {
        k: len(v) for k, v in owners.items()
    }


def check_serials(c, state, balances):
    minted = {}
    for key, raw in by_prefix(state, '11').items():
        serial = rc.Reader(bytes.fromhex(key))
        meta = rc.Reader(bytes.fromhex(raw))
        number = serial.folded()
        assert number == meta.folded()
        serial.finished()
        supply = meta.folded()
        assert meta.number(1) == 0
        issuer = meta.take(21).hex()
        assert issuer in balances
        assert meta.take(9) == b'\x02TK\x05Token'
        meta.finished()
        minted[number] = supply
    expected = {}
    if c.topic == 'DMC':
        expected[1025] = 2
    if c.key in {'HOOK-007','HOOK-009','HOOK-016','HOOK-027','HOOK-028'}:
        expected[1025] = 9
    if c.key == 'HOOK-007':
        expected[1026] = 4
    assert minted == expected
    totals = Counter()
    for wallet in balances.values():
        totals.update({n: qty for n, qty in wallet.items() if isinstance(n, int)})
    assert totals == expected
    return ','.join(f'{n}={q}' for n,q in sorted(expected.items())) or '-'


def images(state, owner):
    deployed = by_prefix(state, 'c9')
    editions = by_prefix(state, 'ca')
    assert set(editions) == set(deployed)
    assert set(deployed) == {rc.contract(owner, i+1) for i in range(len(deployed))}
    for address, code in deployed.items():
        raw = bytes.fromhex(code)
        assert editions[address] == code[2:6] + f'{len(raw):08x}' + sha3_256(raw).hexdigest()
    assert set(by_prefix(state, 'ce')) <= set(deployed)
    return len(deployed)


def funding(c, setup, current):
    """Enumerate every directly assigned input at the setup boundary."""
    baseline = rc.close(setup)
    changed = different(baseline, current)
    extra = {k[:2] for k in changed if not k.startswith('0b')}
    assert extra == ({'0d','0e','0f','10'} if c.key in TITLES else set())
    wallets = [k[2:] for k in changed if k.startswith('0b')]
    assert c.p in wallets
    baseline_accounts = assets(baseline)
    current_accounts = assets(current)
    hac = {}
    for wallet in wallets:
        before = baseline_accounts.get(wallet, {})
        after = current_accounts[wallet]
        for symbol in set(before) | set(after):
            if symbol == 'HAC':
                a, b = rc.amount(before.get('HAC',0)), rc.amount(after.get('HAC',0))
                if a != b:
                    hac[wallet] = b
            elif before.get(symbol,0) != after.get(symbol,0):
                assert before.get(symbol,0) == 0
                if symbol == 'SAT':
                    assert after[symbol] == SAT[c.key]
                else:
                    assert symbol == 'HACD' and after[symbol] == TITLES[c.key]
    assert hac[c.p] == rc.balance(current, c.p)
    others = [(k[:2],q) for k,q in hac.items() if k != c.p]
    expected = {
        'HFL': [('00',4_000_000)],
        'SIG': [('00',9*rc.HAC)],
        'INT': [(v,100*rc.HAC) for v in ('00','01','01','01','05')],
    }.get(c.topic, [])
    assert sorted(others) == expected
    return ','.join(k+'='+str(v) for k,v in hac.items())


def deployment(c, setup):
    """The setup parent cannot supply pre-existing code, status or tokens."""
    assert setup['height'] == H-1 and setup['outcome'] == 'ACCEPT'
    start = opening(setup)
    assert {key[:2] for key in start} == {'0b','5f'}
    assert all(not q for a in assets(start).values() for s,q in a.items() if s != 'HAC')
    end = rc.close(setup)
    deployed = images(end, c.p)
    assert width(setup) >= deployed
    # Every code image and edition was absent before the accepted block.
    # Confirm the actual image bytes and asset metadata in the signed wire.
    for prefix in ('c9','11'):
        for raw in by_prefix(end,prefix).values():
            assert raw in setup['wire'][262:]
    return deployed


def replay(c, r):
    """Check the full signed second execution on the deployed receiver."""
    assert r['id'] == 'ORIGIN.'+c.key and c.blocks[0]['height'] == H
    setup, *history = r['blocks']
    assert deployment(c, setup) == 1
    assert width(setup) == (2 if c.topic == 'LIV' else 3)
    assert r['notes'][0] == 'ROOT ' + setup['publication']['after']
    if c.ok:
        assert not r['notes'][1:]
    else:
        stop, = r['notes'][1:]
        assert stop.startswith('STOP ') and 'msg: ' + json.dumps(stop[5:],ensure_ascii=False) + ',' in c.final['error']
    base = rc.close(setup)
    # Allow setup-only keys carried forward unchanged. The extra accounts are
    # the setup author and grant signer. They cannot be business principals.
    extras = {k: v for k,v in base.items() if k.startswith(('0a','0b')) and k not in c.initial}
    assert sum(k.startswith('0b') for k in extras) == 2
    assert sum(k.startswith('0a') for k in extras) == width(setup)
    assert '0b'+setup['wire'][180:222] in extras
    previous = setup
    for earlier, new in zip(c.blocks,history,strict=True):
        child(previous,new)
        previous = new
        # The fork has a different parent hash and resulting block hash.
        assert earlier['wire'][:22] == new['wire'][:22]
        assert earlier['wire'][86:] == new['wire'][86:]
        assert earlier['height'] == new['height']
        for field in ('outcome','error','gas'):
            assert earlier.get(field) == new.get(field)
        assert earlier.get('receipts','')[66:] == new.get('receipts','')[66:]
        for a,b in [(opening(earlier),opening(new)), (rc.close(earlier),rc.close(new))]:
            assert all(k not in a and b[k] == value for k,value in extras.items())
            delta = set(different(a,b)) - extras.keys()
            assert all(k in {'01','12','5f6861632e7265636f6e63696c65'} for k in delta), delta
    return setup


def path(c, available):
    """Recover persisted graph prefixes by content and snapshot, never by verdict."""
    now = c.blocks[0]
    edges = []
    while now['height'] > H:
        parents = available[parent_hash(now)]
        prev = [(key,i,b) for key,i,b in parents if b['child'] == now['parent']
                and b['publication']['after'] == now['publication']['before']]
        assert prev
        key,i,b = min(prev, key=lambda x: (x[0]!=c.key,x[0],x[1]))
        child(b,now)
        edges.append((key,i,b))
        now = b
    assert now['height'] == H
    assert not edges or c.topic in rc.receiver.GRAPH
    return now, edges[::-1]


def phase(c, first, available, original, origins, verified, stats):
    def verify(b):
        if id(b) not in verified:
            block(b,stats,full=True)
            verified.add(id(b))

    if c.topic in REPLAY:
        k = 'ORIGIN.'+c.key
        number, experiment = origins[k]
        for b in experiment['blocks']:
            verify(b)
        setup = replay(c,experiment)
        return k,number,0,setup,'deployment-replay','-'
    if c.topic == 'OBS' or c.key == 'HOOK-021':
        assert not available[parent_hash(first)]
        assert {key[:2] for key in opening(first)} == {'0b','0d','0e','0f','10','5f'}
        return '-',0,0,None,'title-fixture','-'
    candidates = available[parent_hash(first)]
    assert candidates and len({b['publication']['after'] for _,_,b in candidates}) == 1
    k,i,setup = min(candidates, key=lambda x:(x[0]!=c.key,x[0],x[1]))
    verify(setup)
    assert deployment(c,setup) == len(by_prefix(opening(first), 'c9'))
    assigned = funding(c,setup,opening(first))
    if c.topic in SHARED:
        assert k.startswith('ORIGIN.'+c.topic)
        number, r = origins[k]
        assert len(r['blocks']) == 1
        root = opening(first)
        if c.topic == 'HFL':
            # The fixture earns the wage allocation before selecting x.
            root['0b'+c.p] = rc.close(setup)['0b'+c.p]
        assert r['notes'] == ['ROOT '+contracts.state_digest(root)]
        how = 'shared-deployment'
    else:
        assert k in original
        number = original[k]
        how = 'recorded-setup'
    return k,number,i,setup,how,assigned


def limits(c, plan, submitted, local, extra):
    reasons = {}
    if c.topic == 'OBS':
        reasons['titles'] = 'Mint and inscription history supplied. Both titles, contents and owner indexes are checked.'
    elif c.key in TITLES:
        reasons['titles'] = 'The transferable diamond inventory and owner indexes are supplied without mint or acquisition histories.'
    elif c.key in SAT:
        reasons['sat'] = 'SAT endowment assigned directly. No Mainnet SAT funding history.'
    elif c.topic == 'INT':
        reasons['prefunded'] = 'Three contract balances of 100 HAC each are supplied after deployment without incoming transfer histories.'
    elif c.topic in REPLAY:
        reasons['deployment-replay'] = 'Original images supplied. Signed deployment and funding on a second parent preserve the business projection.'
    if c.key in {'HOOK-023','LIF-055','LIF-056','LIF-057'}:
        reasons['topology'] = 'The signed tree fails eligibility before the business body. The proposed inner operation does not run.'
    if c.key == 'HOOK-037':
        reasons['host-policy'] = 'Strict execution stops at ActDisabled. The proposed depth refusal requires the separate host model.'
    if not local[-1]:
        reasons['static'] = 'Static admission refused before any business transaction was metered.'
    elif local[-1] < submitted[-1]:
        reasons['unreached'] = 'Later transactions in the failed block are present in the envelope and have no execution evidence.'
    if plan != submitted:
        reasons['later-blocks'] = 'The first rejection ends this history before the remaining scheduled blocks.'
    if follow.selected(c.key):
        packet = extra[c.key]
        focal = packet['blocks'][0]
        assert focal['wire'] == c.final['wire']
        assert focal['publication'] == c.final['publication']
        if any(line.startswith('VIEWS ') for line in packet['notes']):
            reasons['getter'] = 'Additional private state reads use a different signed deployment with an exported getter.'
        elif c.topic == 'INT':
            reasons['transient'] = 'Fresh execution repeats a transaction-local observation. No persistent intent is asserted.'
    elif c.topic in {'INT','CBK','HOOK'}:
        mode = {'INT':rc.INT_PLAN, 'CBK':rc.CBK_PLAN, 'HOOK':rc.HOOK_PLAN}[c.topic][c.n]
        if 'S' in mode:
            reasons['alternate-setup'] = 'At least one control requires a new signed deployment with its own parent.'
    elif c.topic in {'PIV','LMR','RSP'}:
        b = c.record['blocks'][c.offsets[-1]+1]
        if b['publication']['before'] != c.blocks[0]['publication']['before']:
            reasons['alternate-opening'] = 'The named alternate varies its starting balance or program. It cannot serve as a same-parent control.'
    return '+'.join(reasons) or 'bound', ' '.join(reasons.values()) or '-'


def load(folder, rows, origin):
    originals = {}
    lines = {}
    digest = {}
    available = defaultdict(list)
    origins = {}
    extra = {}
    for line,r,raw in journal(source(folder,'semantic_receivers')):
        k = r['id']
        assert k not in lines and r['status'] == 'MATCH'
        lines[k] = line
        if k in rows:
            originals[k] = r
            digest[k] = sha256(raw).hexdigest()
        for i,b in enumerate(r['blocks']):
            # Only graph witnesses can supply business heights before a focal
            # candidate. Retain setup heights even under auxiliary IDs.
            if b['outcome'] == 'ACCEPT' and (
                    b['height'] == H-1 or k.split('-')[0] in rc.receiver.GRAPH and k in rows):
                available[b['hash']].append((k,i,b))
    assert set(originals) == set(rows)
    for line,r,_ in journal(source(origin,'semantic_receivers')):
        k = r['id']
        assert k.startswith('ORIGIN.') and k not in origins
        assert r['status'] == 'MATCH' and r['level'] == 'BLOCK'
        origins[k] = line,r
        if k[7:].split('.')[0] in SHARED:
            b, = r['blocks']
            assert b['height'] == H-1 and b['outcome'] == 'ACCEPT'
            available[b['hash']].append((k,0,b))
    for _,r,_ in journal(source(folder,'semantic_receivers_next')):
        k = r['id'].removeprefix('RNEXT.')
        assert r['status'] == 'MATCH' and k in rows and k not in extra
        extra[k] = r
    assert set(extra) == {k for k in rows if follow.selected(k)}
    return originals,lines,available,origins,extra,digest


def vector(seq):
    return '/'.join(map(str,seq))


def audit(c,line,available,lines,origins,extra,verified,stats):
    first,edges = path(c,available)
    for b in [p for _,_,p in edges] + c.blocks:
        if id(b) not in verified:
            block(b,stats,full=True)
            verified.add(id(b))
    for a,b in zip(c.blocks,c.blocks[1:]):
        child(a,b)
    pre = opening(first)
    balances = assets(pre)
    n_titles = 2 if c.topic == 'OBS' else TITLES.get(c.key,0)
    sat = sum(wallet['SAT'] for wallet in balances.values())
    assert sat == SAT.get(c.key,0)
    check_titles(pre,balances,n_titles,c.topic=='OBS')
    issued = check_serials(c,pre,balances)
    deployed = images(pre,c.p)
    src,number,i,setup,how,assigned = phase(c,first,available,lines,origins,verified,stats)
    plan,submitted,local = envelope(c)
    scope, reason = limits(c,plan,submitted,local,extra)
    next_id, next_line, checks = additional(c,setup,origins,stats)
    return dict(
        id=c.key, scope=scope, reason=reason, basis=c.row['basis'], reach=c.row['reach'],
        status=c.record['status'], decision=c.row['decision'], actual=c.final['outcome'],
        line=line, focal=c.offsets[-1], positions=vector(c.offsets), origin=how, setup_id=src,
        setup_line=number or '-', setup_offset=i if setup else '-',
        setup_hash=setup['hash'] if setup else '-', contracts=deployed,
        issued=issued, diamonds=n_titles, sat=sat, supplied_zhu=assigned,
        prior=','.join(f'{k}@{i}' for k,i,_ in edges) or '-',
        planned=vector(plan), submitted=vector(submitted), metered=vector(local),
        additional_id=next_id, additional_line=next_line, additional_checks=checks
    )


def run(folder, out, origin=None):
    rows = rc.catalog()
    data,lines,available,origins,extra,digest = load(folder,rows,origin or folder/'origin')
    verified = set()
    stats = Counter()
    results = []
    for k,row in rows.items():
        try:
            c = rc.Case(data[k],row)
            results.append(audit(c,lines[k],available,lines,origins,extra,verified,stats))
        except Exception as exc:
            raise ValueError((k,lines[k])) from exc
    for report in results:
        if report['id'].startswith('BND-'):
            row = rows[report['id']]
            target, expectation = re.search(
                r'Compare (BND-\d+) independently \(([^)]+)\)', row['next']).groups()
            other = rc.Case(data[target],rows[target])
            assert other.key != report['id']
            rc.compare_error(other)
            declaration = rc.aux(other,'bindings')
            if other.ok:
                n, letters = re.fullmatch(r'(\d+) HAC, ab=(..)',expectation).groups()
                assert other.bal(other.a(2)) == int(n)*rc.HAC
                assert [other.state(2)[k] for k in 'ab'] == [(8,ch.encode()) for ch in letters]
            else:
                assert declaration['stop'] == expectation
            report['additional_checks'] += ' compare '+target+' '+expectation
    used = {r['setup_id'] for r in results if r['setup_id'].startswith('ORIGIN.')}
    added = {r['additional_id'] for r in results} - {'-'}
    assert len(used) == 595 and len(added) == 216 and used | added == set(origins)
    assert len(results) == 2060 and len(origins) == 811
    assert stats['blocks'] == stats['reconstructed']
    print('Receiver setup origins',dict(Counter(r['origin'] for r in results)))
    print('Evidence scope',dict(sorted(Counter(tag for r in results for tag in r['scope'].split('+')).items())))
    print('Prior graph or drain paths',sum(r['prior'] != '-' for r in results))
    print('Checked block observations',dict(sorted(stats.items())))
    checkpoints(folder,rows,results,data,digest)
    tsv(out,results)


def guard(c, wrong):
    """Construct the exact BND or MND guard from the frozen binding."""
    body = bytearray([0x2a])
    if c.topic == 'BND':
        plan = rc.aux(c,'bindings')
        for i,k in enumerate('hurabhurab'):
            v = plan['A_'+k] if i<5 else '.'
            body.extend([0x22,1,ord(k),0x15,1+i//5,0,0,0,2])
            if v == '.':
                body.append(0x38)
            elif v in ('t','f'):
                body.extend([0x2a if v=='t' else 0x2b,0xa2])
            else:
                assert v in ('x','y','e')
                body.extend([0x22,1,ord(v),0xa2])
            if i == wrong:
                body.append(0xa8)
            body.append(0xa0)
        addresses = [c.p,c.a(2),c.a()]
        required = ''
        age = 1
    else:
        plan = rc.aux(c,'mandates')
        tags = {'unbooked':0,'O':1,'N':2,'closed':3}
        for i,k in enumerate(['x_probe','y_probe']):
            code = tags[plan[k]]
            if i == wrong:
                code = (code+1)%4
            body.extend([0x28,0x15,1,0,0,0,2+i,0x20,code,0xa2,0xa0])
        addresses = [c.p,c.a()]
        # These are the ordinary Y and Z public addresses of Roles::new().
        y = '00db7d519429ba8144ff56667b44d16d25cf9ace5c'
        z = '00e57c6b07ef9bec100ad49b268283b430c42428bb'
        required = '04140002'+y+z
        assert required in c.record['blocks'][c.offsets[-1]+1]['wire'][262:]
        age = 18
    body.extend([0xa8,0xee])
    prefix = bytes([3]) + (1_700_000_000-age).to_bytes(5,'big') + bytes([20+len(addresses)])
    prefix += bytes.fromhex(''.join(addresses)+'f40101'+('0002' if required else '0001')+required+'002c00000000')
    return prefix + len(body).to_bytes(2,'big') + body


def guard_probes(c, base, bs):
    q = 10 if c.topic == 'BND' else 2
    signatures = 1 if c.topic == 'BND' else 3
    assert len(bs) == q+1
    for wrong,b in enumerate(bs,-1):
        follow.linked(base,b)
        assert width(b) == 1
        raw = bytes.fromhex(b['wire'])[131:]
        assert raw[:-97*signatures-2] == guard(c,wrong) + signatures.to_bytes(2,'big')
        assert raw[-2:] == b'\x63\x00'
        assert (b['outcome']=='ACCEPT') == (wrong == -1)
        if wrong == -1:
            assert all(k.startswith(('01','0a','0b','12','5f')) for k,_,_ in b['changes'])
            for key,old,new in b['changes']:
                if key.startswith('0b') and old != new:
                    assert key[2:] in (c.miner,c.p)
        else:
            assert 'main call return error code 1' in b['error']
    return f'guard+{q}-controls'


# Literal continuation requests, including independent forks. Labels here
# distinguish controls beginning before the focal history from those following it.
BOOKINGS = {
    4: 'ROOT W M(abc)', 6:'TIP W M(acb)',
    8: 'TIP V(4,2,2)|ROOT W M(cab) // V(4,2,2)',
    9: 'TIP V(0,2,0) / W M(ab)', 10:'ROOT W M(abc)', 11:'ROOT W M(abc)',
    12:'TIP X|ROOT T // X', 15:'ROOT T[5]', 17:'ROOT U4 / T', 18:'TIP T',
    19:'TIP U6 / T', 20:'TIP W M(a) K[M(b),M(d)]', 21:'TIP U6 // W M(a) K[M(bb),M(d),M(b)]',
    22:'TIP U4 / W M(ab)', 26:'TIP T / V!(4,2,32)', 27:'TIP T+ / V!(4,2,23)',
    28:'TIP V(4,2,32)|ROOT T / V(4,2,32)', 30:'TIP X', 31:'TIP T / X', 32:'TIP T / X',
    33:'TIP Y', 34:'TIP W M(ab) / Y', 35:'TIP T', 36:'TIP Y // T', 41:'TIP X',
    42:'TIP U6 / T / X', 43:'TIP T', 44:'TIP X // T|TIP X // Z+ / T',
    47:'TIP T / V!(6,6,6)', 48:'TIP Z+ / T', 49:'TIP T', 50:'TIP X / T',
    51:'TIP V!(0,0,0)|TIP X', 53:'TIP W M(a) K[M(bc),M(d)]',
    54:'TIP W M(a) K[M(bc),M(d)]', 55:'TIP X', 56:'TIP U4 / T',
    57:'TIP W M(a) W K[M(bc),M(d)]', 58:'TIP W K[All[K[K[M(ab)]],H1],M(d)]',
    60:'TIP U6 / Ycap // T|TIP U6 / Ycap // X / T',
}
# Final sales and receipt where the request changes the initial ledger.
SALES = {
    4:(4,2,32),6:(4,2,23),9:(1,4,2),18:(4,2,32),19:(4,2,32),20:(1,2,2),
    22:(1,2,2),26:(4,2,32),27:(4,2,23),31:(4,2,32),32:(4,2,32),
    34:(1,2,2),35:(8,4,32),42:(9,8,32),43:(8,4,36),47:(6,6,6),
    48:(8,4,36),50:(8,4,36),53:(8,4,36),54:(8,4,32),56:(5,4,2),58:(5,4,6)
}
SECOND = {12:(4,2,32),44:(12,6,36),60:(8,4,36)}
STOPS = {
    (12,0):'.Change return error code 1', (21,0):'IntentAlreadyOpen',
    (36,0):'.Deferred return error code 1', (44,0):'.Deferred return error code 1',
    (49,0):'.Deferred return error code 1', (51,1):'.Change return error code 1',
    (57,0):'p2sh unlock already registered', (60,0):'.Deferred return error code 1'
}

def itinerary(c, n):
    if n == 3:
        return 'TIP V(4,2,2)|TIP V(4,2,23)'
    if n in BOOKINGS:
        return BOOKINGS[n]
    view, = re.findall(r'V!?\([\d,]+\)',c.row['next'])
    return 'TIP '+view


def booking_probes(c, primary, bs, r):
    seq = itinerary(c,c.n).split('|')
    assert [line[5:] for line in r['notes'] if line.startswith('NEXT ')] == seq
    counts = [json.loads(line[7:]) for line in r['notes'] if line.startswith('COUNTS ')]
    assert len(counts) == len(seq)
    if c.n in (10,11,15,17):
        assert counts == [{10:[1,3,3,3],11:[1,3,3,3],15:[4,6,6,2],17:[5,7,4,2]}[c.n]]
    available = iter(bs)
    reports = []
    for i,order in enumerate(seq):
        mode, acts = order.split(' ',1)
        start = c.initial if mode=='ROOT' else c.end
        previous = None if mode=='ROOT' else primary[-1]
        outcome = STOPS.get((c.n,i))
        groups = acts.split(' // ')
        for j,group in enumerate(groups):
            b = next(available)
            if previous is None:
                assert b['height'] == H and opening(b) == start
                assert parent_hash(b) == parent_hash(primary[0])
            else:
                follow.linked(previous,b)
            assert width(b) == group.count(' / ')+1
            assert rc.payer(b) == c.p
            if j == len(groups)-1 and outcome:
                assert b['outcome'] == 'REJECT' and outcome in b['error']
            else:
                assert b['outcome'] == 'ACCEPT'
            previous = b
        end = rc.close(previous)
        expected = tuple(rc.numbers(c.commit.split(']')[0].replace('Ø','0')))
        a,y,r = SECOND[c.n] if i and c.n in SECOND else SALES.get(c.n,expected)
        assert rc.balance(end,c.a(5)) == rc.HAC * a
        assert rc.balance(end,c.a(6)) == rc.HAC * y
        script, = rc.scripts(c)
        assert rc.balance(end,script) == rc.HAC * (32-a-y)
        assert rc.slots(end,c.a(5)) == {k:(2,v) for k,v in [('x',a),('r',r)] if v}
        assert rc.slots(end,c.a(6)) == ({'x':(2,y)} if y else {})
        pay = '-'
        if 'V(' in acts:
            value, = re.findall(r'V\(([\d,]+)\)',acts)
            # For 009 the extra booking occurs after the guarded read.
            prior = (0,2,0) if c.n==9 else (a,y,r)
            pay = 'C' if tuple(rc.numbers(value)) == prior else 'F'
            if c.n != 8:
                assert f'pays {pay}' in c.row['next']
        for actor,role,n in [('I','C',1),('O','F',2)]:
            party = rc.who(c,actor)
            assert rc.balance(end,party)-rc.balance(start,party) == n*(role == pay)
        reports.append(f'{mode} {acts} -> '+(outcome or 'ACCEPT')+f' [{a},{y},{r}] {pay}')
    assert not list(available)
    return ' | '.join(reports)


def additional(c, setup, origins, stats):
    if c.topic not in {'LIF','BND','MND'}:
        return '-','-','-'
    k = 'ORIGIN.NEXT.'+c.key
    line,r = origins[k]
    bs = r['blocks']
    for b in bs:
        block(b,stats,full=True)
    if c.topic != 'LIF':
        other, *bs = bs
        assert other['hash'] == setup['hash']
        assert other['publication'] == setup['publication']
        assert other['wire'] == setup['wire']
    primary = bs[:len(c.blocks)]
    bs = bs[len(c.blocks):]
    for x,y in zip(c.blocks,primary,strict=True):
        for key in ('wire','height','outcome','error','gas','receipts','publication'):
            assert x.get(key) == y.get(key), key
    if c.topic == 'LIF':
        summary = booking_probes(c,primary,bs,r)
    else:
        summary = guard_probes(c,primary[-1],bs)
    return k,line,summary


def checkpoints(folder,rows,results,originals,digest):
    """Bind the attempted length to the passive ledger checkpoints."""
    by_id = {r['id']:r for r in results}
    names = {'WITNESS.'+k for k in rows}
    sinks = {name: (lambda *args:None) for name in ('balances','events','writes','checkpoints','transactions')}
    seen = set()
    for number,packet,raw in journal(source(folder,'semantic_witnesses'),only=names):
        k = packet['id'].removeprefix('WITNESS.')
        assert packet['status'] == 'MATCH' and k not in seen
        seen.add(k)
        out = by_id[k]
        out.update(source_sha256=digest[k], witness_line=number, witness_sha256=sha256(raw).hexdigest())
        counts = Counter()
        attempted = []
        for i,length in zip(map(int,out['positions'].split('/')),map(int,out['metered'].split('/')),strict=True):
            b = originals[k]['blocks'][i]
            note = packet['notes'][i]
            assert note.startswith('OBSERVED ')
            observed = json.loads(note[9:])
            tally = witnesses.observe(k,i,b,observed,sinks)
            n = tally['attempts']-1
            assert n == max(1,length), (k,i,n,length)
            attempted.append(n)
            counts.update(tally)
        out.update(attempted=vector(attempted), unentered=int(out['submitted'].split('/')[-1])-n,
                   frozen=counts['frozen'], reverted=counts['reverted'], unpublished=counts['unpublished'])
    assert seen == set(rows)
    print('Passive overlays',dict((field,sum(r[field] for r in results)) for field in
          ('frozen','reverted','unpublished','unentered')))


if __name__ == '__main__':
    if len(sys.argv) != 3:
        raise SystemExit('usage: receivers_scope.py JOURNALS OUT.tsv')
    run(Path(sys.argv[1]),Path(sys.argv[2]))
