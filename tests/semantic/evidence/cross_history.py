"""Check all sixteen signed CROSS.md economic examples, including rollback.

Arguments: ORIGINAL_JOURNALS EXTRA_JOURNALS OUTPUT.tsv
"""
from collections import Counter
from hashlib import sha256, new
from pathlib import Path
import json
import re
import sys

import accounting
import frames
import journals as j
import witnesses
from ledger_next import state
from replay import compare

HAC, ZHU = 100_000_000, 10**240
H = 1_000_000
A = '0074153d958779fe87605e251b32150ec46100d75d'
B = '006bad54aaecc7b59199fa8b29b5f95cf9a20fc979'
C = '00212538835d04cde331fe811fba6a39342e0c94c5'
M = '00a077876951f160d2f43518ca19f8d29ad841b046'
P = '0046a70e81755bd0f092cbeea18b387a1d903fc14b'
R = '0088cf29ec83b68c65c5b42c629b507cacfc542368'
PEOPLE = dict(zip('ABCMPR', (A, B, C, M, P, R)))
SYMBOLS = {v: k for k, v in PEOPLE.items()}
K = '51'*16
S = '244d'
META = S+'206402'+B+'02544b05546f6b656e'
MINT = b'_mint.total'.hex()
DIAS = {k: (n+'WWWWW').encode().hex() for k, n in zip('xyzw', 'TYUI')}
X = DIAS['x']
PUSH = '002001'+X+'00000101'
ACTIONS = {
    'I5': '0010'+META+'f80105', 'I8': '0010'+META+'f80108',
    'O': '0002'+K+A+'f80103'+B+'f80101', 'L': '0003'+K,
    'T40': '0011'+C+S+'2028', 'F40': '0413'+C+'00'*13+'01'+S+'2028',
    'F41': '0413'+C+'00'*13+'01'+S+'2029', 'R40': '0012'+C+S+'2028',
    'R41': '0012'+C+S+'2029', 'T': '0005'+X+B,
    'C': '002101'+X+'f90101', 'D': '0024'+X+'00f70102',
    'N': PUSH+'6e', 'P': PUSH+'70', 'R': PUSH+'72',
}
FAILURES = {
    'X3': 'Protocol fee must be 5:248 but got 8:248',
    'X4': 'balance 99999999:240 is insufficient',
    'X5': 'asset 1101:40 is lower than floor 1101:41',
    'X6': 'asset <1101> does not exist',
    'X7': 'asset 1101:40 is lower than floor 1101:41',
    'X8': 'channel is not open',
    'Y2': 'inscription cooldown not met, need 200 blocks',
    'Y5': 'diamond TWWWWW does not belong to address',
    'Y7': 'balance 3:248 is insufficient',
}
Y = {1: 'A CT/B N', 2: 'A DT/B N', 3: 'A DT', 4: 'A CT',
     5: 'AB TC', 6: 'A CNT', 7: 'A T/B CN', 8: 'A T/B CN'}


def schedule(k):
    """Yield (height, parent block, role, signed bodies, first failure)."""
    i = int(k[-1])
    if k[0] == 'X':
        h = 1599999 if i == 1 else 1600000
        first = ('AB', ['I8' if i in (1, 3) else 'I5', 'O']+(['L'] if i == 8 else []))
        second = ('BA', ['T40', 'F41' if i in (5, 7) else 'F40', 'L'])
        if i == 7:
            yield h, None, 'prior I', [first], None
            yield h+1, 0, 'focal', [second], FAILURES[k]
            yield h+1, 0, 'original J', [('BA', ['T40', 'F40', 'L'])], None
        else:
            txs = [second, first] if i == 6 else [first, second]
            yield h, None, 'focal', txs, FAILURES.get(k)
            if i == 1:
                yield h+1, 0, 'reissue', [('M', ['I5'])], 'serial 1101 already exists'
            elif i == 2:
                yield h+1, 0, 'C sends 41', [('BC', ['R41'])], 'asset is insufficient, at least 41'
                yield h+1, 0, 'C sends 40', [('BC', ['R40'])], None
            elif i == 8:
                yield h, 0, 'I alone', [first], None
        yield h+int(i in (1, 2, 7)), int(i == 7), 'reader', [], None
    else:
        yield H-200, None, 'prior p', [('A', ['P'])], None
        txs = [(keys, list(ops)) for keys, ops in (part.split() for part in Y[i].split('/'))]
        yield H, 0, 'focal', txs, FAILURES.get(k)
        if i == 3:
            yield H+199, 1, 'early append', [('B', ['N'])], FAILURES['Y2']
        if i in (3, 4):
            yield H+(200 if i == 3 else 1), 1, 'append', [('B', ['N'])], None
        if i == 6:
            yield H+1, 1, 'cooldown', [('B', ['R'])], FAILURES['Y2']
        yield H+int(k not in FAILURES), 1, 'reader', [], None


def packet(block, txs, miner, height):
    r = accounting.Reader(bytes.fromhex(block['wire']))
    assert int.from_bytes(r.take(6)[1:], 'big') == height == block['height']
    r.take(69)
    assert r.number(4) == 1+(len(txs) or 1)
    r.take(10)
    assert r.number(1) == 0 and r.take(21).hex() == miner
    assert r.amount() == accounting.issuance(height)*HAC*ZHU
    r.take(17)
    program = None
    wires = []
    for people, acts in txs or [('M', [])]:
        start = r.p
        assert r.number(1) == (2 if txs else 3)
        r.take(5)
        assert r.take(21).hex() == PEOPLE[people[0]]
        assert r.amount() == (HAC if txs else 10000)*ZHU
        if txs:
            assert r.number(2) == len(acts)
            for act in acts:
                expected = bytes.fromhex(ACTIONS[act])
                assert r.take(len(expected)) == expected, act
        else:
            assert r.take(7).hex() == '0001002c000000'
            program = r.take(r.number(3))
        assert r.number(2) == len(people)
        keys = []
        for _ in people:
            key = r.take(33)
            keys.append('00'+new('ripemd160', sha256(key).digest()).hexdigest())
            r.take(64)
        assert sorted(keys) == sorted(PEOPLE[p] for p in people)
        assert r.take(2) == (b'\0\0' if txs else b'\x63\0')
        wires.append(r.b[start:r.p])
    r.finished()
    return wires, program


def unpack(raw, sizes=accounting.MINT_WIDTH):
    if raw is None:
        return [0]*len(sizes)
    r = accounting.Reader(bytes.fromhex(raw))
    fields = [r.number(w) for w in sizes]
    r.finished()
    return fields


def positions(s):
    result = {}
    for name, account in PEOPLE.items():
        bal = accounting.Reader(bytes.fromhex(s.get('0b'+account, '0000000000')))
        values = bal.balance()
        bal.finished()
        assert values['HAC'] % ZHU == 0 and not values['SAT']
        assert not values.keys()-{'HAC', 'SAT', 'HACD', 1101}
        result[name] = (values['HAC']//ZHU, values.get(1101, 0), values['HACD'])
    return result


def title(role, height=0, inscription=None):
    tail = '00' if not inscription else '010101'+inscription.encode().hex()
    return '01'+PEOPLE[role]+f'{height:010x}'+tail


def owned(sequence):
    data = ''.join(DIAS[x] for x in sequence)
    return f'{len(data)//2:08x}'+data


def channel(h, close=0):
    prefix = ('02' if close else '00')+'00000001'+f'{h:010x}{close:010x}'+'138800'
    bills = A+'f80103'+'00'*3+B+'f80101'+'00'*3
    return prefix+bills+'00'+('01f80103000000f80101000000' if close else '00')


def overlay(b, note):
    """Read a passive log, replay its savepoints, and keep temporary writes."""
    assert note.startswith('OVERLAY ')
    tape = json.loads(note[8:])
    assert tape['hash'] == b['hash']
    values = state(b)
    saves, moves, counts, ids = [], [], [], []
    attempt, undo, freeze = -1, 0, 0
    for ix, (op, *args) in enumerate(tape['events']):
        if op == 'fork':
            assert ix == 0
        elif op == 'save':
            assert len(saves) == args[0]
            if not saves:
                attempt += 1
            saves.append(values.copy())
        elif op in ('commit', 'undo'):
            token, ok = args
            assert ok and 0 <= token < len(saves)
            if op == 'undo':
                values = saves[token]
                undo += token == 0
            del saves[token:]
        elif op == 'freeze':
            freeze += 1
            assert args == [True] and not saves
        elif op == 'read':
            assert values.get(args[0]) == args[1]
        else:
            assert op in ('write', 'delete')
            key = args[0]
            val = args[1] if op == 'write' else None
            if val is None:
                values.pop(key, None)
            else:
                values[key] = val
            if key == MINT:
                counts.append(unpack(val))
            elif key.startswith('0a') and len(key) == 66:
                assert int(val, 16) == b['height']
                ids.append(key)
            elif key.startswith('0b'):
                symbol = SYMBOLS[key[2:]]
                moves.append((symbol, positions(values)[symbol]))
            elif key.startswith(('0c', '0d', '0e', '0f', '10', '11')):
                moves.append((key, val))
    ok = b['outcome'] == 'ACCEPT'
    assert freeze == int(ok) and undo == int(not ok) and not saves
    if ok:
        assert values == state(b, True) and len(ids) == len(set(ids)) == attempt
    else:
        assert state(b) == state(b, True)
    return attempt, moves, counts


class Refusal(Exception):
    pass


class History:
    """Model only the action vocabulary used by CROSS, in whole zhu."""
    def __init__(self, b, k, miner):
        self.b, self.k, self.miner = b, k, miner
        self.start = state(b)
        self.cash = positions(self.start)
        self.birth = 1599999 if k == 'X1' else 1600000
        self.h = b['height']
        self.counters = unpack(self.start.get(MINT))
        self.special = {key: val for key, val in self.start.items() if key.startswith(('0c', '0d', '0e', '0f', '10', '11'))}
        self.moves, self.counts, self.events = [], [], []
        self.paid = self.share = self.burn = self.attempt = 0
        self.path = '-'
        self.reward = 5 if self.h >= 1600000 else 8

    def move(self, who, money=0, atoms=0, diamonds=0):
        p, n, d = self.cash[who]
        if p+money < 0:
            raise Refusal(f'balance {p}')
        if n+atoms < 0:
            raise Refusal('asset is insufficient, at least 41')
        self.cash[who] = p+money, n+atoms, d+diamonds
        self.moves.append((who, self.cash[who]))

    def count(self, pairs):
        for n, add in pairs:
            self.counters[n] += add
            assert self.counters[n] >= 0
        self.counts.append(self.counters.copy())

    def put(self, key, value):
        self.moves.append((key, value))
        self.special[key] = value

    def event(self, group, kind, data):
        self.events.append((self.attempt, self.path, group, kind, 1, data))

    def action(self, actor, op):
        if op in ('I5', 'I8'):
            q = int(op[1])
            if q != self.reward:
                raise Refusal(FAILURES['X3'])
            self.move(actor, -q*HAC)
            if '11'+S in self.special:
                raise Refusal('serial 1101 already exists')
            self.put('11'+S, META)
            self.count([(6, 1), (7, q*10**10)])
            self.move('B', atoms=100)
            self.burn += q*HAC
            self.event(7, 16, '')
            self.event(1, 5, PEOPLE[actor]+'01f8010'+op[1]+'10')
        elif op == 'O':
            assert '0c'+K not in self.special
            self.move('A', -3*HAC)
            self.move('B', -HAC)
            self.put('0c'+K, channel(self.h))
            self.count([(2, 1), (3, 4*10**10), (16, 1)])
            self.event(6, 2, '00000001')
        elif op == 'L':
            if self.special['0c'+K] != channel(self.birth):
                raise Refusal('channel is not open')
            self.move('A', 3*HAC)
            self.move('B', HAC)
            self.put('0c'+K, channel(self.birth, self.h))
            self.count([(2, -1), (3, -4*10**10), (17, 1), (18, 4*10**10)])
            self.event(6, 3, '00000001'+A+'f80103'*2+'00'*8+B+'f80101'*2+'00'*16)
        elif op in ('T40', 'R40', 'R41'):
            if '11'+S not in self.special:
                raise Refusal('asset <1101> does not exist')
            sender, recipient = ('B', 'C') if op == 'T40' else ('C', 'B')
            self.move(sender, atoms=-int(op[1:]))
            self.move(recipient, atoms=int(op[1:]))
            self.event(2, 1, PEOPLE[sender]+PEOPLE[recipient]+'04'+S+'2028'+('11' if op == 'T40' else '12'))
        elif op in ('F40', 'F41'):
            if self.cash['C'][1] < int(op[1:]):
                raise Refusal(FAILURES['X5'])
        elif op == 'T':
            current = self.special['0d'+X]
            assert current.startswith('01'+A) and self.special['10'+A] == owned('xyz')
            self.put('0d'+X, '01'+B+current[44:])
            self.put('10'+A, owned('zy'))
            self.put('10'+B, owned('wx'))
            self.move('A', diamonds=-1)
            self.move('B', diamonds=1)
            self.event(2, 1, A+B+'0301'+X+'05')
        elif op in ('C', 'D'):
            if not self.special['0d'+X].startswith('01'+PEOPLE[actor]):
                raise Refusal(FAILURES['Y5'])
            assert self.special['0d'+X] == title(actor, H-200, 'p')
            self.put('0d'+X, title(actor, 0 if op == 'C' else H))
            q = 10*HAC if op == 'C' else HAC//5
            self.count([(9, 100*q)])
            if op == 'C':
                self.count([(11, 1)])
            self.count([(14, 1)])
            self.count([(15, -1)])
            self.move(actor, -q)
            self.burn += q
            self.event(1, 5, PEOPLE[actor]+'01'+('f9010121' if op == 'C' else 'f7010224'))
            self.event(5, 33 if op == 'C' else 36, '0000000000000001' if op == 'C' else PEOPLE[actor])
        else:
            assert op in ('P', 'N', 'R')
            current = self.special['0d'+X]
            assert current.startswith('01'+PEOPLE[actor])
            if self.h-int(current[44:54], 16) < 200:
                raise Refusal(FAILURES['Y2'])
            assert current[54:] == '00'
            self.put('0d'+X, title(actor, self.h, op.lower()))
            for field in (8, 10, 15):
                self.count([(field, 1)])
            self.event(5, 32, '')

    def play(self, txs):
        self.move(SYMBOLS[self.miner], self.reward*HAC)
        self.event(1, 4, self.miner+f'f801{self.reward:02x}')
        for people, ops in txs:
            self.attempt += 1
            actor = people[0]
            for index, op in enumerate(ops):
                self.path = str(index)
                self.action(actor, op)
            self.path = '-'
            self.move(actor, -HAC)
            reduced = any(op in ('R40', 'T40', 'C', 'D', 'N', 'P') for op in ops)
            self.paid += HAC
            self.share += HAC//10 if reduced else HAC
            if reduced:
                self.event(1, 5, PEOPLE[actor]+'01f70109fdff03')
            self.event(1, 1, PEOPLE[actor]+'f80101'+('01f70101' if reduced else '00'))
        self.attempt += 1
        self.event(1, 2, self.miner+('f80101' if self.share == HAC else f'f701{self.share*10//HAC:02x}'))
        self.attempt -= 1
        self.move(SYMBOLS[self.miner], self.share)

    def check(self, txs, reason, tape):
        try:
            self.play(txs)
            assert reason is None
        except Refusal as error:
            assert reason and reason in self.b['error'], reason
            expected = {FAILURES['X4']: 'balance 99999999', FAILURES['Y7']: 'balance 300000000'}.get(reason, reason)
            assert str(error) == expected, (str(error), reason)
        assert tape == (self.attempt, self.moves, self.counts), (tape, self.moves, self.counts)
        if reason:
            return
        actual = []
        witnesses.decode_events(self.b['receipts'], lambda _, n, seq, *rest: actual.append((n, *rest)), [self.b['hash']])
        assert self.events == actual, (self.events, actual)
        after = state(self.b, True)
        assert self.special == {key: v for key, v in after.items() if key.startswith(('0c', '0d', '0e', '0f', '10', '11'))}
        assert self.cash == positions(after)
        assert self.counters == unpack(after.get(MINT))
        assert self.b['gas'] == [[0, 0]]*(len(txs)+1)


def origin(k, block):
    before = state(block)
    roles = positions(before)
    totals = unpack(before.get(MINT))
    assert roles['M'] == (10*HAC, 0, 0) and roles['C'] == (0, 0, 0)
    if k.startswith('X'):
        a = {'X1': 12*HAC, 'X3': 12*HAC, 'X4': 9*HAC-1}.get(k, 9*HAC)
        assert roles['A'] == (a, 0, 0) and roles['B'] == (4*HAC, 0, 0)
        assert '11'+S not in before and '0c'+K not in before and not any(totals)
    else:
        assert totals == [4]+[0]*18
        assert roles['A'] == (13*HAC, 0, 3) and roles['B'] == ((11 if k == 'Y8' else 3)*HAC, 0, 1)
        assert before['10'+A] == owned('xyz') and before['10'+B] == owned('w')
        for n, (role, name) in enumerate(DIAS.items(), 1):
            assert before['0d'+name] == title('B' if role == 'w' else 'A')
            assert before[f'0e{n:06x}'] == name
            birth = before['0f'+name]
            assert birth.startswith(name+f'{n:06x}') and int(birth[-68:-64], 16) == 10


def reader(k, b, attempt, program):
    assert attempt['error'] is None and attempt['exit'] is None
    frame, = [e for e in attempt['events'] if e[0] == 'prepare']
    assert frame[2] == program.hex() and attempt['events'][-1][-1] == 'Nil'
    sites = frames.transaction(attempt, (), Counter(), dict.fromkeys(frames.FIELDS, lambda *a: None))
    actual = [(p['kind'], p['input'], p['handler']['value']) for p in sites if p['name'] == 'ACTVIEW']
    before = state(b)
    expected = []
    if k[0] == 'X':
        for address in ('B', 'C'):
            number = positions(before)[address][1]
            expected.append((1539, PEOPLE[address]+S, f'{number:016x}'))
        if '11'+S in before:
            expected.append((1540, S, '020000000000000064'+B))
    else:
        for account in (A, B):
            names = before['10'+account][8:]
            expected.append((1555, account+'000000000020', names))
            expected.extend((1556, '01'+names[n:n+12], account) for n in range(0, len(names), 12))
        info = before['0d'+X]
        expected.append((1553, X, info[54:56]))
        if info[54:56] == '01':
            expected.append((1554, X+'00', info[-2:]))
    assert actual == expected
    assert b['gas'][1] == [sum(attempt['cost'])]*2
    assert positions(before)['M'][0]-positions(state(b, True))['M'][0] == 10000+500*b['gas'][1][1]
    return len(actual)


def independent_cases(folder):
    """Retain the primary reference checks at their own original granularity."""
    facts = {
        'ASSET-007': (1599999, {6: 1, 7: 80000000000}),
        'ASSET-008': (1600000, FAILURES['X3']),
        'ASSET-009': (1600000, {6: 1, 7: 50000000000}),
        'CHN-028': (H, {16: 1, 17: 1, 18: 50000000000}),
        'DIA-025': (900000, {}),
        'INS-007': (H, {8: 2, 9: 100000000000, 10: 2, 11: 1, 14: 1, 15: 1}),
        'INS-010': (H, FAILURES['Y2']),
    }
    refs = {'X': [], 'Y': []}
    catalog = j.by_id('catalog/cases')
    for n, r, _ in j.journal(j.source(folder, 'semantic_assets'), set(facts)):
        key = r['id']
        ix, = j.asset.focal(key, catalog[key], r)
        b = r['blocks'][ix]
        h, delta = facts.pop(key)
        assert b['height'] == h and b['outcome'] == catalog[key]['decision']
        if isinstance(delta, str):
            assert delta in b['error']
        else:
            old, updated = unpack(state(b).get(MINT)), unpack(state(b, True).get(MINT))
            assert {n: y-x for n, (x, y) in enumerate(zip(old, updated)) if x != y} == delta
        if key == 'DIA-025':
            order = set()
            for k, start, end in b['changes']:
                if k[:2] == '10':
                    order.add((bytes.fromhex(start)[4:], bytes.fromhex(end)[4:]))
            assert order == {(b'TWWWWWYWWWWWUWWWWWIWWWWWAWWWWW', b'IWWWWWAWWWWWUWWWWW'),
                             (b'HWWWWW', b'HWWWWWYWWWWWTWWWWW')}
        refs['X' if key.startswith(('ASSET', 'CHN')) else 'Y'].append(f'{key}@{n}.{ix}')
    assert not facts
    return {k: ','.join(sorted(v)) for k, v in refs.items()}


def load(folder, target):
    out = {}
    for line, r, raw in j.journal(j.source(folder, target)):
        assert r['id'] not in out and r['status'] == 'MATCH'
        out[r['id']] = line, r, sha256(raw).hexdigest()
    return out


def compare_variants(records, wires):
    def only_one(k, other, n, who):
        left, right = records[k][n], records[other][n]
        assert left['wire'] == right['wire'] and left['parent'] != right['parent']
        a, b = state(left), state(right)
        assert {k for k in a.keys() | b.keys() if a.get(k) != b.get(k)} == {'0b'+who}
    only_one('X2', 'X4', 0, A)
    only_one('Y7', 'Y8', 1, B)
    assert len({records['X'+n][0]['parent'] for n in '25678'}) == 1
    assert len({records['Y'+n][1]['parent'] for n in '1234567'}) == 1
    assert wires['X1'][0] == wires['X3'][0]
    first, second = wires['X2'][0]
    assert second == wires['X1'][0][1] == wires['X8'][0][1]
    assert wires['X6'][0] == [second, first]
    assert wires['X7'][0]+wires['X7'][1] == wires['X5'][0]
    assert wires['X7'][2] == [second]
    assert wires['X8'][1] == wires['X8'][0][:1]
    assert wires['Y1'][1][:1] == wires['Y4'][1] and wires['Y2'][1][:1] == wires['Y3'][1]
    assert wires['Y3'][2] == wires['Y3'][3] == wires['Y4'][2]
    assert len({state(records['Y'+n][1], True)['0d'+X] for n in '168'}) == 1
    for n, height in (('3', H), ('4', 0)):
        assert state(records['Y'+n][1], True)['0d'+X] == title('B', height)


def verify(k, sample, observer, pairs, wires):
    line, record, digest = sample
    trace_line, traces, _ = observer
    assert record['level'] == 'BLOCK' and traces['level'] == 'OBSERVER'
    blocks = record['blocks']
    seen, replays, reads = [], [], 0
    facts = {}
    for n, (trial, b, note, observation) in enumerate(zip(
            schedule(k), blocks, record['notes'], traces['notes'], strict=True)):
        h, via, role, txs, refusal = trial
        assert b['outcome'] == ('REJECT' if refusal else 'ACCEPT')
        j.block(b, Counter(), full=True)
        if via is None:
            origin(k, b)
        else:
            previous = blocks[via]
            assert state(b) == state(previous, True)
            accepted = previous['outcome'] == 'ACCEPT'
            assert h >= previous['height']+accepted
            if h == previous['height']+accepted:
                assert b['parent'] == (previous['child'] if accepted else previous['parent'])
                assert b['wire'][22:86] == (previous['hash'] if accepted else previous['wire'][22:86])
            else:
                assert k.startswith('Y') and role in ('focal', 'early append', 'append')
        miner = P if role == 'prior p' else R if role == 'reader' else M
        bodies, program = packet(b, txs, miner, h)
        wires.append(bodies)
        tape = overlay(b, note)
        assert observation.startswith('FRAME ')
        obs = json.loads(observation[6:])
        assert obs['hash'] == b['hash'] and obs['result'] == b['outcome']
        assert len(obs['attempts']) == tape[0]+1
        assert not obs['attempts'][0]['events']
        if txs:
            assert not any(a['events'] for a in obs['attempts'])
            history = History(b, k, miner)
            history.check(txs, refusal, tape)
            if role == 'focal':
                before, after = state(b), state(b, True)
                outcome = positions(after)
                if k.startswith('Y'):
                    assert positions(before)['A'] == (12*HAC, 0, 3)
                    assert before['0d'+X] == title('A', H-200, 'p')
                changes = [unpack(before.get(MINT))]+tape[2]
                counter = 2 if k.startswith('X') else 15
                rights = ' -> '.join(str(a[counter]) for n, a in enumerate(changes)
                                     if not n or changes[n-1][counter] != a[counter])
                actual = record['blocks'][n]['outcome']
                facts = dict(id=k, scope='MODEL', original_line=line, original_sha256=digest,
                             frame_line=trace_line, focal=n, height=h, outcome=actual,
                             rejection=refusal or '-', attempted=tape[0], submitted=len(txs),
                             open_channels_or_inscribed=rights, published_counter=unpack(after.get(MINT))[counter],
                             opening_zhu=','.join(str(positions(before)[a][0]) for a in 'ABCM'),
                             closing_zhu=','.join(str(outcome[a][0]) for a in 'ABCM'),
                             position_B=outcome['B'][1 if k[0] == 'X' else 2],
                             position_C=outcome['C'][1] if k[0] == 'X' else '-',
                             x_after=after.get('0d'+X, '-'),
                             reward_zhu=0 if refusal else history.reward*HAC,
                             fee_zhu=0 if refusal else history.paid,
                             miner_fee_zhu=0 if refusal else history.share,
                             business_burn_zhu=0 if refusal else history.burn,
                             provisional_writes=len(tape[1])+len(tape[2]), block=b['hash'])
        else:
            attempt, = obs['attempts'][1:]
            reads = reader(k, b, attempt, program)
        for tag in 'QE':
            copy_line, row, _ = pairs.pop(f"{tag}.{record['id']}.{n}")
            clone, = row['blocks']
            compare(b, clone, tag, False)
            replays.append(str(copy_line))
        seen.append(f"{n}:{role}:{b['outcome']}")
    assert facts and reads
    facts.update(steps=' | '.join(seen), vm_reads=reads, qe_lines=','.join(replays))
    return facts


def run(original, extra, output):
    raw = (j.BASE/'review/CROSS.md').read_bytes()
    assert sha256(raw).hexdigest() == 'd5820f5ff39f61f3e9fb28570d349844b2b9c069f7020c9f90e15285ce76baeb'
    references = independent_cases(original)
    signed = load(extra, 'cross_history')
    observers = load(extra/'frames/cross_history', 'semantic_frames')
    paired = load(extra/'recheck/cross_history', 'semantic_envelopes')
    rows, blocks, wires = [], {}, {}
    for n, line in enumerate(raw.decode().splitlines(), 1):
        if not re.match(r'^\| [XY][1-8] \| ', line):
            continue
        k = line[2:4]
        key = 'CONTROL.CROSS.'+k
        try:
            source = signed.pop(key)
            blocks[k] = source[1]['blocks']
            wires[k] = []
            result = verify(k, source, observers.pop('FRAMES.'+key), paired, wires[k])
            assert (k in FAILURES) == ('Reject' in line)
            rows.append(dict(**result, frozen_line=n, primary_references=references[k[0]]))
        except Exception:
            print('At', k, file=sys.stderr)
            raise
    assert len(rows) == 16 and not (signed or observers or paired)
    compare_variants(blocks, wires)
    j.tsv(output, rows)
    count = sum(map(len, blocks.values()))
    print(len(rows), 'CROSS histories', dict(Counter(r['outcome'] for r in rows)),
          count, 'signed blocks', 2*count, 'Q/E controls', sum(r['vm_reads'] for r in rows), 'VM reads')


if __name__ == '__main__':
    run(*map(Path, sys.argv[1:]))
