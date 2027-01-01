"""Check frozen receiver predictions against signed histories and local meters."""

from collections import Counter
from functools import lru_cache
import hashlib
from pathlib import Path
import re
import sys

from contract_traces import close
from journals import by_id, journal, receiver, source, tsv
import receipts
from accounting import Reader
from portfolio import asset

HAC = 100_000_000
ZHU = 10**240
REWARD = 8 * HAC
FEE = 10_000
PRICE = 500
H = 900_000
TOPICS = set("""
TIL RID LIV PIV RSP OBS LMR SGX DRN HFL LCK CBK RLY SIG LIF SET GRT PEN TRI
ORD TAG DMC HOOK INT BND MND
""".split())
METER = re.compile(
    r'H(\d+) tx(\d+) \[(\d+), (\d+), (\d+), (\d+)\] gross (\d+) exit (None|Some\(.+\))'
)
HEAD = re.compile(r'head=(\d+) P=(\d+) M=(\d+) burn=(\d+)')


def numbers(raw):
    return list(map(int, re.findall(r'\d+', raw)))


def amount(n):
    quotient, remainder = divmod(n, ZHU)
    assert remainder == 0
    return quotient


def balance(state, address, asset='HAC'):
    raw = state.get('0b'+address)
    if raw is None:
        return 0
    parser = Reader(bytes.fromhex(raw))
    n = parser.balance().get(asset, 0)
    parser.finished()
    return amount(n) if asset == 'HAC' else n


@lru_cache(maxsize=None)
def contract(owner, nonce):
    body = bytes.fromhex(owner) + nonce.to_bytes(4, 'big')
    digest = hashlib.sha3_256(body).digest()
    return '01' + hashlib.new('ripemd160', digest).hexdigest()


def slots(state, addr):
    """The status format distinguishes absent, zero, false and empty bytes."""
    raw = state.get('ce'+addr)
    if raw is None:
        return {}
    r = Reader(bytes.fromhex(raw))
    out = {}
    previous = b''
    for _ in range(r.number(2)):
        key = r.take(r.number(1))
        assert key > previous
        previous = key
        kind = r.number(1)
        if kind == 1:
            value = (False, True)[r.number(1)]
        elif 2 <= kind <= 6:
            value = r.number(2**(kind-2))
        elif kind == 8:
            value = r.take(r.number(2))
        else:
            assert kind == 9
            value = r.take(21).hex()
        out[key.decode('latin1')] = kind, value
    r.finished()
    return out


def payer(b):
    # Header, fixed coinbase, first regular type and timestamp, then address
    # or a count (biased by 21) followed by the main address.
    wire = bytes.fromhex(b['wire'])
    assert wire[89] == 0 and wire[131] in (2, 3)
    pos = 137 + (wire[137] > 20)
    assert wire[pos] == 0
    return wire[pos:pos+21].hex()


def publication(block, payer_addr, transfers=None, conditions=None):
    """Decode posted fees, gas precharges, refunds and surviving AST events."""
    body = receipts.Record(bytes.fromhex(block['receipts']))
    assert body.number(1) == 3 and body.take(32).hex() == block['hash']
    selected = {(body.var(), body.var()) for _ in range(body.var())}
    n = body.var()
    assert {(0,0),(1,1),(1,3),(2,1),(3,1),(3,2)} <= selected
    assert n == len(block['gas'])
    ballots, charged = [], []
    for i in range(n + 1):
        if i < n:
            gas = body.gas()
            assert gas == block['gas'][i]
        fee, precharge, burned = None, 0, 0
        legs = []
        for path, selector, ver, p in body.paths(selected):
            if selector == (1, 1):
                assert not path and ver == 1 and fee is None
                owner, fee = p.take(21).hex(), amount(p.amount())
                assert owner == payer_addr and fee == FEE and p.number(1) == 0
            elif selector == (1, 3):
                assert not path and ver == 1 and not precharge
                assert p.take(21).hex() == payer_addr
                precharge, burned = amount(p.amount()), amount(p.amount())
                assert precharge >= burned
                if p.number(1):
                    assert amount(p.amount()) == precharge - burned
            elif selector == (2, 1):
                assert ver == 1 and path and 0 < i < n
                debtor = p.take(21).hex()
                creditor = p.take(21).hex()
                serial, units = asset(p)
                legs.append((debtor, creditor, serial, amount(units) if serial == 1 else units, p.var(16)))
            elif selector == (3, 1):
                assert ver == 1 and path
                verdict = p.number(1)
                assert verdict in (0,1)
                if conditions is not None:
                    conditions.append(verdict)
            elif selector == (3, 2):
                assert ver == 1 and path
                size = p.number(1)
                if size == 255:
                    size += p.var()
                bits = p.take((size + 7)//8)
                assert int.from_bytes(bits, 'little') < 2**size
                ballots.append((i, path, bits.hex()))
            else:
                continue
            p.finished()
        if 0 < i < n:
            assert fee == FEE and burned == PRICE * gas[1]
            charged.append((precharge, burned))
            if transfers is not None:
                transfers.append(legs)
    body.finished()
    return ballots, charged


def primary(record, row):
    key = record['id']
    seq = record['blocks']
    if key == 'HOOK-037':
        # Separate evidence of the earlier strict refusal, never a model block.
        pos = next(i for i, b in enumerate(seq) if b['height'] == H)
    else:
        pos, = receiver.focal(key, row, record)
    offsets = [i for i in range(pos + 1) if seq[i]['height'] >= H]
    start = 0
    if key.split('-')[0] in receiver.GRAPH:
        start = len(offsets) - 1
    return offsets[start:], start


def metered(record, count, skip):
    if record['id'].startswith('SIG-') and record['notes'][1].startswith('H='):
        return [(None, [], None)]
    groups, txs = [], []
    for line in record['notes']:
        if match := METER.fullmatch(line):
            height, index, c, r, s, j, gross = map(int, match.groups()[:7])
            assert index == len(txs) + 1 and c+r+s+j == gross
            txs.append(((c, r, s, j), match[8]))
        if match := HEAD.fullmatch(line):
            assert txs
            groups.append((height, txs, tuple(map(int, match.groups()))))
            if len(groups) == count + skip:
                return groups[skip:]
            txs = []
    raise ValueError('incomplete primary history')


class Case:
    def __init__(self, record, row):
        self.key = record['id']
        self.topic = self.key.split('-')[0]
        self.n = int(self.key.split('-')[1])
        self.row = row
        self.record = record
        self.cost = row['cost']
        self.commit = row['commit']
        self.path = row['path']
        self.observe = row['observe']
        self.offsets, skip = primary(record, row)
        self.blocks = [record['blocks'][i] for i in self.offsets]
        self.final = self.blocks[-1]
        self.ok = self.final['outcome'] == 'ACCEPT'
        self.initial = dict(self.blocks[0]['publication']['opening'])
        self.end = close(self.final)
        self.p = payer(self.final)
        self.miner = self.final['wire'][180:222]
        self.notes = record['notes']
        self.meters = metered(record, len(self.blocks), skip)
        self.local, self.kept, self.ballots = [], [], []
        self.transfers, self.conditions = [], []
        self.fees = self.burn = self.refund = self.rewards = 0
        self.checked = []
        self.evidence = []
        self.failure = '-'
        self.after = '-'
        self.check_history()

    def a(self, nonce=1):
        return contract(self.p, nonce)

    def bal(self, address, symbol='HAC'):
        return balance(self.end, address, symbol)

    def state(self, nonce=1):
        return slots(self.end, self.a(nonce))

    def check_history(self):
        previous = None
        for b, (height, txs, head) in zip(self.blocks, self.meters, strict=True):
            passed = b['outcome'] == 'ACCEPT'
            assert self.p == payer(b) and self.miner == b['wire'][180:222]
            if previous is not None:
                assert previous['outcome'] == 'ACCEPT' and b['height'] == previous['height']+1
                assert b['parent'] == previous['child']
                assert b['publication']['before'] == previous['publication']['after']
            previous = b
            if not passed:
                assert b is self.final
                assert b['publication']['status'] == 'UNCHANGED'
                assert b['publication']['before'] == b['publication']['after']
                assert not any(key in b for key in ('child', 'gas', 'changes', 'receipts'))
            if height is None:
                assert self.topic == 'SIG' and not passed and not txs
                assert self.n <= 10 and self.notes[0] == self.observe.split(',')[0]
                assert b['error'] in self.notes[1]
                self.failure = 'static'
                continue
            assert b['height'] == height
            assert all(text == 'None' for _, text in txs[:-1])
            assert (txs[-1][1] == 'None') == passed
            vectors = [parts for parts, _ in txs]
            self.local.extend(vectors)
            burned = 0
            if passed:
                assert b['publication']['status'] == 'COMMIT_REOPEN'
                assert [sum(v) for v in vectors] == [cost[0] for cost in b['gas'][1:]]
                ballots, charges = publication(b, self.p, self.transfers, self.conditions)
                self.ballots.extend(value for _, _, value in ballots)
                self.fees += len(txs) * FEE
                self.rewards += 1
                self.kept.extend(vectors)
                burned = sum(cost for _, cost in charges)
                self.burn += burned
                self.refund += sum(escrow - cost for escrow, cost in charges)
                assert len([k for k, a, v in b['changes'] if k.startswith('0a')
                            and a is None and int(v, 16) == height]) == len(vectors)
            else:
                message = txs[-1][1][5:-1]
                assert message in b['error'], (message, b['error'])
                self.failure = f'{height}.{len(txs)}'
            end = close(b)
            assert head == (height-int(not passed), balance(end, self.p),
                            balance(end, self.miner), burned), head
        assert self.ok == (self.row['decision'] == 'ACCEPT')
        assert self.bal(self.miner) - balance(self.initial, self.miner) == (
            self.rewards * REWARD + self.fees)
        self.checked.append('strict')
        if self.local:
            self.checked.append('local')
        if self.key == 'HOOK-037':
            assert 'ActDisabled(223)' in self.final['error']
            assert any('OutOfCallDepth(407)' in line for line in self.notes)
            self.checked.append('separate-model')


def subtotal(costs):
    return [sum(v[i] for v in costs) for i in range(4)]


def load_cost(state, only=None):
    return sum(32 + (len(raw)//2 + 63)//64 for key, raw in state.items()
               if key.startswith('c9') and (only is None or key[2:] == only))


def e_cost(case):
    """Check the frozen entry/letter floors and the actual attempted edges."""
    caps = {'6': [3, 5, 5, 3, 5], '5': [4, 6, 4, 2, 6], '4': [5, 7, 4, 2, 7],
            '3': [5, 6, 3, 2, 7], '2': [5, 5, 1, 0, 7]}
    if case.topic == 'CBK':
        entries = re.findall(r'E\(([0-9,]+)\)', case.cost)
        assert len(entries) == len(case.local)
        for vector, (c, r, s, j) in zip(entries, case.local):
            m, w, p, d, a, edges = numbers(vector)
            assert c >= 48*m + 64*w + 80*(p+d) + 49*a
            assert r >= 6*a and j == edges*40
            if match := re.search(r'\bS(\d+)', case.cost):
                assert s == int(match[1])
            if match := re.search(r'\bb(\d+)', case.cost):
                if case.ok:
                    gross, net = case.final['gas'][1]
                    assert gross - net == int(match[1])
    else:
        groups = case.cost.split(' // ')
        for group, (_, txs, head) in zip(groups, case.meters, strict=True):
            parts = group.split(' / ')
            assert len(txs) == len(parts) or (len(txs) < len(parts) and txs[-1][1] != 'None')
            for part, ((c, r, s, j), error) in zip(parts, txs):
                if 'only' in part:
                    assert c+r+s+j == 0
                    continue
                m = w = p = d = count = 0
                if match := re.search(r'E\(([0-9,]+)\)', part):
                    m, w, p, d, count = numbers(match[1])
                elif match := re.search(r'T(\d)', part):
                    m, w, p, d, count = caps[match[1]]
                else:
                    assert 'V' in part or 'G' in part
                letters = w + int('plus one letter' in part)
                floor = 48*(m + part.count('V')) + 64*w + 80*(p+d+part.count('G')) + 49*letters
                assert c >= floor and r >= 6*letters and j == 40*count
                if 'budget 147' in part:
                    assert c+r+s == 0 and j == 120 and 'gas has run out' in error


def compare_cost(case):
    t, cost = case.topic, case.cost
    local = case.local
    c, r, s, j = subtotal(local)
    kc, kr, ks, kj = subtotal(case.kept)
    check = 'exact-gas'
    if t in {'LIV', 'OBS', 'DMC', 'PIV', 'LMR', 'TIL'}:
        a, b, d, e, total = numbers(cost)[:5]
        assert local == [(a, b, d, e)] and sum(local[0]) == total
    elif t in {'DRN', 'BND'}:
        a, b, *rest = numbers(cost)
        d, e = (0, rest[0]) if t == 'DRN' else rest[:2]
        cold = load_cost(case.initial)
        assert local == [(a, b+cold, d, e)]
        if 'gross' in cost.lower():
            assert numbers(cost)[-1] + cold == c+r+s+j
    elif t == 'RID':
        terms = cost.partition(',')[0].split(' / ')
        for vector, term in zip(local, terms, strict=True):
            values = numbers(term)
            if len(values) == 1:
                assert sum(vector) == values[0] == 0
            else:
                assert [*vector, sum(vector)] == values
    elif t in {'SGX', 'RSP'}:
        assert list(map(sum, local)) == numbers(cost.partition(',')[0])
        assert sum(map(sum, case.kept)) == int(re.search(r'retained U=(\d+)', cost)[1])
        check = 'transaction-totals'
    elif t == 'HFL':
        gross, gas, fees, business = map(int, re.findall(r'-?\d+', cost))
        assert sum(local[-1]) == gross and (case.burn, case.fees) == (gas, fees)
        assert case.bal(case.p) - balance(case.initial, case.p) + fees + gas == business
        check = 'focal-total'
    elif t in {'ORD', 'TRI', 'PEN', 'GRT', 'LCK', 'TAG'}:
        direct, compute, store, *published = numbers(cost)
        if t in {'GRT', 'LCK', 'TAG'}:
            direct *= 40
        assert c >= compute and j == direct and store == s
        assert ks == (published[0] if published else 0)
        check = 'storage-edges-floor'
    elif t == 'RLY':
        p, d, store, edges = numbers(cost)
        assert c >= 48+64+80*(p+d) and j == edges*40 and s == store
        check = 'storage-edges-floor'
    elif t == 'SIG':
        compute, direct, store = numbers(cost)[:3]
        assert c >= compute and direct == j and s == store
        check = 'storage-edges-floor' if local else 'static-refusal'
    elif t == 'MND':
        a, b, d, e, ca, cb, cd, ce = numbers(cost)
        assert c >= a and r >= b and (s, j) == (d, e)
        assert kc >= ca and kr >= cb and (ks, kj) == (cd, ce)
        check = 'storage-edges-floor'
    elif t == 'SET':
        rewards, fees, compute, direct, writes = numbers(cost)[:5]
        assert case.rewards == rewards and case.fees == fees
        assert c >= compute and j == direct and s >= writes and (s-writes) % 8 == 0
        check = 'edges-write-floor'
    elif t == 'CBK' and case.n >= 57:
        compute, resource = numbers(cost.split('C')[-1])[:2]
        first = case.a(1) if case.n == 65 else None
        assert c == compute and s == j == 0
        assert r == resource + load_cost(case.initial, first)
    elif t in {'CBK', 'LIF'}:
        e_cost(case)
        check = 'edges-entry-floor'
    elif t == 'HOOK':
        if 'entries 0' in cost:
            assert c == 0
        elif cost.startswith('BASE includes'):
            assert c >= numbers(cost)[0]
        if 'attempts ' in cost:
            assert j == int(re.search(r'attempts (\d+)', cost)[1])
        check = 'entry-floor' if case.ok else 'no-new-debit'
    else:
        assert t == 'INT'
        assert c >= sum(map(int, re.findall(r'\bC(\d+)', cost)))
        assert r >= sum(map(int, re.findall(r'\bR(\d+)', cost)))
        if term := re.search(r'\bJ(\d+)', cost):
            assert j == int(term[1])
        else:
            assert j == 0
        store = re.search(r'\bS(\d+)',cost)
        assert s == (int(store[1]) if store else 0)
        check = 'operation-floor'
    case.checked.append(check)
    for label, number in re.findall(r'\b(burn|refund|fees?|Gas|Published gas) (\d+)', cost):
        observed = {'refund': case.refund, 'fee': case.fees, 'fees': case.fees}.get(label, case.burn)
        assert observed == int(number), (cost, label, observed)
    if 'no chain debit' in cost or '0 on chain' in cost:
        assert case.burn == case.fees == 0


@lru_cache(maxsize=None)
def table(name):
    return by_id('hvm/' + name)


def fixture_labels():
    profiles = {
        'GRT': 'O', 'ORD': 'O', 'PEN': 'O', 'TRI': 'O', 'bindings': '',
        'hooks': 'OIN', 'typed': 'OIN', 'relay': 'OI', 'metered': 'OI',
        'intent': 'O', 'cbk-epochs': 'O', 'cbk-capacity': 'O', 'lif': 'IO',
        'float': 'IO', 'mandate': 'O', 'settlement': 'IO', 'labels': 'O',
        'OBS': 'O', 'consent': 'ION', 'stamps': 'O', 'drain': '',
    }
    for topic, name in (('TIL', 'message-reads'), ('RID', 'ticket-reuse'), ('SGX', 'grant-sequence')):
        for row in table(name).values():
            profiles[topic+'/'+row['profile']] = {'RID':'INO','TIL':'IO','SGX':'I'}[topic]
    for topic, name in (('LMR', 'lock-meter'), ('LIV', 'live-reads')):
        for row in table(name).values():
            profiles[topic+'/'+row['profile']] = 'O'
    for profile, roles in sorted(profiles.items()):
        for role in 'P' + roles:
            yield f'receivers/{profile}/{role}'
    yield from ('TAG.O', 'TAG.N', 'mandate/O', 'mandate/N', 'receivers/settle/G',
                'PEN old', 'PEN new', 'ORD X', 'ORD Y', 'ORD Z')


def public_fixtures():
    """Optional regeneration of public fixture addresses from the Rust test labels."""
    from cryptography.hazmat.primitives.asymmetric import ec
    from cryptography.hazmat.primitives.serialization import Encoding, PublicFormat
    print('label\taddress')
    for label in fixture_labels():
        seed = hashlib.sha256(label.encode()).digest()
        key = ec.derive_private_key(int.from_bytes(seed, 'big'), ec.SECP256K1())
        public = key.public_key().public_bytes(Encoding.X962, PublicFormat.CompressedPoint)
        digest = hashlib.new('ripemd160', hashlib.sha256(public).digest()).hexdigest()
        print(label, '00'+digest, sep='\t')


@lru_cache(maxsize=1)
def addresses():
    path = Path(__file__).parent.parent / 'receivers' / 'public_accounts.tsv'
    labels = dict(line.split('\t') for line in path.read_text().splitlines()[1:])
    assert set(labels) == set(fixture_labels()) and len(labels) == len(set(labels.values()))
    owners = {address: label[:-1] for label, address in labels.items() if label.endswith('/P')}
    return labels, owners


def who(case, label):
    labels, owners = addresses()
    return labels[owners[case.p]+label if len(label) == 1 else label]


def fallback(case, n, incremental=False):
    f = who(case, 'O')
    before = balance(case.initial, f) if incremental else 0
    observed = case.bal(f) - before
    assert observed == int(n)
    case.evidence.append(f'F={observed}')


def scripts(case):
    return [k[2:] for k in case.end if k.startswith('0b05')]


def slots_u8(keys, values):
    return {key: (2, int(v)) for key, v in zip(keys, values, strict=True)
            if str(v) not in ('-', '∅', 'Ø', 'n')}


def ticket(n):
    return 8, bytes([248, 1, int(n)])


def cash_balances(c, roles, actual, expected, unit=1, symbol='HAC'):
    values = [c.bal(addr, symbol) for addr in actual]
    assert values == [int(n)*unit for n in expected], (roles, values, expected)
    c.evidence.append(roles+'='+'/'.join(str(n//unit) for n in values))


def status_is(c, nonce, expected):
    observed = c.state(nonce)
    assert observed == expected, (nonce, observed, expected)
    c.checked.append(f'status-{nonce}')


def decision_path(c, expected):
    assert c.ballots == expected, (c.ballots, expected)
    c.checked.append('selection')


def check_named_ledger(c):
    for prefix, addr in (('P', c.p), ('W' if c.topic == 'OBS' else 'M', c.miner)):
        if match := re.search(r'\b'+prefix+r'=(\d+)', c.commit):
            assert c.bal(addr) == int(match[1]), (prefix, c.bal(addr), match[1])
            c.checked.append(prefix)
    if match := re.search(r'Head (\d+)', c.commit):
        assert c.final['height'] - int(not c.ok) == int(match[1])
    if match := re.search(r'\bx=(\d+)', c.observe):
        if c.topic in {'RID', 'RSP', 'HFL', 'SGX'}:
            assert balance(c.initial, c.p) == int(match[1])
    if c.topic in {'HFL', 'SGX', 'RID', 'RSP', 'TIL'}:
        markers = re.findall(r'@(\d+)', c.commit)
        assert list(map(int, markers)) == [b['height'] for b in c.blocks for _ in b.get('gas', [])[1:]]
        c.checked.append('id-heights')


def check_read(c):
    t, msg = c.topic, c.commit
    a = c.a()
    if t == 'TIL':
        i, v, r, s = re.search(r'I(\d+)V(\d+)\.r(\w)\.s(\w)', msg).groups()
        cash_balances(c, 'IV', [who(c,'I'), a], [i, v], HAC)
        expect = slots_u8('\x02', [s])
        if r != 'n':
            expect['\x01'] = ticket(r)
        if c.ok:
            decision_path(c, [re.search(r'sel(\d+)', c.path)[1]])
    elif t == 'RID':
        i, n, v, r, s, x, y = re.search(
            r'I(\d+)N(\d+)V(\d+)\.r(\w)\.s(\w)\.a(\w)\.b(\w)', msg).groups()
        cash_balances(c, 'INV', [who(c,'I'), who(c,'N'), a], [i, n, v], HAC)
        expect = slots_u8('ab', [x, y])
        for slot, value in (('\x01', r), ('\x02', s)):
            if value != 'n':
                expect[slot] = ticket(value)
        decision_path(c, re.findall(r'>(0[12])>', c.path)[:len(c.kept)])
    elif t == 'SGX':
        i, x, v, q, r = re.search(r'I(\d+)X(\d+)V(\d+)\.q(\w)\.r(\w)', msg).groups()
        script, = scripts(c)
        cash_balances(c, 'IXV', [who(c,'I'), script, a], [i, x, v], HAC)
        expect = slots_u8('\x01', [q])
        if r != 'n':
            expect['\x02'] = ticket(r)
        paths = {'grant': [], 'paid': ['03', '01'], 'late': ['03', '01'], 'stale': ['03', '01']}
        decision_path(c, [b for part in c.path.split(' / ')[:len(c.kept)]
                          for b in paths.get(part.split()[1], ['02'])])
    elif t in {'PIV', 'RSP'}:
        x, v, r, d = re.search(r'X(\d+)\.V(\d+)\.r([0-9a-f-]+)\.d([0-9a-f-]+)', msg).groups()
        script, = scripts(c)
        cash_balances(c, 'XV', [script, a], [x, v])
        expect = {slot: (8, bytes.fromhex(value)) for slot, value in (('\x01', r), ('\x02', d))
                  if value != '-'}
        parts = c.path.split(' / ')[:len(c.kept)]
        decision_path(c, [v for part in parts for v in re.findall(r'\b0[12348]\b', part)])
        if t == 'PIV':
            reads = numbers(c.observe.partition(', y=')[2].split(',')[1])
            measured = numbers(next(x for x in c.notes if x.startswith('provisional P reads ')))
            assert reads == measured
            c.checked.append('live-reads')
    elif t == 'LIV':
        value, u, n = re.search(r'A(\d+)\.U(\d+)\.K(\w+)', msg).groups()
        cash_balances(c, 'AU', [a,who(c,'O')], [value,u])
        assert c.bal(c.p) + c.burn + c.fees + int(value) + int(u) == balance(c.initial, c.p)
        expect = {'\x01': (5, int(n))} if n != 'nil' else {}
        reads = list(map(int, re.findall(r'=(\d+)', c.path.partition('. Votes')[0])))
        observed = numbers(next(x for x in c.notes if x.startswith('live P reads ')))
        assert reads == observed
        c.checked.append('live-reads')
    else:
        assert t == 'HFL'
        e, v, u, k = re.search(r'E(\d+)\.V(\d+)\.U(\d+)\.K(\d+)', msg).groups()
        cash_balances(c, 'EVU', [who(c,'I'), a, who(c,'O')], [e, v, u])
        expect = slots_u8('\x01', [k])
        step, op, p = re.search(r'At step (\d) ([ABC]), P=(\d+)', c.path).groups()
        assert len(c.local) == int(step) and c.row['sequence'][int(step)-1] == op
        c.checked.append('first-stop')
    status_is(c, 1, expect)


def ordered_scripts(state, host, n):
    image = state['c9'+host]
    addrs = [key[2:] for key in state if key.startswith('0b05')]
    assert len(addrs) == n and all(address in image for address in addrs)
    return sorted(addrs, key=image.index)


def edition(state, a):
    image = bytes.fromhex(state['c9'+a])
    metadata = bytes.fromhex(state['ca'+a])
    assert metadata == image[1:3]+len(image).to_bytes(4,'big')+hashlib.sha3_256(image).digest()
    return int.from_bytes(metadata[:2], 'big')


def graph_node(c, state, node):
    def fields(names):
        return [int(node[key]) for key in names.split()]

    def values(addresses, names):
        assert [balance(state, a) for a in addresses] == [HAC*n for n in fields(names)]

    t = c.topic
    if t in {'GRT', 'PEN'}:
        script, = [key[2:] for key in state if key.startswith('0b05')]
        if t == 'GRT':
            expect = {'s': (9, script), 'e': (2, int(node['status_b']))}
            values([script, c.a()], 'script_hac receiver_hac')
        else:
            expect = {'b': (9, script)}
            expect.update(slots_u8('exyrs', [node[key] for key in 'exyrs']))
            values([script, c.a(), who(c, 'PEN old'), who(c, 'PEN new')],
                   'script_hac escrow_hac o_hac n_hac')
        assert slots(state, c.a()) == expect
        assert slots(state, c.a(2)) == {'e': (2, 7)}
    elif t == 'TRI':
        assert slots(state, c.a(3)) == slots_u8('kxyz', fields('k x y z'))
        assert edition(state, c.a(1)) == int(node['L_rev'])
        scripts_xyz = ordered_scripts(state, c.a(2), 3)
        values([*scripts_xyz, c.a(3)], 'Sx_HAC Sy_HAC Sz_HAC A_HAC')
        assert int(node['charge']) == sum(fields('x y z'))
    else:
        assert t == 'ORD'
        assert slots(state, c.a()) == slots_u8('mq', fields('enrolled q_byte'))
        values([c.a()] + [who(c, 'ORD '+name) for name in 'XYZ'], 'A_HAC X_HAC Y_HAC Z_HAC')
        word = node['queue'].replace('-', '')
        assert int('0'+word, 4) == int(node['q_byte'])
        assert sum(map(int, node['owed'].replace('-', ''))) == int(node['A_HAC'])


def operations(c):
    """Split a named continuation into serial transactions or independent forks."""
    nxt = c.row['next']
    if c.topic in {'TRI', 'ORD'}:
        return [[nxt.split()[0]]]
    if c.topic == 'GRT':
        if nxt.startswith('Compare'):
            return [['old'], ['fresh']]
        if nxt.startswith('Renew'):
            return [['renew', 'fresh']]
        if nxt.startswith('Repeat old'):
            return [['old', 'revoke']]
        return [['fresh' if 'fresh' in nxt else 'old']]
    text = nxt.partition('.')[0]
    ops = re.findall(r'\b(?:old|fresh|renew|revoke|collect|takeO|lateO|lateN)\b',
                     text.replace('Collect', 'collect'))
    assert ops
    if nxt.startswith('Compare') or 'separately' in nxt:
        return [[op] for op in ops]
    return [ops]


def linked(b, later):
    parent = b.get('child', b['parent'])
    assert later['parent'] == parent and later['height'] == b['height']+int(b['outcome']=='ACCEPT')
    assert later['publication']['before'] == b['publication']['after']
    assert dict(later['publication']['opening']) == close(b)


def graph_case(c):
    model = receiver.GRAPH[c.topic]
    edges = table(model.lower()+'-edges')
    nodes = table(model.lower()+'-nodes')
    labels = [note for note in c.notes if note.startswith(model+'-')]
    attempts = [b for b in c.record['blocks'] if b['height'] >= H]
    assert len(labels) == len(attempts)
    pos = labels.index(c.observe.partition(',')[0])
    assert attempts[pos] is c.final

    def check_edge(index):
        edge, b = edges[labels[index]], attempts[index]
        before, after = dict(b['publication']['opening']), close(b)
        graph_node(c, before, nodes[edge['source']])
        graph_node(c, after, nodes[edge['target']])
        assert b['outcome'] == edge['decision']
        fallback = int(edge.get('retained_f_zhu', edge.get('F_zhu')))
        assert balance(after, who(c, 'O')) - balance(before, who(c, 'O')) == fallback
        if edge['decision'] == 'ACCEPT':
            votes, _ = publication(b, c.p)
            outer = [bits for _, path, bits in votes if len(path) == 1]
            published = edge.get('selection', edge.get('ballot'))
            assert outer == ([] if published == '-' else published.split('/'))
            for _, path, bits in votes:
                if len(path) > 1:
                    assert c.topic == 'ORD' and bits == '03'
        return edge

    edge = check_edge(pos)
    assert edge['target'] in c.commit
    node = nodes[edge['target']]
    if m := re.search(r'F\+(\d+)', c.commit):
        fallback(c, m[1], True)
    if c.topic == 'ORD':
        assert f"m={node['enrolled']} q={node['q_byte']}({node['queue']}) A={node['A_HAC']}" in c.commit
        assert f"paid={node['paid']} owed={node['owed']} valid={node['valid']}" in c.commit
    elif c.topic == 'TRI':
        assert f"L{node['L_rev']} k={node['k']} xyz={node['x']}{node['y']}{node['z']}" in c.commit
        assert f"A={node['A_HAC']} charge={node['charge']}" in c.commit
    elif c.topic == 'PEN':
        assert f"O/N due {node['due_o_hac']}/{node['due_n_hac']} HAC" in c.commit
        if c.ok:
            assert 'e/x/y/r/s='+'/'.join(node[x] for x in 'exyrs') in c.commit
            assert 'S/A/O/N='+'/'.join(node[x+'_hac'] for x in ('script','escrow','o','n')) in c.commit
    else:
        assert f"B.e={node['status_b']}" in c.commit
        if c.ok:
            assert f"S/B={node['script_hac']}/{node['receiver_hac']}" in c.commit
    c.checked.extend(['source-node', 'target-node', 'edge-selection'])
    observed = []
    for branch in operations(c):
        prev, origin = c.final, edge['target']
        for op in branch:
            pos += 1
            linked(prev, attempts[pos])
            step = check_edge(pos)
            assert step['source'] == origin and step['op'] == op
            if c.topic in {'ORD','TRI'}:
                assert step['target'] in c.row['next'] and step['result'] in c.row['next']
            origin, prev = step['target'], attempts[pos]
            observed.append(labels[pos]+'>'+origin)
    c.after = ','.join(observed)
    c.checked.append('named-next')
    c.evidence.append(edge['source']+'>'+edge['target'])


def aux(c, table_name):
    key = c.observe.partition(',')[0]
    row = table(table_name)[key]
    assert row['decision'] == c.final['outcome']
    c.evidence.append(key)
    return row


def schedule(c, retained):
    assert len(retained.replace('∅', '')) == len(c.kept)
    c.checked.append('retained-prefix')


def check_admin(c):
    t, msg = c.topic, c.commit
    if t == 'SET':
        row = aux(c, 'settlement')
        kept, rev, issued, s, b, customer, q, d, r, f, g = re.fullmatch(
            r'IDs (\S+), L rev (\d), issued (\d), S/B/C=(\d)/(\d)/(\d) atoms, '
            r'q/d/r=(.)/(.)/(.), F/G=(\d+)/(\d+) zhu', msg).groups()
        schedule(c, kept)
        assert edition(c.end, c.a()) == int(rev)
        assert bool(int(issued)) == ('112401' in c.end)
        serial = c.end.get('112401')
        if serial:
            assert serial.startswith('24010600')
            script = serial[8:50]
            assert script.startswith('05')
            cash_balances(c, 'SBC', [script,c.a(2),who(c,'I')], [s,b,customer], symbol=1025)
        else:
            assert s == b == customer == '0'
            assert not any(balance(c.end, key[2:], 1025) for key in c.end if key.startswith('0b'))
        status_is(c, 2, slots_u8('qdr', [q,d,r]))
        cash_balances(c, 'FG', [who(c,'O'),who(c,'receivers/settle/G')], [f,g])
        assert row['surviving_ids'] == kept
        choices = {'T': '01' if f == '0' else '02', 'W': '01' if g == '0' else '02'}
        decision_path(c, [choices[op] for op in kept if op in choices])
        c.checked.extend(['revision', 'issuance'])
    elif t == 'MND':
        row = aux(c, 'mandates')
        retained = row['retained']
        schedule(c, retained)
        assert msg.startswith('Parent' if retained == '∅' else 'BASE '+retained+' ')
        a, o, n, f = re.search(r'A/O/N=(\d+)/(\d+)/(\d+) HAC, F=(\d+) zhu', msg).groups()
        cash_balances(c, 'AON', [c.a(),who(c,'mandate/O'),who(c,'mandate/N')], [a,o,n], HAC)
        fallback(c, f)
        fields = msg.split('A(b,x,y,p,r,s)=(')[1].partition(')')[0].split(',')
        status_is(c, 1, slots_u8('bxyprs', fields))
        decisions = {'M': row['M_choice'], 'T': row['T_choice']}
        decision_path(c, [decisions[key] for key in retained if key in decisions])
        assert f"O/N due {row['O_due_HAC']}/{row['N_due_HAC']} HAC" in msg
        trace = next(s for s in c.notes if s.startswith('M ['))
        left, right = trace.split(' eligible party ')[0].split(' T ')
        for part, label in ((left,'M'),(right,'T')):
            if row[label+'_count'] != '-':
                assert f"(10, U8({row[label+'_count']}))" in part
        if row['D_write'] != '-':
            slot, value = row['D_write']
            assert f"({ord(slot)}, U8({value}))" in trace
        c.checked.append('quorum-trace')
    elif t == 'TAG':
        row = aux(c, 'tickets')
        retained, a, b, o, n, f = re.search(
            r'Keep (\S+)\. A,B,O,N=\((\d+),(\d+),(\d+),(\d+)\) HAC, F=(\d+)', msg).groups()
        schedule(c, retained)
        cash_balances(c, 'ABON', [c.a(),c.a(2),who(c,'TAG.O'),who(c,'TAG.N')], [a,b,o,n], HAC)
        fallback(c, f)
        for i, role, keys in ((1,'A','pt'), (2,'B','qdr')):
            expected = {k: (8, row[role+'_'+k].encode()) for k in keys if row[role+'_'+k] != '∅'}
            status_is(c, i, expected)
        assert f"A.t={row['A_t']}, B.d={row['B_d']}" in msg
        assert f"right {row['right']}, unpaid {row['open_HAC']} HAC" in msg
        votes = {'T': row['T_selection'], 'J': '01' if row['J_path']=='pay' else '02'}
        decision_path(c, [votes[k] for k in retained if k in votes])
    elif t == 'LCK':
        row = aux(c, 'stamps')
        s, z, a, f, val = re.search(
            r'S=(\d+), Z=(\d+), A=(\d+) HAC\. F=(\d+) zhu\. A.q=A.d=(.)', msg).groups()
        cash_balances(c, 'SZA', [*ordered_scripts(c.end, c.a(), 2),c.a()], [s,z,a], HAC)
        fallback(c, f)
        status_is(c, 1, slots_u8('qd', [val,val]))
        status_is(c, 2, {'q': (2,77)})
        assert c.rewards == int(row['blocks'])
        assert c.path.startswith(f"Second stamp {row['second_seen']}, {row['second_route']}")
        # Fallback amounts are 1 and 2 zhu, so the low two bits identify
        # exactly which of the retained payment actions selected fallback.
        n = 2 if c.ok else len(c.kept)
        decision_path(c, ['02' if int(f) & (1 << j) else '01' for j in range(n)])
    elif t == 'SIG':
        row = aux(c, 'consent')
        script, = scripts(c)
        if c.ok:
            u, s, b, f, val = re.search(
                r'U/S/B=(\d+)/(\d+)/(\d+) HAC, F=(\d+) zhu, B.k=(.)', msg).groups()
            assert c.ballots[-1] == ('02' if f == '1' else '01')
        else:
            u, s, b, f, val = '9','9','0','0','∅'
            if c.path.startswith('overlap'):
                assert 'overlaps intrinsic' in c.final['error']
            if c.path.startswith('wrong set'):
                assert any(x in c.final['error'] for x in ('length','undeclared'))
        cash_balances(c, 'USBV', [who(c,'I'),script,c.a(),who(c,'N')], [u,s,b,9], HAC)
        fallback(c, f)
        status_is(c, 1, slots_u8('k', [val]))
    elif t == 'RLY':
        s, a, k, z, f, d = re.fullmatch(
            r'S=(\d+), A=(\d+) HAC. A.k=(.), A.z=(.). F=(\d+), D=(\d+) zhu', msg).groups()
        script, = scripts(c)
        cash_balances(c, 'SA', [script,c.a(4)], [s,a], HAC)
        cash_balances(c, 'FD', [who(c,'O'),who(c,'I')], [f,d])
        for nonce in range(1,4):
            status_is(c, nonce, {})
        status_is(c, 4, slots_u8('kz', [k,z]))
        decision_path(c, [('01' if f=='0' else '02')] if c.ok else [])
    else:
        assert t == 'BND'
        row = aux(c, 'bindings')
        assert c.bal(c.a(2)) == int(row['A_HAC'])*HAC
        status_is(c, 1, {})
        expected = {}
        if c.ok:
            flags, letters = re.search(r'A.hur=(...), A.ab=(..)', msg).groups()
            expected = {k: (1,v=='t') for k,v in zip('hur', flags) if v != '.'}
            expected.update({k:(8,v.encode()) for k,v in zip('ab', letters)})
            decision_path(c, [row['selection']])
        status_is(c, 2, expected)
        emitted = next(line for line in c.notes if 'provisional writes ' in line)
        tries = int(row['tries'])
        assert 'captured '+row['queue_once'].strip('-')*tries+',' in emitted
        provisional = [f"({ord(k)}, Bool({str(v == 't').lower()}))"
                       for k, v in zip('hur', row['local_hur']) if v != '.'] * tries
        provisional.extend(f"({ord(k)}, Bytes([{ord(v)}]))"
                           for k, v in zip('ab', row['local_ab']) if v != '.')
        assert emitted.partition('provisional writes ')[2] == '['+', '.join(provisional)+']'
        c.checked.append('captured-queue')


def rent(c, addr, key, units, value):
    wanted = 'cd00'+addr+key
    raw = bytes.fromhex(c.end[wanted])
    assert len(raw) == 15 and int.from_bytes(raw[:5], 'big') == c.final['height']
    assert int.from_bytes(raw[5:9], 'big') == units
    assert raw[9:] == bytes([0,0,0,0,2,value])
    c.checked.append('rent')


def check_metered(c):
    if c.topic == 'DMC':
        r = aux(c, 'drain-meter')
        a, b, e, f = numbers(c.commit.replace('B=E=', 'B=0 E='))[:4]
        cash_balances(c, 'ABE', [c.a(),c.a(2),who(c,'I')], [a,b,e], symbol=1025)
        assert c.end['112401'] == c.initial['112401']
        fallback(c, f)
        count = 0
        for index, label, credit in ((1,'A',a),(2,'B',b)):
            rented = label+' rent 5220' in c.commit
            status_is(c, index, {'\x01': (2,2)} if credit == 1 and not rented else {})
            if rented:
                rent(c, c.a(index), '01', 5220*2100, 2)
                count += 1
        assert sum(k.startswith('cd') for k in c.end) == count
        decision_path(c, [('01' if b else '02')] if c.ok else [])
        assert f"bases {r['bases']}, misses {r['misses']}" in c.path
        assert c.notes[0].endswith(f"misses {r['misses']} bases {r['bases']}")
        n = int(re.search(r'n=(\d+)', c.observe)[1])
        assert f" n={n} " in c.notes[0] and int(r['lo'])<=n<=int(r['hi'])
        assert c.local == [(int(r['C']),int(r['R0'])+n,int(r['S']),int(r['J']))]
    elif c.topic == 'LMR':
        x, a, f = re.search(r'X=(\d+), A=(\d+) HAC, F=(\d+) zhu', c.commit).groups()
        script, = scripts(c)
        cash_balances(c, 'XA', [script, c.a()], [x,a], HAC)
        paid = re.search(r'PAID\d+', c.commit)
        status_is(c, 1, {'\x01': (8, paid[0].encode())} if paid else {})
        fallback(c,f)
        assert int(f) == balance(c.initial, c.p)-c.bal(c.p)-c.fees-c.burn
        decision_path(c, [('02' if int(a) else '04')] if c.ok else [])
        r = aux(c, 'lock-meter')
        assert c.notes[0].startswith(r['id']+' '+r['profile']+' m='+r['m']+' ')
        n = int(re.search(r'n=(\d+)', c.observe)[1])
        assert c.notes[0].endswith('n='+str(n)) and int(r['lo'])<=n<=int(r['hi'])
        assert c.local == [(int(r['C']),int(r['R0'])+n,int(r['S']),int(r['J']))]
    else:
        assert c.topic == 'DRN'
        r = aux(c, 'drain')
        p, n, pad = numbers(c.row['pre'])
        assert [p,n,pad] == [int(r[k]) for k in ('p','n','pad')]
        assert sum(k.startswith('c9') for k in c.end) == 2*p
        for index in range(p):
            x, y = c.a(2*index+1), c.a(2*index+2)
            assert balance(c.initial,x) == HAC and balance(c.initial,y) == 0
            assert c.bal(x) == HAC*int(not c.ok) and c.bal(y) == HAC*int(c.ok)
        marker = c.notes.index(r['id'])
        assert c.notes[marker+1] == (
            f"{r['route']} pad {pad}, {r['completed_D']} completed, first unpaid {r['first_unpaid']}")
        before, queued, completed = map(int, (r['before_D'],r['queued'],r['completed_D']))
        assert queued == 2*p+n and completed == min(queued,(18009-before)//81)
        assert c.local[0][0] == before+81*completed+int(not c.ok and before+81*completed < 18009)
        if c.ok:
            inner = {'keep':['03'], 'direct':[f'{2**p-1:02x}'], 'again':[]}[r['route']]
            decision_path(c, inner + [r['bitmap']])
        c.checked.append('paid-pairs')


def check_lif(c):
    sales, labels = c.commit.partition(']')[::2]
    a, b, receipt = sales.lstrip('[').split(',')
    a, b = int(a), int(b)
    script, = scripts(c)
    cash_balances(c, 'ABS', [c.a(5),c.a(6),script], [a,b,32-a-b], HAC)
    status_is(c, 5, slots_u8('xr', [a,receipt]) if a else {})
    status_is(c, 6, slots_u8('x', [b]) if b else {})
    for i in range(1, 5):
        status_is(c, i, {})
    labels = labels.split()
    revision = [0, sum(x.startswith(('U','Z')) for x in labels), 0, 0,
                labels.count('X'), labels.count('Y')]
    assert [edition(c.end, c.a(i)) for i in range(1,7)] == revision
    cash_balances(c, 'CF', [who(c,'I'),who(c,'O')], [labels.count('C'), 2*labels.count('F')])
    c.checked.append('editions')


def check_obs(c):
    p, q = '575459554941', '4858564d454b'
    to = who(c, 'O')
    paid = 'p→B' in c.commit
    owner = to if paid else c.p
    for name, address in ((p, owner), (q, to)):
        key = '0d'+name
        assert c.end[key][2:44] == address
        assert c.end[key][44:] == c.initial[key][44:]
    assert c.end['0d'+p].endswith('000200016100026263')
    for a, word in ((c.p, '' if paid else p), (to, q + (p if paid else ''))):
        raw = c.end.get('10'+a, '00000000')
        assert raw[:8] == f'{len(word)//2:08x}' and raw[8:] == word
        assert c.bal(a,'HACD') == len(word)//12
    if c.ok:
        expected = re.findall(r'(?:group|select|Z|Blob) ([0-9a-f]{2})\b', c.path)
        decision_path(c, expected)
    c.checked.extend(['title','owner-order','inscriptions'])


def payments(c, expected):
    """Compare the complete net HAC movement, stripping only BASE and gas."""
    accounts = {key[2:] for state in (c.initial, c.end) for key in state if key.startswith('0b')}
    actual = Counter({a: c.bal(a)-balance(c.initial,a) for a in accounts})
    actual[c.p] += c.fees + c.burn
    actual[c.miner] -= c.rewards*REWARD + c.fees
    assert dict((k,v) for k,v in actual.items() if v) == {k:v*HAC for k,v in expected.items() if v}
    c.checked.append('all-hac')


def status_tables(c, expected):
    observed = {key[2:]:slots(c.end,key[2:]) for key in c.end if key.startswith('ce')}
    assert observed == {c.a(i):m for i, m in expected.items() if m}, (observed, expected)
    c.checked.append('all-status')


def hook_frames(c):
    """Decode the local typed frame diagnostic, including abandoned calls."""
    n = c.n
    entries = [x.split('typed frames ')[1].partition(', surviving head')[0]
               for x in c.notes if 'typed frames ' in x]
    if n in (3,4,5,6,7,14,15,16,21):
        # The typed-asset tests use in-VM guards and export no frame arrays.
        assert not entries
        return
    actual, = entries
    a,b,p = c.a(),c.a(2),c.p

    def addr(address):
        return f'Address(Address(Fixed<21>(0x){address}))'

    def hac(address, qty=3):
        return f'[{addr(address)}, Bytes([248, 1, {qty}])]'

    def lock(kind, address, qty=3, msg=170):
        return f'[Bytes([{msg}]), U16({kind}), {addr(address)}, Bytes([248, 1, {qty}]), Nil]'

    if n in (1,2,8,11,12,17,19,20,22,23,36,39):
        frames = []
    elif n in (9,27,28):
        frames = [f'[{addr(x)}, U64(1025), U64(3)]' for x in ([b] if n==9 else [b,a])]
    elif n == 10:
        frames = [lock(14,b)]
    elif n == 13:
        frames = [lock(13,p),lock(14,p,2)]
    elif n == 18:
        frames = [lock(13,p,1)]
    elif n == 24:
        frames = [lock(13,p,1,187)]
    elif n == 25:
        frames = [hac(b),hac(a),hac(a,1),hac(b,1)]
    elif n == 26:
        frames = [hac(b)]
    elif n in (29,35,40,41,42,43):
        frames = [lock(13,p)]
    elif n == 31:
        script, = scripts(c)
        frames = [lock(14,b),hac(script),lock(14,b,2),hac(script,2)]
    elif n in (32,33,48,49,50):
        frames = [hac(b),hac(a)]
        if n == 33:
            frames.append(hac(who(c,'I'),2))
    elif n == 38:
        frames = [hac(who(c,'I'))]
    else:
        assert n in (30,34,37,44,45,46,47,51,52)
        frames = [hac(p)]
        if n == 51:
            frames.append(hac(p,2))
    assert actual == '['+', '.join(frames)+']'
    c.checked.append('typed-frames')
    c.evidence.append('frames='+str(len(frames)))


def check_hook(c):
    hook_frames(c)
    n = c.n
    if not c.ok:
        assert c.end == c.initial
        c.checked.append('unchanged')
        return
    move = {}
    state = {}
    if n in {3,31,33,41,45,47,50,51}:
        for i in {3:[1],31:[2],33:[2],41:[1],45:[2],47:[3],50:[1,2],51:[2]}[n]:
            value = 7 if n in (41,47) else 2 if n==31 else 1
            state[i] = {'k': (2,value)}
    status_tables(c, state)
    if 'M−1H, V+1H' in c.commit:
        move[c.p], move[who(c,'O')] = -1, 1
        if n != 50:
            decision_path(c, ['02'])
    if n in {1,13,41}:
        script, = scripts(c)
        shift = {1:3,13:-5,41:-3}[n]
        move = {c.p:-shift, script:shift}
    elif n in {3,25,48,50}:
        qty = 2 if n == 25 else 3
        move.update({c.a():-qty, c.a(2):qty})
    elif n in {4,7,14,16,27}:
        symbol = 'SAT' if n in (4,14) else 1025
        if n in (14,16):
            script, = [addr for addr in scripts(c) if balance(c.initial, addr, symbol)]
            origin = script
        else:
            origin = c.a()
        target = c.a(2)
        if n == 16:
            target, = [addr for addr in scripts(c) if addr != origin]
        qty = 0 if n==27 else 65537 if n==4 else 3
        assert c.bal(origin,symbol) == (70000 if n==4 else 9)-qty
        assert c.bal(target,symbol) == qty
        c.checked.append(str(symbol))
    elif n in {5,6,15,21}:
        target = c.p if n == 21 else c.a(2)
        titles = [x for x in c.end if x.startswith('0d') and c.end[x][2:44] == target]
        count = {5:2,6:1,15:2,21:200}[n]
        assert len(titles) == c.bal(target,'HACD') == count
        assert all(c.end[x][2:44] != c.initial[x][2:44] for x in titles)
        listing = c.end['10'+target]
        assert int(listing[:8],16) == 6*count
        assert set(re.findall('.{12}',listing[8:])) == {x[2:] for x in titles}
        c.checked.append('title-transfer')
    elif n == 31:
        script, = scripts(c)
        move = {script:-2, c.a(2):2}
    elif n == 33:
        move = {c.a():-3, c.a(2):1, who(c,'I'):2}
    elif n == 38:
        move = {who(c,'I'):-3, c.a(2):3}
    elif n in {45,47,51}:
        qty = 2 if n==51 else 3
        move = {c.p:-qty, c.a(3 if n==47 else 2):qty}
    else:
        assert move
    payments(c,move)


def check_callback(c):
    n, msg = c.n, c.commit
    t = c.topic
    assert t in {'CBK','INT'}
    move, state = {}, {}
    if not c.ok and not c.kept:
        assert c.end == c.initial
        c.checked.append('unchanged')
        return
    if t == 'CBK' and n >= 57:
        count = int(re.fullmatch(r'Paid\((\d+)\)', msg)[1])
        for i in range(count):
            move[c.a(2*i+1)] = -1
            move[c.a(2*i+2)] = 1
    else:
        order = (3,2) if t=='INT' else (3,4) if 10<=n<=15 else (2,1) if n==51 else (1,2)
        ids = {'A':order[0], 'B':order[1], 'Y₁':2, 'Z':19, 'Z′':20}
        roles = {name:c.a(i) for name,i in ids.items()}
        roles.update({'P':c.p, 'U':who(c,'O')})
        if 'S−' in msg:
            roles['S'], = scripts(c)
        for name, sign, quantity in re.findall(r'(Y₁|Z′?|[PSABU])([+−])(\d+)', msg):
            move[roles[name]] = int(quantity)*(1 if sign=='+' else -1)
        for role, key, val in re.findall(r'(Y₁|[AB])\.(\w)=(\d+)', msg):
            state.setdefault(ids[role], {})[key] = (2, int(val))
    payments(c, move)
    status_tables(c, state)
    rents = sum(key.startswith('cd') for key in c.end)
    if t=='CBK' and n==45:
        assert rents == 1
        rent(c, c.a(2),'72',4200,5)
    elif t=='INT' and n==43:
        assert rents == 1
        rent(c, c.a(3),'73',2100,7)
    else:
        assert not rents


def compare_state(c):
    t = c.topic
    if t in {'RSP', 'TIL', 'RID', 'PIV', 'LIV', 'HFL', 'SGX'}:
        check_read(c)
    elif t in {'ORD','TRI','GRT','PEN'}:
        graph_case(c)
    elif t in {'RLY', 'LCK', 'BND', 'SET', 'MND', 'TAG', 'SIG'}:
        check_admin(c)
    elif t in {'DRN','LMR','DMC'}:
        check_metered(c)
    elif t == 'LIF':
        check_lif(c)
    elif t == 'OBS':
        check_obs(c)
    elif t == 'HOOK':
        check_hook(c)
    else:
        check_callback(c)


DEFER = '.Deferred return error code'
CHANGE = '.Change return error code'
MAIN = 'main call return error code'
SELECT = 'action ast select must succeed at least'
SIGN = 'signature verification failed'
ABSENT = 'not found'
DUPLICATE = 'duplicate deferred cleanup'
SHORT = 'is insufficient, at least'

# The prose-only refusals specify a stage or condition. Bind those stages to
# the protocol handler, ahead of searching the journal for any diagnostic.
HOOK_STOPS = {
    2:'too low for vm', 8:'PermitHAC not found', 9:'PayableAsset not found',
    10:'NotFindContract', 12:'non-privkey address cannot transfer HAC',
    17:ABSENT, 18:ABSENT, 19:'already registered', 20:ABSENT, 22:'witness bytes too long',
    23:'action node invalid', 28:'.PayableAsset return error code', 29:'CastBeFnRetvFail',
    30:'.PayableHAC return error code', 34:'ActDisabled', 35:'ActDisabled', 36:'ActDisabled',
    37:'ActDisabled', 39:SIGN, 42:'CallOtherInP2sh', 43:'StorageError', 44:'CallInAbst',
    49:'IntentNotOwner', 52:DEFER,
}
CBK_STOPS = {
    8:ABSENT, 9:ABSENT, 14:DUPLICATE, 16:DUPLICATE, 19:'DeferredError',
    20:DUPLICATE, 21:DUPLICATE, 22:DUPLICATE, 23:'defer can only be registered',
    26:'IntentMissingKey', 27:'IntentNotFound', 28:'IntentNotFound', 30:DEFER, 31:DEFER,
    32:'defer can only be registered', 35:'IntentAlreadyOpen', 36:DUPLICATE,
    38:'IntentNotFound', 41:'IntentAlreadyOpen', 46:DEFER, 48:DUPLICATE, 50:'StorageKeyExists',
    52:'p2sh_set overflow', 53:'p2sh_set overflow', 55:'OutOfLoadContract',
    59:'compute gas limit', 62:'compute gas limit', 64:'compute gas limit', 65:'IntentCreationLimit',
}
LIF_STOPS = {
    4:DEFER, 5:DEFER, 6:DEFER, 9:DEFER, 18:SELECT, 19:'ActCallRevert',
    20:'IntentAlreadyOpen', 22:'IntentAlreadyOpen', 26:MAIN, 27:MAIN, 28:MAIN, 31:CHANGE,
    32:CHANGE, 33:CHANGE, 34:CHANGE, 35:DEFER, 36:DEFER, 41:CHANGE, 42:CHANGE, 43:DEFER,
    47:DEFER, 48:DEFER, 49:SELECT, 50:DEFER, 51:MAIN, 52:MAIN, 53:ABSENT,
    54:'already registered', 55:'tx topology invalid', 56:'action node invalid',
    57:'action node invalid', 58:'gas has run out', 60:'call target function 0x00000001 not found',
}


def refusal(c):
    t, path = c.topic, c.path

    def field(name, key='stop'):
        return table(name)[c.observe.partition(',')[0]][key]

    if t == 'HOOK':
        return HOOK_STOPS[c.n]
    if t == 'CBK':
        return CBK_STOPS[c.n]
    if t == 'LIF':
        return LIF_STOPS[c.n]
    if t == 'INT':
        return DEFER if c.n == 35 else re.search(
            r'\b(?:Intent|Call|Act|Cast|Deferred|Inst|OutOf|Memory)\w+',path)[0]
    if t == 'LIV':
        return {'S11.short':SELECT, 'T.debit':SHORT, 'D.true':DEFER}[field('live-reads')]
    if t == 'PIV':
        return SELECT if 'outer.min' in path else DEFER
    if t == 'TIL':
        return {'D.status':DEFER, 'D.0622':'must contain exactly one message',
                'D.0621.2':'message index 2 out of range',
                'Y2.0621.1':'message index 1 out of range'}[field('message-reads')]
    if t in {'RID','RSP','SGX'}:
        if 'reserve' in path:
            return SHORT
        return ABSENT if 'W.lookup' in path else DEFER
    if t in {'LMR','DMC'}:
        limit = field('lock-meter' if t=='LMR' else 'drain-meter', 'limit')
        return {'TX':'gas has run out', 'R':'resource gas limit', 'S':'storage gas limit',
                'LOGIC':DEFER}[limit]
    if t == 'DRN':
        return 'compute gas limit'
    if t in {'GRT','PEN','MND'}:
        return DEFER
    if t == 'HFL':
        return '.PermitHAC return error code' if 'BODY.' in path else SHORT
    if t == 'OBS':
        return ('diamond BSZNWT not found' if 'N.missing' in path else
                'diamond WTYUIA inscripts' if 'I.range' in path else MAIN)
    if t == 'LCK':
        return {'cleanup refuses':DEFER, 'memory fault':'MemoryKeyExists',
                'receiver fault':'.PayableHAC return error code'}[field('stamps','second_route')]
    if t == 'RLY':
        stop = field('relay')
        return DEFER if stop == 'late refusal' else stop
    if t == 'SET':
        return {'T':DEFER, 'U':CHANGE, 'W':'.PermitAsset return error code'}[field('settlement')]
    if t == 'TRI':
        return 'contract revision' if field('triple-edges','result')=='revision' else DEFER
    if t == 'ORD':
        return DUPLICATE if field('order-edges','result')=='duplicate' else DEFER
    if t == 'TAG':
        return {'J Permit':'.PermitHAC return error code','B foreign':'IntentNotOwner',
                'A Deferred':DEFER}[field('tickets')]
    if t == 'SIG':
        return ('overlaps intrinsic' if path.startswith('overlap') else
                'Type3' if path.startswith('wrong set') else SIGN)
    assert t == 'BND'
    stop = field('bindings')
    if stop.startswith('Duplicate'):
        return DUPLICATE
    return {'BindDepth':'IntentBindDepth','EmptyStack':'IntentEmptyStack','Veto2':DEFER,
            'Foreign1':'DeferredError','Foreign2':'DeferredError','Unbound2':'defer_current'}[stop]


def compare_error(c):
    if c.ok:
        return
    required = refusal(c)
    error = c.final['error']
    assert required in error, (required,error)
    c.failure += ' ' + required
    c.checked.append('refusal-class')
    if required != SHORT:
        return
    a, u, b, v = map(int, re.search(
        r'balance (\d+):(\d+) is insufficient, at least (\d+):(\d+)', error).groups())
    left, needed = amount(a*10**u), amount(b*10**v)
    assert left < needed
    if c.topic == 'HFL':
        if 'RESERVE.' in c.path:
            assert int(re.search(r'P=(\d+) before reserve',c.path)[1]) == left
            assert int(re.search(r'Need reserve (\d+)',c.path)[1]) == needed
        else:
            match = re.search(r'(?:After reserve|after refund) (\d+), need (\d+)', c.path)
            # The forwarding leg tests the full amount after the draw.
            # The path gives the working balance and required net float.
            draw = 3_000_000 if 'Paid draw and clear' in c.path else 0
            assert (left-draw,needed-draw) == tuple(map(int,match.groups()))
    elif c.topic in {'RID','RSP'}:
        assert left - needed == int(re.search(r'y2=(-?\d+)',c.observe)[1])
    else:
        assert c.topic == 'LIV' and needed == 12 and left == int(re.search(r'Z=(\d+)',c.path)[1])
    c.evidence.append(f'short={left}/{needed}')


@lru_cache(maxsize=1)
def catalog():
    return {k:r for k,r in by_id('catalog/cases').items() if k.partition('-')[0] in TOPICS}


def alternate(c, later):
    nxt = c.row['next']
    if c.topic == 'RSP':
        key, x, cut, outcome, suffix = re.fullmatch(
            r'Sibling (RSP-\d+) at x=(\d+), ([CJ]) gives (\w+), (.*)',nxt).groups()
        start = c.notes.index('independent sibling '+key)
        target = catalog()[key]
        assert 'cuts='+cut in target['observe'] and target['decision']==outcome
        assert all(word in target['commit'] for word in suffix.split())
        # Locate the alternate using the named boundary, with its own opening.
        group = {'blocks':later,'notes':c.notes[start+1:],'id':key}
        sibling = Case(group,target)
        assert sibling.offsets[-1] == len(later)-1
        assert balance(sibling.initial,sibling.p) == int(x)
        compare_cost(sibling)
        check_named_ledger(sibling)
        check_read(sibling)
        compare_error(sibling)
        ordered_transfers(sibling)
        c.after = key+':'+outcome
    else:
        b, = later
        height, txs, head = metered(c.record, 1, 1)[0]
        (actual, exit_text), = txs
        assert b['height'] == height == H
        if c.topic == 'LMR':
            profile, m, point, endpoint = re.fullmatch(
                r'Sibling (\w+), m=(\d+), n=(\d+) gives (\S+)',nxt).groups()
            label = [line for line in c.notes if line.startswith('LOCKG-')][1]
            key = label.split()[0]
            assert label == f'{key} {profile} m={m} n={point}'
            row = table('lock-meter')[key]
            assert row['m'] == m and row['profile'] == profile and row['result'] == endpoint
            want = [int(row[k]) for k in ('C','R0','S','J')]
            want[1] += int(point)
        else:
            key = re.search(r'LOCKR-\d+', nxt)[0]
            point = re.search(r'y=(\d+)',nxt)[1]
            row = table('script-reads')[key]
            want = [int(row[k]) for k in 'CRSJ']
            assert ('U='+str(sum(want))) in nxt
            assert (row['stop'] if row['decision']=='REJECT' else row['effect']) in nxt
            label = [line for line in c.notes if line.startswith('LOCKR-')][1]
            assert label.startswith(key+' ') and label.endswith('y='+point)
            m = int(re.search(r'm=(\d+)',label)[1])
            escrow = {57:3263500,58:3492000,99:55955500}[m]
            assert balance(dict(b['publication']['opening']),payer(b)) == escrow+int(point)
            if nxt.startswith('Same x'):
                assert escrow+int(point) == balance(c.initial,c.p)
        assert int(row['lo']) <= int(point) <= int(row['hi'])
        assert list(actual) == want and b['outcome'] == row['decision']
        if b['outcome'] == 'ACCEPT':
            assert exit_text == 'None' and b['gas'][1] == [sum(actual)]*2
        else:
            assert exit_text[5:-1] in b['error']
        c.after = key+':'+b['outcome']
    c.checked.append('named-alternate')


def read_probe(c, block):
    assert block['outcome'] == 'ACCEPT'
    allowed = {payer(block), c.miner}
    touches = 0
    for key, old, new in block['changes']:
        assert not key.startswith(('0d','10','11','c9','ca','ce'))
        if key.startswith('0b') and key[2:] not in allowed:
            # A DRN child pays X and draws the payment back in the same block.
            assert c.topic == 'DRN' and key[2:] == c.a() and old == new
        if key.startswith('cd'):
            # Reading a rented DMC slot settles one block of 21-byte rent.
            assert c.topic == 'DMC'
            assert int(new[:10],16) == int(old[:10],16)+1 == block['height']
            assert int(old[10:18],16) - int(new[10:18],16) == 21
            assert new[18:] == old[18:]
            touches += 1
    if c.topic == 'DMC':
        assert touches == int(' rent ' in c.commit)
    c.checked.append('read-probe')


def next_history(c):
    t, nxt = c.topic, c.row['next']
    later = c.record['blocks'][c.offsets[-1]+1:]
    if t in {'ORD','TRI','PEN','GRT'}:
        return
    if t in {'RSP','PIV','LMR'}:
        alternate(c, later)
        return
    if t in {'CBK','INT','HOOK'}:
        continuation(c, later)
        return
    if t in {'SIG','RLY'}:
        # These rows specify a direct read of the surviving keys and funds.
        # Extra blocks in the same group belong to auxiliary table placements.
        if t == 'SIG':
            f, v = re.search(r'F=(\d+) zhu, V=(\d+) HAC',nxt).groups()
            assert c.bal(who(c,'O')) == int(f) and c.bal(who(c,'N')) == HAC*int(v)
        c.after = 'state-read'
        return
    b = later[0]
    linked(c.final, b)
    state = close(b)
    passed = b['outcome']=='ACCEPT'
    c.after = str(c.offsets[-1]+1)+':'+b['outcome']
    if match := re.search(r'\b[Aa]t (90000\d)', nxt):
        assert b['height'] == int(match[1])
    if t in {'LIV','OBS','DMC','MND','LIF','BND','DRN'}:
        read_probe(c,b)
        if t == 'LIV':
            value = re.search(r'U64\((\d+)\)',nxt)
            assert c.state() == ({'\x01':(5,int(value[1]))} if value else {})
            assert nxt.endswith('U=12 zhu' if c.ok else 'U=0 zhu')
        elif t == 'MND':
            r = aux(c,'mandates')
            assert f"x→{r['x_probe']}, y→{r['y_probe']}" in nxt
            if r['y_probe']=='unbooked':
                retry = later[1]
                linked(c.final,retry)
                assert retry['outcome']=='ACCEPT'
                fresh = close(retry)
                assert balance(fresh,c.a()) == 6*HAC
                assert slots(fresh,c.a())['y'] == c.state()['b']
                c.after += ',rebook'
            if r['mandate']=='veto' and r['x_probe']==r['y_probe']=='O':
                claim = later[1]
                linked(c.final,claim)
                assert claim['outcome']=='ACCEPT'
                collected = close(claim)
                assert balance(collected,c.a()) == 2*HAC
                assert balance(collected,who(c,'mandate/O')) == 4*HAC
                assert slots(collected,c.a())['r'] == (2,1)
                c.after += ',claim'
    elif t in {'TIL','RID'}:
        parties = 'I' if t == 'TIL' else 'IN'
        outcomes = []
        for side, probe in zip(parties,later,strict=True):
            linked(c.final,probe)
            buyer = who(c,side)
            expect = 'pays O' in nxt if t=='TIL' else side+' pays' in nxt
            assert (probe['outcome']=='ACCEPT') == expect == (c.bal(buyer)>=3*HAC)
            assert payer(probe) == buyer
            result = close(probe)
            assert slots(result,c.a()) == c.state()
            if expect:
                assert balance(result,buyer) == c.bal(buyer)-3*HAC
                assert balance(result,who(c,'O')) == 3*HAC-FEE
            else:
                assert 'insufficient' in probe['error']
            outcomes.append(side+':'+probe['outcome'])
        c.after = ','.join(outcomes)
    elif t == 'SET':
        exists = '112401' in c.end
        assert passed != exists
        if exists:
            assert 'Asset serial 1025 already exists' in b['error']
        else:
            assert state['112401'].startswith('240106')
    elif t == 'HFL':
        active = c.state()['\x01'][1]
        assert f"V[01]={active} and U={c.bal(who(c,'O'))} zhu" in nxt
        funded = c.bal(c.a()) >= 3_000_000
        assert passed == (funded and (active == 1 or c.row['pre'].startswith('PASS')))
        if passed:
            assert balance(state,c.a()) == c.bal(c.a())-3_000_000
            assert slots(state,c.a()) == {'\x01':(2,0)}
        else:
            assert ('PermitHAC' if funded else 'insufficient') in b['error']
    elif t == 'LCK':
        r = aux(c,'stamps')
        fallback_selected = r['first']=='PAY'
        late = r['signal']=='late' and int(r['A_HAC'])>0 and not fallback_selected
        assert passed != late
        s = ordered_scripts(c.end,c.a(),2)[0]
        assert balance(state,s) == c.bal(s)-int(passed and not fallback_selected)*HAC
        if late:
            assert DEFER in b['error']
        else:
            assert balance(state,who(c,'O')) == c.bal(who(c,'O'))+int(fallback_selected)
    elif t == 'SGX':
        _, effect, units, final = nxt.split(', ')
        assert b['gas'][1] == [int(units[2:])]*2
        votes,_ = publication(b,c.p)
        assert [bits for _,_,bits in votes] == (
            ['03','01'] if effect in {'late','paid'} else ['02'])
        i,x,v,q,r = re.match(r'I(\d+)X(\d+)V(\d+)\.q(\w)\.r(\w)',final).groups()
        script, = scripts(c)
        assert [balance(state,addr) for addr in (who(c,'I'),script,c.a())] == [
            int(n)*HAC for n in (i,x,v)]
        expect = slots_u8('\x01',[q])
        if r != 'n':
            expect['\x02'] = ticket(r)
        assert slots(state,c.a()) == expect
    else:
        assert t == 'TAG'
        values = []
        for actor, tag, probe in zip(('TAG.O','TAG.N'),(b'x',b'y'),later[:2],strict=True):
            linked(c.final,probe)
            b_addr = c.a(2)
            collectible = c.state(2).get('d')==(8,tag) and c.bal(b_addr)==2*HAC
            assert probe['outcome']=='ACCEPT'
            receiver_addr = who(c,actor)
            after = close(probe)
            assert balance(after,b_addr) == c.bal(b_addr)-2*HAC*int(collectible)
            assert balance(after,receiver_addr) == c.bal(receiver_addr)+2*HAC*int(collectible)
            assert balance(after,who(c,'O')) == c.bal(who(c,'O'))+2*int(not collectible)
            values.append(actor+(':paid' if collectible else ':fallback'))
        c.after = ','.join(values)
    c.checked.append('linked-next')


# Branches follow the dispatch order of the signed control and next-step tests.
# A number identifies the surviving head of a previous candidate (0 is focal).
# S is a separate setup. F binds that setup with the declared balance fixture.
# P uses the same opening as the focal, independently of its publication.
HOOK_PLAN = {
    1:'00',2:'0',3:'0',4:'0',5:'0',6:'0',7:'00',8:'S1',10:'01S33S66',11:'01',
    13:'00',14:'0',15:'0',16:'00',17:'0',19:'0',20:'0',21:'0',22:'0',23:'0',
    24:'0',25:'0',28:'S1',29:'01',31:'0',33:'0',34:'0S2',35:'0',36:'0',37:'0',
    38:'0',39:'0',40:'0',43:'S12',44:'S1',46:'01',48:'0S2S4',51:'00',
}
INT_PLAN = {
    **dict.fromkeys([2,4,6,9,10,14,18,20,21,23,24,25,26,28,29,30,34,35,36,38,39,41,45], 'SF'),
    7:'SFSF',13:'SFSF',27:'0',40:'00',42:'P',43:'0SF',44:'PSF',46:'0',
}
CBK_PLAN = {
    **dict.fromkeys([1,7,9,17,43,45,53,57,58,60,61,63], '0'),
    **dict.fromkeys([6,14,16,19,20,22,23,26,31,32,35,36,38,41,59,62,64,65], 'SF'),
    21:'SF2',51:'000',52:'01',
}
# Positions here are one-based after the focal block and include any setups.
FOLLOWUP_FAULTS = {
    'HOOK-001':{1:ABSENT},'HOOK-006':{1:'does not belong'},'HOOK-007':{1:'asset is insufficient'},
    'HOOK-010':{4:'NotFindContract',5:'NotFindContract',7:'p2sh transfer authorize'},
    'HOOK-011':{2:ABSENT},'HOOK-013':{1:ABSENT},'HOOK-016':{1:ABSENT},'HOOK-031':{1:ABSENT},
    'HOOK-048':{5:'IntentNotFound'},'HOOK-051':{1:SHORT},
    'INT-013':{4:'IntentUnbound'},'INT-040':{1:ABSENT},'INT-043':{3:'IntentUnbound'},
    'INT-044':{3:'OutOfLogSize'},'CBK-051':{2:ABSENT},'CBK-053':{1:'already registered'},
}


def continuation(c, later):
    t, n = c.topic, c.n
    plan = {'HOOK':HOOK_PLAN,'INT':INT_PLAN,'CBK':CBK_PLAN}[t].get(n, '')
    assert len(later) == len(plan)
    if not plan:
        return
    outcomes = []
    for i,(mode,b) in enumerate(zip(plan,later),1):
        if mode == 'S':
            assert b['height'] == H-1 and b['outcome']=='ACCEPT'
        elif mode == 'F':
            assert plan[i-2]=='S' and b['height']==H
            confirmed = close(later[i-2])
            opening = dict(b['publication']['opening'])
            keys = {k for k in confirmed.keys() | opening.keys() if confirmed.get(k)!=opening.get(k)}
            assert keys and all(k.startswith('0b') for k in keys)
            assert balance(opening,c.p) == HAC*(101 if t=='INT' else 100)
        elif mode == 'P':
            assert b['parent']==c.final['parent'] and dict(b['publication']['opening'])==c.initial
        else:
            parent = c.final if mode=='0' else later[int(mode)-1]
            linked(parent,b)
        expected = FOLLOWUP_FAULTS.get(c.key,{}).get(i)
        if expected:
            assert b['outcome']=='REJECT' and expected in b['error']
            assert close(b)==dict(b['publication']['opening'])
        else:
            assert b['outcome']=='ACCEPT'
        outcomes.append(mode+('!' if expected else '+'))
    c.after = ','.join(outcomes)
    c.checked.append('control-branches')
    state = close(later[-1])
    if t=='HOOK':
        if n in (4,14):
            assert balance(state,c.a(2),'SAT') == 0
        elif n in (5,15,21):
            assert balance(state,who(c,'O'),'HACD') == (2 if n==5 else 1)
        elif n in (7,16):
            assert balance(state,who(c,'O'),1025) == 3
        elif n in (3,25,33,38,51):
            assert balance(state,c.a(2)) == 0
        elif n in (39,40):
            assert who(c,'I') in later[-1]['wire']
    elif t=='CBK':
        if n in (1,7,9):
            value = c.state(2)['k'][1]+1
            assert slots(state,c.a(2)) == {'k':(2,value)}
        if n in (51,52):
            assert balance(state,c.a()) == (4 if n==51 else 3)*HAC
        if 57 <= n <= 65:
            assert balance(state,c.a(2)) == (2 if c.ok else 1)*HAC
    if c.key in {'CBK-045','INT-043'}:
        key, = [k for k in c.end if k.startswith('cd')]
        touched = close(later[0])[key]
        assert int(touched[:10],16) == H+1
        assert int(c.end[key][10:18],16)-int(touched[10:18],16) == 21
        assert c.end[key][18:]==touched[18:]


ESCROW = {57:3_263_500, 58:3_492_000, 99:55_955_500}


def check_opening(c):
    t, pre = c.topic, c.row['pre']
    if t not in {'RID','RSP','TIL','PIV','LIV','HFL','SGX'}:
        return
    x = balance(c.initial,c.p)
    assert x == int(re.search(r'P=(\d+)', pre)[1]) * (HAC if t=='SGX' else 1)
    c.checked.append('opening')
    if t in {'TIL','PIV','LIV'}:
        m = int(re.search(r'm=(\d+)', pre)[1])
        y = int(re.search(r'y=(\d+)', c.observe)[1])
        assert x - ESCROW[m] == y
        assert c.burn+c.refund == ESCROW[m]*int(c.ok)
        name = {'TIL':'message','PIV':'script','LIV':'live'}[t]
        a = table(name+'-reads')[c.observe.partition(',')[0]]
        assert int(a['lo']) <= y <= int(a['hi']) and a['decision']==c.final['outcome']
        assert c.local[0] == tuple(int(a[k]) for k in 'CRSJ')
        if t == 'LIV':
            choice = a['selected']
            decision_path(c, [{'M':'01','F':'02'}[choice]] if c.ok else [])
        if t == 'TIL':
            assert a['trace'] in c.path
        c.checked.append('read-band')
    elif t in {'RID','RSP'}:
        refs = c.observe.partition(',')[0].split('>')
        bands = table('ticket-reuse' if t=='RID' else 'grant-reuse')
        assert len(refs) == len(c.local)
        assert c.burn+c.refund == ESCROW[57]*len(c.kept)
        for j, name in enumerate(refs, 1):
            y = int(re.search(fr'y{j}=(-?\d+)', c.observe)[1])
            assert y == x-ESCROW[57]
            v = c.local[j-1]
            if name == 'RESERVE':
                assert y<0 and sum(v)==0
                continue
            a = bands[name]
            assert int(a['step']) == j and int(a['lo']) <= y <= int(a['hi'])
            assert v == tuple(int(a[k]) for k in 'CRSJ')
            x += int(a['delta']) - PRICE*sum(v) - FEE
        if t == 'RSP':
            captured = [numbers(line) for line in c.notes[:c.notes.index(
                'independent sibling '+re.search(r'RSP-\d+', c.row['next'])[0])]
                        if line.startswith('provisional P reads ')]
            expected = [list(map(int,re.findall(r'\((\d+)\)=', piece)))
                        for piece in c.observe.split(' / ')]
            assert captured == [part for key,part in zip(refs,expected,strict=True) if key != 'RESERVE']
            c.checked.append('live-reads')
        c.checked.append('two-order-band' if len(refs)==2 else 'first-band')
    elif t == 'HFL':
        rates = list(map(int,re.search(r'mABC=([\d-]+)', pre)[1].split('-')))
        terms = table('float-sequence')
        steps = re.findall(r'FLOWX-\d+', c.notes[0])
        for key, v in zip(steps[:len(c.local)-1], c.local[:-1], strict=True):
            unit = terms[key]
            assert tuple(int(unit[k]) for k in 'CRSJ') == v
            x += int(unit['delta']) - PRICE*sum(v) - FEE
        assert x == int(re.search(r'P=(\d+) before reserve',c.path)[1])
        assert c.burn+c.refund == sum(ESCROW[rates[ord(terms[key]['op'])-65]]
                                     for key in steps[:len(c.kept)])
        c.checked.append('working-float')
    else:
        ids = c.notes[0].split(',')
        for key, vector in zip(ids,c.local,strict=True):
            step = table('grant-sequence')[key]
            assert vector == tuple(int(step[k]) for k in 'CRSJ')
        assert c.burn+c.refund == ESCROW[57]*len(c.kept)
        c.checked.append('schedule-gas')


def ordered_transfers(c):
    """Use the published branch specification to predict individual receipt legs."""
    assert len(c.kept) == len(c.transfers)
    if c.topic in {'CBK','INT','HOOK'}:
        words = {
            'CBK':{**dict.fromkeys((2,3,6,15,33,37,40,44,45,47,54,56),'02'),
                   25:'01',29:'01',34:'02+03+01',39:'01',42:'01+01+01'},
            'INT':dict.fromkeys((40,42,43,44),'02'),
            'HOOK':dict.fromkeys((11,24,26,27,31,32,40,46,51),'02'),
        }
        assert '+'.join(c.ballots) == words[c.topic].get(c.n,'')
        c.checked.append('retained-ast')
    assert c.conditions == {'CBK-039':[0], 'CBK-042':[1]}.get(c.key,[])
    if not c.kept:
        return
    t, p, a = c.topic, c.p, c.a()
    k = len(c.kept)
    key = c.observe.partition(',')[0]
    schedule = c.row['sequence']

    def o():
        return who(c, 'O')

    def post(origin, target, qty, act=1, serial=1):
        return origin, target, serial, qty, act

    def send(origin, target, n, act=14):
        return post(origin, target, n*HAC, act)

    if t == 'TIL':
        v = int(re.search(r'V(\d+)\.', c.commit)[1])
        tx = [[send(who(c,'I'), a, v)]]
    elif t == 'RID':
        counts = re.search(r'I(\d+)N(\d+)V', c.commit).groups()
        tx = [[send(who(c,label), a, 5-int(amount))]
              for label, amount in zip('IN',counts)][:k]
    elif t == 'LIV':
        value = int(re.match(r'A(\d+)', c.commit)[1])
        tx = [[post(p,a,value),post(p,o(),12)]]
        if c.row['pre'].startswith('FIRST-'):
            tx[0].reverse()
    elif t == 'HFL':
        forward = [post(a,p,3_000_000,13),post(p,o(),3_000_001)]
        if 'SEND' in c.row['pre']:
            forward.reverse()
        plans = {'A':[post(who(c,'I'),p,4_000_000,13)],'B':[post(p,a,3_000_000)],'C':forward}
        tx = [plans[letter] for letter in schedule[:k]]
    elif t == 'SGX':
        script, = scripts(c)
        tx = []
        for step in c.path.split(' / ')[:k]:
            op, effect = step.split()[:2]
            if effect == 'grant':
                tx.append([send(who(c,'I'),a,1)])
            elif effect in ('paid','late','stale'):
                tx.append([send(script,a,{'B':2,'C':3}[op])])
            else:
                tx.append([])
    elif t == 'PIV':
        row = table('script-reads')[key]
        script, = scripts(c)
        pay, to = numbers(row['effect'])
        order = row['route']
        tx = [[post(script,p,pay,13) if op in 'ABR' else post(script,a,to,14)
               for op in order if op != 'Z']]
    elif t == 'RSP':
        script, = scripts(c)
        tx = []
        for label in key.split('>')[:k]:
            row = table('grant-reuse')[label]
            n = {'B':8000,'C':8000,'F':6000,'Z':0}[row['effect']]
            tx.append([post(script,a,n,14),post(script,p,2000,13)] if n else [])
    elif t == 'OBS':
        tx = [[post(p,o(),1,5,3)] if 'p→B' in c.commit else []]
    elif t == 'SET':
        row = table('settlement')[key]
        tx = []
        for op in row['surviving_ids']:
            if op == 'T':
                tx.append([post(p,o(),11) if int(row['F_zhu'])
                           else post(c.end['112401'][8:50],c.a(2),4,19,1025)])
            elif op == 'W':
                tx.append([post(p,who(c,'receivers/settle/G'),13) if int(row['G_zhu'])
                           else post(c.a(2),who(c,'I'),3,19,1025)])
            else:
                assert op in 'IU'
                tx.append([])
    elif t == 'MND':
        row = table('mandates')[key]
        tx = []
        for op in row['retained']:
            if op == 'M':
                tx.append([post(p,o(),1)] if row['M_choice'] == '02' else [])
            elif op == 'J':
                tx.append([send(p,a,2,1)])
            else:
                assert op == 'T'
                to = 'O' if int(row['O_HAC']) else 'N'
                tx.append([post(p,o(),2) if row['T_choice'] == '02'
                           else send(a,who(c,'mandate/'+to),int(row[to+'_HAC']))])
    elif t == 'TAG':
        row = table('tickets')[key]
        tx = [[post(p,o(),1) if row['T_selection']=='04' else send(a,c.a(2),2)]]
        if k == 2:
            tx.append([send(c.a(2),who(c,'TAG.'+row['claim']),2) if row['J_path']=='pay'
                       else post(p,o(),2)])
    elif t == 'DMC':
        if 'F=1' in c.commit:
            tx = [[post(p,o(),1)]]
        else:
            to = c.a(2) if 'B=1' in c.commit else who(c,'I')
            tx = [[post(a,to,1,19,1025)]]
    elif t == 'LMR':
        script, = scripts(c)
        tx = [[send(script,a,2) if 'A=2' in c.commit else post(p,o(),1)]]
    elif t == 'RLY':
        script, = scripts(c)
        tx = [[post(p,o(),1) if 'F=1' in c.commit else send(script,c.a(4),2)]]
        if 'D=3' in c.commit:
            tx[0].append(post(p,who(c,'I'),3))
    elif t == 'SIG':
        script, = scripts(c)
        origin = who(c,'I') if 'U/S/B=6' in c.commit else script
        tx = [[post(p,o(),1) if 'F=1' in c.commit else send(origin,a,3)]]
    elif t == 'LCK':
        row = table('stamps')[key]
        s,z = ordered_scripts(c.end,a,2)
        orders = [s,s if row['payer']=='S' else z][:2 if c.ok else k]
        legs = [post(p,o(),n) if int(row['F_zhu']) & n else send(addr,a,n)
                for n,addr in enumerate(orders,1)]
        tx = [legs] if row['layout']=='ONE' else [[leg] for leg in legs]
    elif t == 'BND':
        tx = [[send(p,c.a(2),int(re.search(r'P pays A (\d+) HAC',c.commit)[1]),1)]]
    elif t == 'DRN' or t == 'CBK' and c.n >= 57:
        pairs = numbers(c.row['pre'] if t=='DRN' else c.commit)[0]
        tx = [[send(c.a(1+2*j),c.a(2+2*j),1) for j in range(pairs)]]
    elif t in receiver.GRAPH:
        edge = table(receiver.GRAPH[t].lower()+'-edges')[key]
        op = edge['op']
        assert op == schedule.split()[0]
        fallback = int(edge.get('retained_f_zhu',edge.get('F_zhu')))
        legs = []
        if t == 'GRT':
            script, = scripts(c)
            choices = ('old','fresh') if op == 'batch' else (op,)
            for role,vote in zip(choices,edge['selection'].split('/'),strict=True):
                qty = {'old':1,'fresh':2,'revoke':4,'renew':5}[role]
                if vote == '02':
                    legs.append(post(p,o(),qty))
                elif role in ('old','fresh'):
                    legs.append(send(script,a,qty))
        elif fallback:
            legs.append(post(p,o(),fallback))
        elif t == 'PEN':
            script, = scripts(c)
            for name, src, dst in (('booked_hac',script,a),('to_o_hac',a,who(c,'PEN old')),
                                   ('to_n_hac',a,who(c,'PEN new'))):
                if qty := int(edge[name]):
                    legs.append(send(src,dst,qty))
        elif t == 'TRI':
            if int(edge['payment_HAC']):
                script = ordered_scripts(c.initial,c.a(2),3)['XYZ'.index(edge['tag'])]
                legs.append(send(script,c.a(3),1))
        else:
            assert t == 'ORD'
            if op[0] in 'JR':
                for i in ('21' if op == 'R12' else op[1:]):
                    legs.append(send(p,a,int(i),1))
            else:
                n = int(op[1])
                target = p if op[0]=='C' else who(c,'ORD '+'XYZ'[n-1])
                legs.append(send(a,target,n))
        tx = [legs]
    elif t == 'INT':
        if c.n == 46:
            tx = [[send(p,c.a(3),n,1)] for n in (1,2)]
        elif c.n == 37:
            tx = [[send(c.a(3),c.a(2),3)]]
        elif c.n == 40:
            script, = scripts(c)
            tx = [[send(script,c.a(2),1)]]
        elif c.n == 43:
            tx = [[send(p,c.a(3),1,1),send(p,o(),1,1)]]
        elif 'P−' in c.commit:
            tx = [[send(p,c.a(3),int(re.search(r'A\+(\d+)',c.commit)[1]),1)]]
        else:
            tx = [[]]
    elif t == 'CBK':
        # Expand the retained Main calls, excluding attempts undone by K or If.
        n = c.n
        words = {1:'S1A2S2',2:'F',3:'S1A2S2',4:'S1R2S2',5:'S1A2S4',6:'F',7:'S1A2/S1',
                 9:'S1A2',10:'S1A2',11:'A2S1',12:'S3B2',13:'A3B2',15:'S1A2',
                 17:'A1A2A3',18:'A1S2A3',24:'S1A2',25:'A1S2A3',29:'A1S2A3',
                 33:'A1S4A5',34:'A1S2A5',37:'A1S4A5',39:'A1S4A5',40:'A1S4A5',
                 42:'A1S2A5',43:'A1A2S3A4',44:'A1A2S5',45:'A1A2S5',47:'A1A2S5',
                 49:'A1A2S3A4S5',51:'S1S2',54:'S2',56:'Y1Z2S3'}
        left, right = ((c.a(3),c.a(4)) if 10<=n<=15 else (c.a(2),a) if n==51
                       else (a,c.a(2)))
        routes = {'A':(left,right), 'B':(right,left)}
        if 'S' in words[n]:
            script, = scripts(c)
            routes.update(S=(script,right),R=(left,script),Y=(script,c.a(19)),Z=(script,c.a(20)))
        tx = []
        for seq in words[n].split('/'):
            if seq == 'F':
                tx.append([send(p,o(),1,1)])
            else:
                tx.append([send(*routes[op],int(qty)) for op,qty in re.findall(r'(.)(\d)',seq)])
    elif t == 'LIF':
        script, = scripts(c)
        sale = {'a':send(script,c.a(5),1), 'b':send(script,c.a(6),2),
                'c':send(script,c.a(5),3), 'd':send(script,c.a(6),4),
                'F':post(p,o(),2), 'C':post(p,who(c,'I'),1)}
        tx = []
        limit = 6
        votes = []
        for token in re.split(r' //? ',schedule)[:k]:
            if token.startswith('T'):
                if token == 'T[5]':
                    seq = 'abc' if 'standard route wins' in c.path else 'ad'
                elif token == 'T+':
                    seq = 'acb'
                else:
                    seq = {3:'ab',4:'ab',5:'ad',6:'abc'}[limit]
                    if ' V(' in token:
                        seq += 'F'
                votes.extend({'abc':['02','03','01'], 'acb':['01','03','01'],
                              'ab':['04'], 'ad':['02']}[seq.rstrip('F')])
            elif token.startswith('U'):
                limit = int(token[1:])
                seq = ''
            elif token.startswith('V('):
                seq = 'C'
            elif 'K[' in token:
                votes.extend({21:['04'],23:['04'],24:['02'],59:['01','01','03','01']}[c.n])
                seq = {21:'ab',23:'abF',24:'ad',59:'ab'}[c.n]
            elif token.startswith('W'):
                seq = ''.join(re.findall(r'M\(([abcd]+)\)', token))
            else:
                assert token in ('X','Y','Z','Z+')
                seq = ''
            tx.append([sale[x] for x in seq])
        assert votes == c.ballots
        c.checked.append('retained-ast')
    elif t == 'HOOK':
        n, b = c.n, c.a(2)
        if n == 16:
            src, = [addr for addr in scripts(c) if balance(c.initial,addr,1025)]
            dst, = [addr for addr in scripts(c) if addr != src]
            tx = [[post(src,dst,3,19,1025)]]
        elif n in (1,13,14,15,21,31,41):
            s, = scripts(c)
            tx = [{1:[send(p,s,3,1)], 13:[send(s,p,3,13),send(s,p,2)],
                   14:[post(s,b,3,12,2)], 15:[post(s,b,2,6,3)], 21:[post(s,p,200,8,3)],
                   31:[send(s,b,2)],41:[send(s,p,3,13)]}[n]]
        elif n in (3,25,33,48,50):
            legs = [send(a,b,3)]
            if n == 25:
                legs.append(send(b,a,1))
            elif n == 33:
                legs.append(send(b,who(c,'I'),2))
            elif n == 50:
                legs.append(send(p,o(),1,1))
            tx = [legs]
        elif 'M−1H, V+1H' in c.commit:
            tx = [[send(p,o(),1,1)]]
        else:
            tx = [[{4:post(a,b,65537,12,2),5:post(a,b,2,6,3),6:post(p,b,1,5,3),
                    7:post(a,b,3,19,1025),38:send(who(c,'I'),b,3),
                    45:send(p,b,3,1),47:send(p,c.a(3),3,1),51:send(p,b,2,1)}[n]]]
    else:
        raise AssertionError(c.key)
    assert tx == c.transfers, (tx, c.transfers)
    c.checked.append('ordered-transfers')


def result(c, line):
    compares = (compare_cost, check_named_ledger, check_opening, compare_state,
                compare_error, next_history, ordered_transfers)
    for compare in compares:
        compare(c)
    return dict(id=c.key, line=line, positions=','.join(map(str,c.offsets)),
                scope='strict-control' if c.key=='HOOK-037' else 'strict',
                decision=c.final['outcome'], failure=c.failure,
                local_crsj='/'.join(','.join(map(str,v)) for v in c.local) or '-',
                retained_tx=len(c.kept), rewards=c.rewards, fees_zhu=c.fees,
                gas_burn_zhu=c.burn, refund_zhu=c.refund, payer_zhu=c.bal(c.p),
                miner_zhu=c.bal(c.miner), selections='+'.join(c.ballots) or '-',
                posted_actions='/'.join('+'.join(str(x[-1]) for x in tx) or '.'
                                        for tx in c.transfers) or '-',
                next_evidence=c.after, observed=' '.join(dict.fromkeys(c.evidence)) or '-',
                checks=','.join(c.checked))


def audit(folder, output):
    rows = catalog()
    assert len(rows)==2060
    observed = {}
    for line, record, _ in journal(source(folder,'semantic_receivers'), only=rows):
        key = record['id']
        assert key in rows and key not in observed
        try:
            observed[key] = result(Case(record,rows[key]),line)
        except Exception as exc:
            raise ValueError((key,line,str(exc))) from exc
    assert set(rows)==set(observed)
    tsv(output, [observed[k] for k in rows])
    checks = Counter(k for row in observed.values() for k in row['checks'].split(','))
    print('Receiver histories', len(observed))
    print('Strict decisions', dict(Counter(row['decision'] for row in observed.values())))
    print('Checks',dict(sorted(checks.items())))


if __name__ == '__main__':
    if sys.argv[1:] == ['--public-fixtures']:
        public_fixtures()
    elif len(sys.argv)==3:
        audit(Path(sys.argv[1]), Path(sys.argv[2]))
    else:
        raise SystemExit('usage: receiver_cases.py JOURNALS OUT.tsv | --public-fixtures')
