"""Match ordinary contract execution to transaction-scoped runtime diagnostics.

A trace is joined by height, transaction slot, signed transaction ID and
its occurrence in candidate order. No result enters the join.
"""
from collections import Counter, defaultdict
from functools import lru_cache
from hashlib import sha256, sha3_256
import json
from pathlib import Path
import re
import sys

import accounting
from journals import block, by_id, contracts, journal, source, tsv
import witnesses

TX = re.compile(r'h(\d+) tx(\d+) ([a-f0-9]{64}) gas=(\[.*?\]) error=(.*)')
FRAME = re.compile(r'frame (\d+) len=(\d+) pc=(\d+) \((.*?)\) -> (.*?) \[((?:\d+@.*?)?)\]')
SITE = re.compile(r'(\d+)@(\d+):([0-9a-f]{2})([+-])(.*)')
STATIC = {'CODE-006', 'CODE-007', 'ENV-001', 'ENV-002'}
LOCAL = {'CODE-052', 'IR-034', 'IR-035'}
INDEPENDENT = {'CODE-015', 'CALL-034', 'CALL-035', 'ENV-041'}
ATOMIC = 10**248
ZHU = 10**240


@lru_cache(maxsize=None)
def status(raw):
    if raw is None:
        return {}
    data = accounting.Reader(bytes.fromhex(raw))
    items = {}
    previous = b''
    for _ in range(data.number(2)):
        key = data.take(data.number(1))
        assert previous < key
        previous = key
        tag = data.number(1)
        if tag == 1:
            value = ('Bool(false)', 'Bool(true)')[data.number(1)]
        elif 2 <= tag <= 6:
            width = 1 << (tag-2)
            value = f'U{8*width}({data.number(width)})'
        else:
            assert tag == 8
            payload = data.take(data.number(2))
            value = f'Bytes[{len(payload)}]' if len(payload) > 32 else f'Bytes({list(payload)})'
        items[key.hex()] = value
    data.finished()
    return items


def status_write(operand):
    value, key = operand.split('/')
    if key.startswith('U8('):
        k = bytes([int(key[3:-1])])
    else:
        assert key.startswith('Bytes(') and key.endswith(')')
        k = bytes(json.loads(key[6:-1]))
    return k.hex(), value


def editions(state):
    addresses = {k[2:] for k in state if k.startswith('c9')}
    assert addresses == {k[2:] for k in state if k.startswith('ca')}
    result = {}
    for who in addresses:
        image = bytes.fromhex(state['c9'+who])
        assert who.startswith('01') and len(who) == 42
        expected = image[1:3] + len(image).to_bytes(4, 'big') + sha3_256(image).digest()
        assert expected.hex() == state['ca'+who]
        result[who] = int.from_bytes(image[1:3], 'big')
    for k, v in state.items():
        if k.startswith('ce'):
            assert k[2:] in addresses
            status(v)
    return result


def close(block):
    end = dict(block['publication']['opening'])
    for key, old, new in block.get('changes', []):
        assert old == end.get(key)
        if new is None:
            end.pop(key, None)
        else:
            end[key] = new
    return end


def continuation(k, b, seq, i):
    if i+1 == len(seq):
        return 'NO_LATER_BLOCK'
    next_block = seq[i+1]
    initial = dict(next_block['publication']['opening'])
    end = close(b)
    delta = {key for key in initial.keys() | end.keys() if initial.get(key) != end.get(key)}
    if k in INDEPENDENT:
        assert delta and any(key.startswith('c9') for key in delta)
        return 'ALTERNATE_SETUP'
    same = b.get('child', b['parent']) == next_block['parent']
    assert next_block['height'] == b['height'] + (b['outcome'] == 'ACCEPT')
    if same:
        assert not delta
        return 'CHILD' if b['outcome'] == 'ACCEPT' else 'RETRY'
    key, = delta
    assert key.startswith('0b')
    if k == 'ENV-017':
        assert end[key] == 'ef010f000000' and initial[key] == 'f00102000000'
        return 'MODIFIED_BALANCE'
    assert key not in end
    if k == 'CAP-015':
        assert initial[key] == 'f80101000000'
        return 'ADDED_BALANCE'
    assert k[:3] in {'RDR', 'HND', 'EDT'}
    assert initial[key] == 'fa0101000000'
    return 'AUDIT_ACCOUNT'


def diagnostics(record):
    traces = defaultdict(list)
    frames = None
    for number, text in enumerate(record['notes']):
        tx = TX.fullmatch(text)
        if tx:
            frames = []
            traces[int(tx[1]), int(tx[2]), tx[3]].append((number, json.loads(tx[4]), tx[5], frames))
        elif text.startswith('frame '):
            m = FRAME.fullmatch(text)
            assert m and frames is not None, (number, text[:99])
            assert int(m[1]) == len(frames) and int(m[3]) <= int(m[2])
            sites = []
            if m[6]:
                for part in re.split(r' (?=\d+@)', m[6]):
                    site = SITE.fullmatch(part)
                    assert site and int(site[2]) < int(m[2]), (text, part)
                    sites.append((int(site[1]), site[3], site[4], site[5]))
            frames.append((m[5], sites))
    return traces


def transaction_traces(record, obs, i):
    traces = diagnostics(record)
    txs = obs[i]['input']['txs']
    count = sum(x == ['save', 0] for x in obs[i]['events'])-1
    assert 1 <= count <= len(txs)-1
    for slot, tx in enumerate(txs[1:count+1], 1):
        assert sorted(tx['required']) == sorted(tx['supplied'])
        key = (obs[i]['input']['height'], slot, tx['id'])
        candidates = traces[key]
        if not candidates:
            assert record['id'] in STATIC and slot == count == 1
            continue
        if len(candidates) > 1:
            # Controls can exercise the same request against different
            # deployments. Order them by the corresponding candidate index.
            hits = [j for j, row in enumerate(obs) if row['input']['height'] == key[0]
                    and slot < len(row['input']['txs']) and row['input']['txs'][slot]['id'] == key[2]]
            assert len(hits) == len(candidates)
            at = hits.index(i)
        else:
            at = 0
        yield slot, tx, candidates[at]


def touched_status(table, slot):
    # Writes inside a discarded private action layer may never reach the
    # observed transaction overlay. Check every key that did reach it.
    for s, seq, path, op, key, _, old, _, new, fate, undone in table['writes']:
        if s != slot or not key.startswith('ce'):
            continue
        before, after = status(old), status(new)
        for cell in before.keys() | after.keys():
            if before.get(cell) != after.get(cell):
                yield key[2:], cell, after.get(cell, 'Nil'), fate


def diagnostic_error(error):
    if error == 'None':
        return None
    assert error.startswith('Some(') and error.endswith(')')
    return json.loads(error[5:-1])


def verify(k, record, witness, stats, by_commit):
    prediction = record['status']
    blocks = record['blocks']
    focal = contracts.focal(k, blocks)
    assert witness['id'] == 'WITNESS.'+k and witness['status'] == 'MATCH'
    row = dict(record_status=prediction, block='', outcome='', height='', marker='', attempts=0,
               gas_vectors='', frames=0, sites=0, interrupted=0, status_reads=0, status_writes=0,
               log_sites=0, overlay_cells=0, retained_cells=0, code_edits=0, deployments=0, signatures=0,
               next_candidate='', trace_notes='', limits='')
    if not focal:
        assert k in LOCAL
        row.update(marker='DRAFT', limits='No ordinary focal transaction in this record.')
        return row
    target, = focal
    i, = [j for j, b in enumerate(blocks) if b is target]
    obs = []
    for b, message in zip(blocks, witness['notes'], strict=True):
        assert message.startswith('OBSERVED ')
        observed = json.loads(message[9:])
        assert observed['input']['hash'] == b['hash']
        if b is not target:
            block(b, stats, full=True)
            discard = {name: lambda *args: None for name in
                       ('writes', 'transactions', 'checkpoints', 'balances', 'events')}
            witnesses.observe(k, len(obs), b, observed, discard)
        obs.append(observed)
    block(target, stats, full=True)
    beginning = dict(target['publication']['opening'])
    terminal = close(target)
    old, new = editions(beginning), editions(terminal)
    assert old.keys() <= new.keys()
    for a, rev in new.items():
        if a in old:
            changed = terminal['c9'+a] != beginning['c9'+a]
            assert (rev > old[a]) == changed
            row['code_edits'] += rev-old[a]
        else:
            row['deployments'] += 1
    table = {name: [] for name in ('writes', 'transactions', 'checkpoints', 'balances', 'events')}
    collect = {s: lambda *x, s=s: table[s].append(x[3:]) for s in table}
    seen = witnesses.observe(k, i, target, obs[i], collect)
    calls = list(transaction_traces(record, obs, i))
    row.update(block=i, height=target['height'], outcome=target['outcome'], marker='METER',
               attempts=seen['attempts']-1, next_candidate=continuation(k, target, blocks, i))
    if not calls:
        assert k in STATIC and record['notes'][0] in target['error']
        assert obs[i]['events'][-1] == ['undo', 0, True]
        assert not any(t[0] == 1 and t[4].startswith(('0b', 'c9', 'ce')) for t in table['writes'])
        row.update(marker='STATIC', limits='Static action topology fails before VM execution.')
        row['signatures'] = len(obs[i]['input']['txs'][1]['supplied'])
        return row
    assert len(calls) == row['attempts']
    visible = {key: raw for key, raw in beginning.items() if key.startswith('ce')}
    gas, sources = [], []
    for slot, tx, (line, cost, error, frames) in calls:
        sources.append(line)
        row['signatures'] += len(tx['supplied'])
        assert len(cost) == 4 and min(cost) >= 0
        gas.append(cost)
        stop = diagnostic_error(error)
        if row['outcome'] == 'ACCEPT':
            gross, net = target['gas'][slot]
            assert sum(cost) == gross and stop is None
            if net != gross:
                assert (k, slot) in {
                    ('CAP-039', 1), ('CAP-040', 1), ('CAP-041', 1), ('CAP-044', 1), ('CAP-045', 1)}
                assert net == max(0, gross-1044)
        elif slot == len(calls):
            assert stop and target['error'].split('msg: ', 1)[1].startswith(
                json.dumps(stop, ensure_ascii=False)), (stop, target['error'])
        else:
            assert stop is None
        row['frames'] += len(frames)
        sites = sorted(site for result, calls_in_frame in frames for site in calls_in_frame)
        assert [s[0] for s in sites] == list(range(len(sites)))
        row['sites'] += len(sites)
        possible_reads = {v for val in visible.values() for v in status(val).values()} | {'Nil'}
        writes = Counter()
        for seq, opcode, resumed, operand in sites:
            if resumed == '-':
                row['interrupted'] += 1
            if opcode in {'90', '91', '92', '93'} and resumed == '+':
                row['log_sites'] += 1
            if opcode == '96' and resumed == '+':
                cell, value = status_write(operand)
                writes[cell, value] += 1
                possible_reads.add(value)
                row['status_writes'] += 1
            elif opcode == '97' and resumed == '+':
                assert operand in possible_reads, (slot, operand, possible_reads)
                row['status_reads'] += 1
        for owner, cell, value, fate in touched_status(table, slot):
            assert writes[cell, value] > 0, (slot, owner, cell, value, writes)
            writes[cell, value] -= 1
            row['overlay_cells'] += 1
            row['retained_cells'] += int(fate == 'frozen')
        for s, _, _, _, key, _, _, _, after, fate, _ in table['writes']:
            if s == slot and key.startswith('ce') and fate in ('frozen', 'unpublished'):
                visible[key] = after
    if k.startswith('CALL-') and row['outcome'] == 'ACCEPT':
        expected = by_commit[k]['commit'].count('E(')
        assert row['log_sites'] == {'CALL-045': 10, 'CALL-042': 2}.get(k, expected)
    if k == 'CAP-046':
        assert row['log_sites'] == 8
    if row['next_candidate'] == 'AUDIT_ACCOUNT':
        audit(k, target, blocks[i+1], obs[i+1], by_commit[k])
    row['gas_vectors'] = json.dumps(gas, separators=(',', ':'))
    row['trace_notes'] = ','.join(map(str, sources))
    if not row['frames']:
        row['limits'] = 'No VM frame in the focal diagnostic.'
    if prediction != 'MATCH':
        row['limits'] = {'MISMATCH': 'IR-015 expects 205. Actual 206.',
                         'INCOMPLETE': 'IR-036 leaves D09 open.',
                         'BLOCKED': 'RCL requires seeded D/E. Signed deployment blocked.'}[prediction]
    return row

# The signed deployment fixture uses fixed address slots and distinct revision tags.
C = (None,
     '01eba5a16926fab560d8620ea0d3de62d9393caf2e',
     '01f365f725d44499035826136fb562d5a97c6c7d70',
     '01d2bb554d032dfd0d18937df2c628a489cbbe313f',
     '0169da2a67294de91351be2478b08d6ac30de298f4',
     '019bf85521f1c6f22ef0d7e05a78796a60f330dad7',
     '01c0bf97c6c6b0e2a0ac2cfcb1682b3c85af3f147d',
     '015c34e5e33c8e3e4c525a0e02f8d76c7010849a68',
     '0194abd4c761ad7c79d45ccf0d893694bfa045e5c6')
P = '0051ceafa67c1db3829e0dda08f6038b6883202bbb'
M = '00d3cc20a5d6645a6192c13afef501d37874c3b66f'
F = '00a5171ae0c82270617efcd22b023a83efb79f429c'


def amount(state, addr, symbol='HAC'):
    raw = state.get('0b'+addr)
    if raw is None:
        return 0
    return accounting.Reader(bytes.fromhex(raw)).balance().get(symbol, 0)


def compare_fields(k, prediction, blocks, i):
    if i == '':
        return 'DRAFT'
    topic = k.split('-')[0]
    text = prediction['commit']
    nxt = prediction['next']
    target = blocks[i]
    end = close(target)
    codes = editions(end)

    def cell(a, key, state=end):
        assert 'ca'+C[a] in state, a
        return status(state.get('ce'+C[a])).get(key.encode().hex())

    def check(a, keys, values, width=8, state=end):
        for key, v in zip(keys, values, strict=True):
            value = None if v in ('∅', '-') else f'U{width}({v})'
            assert cell(a, key, state) == value, (key, cell(a, key, state), value)

    def script():
        address, = [key[2:] for key in end if key.startswith('0b05')]
        return amount(end, address)

    if topic in ('DBL', 'RDR', 'HND', 'EDT'):
        head = int(re.search(r'Head (\d+)', text)[1])
        assert head == target['height'] - int(target['outcome'] == 'REJECT')
        p, m = re.search(r'P=(\d+), M=(\d+)', text).groups()
        assert amount(end, P) == int(p)*ZHU and amount(end, M) == int(m)*ZHU
        assert C[1] in codes and not status(end.get('ce'+C[1]))
        if topic == 'DBL':
            assert nxt.startswith(f'At {head+1} read the three keys as ')
            values = re.search(r'K(\d+)\.A(\d+)\.B(\d+)', text).groups()
            assert f'K{values[0]}.A{values[1]}.B{values[2]}.' in nxt
        elif topic == 'RDR':
            values = re.search(r'A\.Q(\d+)\.D(\d+)', text).groups()
        else:
            edition, *values = re.search(r'X(\d+)\.Q(\d+)\.D(\d+)\.G(\d+)', text).groups()
            assert codes[C[2]] == int(edition)
        check(2, '\1\2\3'[:len(values)], values)
        return 'head,payer,miner,library,order'
    if topic == 'RCL':
        move = re.match(r'([A-E])=(\d+), others 4', text)
        assert move or text == 'All counters still 4. Head unchanged'
        for a in range(1, 4):
            assert C[a] in codes and not status(end.get('ce'+C[a]))
        for a, name in enumerate('ABCDE', 4):
            if C[a] in codes:
                v = int(move[2]) if move and name == move[1] else 4
                check(a, '\1', [v])
            else:
                assert a in (7, 8) and name not in nxt and (not move or name != move[1])
        name, value = re.search(r'([A-E])\[01\]=(\d+)', nxt).groups()
        check(4+'ABCDE'.index(name), chr(1), [value])
        return 'counters,library'
    if topic == 'EVO':
        a, library, values = re.search(r'A(\d+)/L(\d+) \(k,a,m\)=\(([^)]+)\)', text).groups()
        assert codes[C[4]] == int(a) and codes[C[3]] == int(library)
        check(4, 'kam', values.split(','))
        for index in range(1, 4):
            check(index, 'k', [index+2])
        return 'editions,k,a,m,sentinels'
    if topic in ('PRV', 'FUS', 'MAP'):
        s, a = re.search(r'S=(\d+), A=(\d+) HAC', text).groups()
        idx = 4 if topic == 'PRV' else 3
        assert script() == int(s)*ATOMIC and amount(end, C[idx]) == int(a)*ATOMIC
        if topic != 'FUS':
            assert amount(end, F) == int(re.search(r'F=(\d+) zhu', text)[1])*ZHU
        if topic == 'PRV':
            ar, lr, vals = re.search(r'A/L r(\d+)/(\d+). A\(u,t,v,d\)=\(([^)]+)\)', text).groups()
            assert codes[C[4]] == int(ar) and codes[C[1]] == int(lr)
            check(4, 'utvd', vals.split(','))
            for index in range(1, 4):
                check(index, 'v', [index+70])
            return 'editions,u,t,v,d,sentinels,business_balances'
        if topic == 'FUS':
            assert codes[C[1]] == int(re.search(r'L r(\d+)', text)[1])
            check(3, 'ktab', re.search(r'A\(k,t,a,b\)=\(([^)]+)\)', text)[1].split(','))
            check(1, 'k', [72])
            check(2, 'k', [71])
            return 'edition,k,t,a,b,sentinels,business_balances'
        rev, r, q, d, length = re.search(
            r'Rev (\d+), r=([^,]+), q=([^,]+), d=([^,]+), (\d+) bytes', text).groups()
        assert codes[C[3]] == int(rev)
        for key, value in zip('rqd', (r, q, d)):
            assert (cell(3, key) or '∅') == value
        total = 0
        for key, tag in status(end['ce'+C[3]]).items():
            width = re.match(r'U(\d+)\(', tag)
            size = int(width[1])//8 if width else int(re.fullmatch(r'Bytes\[(\d+)\]', tag)[1])
            total += len(bytes.fromhex(key)) + size
        assert total == int(length)
        return 'edition,r,q,d,map_bytes,business_balances'
    if topic in ('RQA', 'UPR'):
        assert re.search(r'\b(ACCEPT|REJECT)\b', nxt)[1] == blocks[i+1]['outcome']
        for line, state in ((text, end), (nxt, close(blocks[i+1]))):
            if topic == 'RQA':
                values, amount_a = re.search(r'k,g,h=([\d,]+), (\d+) HAC', line).groups()
                check(2, 'kgh', values.split(','), state=state)
                assert amount(state, C[2]) == int(amount_a)*ATOMIC
            else:
                values = re.search(r'\(k,h,m\)=\(([^)]+)\)', line)[1]
                check(2, 'khm', values.split(','), state=state)
        return 'k,g,h,HAC,next' if topic == 'RQA' else 'k,h,m,next'
    if topic == 'RNT':
        values, bk = re.search(r'A\(k,r,d\)=\(([^)]+)\), B.k=(\d+)', text).groups()
        check(4, 'krd', values.split(','))
        check(1, 'k', [bk])
        assert amount(end, C[4]) == int(re.search(r'A[= ](\d+) HAC', text)[1])*ATOMIC
        return 'A.k,r,d,B.k,A.HAC'
    if topic == 'ALS':
        ak, lk, f = re.search(r'Probe A\.k=(\d+|∅), L\.k=(\d+), F=(\d+) zhu', nxt).groups()
        if ak.startswith('0'):
            assert cell(2, 'k') == f'Bytes({list(bytes.fromhex(ak))})'
        else:
            check(2, 'k', [ak])
        check(1, 'k', [lk])
        assert amount(end, F) == int(f)*ZHU
        if m := re.search(r'A=(\d+) HAC', text):
            assert amount(end, C[2]) == int(m[1])*ATOMIC
        return 'A.k,L.k,F'
    if topic == 'CLM':
        b, key, g, c, sd, f = re.search(
            r'B=(\d+) atoms, k=(\d+|∅), g=(\d+|∅), C=(\d+) zhu, s=d=(\d+|∅), F=(\d+) zhu',
            text).groups()
        check(1, 'kg', [key, g], 64)
        check(2, 'sd', [sd, sd], 64)
        assert amount(end, C[1], 1025) == int(b)
        assert amount(end, C[2]) == int(c)*ZHU and amount(end, F) == int(f)*ZHU
        return 'B.1025,k,g,C.HAC,s,d,F'
    if topic == 'ENT':
        s, a, b, f, business, n = re.findall(r'\d+', text)
        assert len(codes) == int(n) and amount(end, F) == int(f)*ZHU
        assert script() == int(s)*ATOMIC
        recipient = '00f8454b1ccc34cde1baede42aa7cb773c5eb5cbf7'
        assert int(business) == (int(a)+int(b)+int(s)-9)*10**8+int(f)
        if target['outcome'] == 'ACCEPT':
            assert sum(v for p, _, v in hac_moves(target) if p == P) == int(business)*ZHU
        assert amount(end, recipient) == int(a)*ATOMIC and amount(end, C[1]) == int(b)*ATOMIC
        return 'deployments,S,A,B,F'
    if text in ('No new persistent state', 'Parent unchanged', 'Parent only', 'Parent only, no marker'):
        assert end == dict(target['publication']['opening'])
        return 'unchanged'
    before = dict(target['publication']['opening'])
    assert target['outcome'] == 'ACCEPT', k
    if text in ('BASE only', 'Read only') or k == 'IR-036':
        allowed = {'01', '12', '0b'+P, '0b'+M, witnesses.START, witnesses.SPENT,
                   accounting.RECON.hex()}
        assert all(key in allowed or key.startswith('0a') and len(key) == 66
                   for key, _, _ in target['changes'])
        return 'base'
    if topic == 'XIT':
        a, s, d, delta, f, ak, dk, done = re.findall(r'-?\d+|∅', text)
        assert script() == int(s)*ATOMIC and amount(end, F) == int(f)*ZHU
        assert amount(end, C[2]) == int(a)*ATOMIC and amount(end, C[3]) == int(d)*ATOMIC
        assert int(delta) == -int(f)-(int(a)+int(s)+int(d)-18)*10**8
        check(2, 'kd', [ak, done])
        check(3, 'k', [dk])
        assert sum(v for p, _, v in hac_moves(target) if p == P) == -int(delta)*ZHU
        return 'balances,A.k,D.k,done'
    if topic == 'CODE':
        expected = set()
        for symbol, index in [('A', 1), ('L', 4)]:
            m = re.search(r'\+'+symbol+r'(\d+)|'+symbol+r'↑(\d+)', text)
            if m:
                expected.add(C[index])
                assert codes[C[index]] == int(m[1] or m[2])
                assert ('c9'+C[index] in before) == bool(m[2])
        assert expected and expected == {key[2:] for key, _, _ in target['changes']
                                         if key.startswith('ca')}
        if m := re.search(r'A\.k=(\d+)', text):
            check(1, 'k', [m[1]])
        return 'editions,explicit_status'
    if topic == 'CALL':
        if text.startswith('Five A'):
            return 'log_sites'
        if text.startswith('SAT'):
            for name, v in re.findall(r'([AMBZ])(\d+)', text):
                z = '058db07630098f991f27a2af9b03068f2643547815'
                who = dict(A=C[5], B=C[4], M=P, Z=z)[name]
                assert amount(end, who, 'SAT') == int(v)
            if 'B=41' in text:
                check(4, 'k', [41])
            return 'SAT'
        v = re.search(r'A=(?:u(\d+)\()?(\d+)', text)
        check(5, 'k', [v[2]], int(v[1] or 8))
        if m := re.search(r'Q=(\d+)', text):
            check(1, 'k', [m[1]])
        return 'typed_status'
    if topic == 'IR':
        if 'D+1' in text:
            assert amount(end, F)-amount(before, F) == ATOMIC
            return 'D.HAC'
        check(2, 'k', [7])
        if 'C+2' in text:
            assert amount(end, C[2])-amount(before, C[2]) == 2*ATOMIC
        return 'C.k,explicit_HAC'
    if topic == 'LNK':
        slots = dict(A=5, B=6, C=7, K=4, L=3, Q=1)
        for symbol, rev in re.findall(r'\b([ABKL])(\d+)', text):
            assert codes[C[slots[symbol]]] == int(rev)
        if m := re.search(r'G\((\d+),(\d+)\)', text):
            check(5, 'hp', m.groups())
        if m := re.search(r'J\((\d+)\)', text):
            check(5, 'j', [m[1]])
        if m := re.search(r'z=U16\((\d+)\)', text):
            check(5, 'z', [m[1]], 16)
        if m := re.search(r'y=(\d+)', text):
            check(5, 'y', [m[1]])
            sent = 2 if '2D+' in text else 1
            assert amount(end, C[5]) == sent*3*ATOMIC and script() == (3-sent)*3*ATOMIC
        for match in re.finditer(r'((?:(?:[ABCQLK]\.)?[ks]=)+)(\d+)', text.replace(' remains ', '=')):
            for term in match[1][:-1].split('='):
                who = slots[term[0]] if '.' in term else 5
                check(who, term[-1], [match[2]])
        return 'editions,stamps,explicit_status'
    if topic == 'NUM':
        if 'B+3' in text:
            assert list(hac_moves(target)) == [(P, F, 3*ATOMIC)]
            return 'B.HAC'
        address = '01f58e48992e5a5c3929af064bb874500d40e1f9a8'
        assert list(hac_moves(target)) == [(P, address, 7*ATOMIC)]
        prefix = 'A−7, C+7 HAC, P=1, K=['
        assert text.startswith(prefix) and text.endswith(']')
        tokens = text[len(prefix):-1]
        wide = tokens.startswith('(')
        if wide:
            assert tokens.endswith(')u128')
            tokens = tokens[1:-5]
        expected = {'70': 'U8(1)'}
        for n, token in enumerate(tokens.split(','), 1):
            if token in ('T', 'F'):
                value = 'Bool(true)' if token == 'T' else 'Bool(false)'
            elif token.startswith(('M', 'L', 'B64')):
                base, sign, extra = re.fullmatch(r'(M|L|B64)([+−]?)(\d*)', token).groups()
                x = {'M': (1 << 128)-1, 'L': 1 << 127, 'B64': 1 << 64}[base]
                value = f'U128({x+int(extra or 0)*(-1 if sign=="−" else 1)})'
            else:
                x, _, tag = token.partition('u')
                value = f'U{tag or (128 if wide else 8)}({int(x)})'
            expected[f'{n:02x}'] = value
        assert status(end['ce'+address]) == expected, (expected, status(end['ce'+address]))
        return 'HAC,P,typed_vector'
    if topic == 'CAP':
        dest = '00f990559f3d9e60a865bb957bca46d5e229450418'
        moves = dict(P=(P, dest, 3*ZHU), Q=(P, F, 5*ZHU))
        expected = [moves[m] for m in re.findall(r'\b([PQ])\b', text)]
        assert expected and list(hac_moves(target)) == expected
        if m := re.search(r'atoms (\d+)/(\d+)', text):
            other = '00f4352b5aa4f773e46b0819272ca747a111a06cf0'
            assert amount(end, P, 1025) == int(m[1]) and amount(end, other, 1025) == int(m[2])
        addr = 'cd00'+P
        if '11075400' in text:
            raw = accounting.Reader(bytes.fromhex(end[addr+'01']))
            assert [raw.number(n) for n in (5, 4, 4, 1, 1)] == [target['height'], 11075400, 0, 2, 2]
            raw.finished()
        if '02' in text:
            assert addr+'01' in before and addr+'01' not in end
            assert before[addr+'02'] == end[addr+'02']
        return 'directed_payouts,explicit_asset_and_storage'
    assert topic == 'ENV'
    b = '0029eb4686eff99aadb3cdcf114d96975ee7feba1d'
    if k == 'ENV-015':
        assert list(hac_moves(target)) == [(P, F, ATOMIC)]
        return 'A.HAC'
    if 'holds' in text:
        a_names, b_names = { 'ENV-023': (b'NHMYYMEYHSIBWKEBKXSSIKZM', b'HNUMMY'),
                             'ENV-026': (b'', b'HNUMMYNHMYYM')}[k]
        for address, names in ((F, a_names), (b, b_names)):
            raw = len(names).to_bytes(4, 'big') + names
            assert end.get('10'+address) == (raw.hex() if names else None)
            assert amount(end, address, 'HACD') == len(names)//6
            for pos in range(0, len(names), 6):
                assert end['0d'+names[pos:pos+6].hex()][2:44] == address
        return 'HACD,order,ownership'
    actors = dict(A=F, B=b, C=C[3], K=C[2], S='056fdab98dc0a5392bc20c63709da49a3e2151ae01')
    holdings = re.findall(r'([ABCKS])=(\d+)X', text)
    assert holdings
    for symbol, count in holdings:
        assert amount(end, actors[symbol], 1025) == int(count)
    return 'asset_1025'


def hac_moves(target):
    import receipts
    reader = receipts.Record(bytes.fromhex(target['receipts']))
    reader.take(33)
    selected = {(reader.var(), reader.var()) for _ in range(reader.var())}
    n = reader.var()
    for i in range(n+1):
        if i < n:
            reader.gas()
        for path, selector, version, p in reader.paths(selected):
            if selector == (2, 1):
                assert version == 1
                origin, recipient = p.take(21).hex(), p.take(21).hex()
                if p.number(1) == 1:
                    yield origin, recipient, p.amount()
    reader.finished()


def audit(k, target, later, observation, prediction):
    assert later['outcome'] == 'ACCEPT'
    tx, = observation['input']['txs'][1:]
    old = close(target)
    funded = dict(later['publication']['opening'])
    payer = tx['main']
    assert '0b'+payer not in old and amount(funded, payer) == 100*ATOMIC
    assert tx['addresses'] == [payer, C[2]] and tx['supplied'] == tx['required'] == [payer]
    assert tx['kind'] == 3 and tx['gas_tier'] == 57 and tx['fee'] == 'f40101'
    next_text = prediction['next']
    assert int(re.search(r'\d{6}', next_text)[0]) == later['height']
    cells = status(old['ce'+C[2]])
    q, d = (int(cells[key][3:-1]) for key in ('01', '02'))
    edition = editions(old)[C[2]]
    if k.startswith('EDT'):
        selector = 4
        v, read = re.search(r'\.q=(\d+) at (\d+)R', next_text).groups()
        assert (int(v), int(read)) in ([(1, 35), (2, 69)] if edition else [(2, 68)])
        assert f'Read Q/D/G={q}/{d}/{cells["03"][3:-1]}' in next_text
        gas = 95+int(read)
    else:
        selector = 9
        assert f'U8({10*q+d})' in next_text
        if k.startswith('HND'):
            assert f'inspect G{cells["03"][3:-1]}, X{edition}' in next_text
            gas = 263+2*edition
        else:
            assert k.startswith('RDR')
            gas = 270
    assert tx['actions'] == [f'002c000000000009251401000000{selector:02x}42ef']
    assert later['gas'] == [[0, 0], [gas, gas]]
    end = close(later)
    assert amount(end, payer) == 100*ATOMIC - ZHU*(10000+500*gas)
    assert all(old.get(key) == end.get(key) for key in old.keys() | end.keys()
               if key.startswith(('ce', 'c9', 'ca', 'cd')))


def run(folder, out):
    topics = set(contracts.TOPICS.split())
    rows = {k: r for k, r in by_id('catalog/cases').items() if k.split('-')[0] in topics}
    assert len(topics) == 23 and len(rows) == 1555
    originals = {}
    for line, r, raw in journal(source(folder, 'semantic_contracts'), only=rows):
        k = r['id']
        assert k not in originals
        originals[k] = (line, r, sha256(raw).hexdigest())
    assert originals.keys() == rows.keys()
    evidence = {}
    names = {'WITNESS.'+k for k in rows}
    stats = Counter()
    for wn, w, raw in journal(source(folder, 'semantic_witnesses'), only=names):
        k = w['id'].removeprefix('WITNESS.')
        assert k not in evidence
        line, r, fingerprint = originals[k]
        try:
            checked = verify(k, r, w, stats, rows)
            fields = compare_fields(k, rows[k], r['blocks'], checked['block'])
        except Exception as error:
            raise RuntimeError(f'{k} contract row {line}, witness row {wn}') from error
        prediction = rows[k]
        evidence[k] = dict(id=k, topic=k.split('-')[0], rule=prediction['rule'], reach=prediction['reach'],
                           decision=prediction['decision'], original_line=line, witness_line=wn,
                           original_sha256=fingerprint, witness_sha256=sha256(raw).hexdigest(),
                           fields=fields, **checked)
    assert evidence.keys() == originals.keys()
    tsv(out, [evidence[k] for k in rows])
    for attr in ('marker', 'outcome', 'record_status', 'next_candidate'):
        print(attr, dict(Counter(row[attr] for row in evidence.values())))
    print('history blocks', stats['blocks'])
    print({key: sum(row[key] for row in evidence.values()) for key in
           ('attempts', 'signatures', 'frames', 'sites', 'interrupted', 'status_reads',
            'status_writes', 'log_sites', 'overlay_cells', 'retained_cells', 'code_edits', 'deployments')})


if __name__ == '__main__':
    if len(sys.argv) != 3:
        sys.exit('usage: contract_traces.py JOURNALS OUT.tsv')
    run(Path(sys.argv[1]), Path(sys.argv[2]))
