"""Cross-check ASSET and STORE first captures against the frozen action histories.

Run with assertions enabled. Arguments are JOURNALS CHECKS OUTPUT.tsv.
The supplementary report describes the first capture, even when a later
test supplies a more literal continuation.
"""
from collections import Counter, defaultdict
import csv
from hashlib import sha256, sha3_256
import json
from pathlib import Path
import re
import sys

import accounting
import journals as j

H = 900000
Q = 2**61 - 1
HAC = 10**248
U238 = 10**238
# Public fixture identities. S is the witness-derived script account.
ASSET = dict(zip('ABCDKMZW', (
    '00dba011a7ea94eec71d38e61af25d1ccfb623d58c',
    '008e3fb0a786af62ca66219443ec1ba1cdf38eb5da',
    '00809d5412716a93ff946520b15e938aa0a332f7db',
    '00d38c2b741c47a3e7ee94c62b4bd7118b5e54115b',
    '012b4678297b7d63ee15163385cad9cfa67f421364',
    '00c7646a63ffe3386d6bd8b9b4f08facd83d748f43',
    '00'*21, '00726c4b6bfa513854963dbee3024fd2670af322aa',
), strict=True))
STORE = dict(zip('MWABL', (
    '00b1ca24b43c3a31f3d6290e43dd29f72c25b08a2a',
    '002c6a3d6a1f8f7d233a2dbc6540eba430dc48078c',
    '01fc4b3143578a00264295f29370b1f0f3b00ed919',
    '014ebe36c038c27a4a85f4b4d56bb1293a2f10b108',
    '01e1368532b17fb48bc1997dd1ad32375729a9df1d',
), strict=True))


def tables(checks, ids):
    tables = {}
    for name in ('results', 'witnesses/transactions', 'witnesses/writes',
                 'witnesses/events', 'frames/sites', 'frames/frames'):
        path = checks / (name + '.tsv' + ('.zst' if '/' in name else ''))
        assert path.is_file()
        index = defaultdict(list)
        with j.contents(path) as f:
            columns = next(f).decode().strip().split('\t')
            for raw in f:
                if raw.startswith((b'ASSET-', b'STORE-')):
                    r = dict(zip(columns, raw.decode().rstrip('\n').split('\t'), strict=True))
                    if r['id'] in ids:
                        index[r['id'], int(r.get('block', 0))].append(r)
        tables[name.split('/')[-1]] = index
    return tables


def opening(b):
    return dict(b['publication']['opening'])


def closing(b):
    state = opening(b)
    for key, old, new in b.get('changes', []):
        assert state.get(key) == old
        if new is None:
            state.pop(key, None)
        else:
            state[key] = new
    return state


def balance(raw):
    reader = accounting.Reader(bytes.fromhex(raw))
    result = reader.balance()
    reader.finished()
    return result


def dollars(state, address):
    return balance(state.get('0b'+address, '0000000000'))['HAC']


def linked(p, b, adjustment=None):
    expected = closing(p)
    if adjustment:
        expected.update(adjustment)
    assert opening(b) == expected
    prev = p['outcome'] == 'ACCEPT'
    if b['height'] > p['height'] + prev:
        return 'jump'
    assert b['height'] == p['height'] + prev
    assert b['wire'][22:86] == (p['hash'] if prev else p['wire'][22:86])
    if adjustment:
        return 'adjusted'
    assert b['parent'] == (p['child'] if prev else p['parent'])
    return 'child' if prev else 'sibling'


class Case:
    def __init__(self, t, row, packet, line, digest):
        self.t, self.row, self.packet = t, row, packet
        self.key = row['id']
        self.topic, n = self.key.split('-')
        self.i = i = int(n)
        self.blocks = packet['blocks']
        result, = self.get('results', 0)
        assert result['line_sha256'] == digest and int(result['line']) == line
        self.f = f = result['focal']
        if f == 'model0':
            assert self.topic == 'STORE' and i in (41, 42)
            self.models = j.asset.model_blocks(packet)
            b = self.models[0]
        else:
            self.f = int(f)
            b = self.blocks[self.f]
        assert result['expected'] == row['decision'] == b['outcome'] == result['actual']
        assert b['hash'] == result['block_hash']
        assert int(b['wire'][2:12], 16) == b['height']
        if b['outcome'] == 'REJECT':
            assert b['publication']['before'] == b['publication']['after']
            assert 'receipts' not in b and 'changes' not in b
        self.b = b
        self.limits, self.links = [], []
        self.out = dict(id=self.key, reach=row['reach'], basis=row['basis'], focal=f, height=b['height'],
                        outcome=b['outcome'], original_line=line, original_sha256=digest,
                        account_opening='-', prior='-', legs_or_operations='-', pricing_u238='-',
                        metadata_or_reads='-', requested_next=row['next'])

    def get(self, table, pos=None):
        return self.t[table][self.key, self.f if pos is None else pos]

    def transactions(self, pos):
        b = self.blocks[pos]
        rows = sorted(self.get('transactions', pos), key=lambda r: int(r['tx']))
        assert len(rows) == int(b['wire'][150:158], 16)
        offset = 89
        for i, row in enumerate(rows):
            assert int(row['tx']) == i and int(row['offset']) == offset and row['hash'] == b['hash']
            end = offset + int(row['bytes'])
            part = bytes.fromhex(b['wire'][2*offset:2*end])
            assert sha256(part).hexdigest() == row['sha256']
            offset = end
            if i:
                yield row, part
        assert offset*2 == len(b['wire'])

    def writes(self, pos):
        rows = sorted(self.get('writes', pos), key=lambda a: int(a['seq']))
        assert all(w['hash'] == self.blocks[pos]['hash'] for w in rows)
        return rows

    def sites(self, pos):
        return sorted(self.get('sites', pos), key=lambda r: (int(r['tx']), int(r['yield_index'])))

    def continuation(self, pos, adjustment=None):
        link = linked(self.b, self.blocks[pos], adjustment)
        self.links.append(f"{pos}:{link}:{self.blocks[pos]['outcome']}")
        return link

    def finish(self):
        self.out.update(links=','.join(self.links) or '-', first_capture_qualification=' | '.join(self.limits) or '-')
        return self.out


def fold(n):
    size = (n.bit_length()+2)//8
    assert 0 <= n <= Q
    return (n + (size << (8*size+5))).to_bytes(size+1, 'big').hex()


def metadata(i, serial, role):
    q = {19: Q, 20: 1, 21: 0, 29: 1}.get(i, 100)
    d = {19: 16, 20: 17, 21: 0}.get(i, 2)
    ticker, name = {19: (b' '*10, b'~'*32), 22: (b'A', b'A\x7f')}.get(i, (b'TK', b'Token'))
    return fold(serial)+fold(q)+f'{d:02x}'+ASSET[role]+''.join(f'{len(s):02x}'+s.hex() for s in (ticker, name))


def asset_order(sequence):
    # Read the exact order and integer operands from the frozen language.
    numbers = {'s': '1101', 't': '1102', 'Q−1': str(Q-1)}
    for part in sequence.split('→'):
        main, text = part[0], part[2:-1]
        actions = []
        for match in re.finditer(r'([ITF])\(([^)]+)\)|13 receive 8 HAC from D', text):
            if not match[1]:
                actions.append(('R', 'D', main, 'HAC', 8))
                continue
            args = [numbers.get(s, s) for s in match[2].split(',')]
            if match[1] == 'I':
                actions.append(('I', main, args[1], int(args[0]), 0))
            elif match[1] == 'T':
                actions.append(('T', args[0], args[1], int(args[2]), int(args[3])))
            else:
                actions.append(('F', args[0], '-', int(args[1]), int(args[2])))
        assert len(actions) == text.count('(') + text.count('13 receive') and actions
        yield main, actions


def check_body(row, body, version, payer, actions, required, supplied):
    sign = {ASSET[role] for role in supplied}
    assert set(row['required'].split(',')) == {ASSET[role] for role in required}
    assert set(row['supplied'].split(',')) == sign
    assert body[0] == version and body[6:27].hex() == row['principal'] == ASSET[payer]
    assert body[27:30].hex() == 'f80101'
    suffix = body[30:-2-97*len(sign)]
    assert suffix.hex() == f'{len(actions):04x}'+''.join(actions)+f'{len(sign):04x}'
    assert body[-2:] == (b'\x39\0' if version == 3 else b'\0\0')


def asset_history(c):
    i, b = c.i, c.b
    state = opening(b)
    cash = {a: {11: 8, 12: 1, 13: 1}.get(i, 100) if a == 'A' else 100 for a in 'ABCD'}
    assert b['height'] == int((re.search(r'h=(\d+)', c.row['pre']) or [0, H])[1])
    assert b['wire'][180:222] == ASSET['M']
    serials = [1101] if i in (8, 27, 29) else list(range(1025, 1043 if i == 32 else 1045)) if i >= 30 else []
    stock = {s: 100 if s == 1101 else 1 for s in serials}
    assert c.f == int(bool(stock))
    if stock:
        p = c.blocks[0]
        assert p['outcome'] == 'ACCEPT' and linked(p, b) == 'child'
        assert dollars(opening(p), ASSET['W']) == 500*HAC
        txs = list(c.transactions(0))
        assert len(txs) == len(stock)+(i == 29)
        for (s, q), (row, raw) in zip(stock.items(), txs):
            registry = metadata(0 if q == 100 else 29, s, 'B')
            check_body(row, raw, 2, 'W', ['0010'+registry+'f80108'], 'W', 'W')
            assert state['11'+fold(s)] == registry and '11'+fold(s) not in opening(p)
        if i == 29:
            check_body(*txs[-1], 2, 'W', ['0013'+ASSET['B']+ASSET['Z']+fold(1101)+fold(100)], 'WB', 'WB')
        assert dollars(state, ASSET['W']) == (500-9*len(stock)-(i == 29))*HAC
        c.out['prior'] = f'{len(stock)} signed issues at {p["height"]}' + (' and burn' if i == 29 else '')
    assert {k for k in state if k.startswith('11')} == {'11'+fold(s) for s in stock}
    for role in 'ABCDKZ':
        assets = balance(state.get('0b'+ASSET[role], '0000000000'))
        assert assets['HAC'] == cash.get(role, 0)*HAC
        assert [(s, q) for s, q in assets.items() if isinstance(s, int)] == (
            list(stock.items()) if role == 'B' and i != 29 else [])
    c.out['account_opening'] = ' '.join(f'{a}={n}' for a, n in cash.items())


def asset(c):
    asset_history(c)
    i, b = c.i, c.b
    ok = b['outcome'] == 'ACCEPT'
    actions, moves, logs, serials = [], [], [], []
    price = 5 if i == 9 else 8
    charged = 'f70150' if i == 10 else f'f801{price:02x}'
    for tx, ((payer, ops), (row, raw)) in enumerate(zip(asset_order(c.row['sequence']),
                                                        c.transactions(c.f), strict=True), 1):
        authority = {payer}
        packet = []
        fate = 'frozen' if ok else 'unpublished' if tx == 1 and i in (6, 27) else 'reverted'

        def move(who, symbol, diff):
            moves.append((tx, who, str(symbol), diff, fate))

        for idx, (kind, a, z, s, n) in enumerate(ops):
            def event(namespace, code, data):
                logs.append((tx, idx, str(namespace), str(code), data))
            if kind == 'I':
                meta = metadata(i, s, z)
                packet.append(('0019010101' if i == 15 else '')+'0010'+meta+charged)
                # Duplicate admission and the 21st slot are reached after
                # the attempted protocol debit. Capacity also follows PUT.
                if ok or i in (6, 11, 24, 29, 31):
                    move(payer, 'HAC', -price)
                    if not (i == 6 and tx == 2 or i == 29):
                        moves.append((tx, 'registry', '11'+fold(s), meta, fate))
                        if i != 31:
                            move(z, s, Q if i == 19 else 100)
                if ok:
                    serials.append(s)
                    event(7, 16, '')
                    event(1, 5, ASSET[payer]+'01'+charged+'10')
            if kind == 'R':
                authority.add(a)
                packet.append('000d'+ASSET[a]+'f80108')
                if ok:
                    move(a, s, -n)
                    move(z, s, n)
                    event(2, 1, ASSET[a]+ASSET[z]+'01f801080d')
            if kind == 'F':
                packet.append('0413'+ASSET[a]+'00'*13+'01'+fold(s)+fold(n))
            if kind == 'T':
                authority.add(a)
                code = 17 if payer == a else 18 if payer == z else 19
                parties = ''.join(ASSET[r] for r in (a, z) if r != payer)
                packet.append(f'{code:04x}'+parties+fold(s)+fold(n))
                if ok or i in (11, 24) or i == 27 and tx == 1:
                    move(a, s, -n)
                    move(z, s, n)
                    suffix = '04'+fold(s)+fold(n)+f'{code:02x}'
                    event(2, 1, ASSET[a]+ASSET[z]+suffix)
                    if z == 'Z':
                        move(z, s, -n)
                        event(1, 5, ASSET[a]+suffix)
        if fate != 'reverted':
            move(payer, 'HAC', -1)
        check_body(row, raw, 3 if i == 15 else 2, payer, packet, authority, {'A'} if i == 16 else authority)
        actions.append(row['action_kinds'])
    got = []
    for w in c.writes(c.f):
        key = w['key']
        if w['tx'] in ('0', 'post', 'pre'):
            continue
        if key.startswith('11'):
            assert w['old'] == '-'
            got.append((int(w['tx']), 'registry', key, w['new'], w['disposition']))
        if key.startswith('0b'):
            role, = [a for a, address in ASSET.items() if address == key[2:]]
            old, new = [balance(w[v]) if w[v] != '-' else {} for v in ('old', 'new')]
            for s in old.keys() | new.keys():
                diff = new.get(s, 0) - old.get(s, 0)
                if diff:
                    if s == 'HAC':
                        assert diff % HAC == 0
                        diff //= HAC
                    got.append((int(w['tx']), role, str(s), diff, w['disposition']))
    assert moves == got, (moves, got)
    events = [e for e in c.get('events') if e['path'] != '-']
    events.sort(key=lambda r: (int(r['tx']), int(r['seq'])))
    assert all(e['version'] == '1' and e['hash'] == b['hash'] for e in events)
    assert [(int(e['tx']), int(e['path']), e['namespace'], e['code'], e['raw']) for e in events] == (
        logs if ok else [])
    c.out['legs_or_operations'] = '/'.join(actions)+' '+','.join(
        f'{tx}:{a}:{s}:{d if a != "registry" else "PUT"}:{f}' for tx, a, s, d, f in got)
    c.out['pricing_u238'] = str(len(serials)*price*10**10)
    expected = closing(b)
    query = ok or i == 29
    for pos in range(c.f+1, len(c.blocks)):
        read = query and pos == c.f+1
        adjust = None
        if read:
            adjust = {'0b006e281abbed66ba9425a016f18cf3d0a0b2a23af7': 'fa0101000000'}
        if i == 11:
            adjust = {'0b'+ASSET['A']: 'f80109000000'}
        link = c.continuation(pos, adjust)
        if read:
            assert link == 'adjusted' and c.blocks[pos]['outcome'] == 'ACCEPT'
            visits = [(r['input'], json.loads(r['handler'])['value']) for r in c.sites(pos) if r['opcode'] == 'ACTVIEW']
            want = []
            for s in serials or [1101]:
                r = accounting.Reader(bytes.fromhex(expected['11'+fold(s)]))
                assert r.folded() == s
                q = r.folded()
                want.append((fold(s), r.take(1).hex()+f'{q:016x}'+r.take(21).hex()))
                for role in ('' if i == 29 else 'ABCDZK'):
                    val = balance(expected.get('0b'+ASSET[role], '0000000000')).get(s, 0)
                    want.append((ASSET[role]+fold(s), f'{val:016x}'))
            assert visits == want
            c.out['metadata_or_reads'] = ','.join(f'{s}={m}' for s, m in want if len(s) < 42)
            c.limits.append('Signed VM reader has one extra funded observer account.')
        elif i in (1, 3, 4):
            assert link == 'jump' and c.blocks[pos]['height'] == b['height']+1
            assert c.blocks[pos]['wire'][262:] == b['wire'][262:]
        elif i == 11:
            assert c.blocks[pos]['wire'] == b['wire']
        else:
            assert link == ('child' if ok else 'sibling')
    if i == 16:
        c.limits.append('The B-authorized repair also adds a floor of 80.')
    if i in (19, 29, 32):
        c.limits.append({19: 'No HTTP decimal string capture.', 29: 'No HTTP metadata flag capture.',
                         32: 'Separate VM reads only. No HTTP filter capture.'}[i])
    return c.finish()


# Host opcodes in chronological yield order, including unresumed sites.
# CALL sites distinguish Ext Edit, Ext View, inherited and script execution.
PATHS = {
    1: 'SPUT SPUT SPUT SNEW SGET SLOAD', 2: 'SPUT SPUT', 3: 'SPUT',
    4: 'SPUT SNEW SGET SLOAD', 5: 'SPUT SNEW', 6: 'SNEW SNEW SNEW CALLEXT SNEW CALLEXT SDEL',
    7: 'SNEW SPUT', 8: 'CALL SPUT CALLEXT SPUT', 9: 'CALLEXTVIEW CODE_CALL SSTAT',
    10: 'CALLEXTVIEW CODE_CALL SSTAT SDEL', 11: 'CALL SSTAT', 12: 'CALL SLOAD SNEW',
    13: 'CALLEXT', 14: 'SSTAT SLOAD SSTAT', 15: 'SSTAT SLOAD', 16: 'SNEW',
    17: 'SRECV SSTAT SRENT SLOAD', 18: 'SRECV SSTAT', 19: 'SDEL SDEL SNEW',
    20: 'SLOAD SDEL SNEW', 21: 'SRENT', 22: 'SEDIT SSTAT', 23: 'SEDIT SSTAT',
    24: 'SRENT', 25: 'SRENT SSTAT', 26: 'SNEW', 27: 'SPATCH SSTAT', 28: 'SEDIT / CALLEXT SPATCH',
    29: 'SPUT CALLEXT SPUT SDEL CALLEXT SGET SLOAD', 30: 'SPUT CALLEXT SPUT SDEL',
    31: 'ACTION SNEW NTCTL CALLEXT SEDIT SLOAD SPUT',
    32: 'ACTION SNEW NTCTL CALLEXT SNEW', 33: 'ACTION SNEW NTCTL SDEL',
    39: 'SRENT SPUT / CALLEXT SLOAD SGET', 40: 'SRENT SPUT',
}
T_CASES = {9, 10, *range(14, 23), *range(27, 31), 39, 40}
U_CASES = {23, 24, 25}
X, Y = b'ABCD', b'Z'*12
PATCH = b'AxyC!D'
KEY = 'cd00'+STORE['A']+'01'
STATUS = 'ce'+STORE['A']
BUDGET = b'_contract_storage_budget_used'.hex()


def slot(age, live, recover, value=X):
    return f'{H+age:010x}{live:08x}{recover:08x}'+(
        f'08{len(value):04x}'+value.hex() if isinstance(value, bytes) else f'02{value:02x}')


def typed(v):
    if v is None:
        return 'Nil'
    if isinstance(v, bytes):
        return f'Bytes({v.hex()})'
    if isinstance(v, tuple):
        return 'Tuple(TupleItem { items: [U64(%s), U64(%s)] })' % v
    return f'U8({v})' if isinstance(v, int) else v


def reads(sites, expected):
    results = []
    for site in sites:
        if site['opcode'] in ('SSTAT', 'SLOAD', 'SGET', 'SPATCH') and site['resume'] != '-':
            results.append(json.loads(site['resumed_stack'])[-1])
    assert results == [typed(v) for v in expected], results
    return results


def host_args(sites, values):
    target = [s for s in sites if s['opcode'].startswith('S')]
    for site, want in zip(target, values, strict=True):
        arg = [typed(v) for v in want]
        assert json.loads(site['operands'])[-len(arg):] == arg, (site, arg)


def input_sites(i, sites):
    z = b'Z'*128
    new = (1, X, 1)
    args = {
        1: [(b'\0\1', 9), ('U16(1)', 7), ('U128(1)', 8), new, (1,), (1,)],
        2: [(1, None), (2, z[:-1])], 3: [(2, z[:-1])], 4: [(z, b''), (z, X, 1), (z,), (z,)],
        5: [(1, 3), (z+b'Z', X, 1)], 6: [(z[:k], X, 1) for k in (10, 11, 12, 11)] + [(z[:11],)],
        7: [new, (1, 1)], 8: [(1, 7), (1, 9)], 12: [(1,), new],
        16: [(1, Y, 2)], 17: [(1, 2), (1,), (1, 1), (1,)], 18: [(1, 1), (1,)],
        19: [(1,), (1,), (1, Y, 1)], 20: [(1,), (1,), (1, Y, 1)], 21: [(1, 1)],
        22: [(1, Y), (1,)], 23: [(1, 7), (1,)], 24: [(1, 1)], 25: [(1, 1), (1,)],
        26: [(1, X, 'U16(30000)')], 27: [(1, X, bytes.fromhex('02000100010002787900030000000121')), (1,)],
        28: [(1, Y), (1, X, bytes.fromhex('010000000100017a'))],
        29: [(1, 1), (1, 2), (1,), (1,), (1,)], 30: [(1, 1), (1, 2), (1,)],
        31: [new, (1, Y), (1,), (1, Y)], 32: [new, (1, Y, 1)], 33: [new, (1,)],
        39: [(1, 1), (1, 1), (1,), (1,)], 40: [(1, 1), (1, 1)],
    }
    host_args(sites, args.get(i, [(1,) for s in sites if s['opcode'].startswith('S')]))
    if i in (31, 32, 33):
        assert sites[0]['input'] == STORE['A']+'f80101'
        assert (sites[0]['resume'] == '-') == (i == 32)
        assert json.loads(sites[2]['operands'])[-1] == 'Nil'
    if i == 26:
        assert 1024+24*30000 == 721024
    return reads(sites, {
        1: [8, X], 4: [b'', X], 9: [(90, 100)], 10: [(90, 100)], 12: [None],
        14: [(1, 100), X, (1, 100)], 15: [(0, 100)], 17: [(0, 300), X], 18: [(0, 101)],
        20: [None], 22: [(75, 75)], 23: [(3000000, 300000)], 25: [(3000000, 300000)],
        27: [sha256(PATCH).digest(), (92, 93)], 29: [1, X], 31: [Y], 39: [X, 1],
    }.get(i, []))


def split_u(c, index):
    sites = c.sites(index)
    ops = ['SNEW']+['SRENT']*9+['SRECV']
    assert [(int(r['tx']), r['opcode']) for r in sites] == [
        (n, v) for n, op in enumerate(ops, 1) for v in ('CALLEXT', op)]
    host_args(sites, [(1, X, 'U16(3000)')]+[(1, 'U16(3000)')]*10)
    assert closing(c.blocks[index])[KEY] == slot(0, 72_000_000, 7_200_000)


def storage_start(c, state, age):
    i = c.i
    assert c.f == (0 if i in (7, 34, 35) else 65 if i == 38 else 3 if i in (2, 3)
                   else 2 if i in T_CASES | U_CASES else 1)
    prior = {}
    if i in T_CASES | U_CASES:
        p = c.blocks[c.f-1]
        assert p['height'] == H and KEY not in opening(p)
        if i in T_CASES:
            sites = c.sites(c.f-1)
            assert [s['opcode'] for s in sites] == ['CALLEXT', 'SNEW', 'SRECV']
            host_args(sites, [(1, X, 1), (1, 1)])
            prior[KEY] = slot(0, 2400, 2400)
            c.out['prior'] = 'T created at H'
        else:
            split_u(c, c.f-1)
            prior[KEY] = slot(0, 72_000_000, 7_200_000)
            c.out['prior'] = 'U in 11 transactions at H'
    if i in (2, 3):
        # Block 0 is an unused alternative deployment. Rebuild from block 1.
        assert c.blocks[1]['height'] == H-2
        assert linked(c.blocks[1], c.blocks[2]) == 'child'
        prior[STATUS] = '0001010108007f'+'5a'*127
        c.out['prior'] = 'status at H-1, initial trial excluded'
    adjustment = None
    if i in (12, 13):
        script_key, = [k for k in state if k.startswith('0b05')]
        assert dollars(state, script_key[2:]) == 2*HAC
        adjustment = {script_key: state[script_key]}
        c.limits.append('Script opening of 2 HAC added after library deployment.')
    if c.f:
        p = c.blocks[c.f-1]
        assert p['outcome'] == 'ACCEPT'
        link = linked(p, c.b, adjustment)
        if link == 'jump':
            assert age > 1
            c.limits.append('Untouched state advanced to the stated height without intervening blocks.')
    assert {k: v for k, v in state.items() if k.startswith(('cd', 'ce'))} == prior
    if i in T_CASES | U_CASES:
        assert linked(c.blocks[0], c.blocks[1]) == 'child'
    want = 100 if i <= 33 else 1000
    assert dollars(state, STORE['M']) == want*HAC
    c.out['account_opening'] = f'M={want}' + (', S=2' if adjustment else '')


def storage_path(c, age):
    i = c.i
    sites = c.sites(c.f)
    path = PATHS[i]
    if i <= 30 and i not in (7, 9, 10, 11, 12, 13):
        path = 'CALLEXT '+path
    expected = [(n, op) for n, part in enumerate(path.split(' / '), 1) for op in part.split()]
    assert [(int(s['tx']), s['opcode']) for s in sites] == expected
    c.out['legs_or_operations'] = path
    c.out['metadata_or_reads'] = ','.join(input_sites(i, sites)) or '-'
    frames = sorted(c.get('frames'), key=lambda r: (int(r['tx']), int(r['frame'])))
    if i in (29, 30, 32, 33, 40):
        no = {29: 2, 30: 2, 32: 1, 33: 2, 40: 0}[i]
        assert frames[no]['result'] == ('U8(1)' if i == 30 else 'Bool(true)')
        assert len(frames) == {29: 6, 30: 4, 32: 4, 33: 3, 40: 1}[i]
    if i in (3, 5, 7, 10, 11, 13, 15, 16, 21, 24, 26, 28):
        assert sites[-1]['resume'] == '-'
    if i in (11, 13):
        assert len(frames) == (2 if i == 11 else 1)
    if i == 26:
        assert 'storage gas limit exceeded: used 721024 > limit 111911' in c.b['error']
    if i == 29:
        c.limits.append('The two transient writes are visible at VM sites. The overlay never received the reverted child batch. The provisional rebate is derived.')
    # Compare reported storage charge and rebate with the gross/net pair,
    # preserving diagnostics as distinct from the block-level receipts.
    if c.b['outcome'] == 'ACCEPT':
        expected_costs = list(map(int, re.search(r's=([0-9,]+\d|\d)', c.row['cost'])[1].split(',')))
        expected_rebate = int((re.search(r'b=(\d+)', c.row['cost']) or [0, 0])[1])
        notes = [re.fullmatch(r'meter=\[(\d+), (\d+), (\d+), (\d+)\] rebate=(\d+) error=None', n)
                 for n in c.packet['notes'] if n.startswith('meter=')]
        assert len(expected_costs) == len(c.b['gas'])-1
        for tx, s in enumerate(expected_costs, 1):
            a, r, storage, jcost, rebate = map(int, notes[tx-1].groups())
            assert storage == s and rebate == expected_rebate
            gross = a+r+s+jcost
            assert c.b['gas'][tx] == [gross, max(0, gross-rebate)]
            if i in (29, 32):
                assert jcost == 80
    # Physical events that a final snapshot alone cannot establish.
    writes = [w for w in c.writes(c.f) if w['key'].startswith(('cd', 'ce'))]
    if i in (2, 19, 20):
        assert [(w['op'], w['key']) for w in writes] == [(op, STATUS if i == 2 else KEY) for op in ('delete', 'write')]
    if i == 6:
        def key(role, size):
            raw = bytes.fromhex(STORE[role])+b'Z'*size
            return 'cd'+('00'+raw.hex() if len(raw) <= 32 else '01'+sha3_256(raw).hexdigest())
        assert [w['key'] for w in writes] == [key('A', s) for s in (10, 11, 12)]+[key('B', 11), key('A', 11)]
    if i == 8:
        assert [(w['key'], w['new']) for w in writes] == [(STATUS, '000101010207'), ('ce'+STORE['L'], '000101010209')]
    if i in (5, 7, 10, 16, 21, 24, 26, 33, 40):
        assert writes and all(w['disposition'] == 'reverted' for w in writes)
    if i == 28:
        assert [w['disposition'] for w in writes] == ['unpublished', 'unpublished', 'reverted']
        assert writes[1]['new'] == writes[2]['old'] == slot(age, 2376, 2400, Y)
    if i in (29, 30):
        assert writes[0]['key'] == STATUS and writes[0]['new'] == '000101010201'
    if i == 31:
        assert [w['new'] for w in writes] == [slot(0, 2400, 0)]*2 + [slot(0, 2400, 0, Y)]*2 + ['0001010108000c'+Y.hex()]
    if i == 32:
        assert [w['new'] for w in writes] == [slot(0, 3200, 0, Y)]
    if i in (39, 40):
        assert [w['new'] for w in writes[:3]] == [slot(100, 0, 2400), slot(100, 2400, 2400), '000101010201']


def raw_budget(balance, capacity=1000000):
    return f'01{balance:024x}{capacity:024x}'


def offer(raw, role='M'):
    assert raw[0] == 3 and raw[6:27].hex() == STORE[role]
    assert raw[27:32].hex() == 'f401010001' and raw[-101:-99].hex() == '0001' and raw[-2:] == b'\x63\0'
    reader = accounting.Reader(raw[32:-101])
    op = reader.number(2)
    paid = reader.amount()
    assert paid % U238 == 0 and op in (40, 41)
    # Deployment excludes the 10 envelope bytes and adds 64 bytes.
    # Amendment excludes the target address and two envelope bytes.
    size = len(reader.b)-reader.p+(54 if op == 40 else -23)
    return size, paid//U238


def budget_writes(c, index):
    return [int(w['new'], 16) for w in c.writes(index) if w['key'] == BUDGET and w['tx'].isdigit()]


def price(c):
    i, b, before = c.i, c.b, opening(c.b)
    if i == 38:
        balance = 1_000_000
        for n, p in enumerate(c.blocks[:65]):
            assert p['outcome'] == 'ACCEPT' and p['height'] == H-65+n
            assert linked(p, c.blocks[n+1]) == 'child'
            size = min(16384, balance)
            period = 10*max(1, (1_000_000-balance+999)//1000)
            lengths = [8192, 8192] if n < 64 else [15424]
            assert [offer(raw, 'W') for _, raw in c.transactions(n)] == [(v, v*period*50000) for v in lengths]
            assert budget_writes(c, n)[-1] == size
            balance += 1000-size
            assert closing(p)['12'] == raw_budget(balance)
        assert balance == 1000
        c.out['prior'] = '65 signed blocks with 64x16384 and then 15424 discounted bytes'
    if i in (36, 37, 41):
        size = {36: 2000, 37: 2001, 41: 3001}[i]
        assert [offer(raw, 'W') for _, raw in c.transactions(0)] == [(size, size*500000)]
        assert budget_writes(c, 0) == [size]
        c.out['prior'] = f'{size} discounted bytes at H-1'
    offers = {
        34: [(8192, 4096000000), (8192, 4096000000), (128, 64000000000)],
        35: [(8192, 4096000000), (8193, 4096499999999)],
        36: [(128, 64000000)], 37: [(128, 64000000)], 38: [(1000, 499500000000)],
        39: [(256, 128000000)], 40: [(256, 128000000)],
        41: [(2500, 2500000000)], 42: [(192, 0), (192, 32000000)],
    }[i]
    if i <= 40:
        actual = [offer(raw) for row, raw in c.transactions(c.f) if row['action_kinds'] in ('0028', '0029')]
    else:
        assert linked(c.blocks[0], b) == 'child' and c.row['reach'] == 'MODEL'
        wire = bytes.fromhex(b['wire'])[131:]
        actual = [offer(wire)] if i == 41 else [offer(wire[:275]), offer(wire[275:])]
        c.limits.append('Custom active parameters, no passive model overlay.')
        if i == 41:
            tip = c.models[1]
            assert linked(b, tip) == 'child' and closing(tip)['12'] == raw_budget(1999499, 2000000)
            c.links.append('model1:child:ACCEPT')
        else:
            other = c.blocks[1]
            assert opening(other) == before and other['wire'] == b['wire'] and other['outcome'] == 'REJECT'
            c.links.append('1:ordinary:REJECT')
    assert actual == offers
    parent = {36: 999000, 37: 998999, 38: 1000, 41: 997999}.get(i, 1000000)
    assert before.get('12', raw_budget(1000000)) == raw_budget(parent)
    cap = 2000000 if i == 41 else 1000000
    start = parent+cap-1000000
    periods = 10*max(1, (1000*(cap-start)+cap-1)//cap)
    used, history = 0, []
    for index, (size, amount) in enumerate(offers):
        m = size-([192, 128][index] if i == 42 else 0)
        if amount >= 10000*m*50000:
            continue
        if amount < periods*m*50000:
            assert i == 37 and periods*m*50000 == 128000000
        elif m+used > min(start, 16384):
            assert i == 35 and m == 8193 and used == 8192
        else:
            used += m
            history.append(used)
    if i <= 40:
        assert budget_writes(c, c.f) == history
    if b['outcome'] == 'ACCEPT':
        expected = sum(v for _, v in offers)
        assert expected == int(re.search(r'burns (\d+) u238', c.row['cost'])[1])
        assert closing(b)['12'] == raw_budget(min(cap, start-used+cap//1000), cap)
    c.out['pricing_u238'] = ','.join(f'{m}@{v}' for m, v in offers)
    if not PATHS.get(i):
        c.out['legs_or_operations'] = f'B={start} p={periods} D={used}'


def store_controls(c):
    i = c.i
    offsets = {1: [100], 2: [1], 4: [1], 6: [1, 1], 8: [1], 9: [11], 12: [1],
               13: [], 14: [100], 17: [200], 18: [299, 300], 19: [299], 20: [299],
               22: [75, 76, 151], 23: [2], 24: [100], 25: [101], 27: [2, 2],
               29: [2], 31: [75], 32: [1], 34: [], 36: [1], 38: [1], 39: []}
    wants = {
        1: [[8, None]], 2: [[None, None]], 4: [[b'']], 5: [[None, None]], 6: [[None], [X]],
        9: [[(89, 100)]], 10: [[(90, 100)]], 11: [[None, None]], 12: [[X]],
        14: [[(0, 100)]], 15: [[None, X]], 16: [[None, X]], 17: [[(0, 300)]],
        18: [[(0, 1)], [None]], 19: [[None]], 20: [[(1, 0)]], 21: [[None]],
        22: [[(1, 75)], [(0, 75)], [None]], 23: [[(2999999, 300000)]],
        27: [[(91, 93)], [None, PATCH]], 29: [[(98, 100)]], 30: [[None, X]],
        31: [[Y, None]], 32: [[(99, 0)]], 40: [[(0, 100)]],
    }
    heights = offsets.get(i, [c.b['height']-H])
    assert len(heights) == len(c.blocks)-c.f-1
    for index, h in enumerate(heights):
        pos = c.f+1+index
        link = c.continuation(pos)
        b = c.blocks[pos]
        assert b['outcome'] == ('REJECT' if i == 25 else 'ACCEPT') and b['height'] == H+h
        if 'Same parent' in c.row['next']:
            assert link == 'sibling'
        sites = c.sites(pos)
        if i in wants:
            reads(sites, wants[i][index])
        if i == 8:
            assert not sites and not list(c.transactions(pos))
            assert closing(b)[STATUS] == '000101010207' and closing(b)['ce'+STORE['L']] == '000101010209'
            c.limits.append('H+1 retained status checked in an empty block. The two named SGET calls are absent.')
        if i == 11:
            assert [s['opcode'] for s in sites] == ['CALLEXT', 'SGET', 'SLOAD']
            c.limits.append('Ext Edit SGET/SLOAD Nil. The named View SSTAT continuation is absent.')
        if i == 26:
            split_u(c, pos)
        if i in (35, 37):
            amounts = [offer(raw) for _, raw in c.transactions(pos)]
            assert amounts == ([(8192, 4096000000), (8193, 4096500000000)] if i == 35 else [(128, 128000000)])
            assert budget_writes(c, pos) == ([8192] if i == 35 else [128])
        if i in (36, 38):
            assert not list(c.transactions(pos))
            assert closing(b)['12'] == raw_budget(1000000 if i == 36 else 2000)
    if i in (14, 21):
        c.limits.append('State projection and signed SSTAT only. No HTTP tip query capture.')
    if i in (34, 39):
        c.limits.append('Projection from the committed data. No subsequent signed block.')


def store(c):
    i, b = c.i, c.b
    age = int((re.match(r'H\+(\d+)', c.row['sequence']) or [0, 0])[1])
    assert b['height'] == H+age
    if i <= 40:
        storage_start(c, opening(b), age)
        rows = list(c.transactions(c.f))
        assert len(rows) == {28: 2, 34: 3, 35: 2, 39: 2}.get(i, 1)
        for r, raw in rows:
            assert (r['kind'], r['principal'], r['fee'], r['tier']) == ('3', STORE['M'], 'f40101', '99')
            assert r['supplied'] == r['required'] == STORE['M']
            assert raw[-2:] == b'\x63\0'
        if i in PATHS:
            storage_path(c, age)
        store_controls(c)
    else:
        assert dollars(opening(b), STORE['M']) == 1000*HAC
        c.out['account_opening'] = 'M=1000'
    if i >= 34:
        price(c)
    return c.finish()


def run(journals, checks, output):
    cases = {r['id']: r for topic in ('ASSET', 'STORE') for r in j.read('topics/'+topic)}
    assert len(cases) == 74
    t = tables(checks, set(cases))
    lines = {}
    for n, packet, raw in j.journal(j.source(journals, 'semantic_assets'), set(cases)):
        k = packet['id']
        assert k not in lines
        try:
            c = Case(t, cases[k], packet, n, sha256(raw).hexdigest())
            lines[k] = (asset if k.startswith('ASSET-') else store)(c)
        except Exception:
            print(f'At {k}', file=sys.stderr)
            raise
    assert lines.keys() == cases.keys()
    j.tsv(output, [lines[k] for k in cases])
    print('First captures', dict(Counter((r['reach'], r['outcome']) for r in lines.values())))


if __name__ == '__main__':
    run(*map(Path, sys.argv[1:]))
