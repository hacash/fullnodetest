"""Plan and check signed child assertions for frozen contract candidates."""
from collections import Counter
from functools import lru_cache
from hashlib import sha256
import json
from pathlib import Path
import re
import sys

from contract_traces import C, F, M, P, ZHU, amount, close, editions, status
from journals import block, by_id, contracts, journal, source, tsv

HAC = 100_000_000


@lru_cache(maxsize=None)
def auxiliary(name):
    return by_id('hvm/'+name)


def assertions(k, frozen, scripts, tx_count, opening, ir_size):
    """Use frozen predictions, signed source shape and opening identities or amounts.

    The opening is used only to bind a seeded account or predict the original
    payer and miner when checking a transfer-free outcome. The plan never
    takes a quantity from resulting state, a receipt, a trace or the verdict.
    """
    topic = k.split('-')[0]
    pre, commit, nxt = (frozen[c] for c in ('pre', 'commit', 'next'))
    checks, writes, stops = [], [], []
    issuer = False

    def balance(name, addr, value, serial=1):
        checks.append(dict(op='balance', name=name, to=addr, type='U64',
                           serial=serial, value=int(value)))

    def call(name, to, selector, value, arg=None, kind='U8', update=False):
        checks.append(dict(op='invoke' if update else 'read', name=name, to=to,
                           selector=selector, arg=arg, type=kind, value=value))

    def stop(name, to, selector, error, arg=None, op="read"):
        stops.append(dict(name=name, op=op, to=to, selector=selector, stop=error, arg=arg))

    def settle(addr, key, n, width=8):
        writes.append([addr, key.encode().hex(), f'U{width}({n})'])

    def delivery(a, s, value):
        script, = scripts
        balance('S.HAC', script, int(s)*HAC)
        balance('A.HAC', a, int(value)*HAC)

    if topic in ('HND', 'EDT', 'RDR', 'DBL'):
        p, m = re.search(r'P=(\d+), M=(\d+)', commit).groups()
        balance('payer', P, p)
        balance('miner', M, m)
        if topic == 'DBL':
            profile = pre.partition(',')[0]
            count, a, b = map(int, re.search(r'K(\d+)\.A(\d+)\.B(\d+)', commit).groups())
            if profile in ('LEDGER', 'HOLD', 'REBASE'):
                value = count
            elif profile in ('RECOVER', 'LOCAL', 'SUM'):
                value = a+b
            else:
                assert profile in ('OWNED', 'FULL')
                value = 2*a+b
            call('seal', C[2], 4, value, arg=1, update=True)
            for key, new in enumerate((3, 0, 0), 1):
                settle(C[2], chr(key), new)
        elif topic == 'EDT':
            stop('view cannot invoke This', C[2], 4, 'CallLocInView(327)', arg=1)
            call('edited quote', C[2], 4, int(re.search(r'\.q=(\d+)', nxt)[1]), arg=1, update=True)
        else:
            call('peek', C[2], 9, int(re.search(r'U8\((\d+)\)', nxt)[1]), arg=1)
    elif topic == 'EVO':
        call('L.peek', C[3], 2, 5)
        quote = re.search(r'quote=(\d+|miss)', commit)[1]
        if quote != 'miss':
            call('A.quote', C[4], 3, int(quote))
        else:
            stop('missing provider', C[4], 3, 'CallNotExist(321)')
    elif topic == 'PRV':
        ar, lr = map(int, re.search(r'A/L r(\d+)/(\d+)', commit).groups())
        parents, rates = re.search(r'A inherits ([RQ]{2}), rates (\w+)', pre).groups()
        delivery(C[4], *re.search(r'S=(\d+), A=(\d+) HAC', commit).groups())
        balance('fallback', F, re.search(r'F=(\d+) zhu', commit)[1])
        call('L.sample', C[1], 2, 1)
        providers = [p for p in parents if rates in ('both', p)]
        if not lr or ar or providers:
            value = 1 if not lr else 4 if ar else {'R': 2, 'Q': 3}[providers[0]]
            call('A.sample', C[4], 3, value)
        else:
            stop('no rate', C[4], 3, 'CallNotExist(321)')
    elif topic == 'RNT':
        k_a, _, _, k_b = map(int, re.search(r'A\(k,r,d\)=\((\d+),(\d+),(\d+)\), B.k=(\d+)', commit).groups())
        call('A.quota>=7', C[4], 4, k_a >= 7, kind='Bool')
        call('B.quota>=7', C[1], 4, k_b >= 7, kind='Bool')
        balance('A.HAC', C[4], int(re.search(r'A[= ](\d+) HAC', commit)[1])*HAC)
    elif topic == 'RCL':
        name, at = re.search(r'([A-E])\[01\]=(\d+)', nxt).groups()
        target = C[4+'ABCDE'.index(name)]
        call('next work at '+name, target, 1, 0, arg=1, update=True)
        tick = name == 'C' or '-new-' not in pre
        settle(target, chr(1), int(at)+1+int(tick and not pre.startswith('hold')))
    elif topic == 'CLM':
        row = auxiliary('claims')[frozen['observe'].split(',')[0]]
        balance('B.asset', C[1], row['B_atoms'], 1025)
        balance('C.HAC', C[2], row['C_zhu'])
        balance('fallback', F, row['F_zhu'])
        if match := re.search(r'fresh claim offers (\d+) zhu', nxt):
            issuer = True
            value = int(match[1])
            editable = row['policy'] != 'READ'
            call('B.claim', C[1], 1, value, kind='U64', update=editable)
            if value and editable:
                settle(C[1], 'g', row['B_k'], 64)
    elif topic == 'RQA':
        issuer = True
        k_a, g, h, value = map(int, re.search(r'k,g,h=(\d+),(\d+),(\d+), (\d+) HAC', commit).groups())
        balance('A.HAC', C[2], value*HAC)
        decline = not h and not k_a
        call('release' if h else 'park', C[2], 3, int(decline), arg=1-h, update=True)
        if not decline:
            settle(C[2], 'k', k_a + (1 if h else -1))
            settle(C[2], 'h', 1-h)
    elif topic == 'UPR':
        issuer = True
        k_a, h, m = re.search(r'\(k,h,m\)=\((\d+),(\d+),(\d+|-)\)', commit).groups()
        available = int(k_a)-int(h) if m == '-' else int(m)
        assert available >= 0
        call('visit', C[2], 1, int(not available), arg=1, update=True)
        if available:
            if m == '-':
                settle(C[2], 'k', int(k_a)-1)
            else:
                settle(C[2], 'm', int(m)-1)
    elif topic in ('MAP', 'FUS'):
        delivery(C[3], *re.search(r'S=(\d+), A=(\d+) HAC', commit).groups())
        if topic == 'MAP':
            balance('fallback', F, re.search(r'F=(\d+) zhu', commit)[1])
        else:
            call('L.sample', C[1], 2, 1)
            call('A.unit', C[3], 1, 2)
    elif topic == 'XIT' and nxt.startswith('Probe '):
        if commit.startswith('A/S/D'):
            a, s, d, delta, f, *_ = map(int, re.findall(r'-?\d+', commit)[:5])
        else:
            assert commit == 'Parent only, no marker'
            a, s, d, f = 9, 9, 0, 0
        delivery(C[2], s, a)
        balance('D.HAC', C[3], d*HAC)
        balance('fallback', F, f)
    elif topic == 'ALS':
        balance('fallback', F, re.search(r'F=(\d+) zhu', nxt)[1])
        if m := re.search(r'A=(\d+) HAC', commit):
            balance('A.HAC', C[2], int(m[1])*HAC)
        else:
            assert 'Parent' in commit
            balance('A.HAC', C[2], 0)
    elif topic == 'ENT':
        s, a, b, f, _, _ = re.findall(r'\d+', commit)
        delivery('00f8454b1ccc34cde1baede42aa7cb773c5eb5cbf7', s, a)
        balance('B.HAC', C[1], int(b)*HAC)
        balance('fallback', F, f)
    elif topic == 'CALL':
        n = int(k[5:])
        # Q, P, L, B and A have separate cells. In 013 the internal reader
        # admits Ext.View and rejects Ext.Edit. In 025/036/037 A's reader
        # has the explicitly widened return descriptor.
        if n != 13:
            m = re.search(r'\bA=(?:u(\d+)\()?(\d+)', commit)
            value = int(m[2]) if m else 10
            kind = 'U'+m[1] if m and m[1] else 'U8'
            call('A.k', C[5], 3, value, kind=kind)
        else:
            call('A.internal reader via View', C[5], 3, 10)
            stop('A.internal reader via Edit', C[5], 3, 'CallNotExternal(331)', op='invoke')
        call('Q.k', C[1], 3, 31 if 'Q=31' in commit else 30)
        call('L.k', C[3], 3, 40)
        if n in (1, 2):
            call('P.k', C[2], 3, 20)
        if n >= 47:
            for name, owner in [('A', C[5]), ('B', C[4]), ('M', P)]:
                m = re.search(r'\b'+name+r'(\d+)', commit)
                balance(name+'.SAT', owner, int(m[1]) if m else 100, 2)
    elif topic == 'CAP':
        dest = '00f990559f3d9e60a865bb957bca46d5e229450418'
        other = '00f4352b5aa4f773e46b0819272ca747a111a06cf0'
        balance('P.payout', dest, 3*int(bool(re.search(r'\bP\b', commit))))
        balance('Q.payout', F, 5*int(bool(re.search(r'\bQ\b', commit))))
        if m := re.search(r'atoms (\d+)/(\d+)', commit):
            balance('A.asset', P, m[1], 1025)
            balance('B.asset', other, m[2], 1025)
        elif m := re.search(r'a=(\d+)', pre):
            balance('A.asset', P, m[1], 1025)
            balance('B.asset', other, 100-int(m[1]), 1025)
    elif topic == 'NUM':
        receiver = '01f58e48992e5a5c3929af064bb874500d40e1f9a8'
        balance('C.HAC', receiver, 7*HAC if 'C+7' in commit else 0)
        if int(k[4:]) in (28, 29):
            balance('B.HAC', F, 3*HAC if 'B+3' in commit else 0)
    elif topic == 'LNK':
        # The explicit typed selector 2 takes a U16, returning its effective
        # owner's sentinel despite the caller's upgrade history.
        for name, address, default in [('Q', C[1], 11), ('L', C[3], 21), ('K', C[4], 31)]:
            m = re.search(name+r'\.s=(?:k=)?(\d+)', commit)
            if name in ('L', 'K') and k in ('LNK-046', 'LNK-047'):
                stop(name+' relay cycle', address, 2, 'OutOfCallDepth(407)', arg=256)
            elif name == 'K' and k == 'LNK-048':
                call('K relay to L.s', address, 2, 21, arg=256)
            else:
                call(name+'.s', address, 2, int(m[1]) if m else default, arg=256)
        if int(k[4:]) >= 56:
            moved = 0 if commit == 'Parent unchanged' else 6 if '2D+' in commit else 3
            if k == 'LNK-064':
                moved = 3
            delivery(C[5], 9-moved, moved)
    elif topic == 'XIT':
        n = int(k[4:])
        assert n <= 34 and ir_size
        debit = 0
        if commit == 'BASE only':
            # Sum executed arithmetic, branches and memory, excluding the
            # 48 unit entry and IR charge. Each group shares an executed path.
            steps = {1: 1, 3: 3, 5: 9, 7: 3, 9: 10, 11: 7, 13: 14, 15: 13,
                     17: 13, 19: 14, 21: 13, 23: 2, 25: 8, 27: 13, 29: 8, 31: 2, 33: 10}
            debit = 10_000 + 500*(48+(ir_size+19)//20+steps[n])
        balance('standalone P.HAC', P, 100*HAC-debit)
    elif topic == 'IR':
        n = int(k[3:])
        if n <= 21:
            debit = 0
            if commit == 'BASE only':
                # For the three nested loops count each condition read,
                # inner branch, back edge and extra memory charge.
                operations = {1: 3, 2: 3, 3: 2, 9: 2, 10: 11, 16: 2, 21: 7}
                if n in (18, 19, 20):
                    rounds = 4 if n == 18 else 2
                    tests = rounds+int(n == 18)
                    total = 5+10+12+3+7*tests
                    total += 15*rounds+1+10*(rounds-1)+1+2*int(n == 20)
                    total += 10*(rounds-2)+int(n == 18)+int(n != 20)
                    operations[n] = total
                debit = 10_000 + 500*(48+(ir_size+19)//20+operations[n])
            balance('standalone P.HAC', P, 100*HAC-debit)
        elif 22 <= n <= 27:
            balance('C.HAC', C[2], 2*HAC if 'C+2' in commit else 0)
            balance('D.HAC', F, HAC if 'D+1' in commit else 0)
    elif topic == 'CODE':
        n = int(k[5:])
        if n in (1, 8, 34, 35, 40, 42):
            value = {1: 7, 8: 3, 34: 3, 35: 3, 40: 3, 42: 2}[n]
            call('A.f', C[1], 1, value)
        elif n in (31, 36):
            call('L.f', C[4], 1, 2)
        elif n in (45, 47):
            call('L.f via View', C[4], 1, 0)
            stop('L.f via Edit', C[4], 1, 'CallNotExternal(331)', op='invoke')
        elif n in (44, 48):
            call('A.w', C[1], 4, 8 if n == 44 else 4, update=True)
    elif topic == 'ENV':
        n = int(k[4:])
        b = '0029eb4686eff99aadb3cdcf114d96975ee7feba1d'
        if n in (2, 8, 16, 18, 19, 20, 21, 22, 41):
            left = {2: 0, 8: 9, 18: 993, 19: 0}.get(n, 7)
            balance('A.asset', F, left, 1026 if n == 19 else 1025)
            if n in (8, 18):
                balance('B.asset', b, 7 if n == 18 else 0, 1025)
        if n == 15:
            balance('A.HAC', F, HAC)
        if n in (16, 23, 24, 25, 26, 27, 28, 29, 30, 31):
            counts = {16: 3, 23: 4, 24: 1, 25: 51, 26: 0, 27: 160, 28: 26, 29: 161, 30: 129, 31: 41}
            balance('A.HACD', F, counts[n], 3)
            if n in (23, 26):
                balance('B.HACD', b, 1 if n == 23 else 2, 3)
        if n in (36, 37):
            script, = scripts
            balance('S.asset', script, 5 if n == 36 else 9, 1025)
            balance('B.asset', b, 4 if n == 36 else 0, 1025)
        if n in (38, 39, 40, 42):
            balance('C.asset', C[3], 5 if n in (38, 42) else 9, 1025)
            balance('K.asset', C[2], {38: 5, 42: 3}.get(n, 1), 1025)
            if n == 42:
                balance('B.asset', b, 2, 1025)
    if not checks:
        # Residual cases have no public method that isolates the tested
        # state. Exercise publication on the miner, and the payer when the
        # candidate should leave the complete opening untouched.
        assert topic in ('ENV', 'IR', 'CODE')
        accepted = frozen['decision'] == 'ACCEPT' or k == 'IR-036'
        reward = 8*HAC + 10_000*tx_count if accepted else 0
        balance('publication.miner', M, amount(opening, M)//ZHU+reward)
        if not accepted:
            balance('rollback.payer', P, amount(opening, P)//ZHU)
    if checks:
        return dict(issuer=issuer, checks=checks, writes=writes, stops=stops)


def inputs(folder):
    topics = set(contracts.TOPICS.split())
    rows = {k: r for k, r in by_id('catalog/cases').items() if k.split('-')[0] in topics}
    assert len(rows) == 1555
    seen = set()
    for line, record, raw in journal(source(folder, 'semantic_contracts'), only=rows):
        k = record['id']
        assert k not in seen
        seen.add(k)
        blocks = record['blocks']
        focal = contracts.focal(k, blocks)
        if focal:
            b, = focal
            scripts = [key[2:] for key, _ in b['publication']['opening'] if key.startswith('0b05')]
            wire = bytes.fromhex(b['wire'])
            tx_count = int.from_bytes(wire[75:79], 'big')-1
            opening = dict(b['publication']['opening'])
            # Standalone IR has one action after a two-address header.
            ir_size = int.from_bytes(wire[191:193], 'big') if len(wire) >= 193 else 0
            meta = assertions(k, rows[k], scripts, tx_count, opening, ir_size)
            if meta:
                meta.update(source_id=k, position=next(i for i, v in enumerate(blocks) if v is b),
                            source_hash=b['hash'], record_status=record['status'])
                yield dict(id=k, source=b, meta=meta), line, sha256(raw).hexdigest()
    assert seen == set(rows)


def plan(folder, path):
    counts = Counter()
    n = 0
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open('w', encoding='utf8') as f:
        for obj, _, _ in inputs(folder):
            counts[obj['id'].split('-')[0]] += 1
            n += len(obj['meta']['checks'])
            print(json.dumps(obj, separators=(',', ':'), ensure_ascii=False), file=f)
    print(sum(counts.values()), n, counts)


AUDITOR = '00574563d95cba2c6738863d627c65a884920af686'
MARKER = '0003e2e0b4608d9e187fddf04a8f8181b2545dc636'
TAG = {'U8': 2, 'U16': 3, 'U32': 4, 'U64': 5, 'Bool': 1}


def assemble(queries, payer, bad, type_error):
    """Independent byte-for-byte assembly of the probes and their faults."""
    code = bytearray()
    addresses = [payer]
    result, pc = [], None
    for i, q in enumerate(queries):
        if q['op'] == 'balance':
            serial = q['serial']
            key = bytes.fromhex(q['to']) + (bytes((0x20+serial//256, serial%256))
                                           if serial >= 32 else bytes([serial]))
            code.extend((0x22, len(key)))
            code.extend(key)
            code.extend((6, 3))
        else:
            if q['to'] not in addresses:
                addresses.append(q['to'])
            arg = q['arg']
            if arg is None:
                code.append(0x28)
            elif arg == 256:
                code.extend((0x21, 1, 0))
            else:
                code.extend((0x20, arg))
            opcode = {'read': 0x15, 'invoke': 0x14}[q['op']]
            code.extend((opcode, addresses.index(q['to']), 0, 0, 0, q['selector']))
        if 'stop' in q:
            assert len(queries) == 1
            code.append(0x42)
            result.append('None')
            continue
        width, value = q['type'], q['value']
        if bad is None or i <= bad:
            result.append(f'Some({width}({str(value).lower()}))')
        ty = TAG[width]
        if i == bad and type_error:
            ty = 3 if width == 'U8' else 2
            pc = len(code)+4
        code.extend((0x40, 0x3b, ty, 0xeb))
        literal = int(value) ^ int(i == bad and not type_error)
        if width == 'Bool':
            code.append(0x2a if literal else 0x2b)
        elif width == 'U8':
            code.extend((0x20, literal))
        elif width == 'U16':
            code.append(0x21)
            code.extend(literal.to_bytes(2, 'big'))
        else:
            size = int(width[1:])//8
            code.extend((0x22, size))
            code.extend(literal.to_bytes(size, 'big'))
            code.append(0x32 if size == 4 else 0x33)
        code.extend((0xa2, 0xeb))
        if i == bad and not type_error:
            pc = len(code)
    code.append(0xef)
    return bytes(code), addresses, result, pc or len(code)


def observe(k, i, b, run, program, addresses, parent):
    import witnesses

    wire = bytes.fromhex(b['wire'])
    assert wire[11:43].hex() == parent and wire[75:79] == bytes.fromhex('00000002')
    time = 1_700_000_000
    assert int.from_bytes(wire[6:11], 'big') == time
    assert wire[89:131] == bytes.fromhex('00'+AUDITOR+'f80108')+bytes(17)
    main = bytes.fromhex('002c00000000')+len(program).to_bytes(2, 'big')+program
    marker = bytes.fromhex('0001'+MARKER+'f00101')
    prefix = bytes([3])+(time-5).to_bytes(5, 'big')
    if len(addresses) > 1:
        prefix += bytes([20+len(addresses)])
    prefix += bytes.fromhex(''.join(addresses)+'f401010002')
    assert wire[131:-99] == prefix+main+marker+bytes.fromhex('0001')
    assert wire[-99] in (2, 3) and wire[-2:] == bytes([57, 0])
    assert run['signer'] == addresses[0]
    txs = [dict(tx=0, id=run['coinbase'], length=42, start=89, main=AUDITOR, kind=0,
                reward='f80108', fee='', gas_tier=0, addresses=[AUDITOR],
                required=[], supplied=[], actions=[]),
           dict(tx=1, id=run['txid'], length=len(wire)-131, start=131, main=addresses[0], kind=3,
                reward=None, fee='f40101', gas_tier=57, addresses=addresses, required=addresses[:1],
                supplied=[run['signer']], actions=[main.hex(), marker.hex()])]
    packet = dict(input=dict(txs=txs, time=time, parent_hash=parent, hash=b['hash'], height=b['height']),
                  events=run['events'], outcome=b['outcome'])
    tabs = {name: [] for name in ('transactions', 'events', 'balances', 'writes', 'checkpoints')}
    consume = {name: lambda *x, table=name: tabs[table].append(x[3:]) for name in tabs}
    stats = witnesses.observe(k, i, b, packet, consume)
    assert stats['attempts'] == 2 and not stats['fault']
    return tabs


def mutations(initial, terminal):
    before, after = editions(initial), editions(terminal)
    assert before == after
    assert all(initial.get(key) == terminal.get(key) for key in initial.keys() | terminal.keys()
               if key.startswith(('c9', 'ca', 'cd')))
    cells = {}
    for addr in before:
        old = status(initial.get('ce'+addr))
        new = status(terminal.get('ce'+addr))
        for key in old.keys() | new.keys():
            if old.get(key) != new.get(key):
                cells[addr, key] = new.get(key)
    return cells


def siblings(meta):
    checks = meta['checks']
    yield checks, None, False
    for i, q in enumerate(checks):
        yield checks, i, False
        if q['op'] != 'balance':
            yield checks, i, True
    for stop in meta['stops']:
        yield [stop], None, False


@lru_cache(maxsize=1)
def catalog():
    return by_id('catalog/cases')


def read_check(k, run, queries):
    """Bind each executed query to a real account lookup or edition fetch.

    Status checks refer to the first observed owner map, before any probe
    writes. No inferred owner is assigned to an unkeyed SGET diagnostic.
    """
    topic = k.split('-')[0]
    text = catalog()[k]['commit']
    reads = {}
    for event in run['events']:
        if event[0] == 'read':
            reads.setdefault(event[1], event[2])
    checked = set()

    def cell(who, key, value, width=8):
        data = status(reads['ce'+who])
        name = key.encode().hex()
        expected = None if value in ('-', '∅') else f'U{width}({value})'
        assert data.get(name) == expected, (who, name, data, expected)
        checked.add((who, name))

    def edition(who, version):
        assert int(reads['ca'+who][:4], 16) == int(version)

    for query in queries:
        who = query['to']
        if query['op'] == 'balance':
            serial = query['serial']
            key = '0b'+who
            symbol = {1: 'HAC', 2: 'SAT', 3: 'HACD'}.get(serial, serial)
            assert amount({key: reads[key]}, who, symbol) == query['value']*(ZHU if serial == 1 else 1)
            continue
        assert reads['c9'+who] and reads['ca'+who]
        if 'stop' in query:
            continue
        if topic in ('RDR', 'HND', 'DBL'):
            if topic == 'DBL':
                vals = re.search(r'K(\d+)\.A(\d+)\.B(\d+)', text).groups()
            elif topic == 'RDR':
                vals = re.search(r'A\.Q(\d+)\.D(\d+)', text).groups()
            else:
                rev, *vals = re.search(r'X(\d+)\.Q(\d+)\.D(\d+)\.G(\d+)', text).groups()
                edition(who, rev)
            for j, v in enumerate(vals, 1):
                cell(who, chr(j), v)
        elif topic == 'EDT':
            edition(who, re.search(r'X(\d+)\.Q', text)[1])
        elif topic == 'RCL':
            cell(who, chr(1), re.search(r'\[01\]=(\d+)', catalog()[k]['next'])[1])
        elif topic in ('CODE', 'CALL'):
            if topic == 'CALL' or k == 'CODE-008':
                cell(who, 'k', query['value'], int(query['type'][1:]))
        elif topic == 'RQA':
            vals = re.search(r'k,g,h=(\d+),(\d+),(\d+)', text).groups()
            for key, value in zip('kgh', vals):
                cell(who, key, value)
        elif topic == 'UPR':
            vals = re.search(r'\(k,h,m\)=\((\d+),(\d+),(\d+|-)\)', text).groups()
            for key, value in zip('khm', vals):
                cell(who, key, value)
        elif topic == 'RNT':
            a, b = re.search(r'A\(k,r,d\)=\((\d+),[^)]+\), B\.k=(\d+)', text).groups()
            cell(who, 'k', a if who == C[4] else b)
        elif topic == 'EVO':
            a, lib = re.search(r'A(\d+)/L(\d+)', text).groups()
            edition(who, a if who == C[4] else lib)
            cell(who, 'k', 7 if who == C[4] else 5)
        elif topic == 'PRV':
            a, lib = re.search(r'A/L r(\d+)/(\d+)', text).groups()
            edition(who, a if who == C[4] else lib)
        elif topic == 'FUS' and who == C[1]:
            edition(who, re.search(r'L r(\d+)', text)[1])
        elif topic == 'CLM':
            kv = re.search(r'k=(\d+), g=(\d+|∅)', text).groups()
            cell(who, 'k', kv[0], 64)
            cell(who, 'g', kv[1], 64)
        elif topic == 'LNK':
            owner = C[3] if k == 'LNK-048' and who == C[4] else who
            cell(owner, 's', query['value'])
    return len(checked)


def examine(obj, probe):
    k, meta = obj['id'], obj['meta']
    b = obj['source']
    assert probe['id'] == 'PROBE.'+k and probe['status'] == 'MATCH'
    assert probe['notes'][0].startswith('PROBE ') and json.loads(probe['notes'][0][6:]) == meta
    stats = Counter()
    block(b, stats, full=True)
    opening = close(b)
    published = b['outcome'] == 'ACCEPT'
    origin = b['hash'] if published else b['wire'][22:86]
    payer = P if meta['issuer'] else AUDITOR
    assert '0b'+AUDITOR not in opening and '0b'+MARKER not in opening
    jobs = list(siblings(meta))
    reference = None
    ids, candidates = set(), []
    for i, ((queries, bad, ty), target, msg) in enumerate(
            zip(jobs, probe['blocks'], probe['notes'][1:], strict=True)):
        assert msg.startswith('RUN ')
        run = json.loads(msg[4:])
        assert run['bad'] == bad and run['type_error'] == ty
        assert run['txid'] not in ids
        ids.add(run['txid'])
        assert dict(target['publication']['opening']) == opening
        assert target['height'] == b['height']+int(published)
        assert target['parent'] == probe['blocks'][0]['parent']
        assert target['outcome'] == ('ACCEPT' if i == 0 else 'REJECT')
        block(target, stats, full=True)
        code, addresses, result, pc = assemble(queries, payer, bad, ty)
        assert code.hex() == run['input'] and result == run['actual']
        tables = observe(k, i, target, run, code, addresses, origin)
        cells = read_check(k, run, queries if bad is None else queries[:bad+1])
        tx_writes = [w for w in tables['writes'] if w[0] == 1]
        candidates.append(target['hash'])
        if i == 0:
            cell_checks = cells
            reference = code
            assert run['error'] is None and run['pc'] == pc
            gross = sum(run['cost'])
            assert len(run['cost']) == 4 and min(run['cost']) >= 0
            assert target['gas'] == [[0, 0], [gross, gross]]
            terminal = close(target)
            assert amount(terminal, MARKER) == ZHU
            assert terminal['0a'+run['txid']] == target['height'].to_bytes(5, 'big').hex()
            expected = {(addr, key): val for addr, key, val in meta['writes']
                        if status(opening.get('ce'+addr)).get(key) != val}
            observed = mutations(opening, terminal)
            assert observed == expected, (expected, observed)
            moves = [e[6] for e in tables['events'] if e[3:5] == (2, 1)]
            assert moves == [payer+MARKER+'01f0010101'], moves
            continue
        assert 'code: ' in target['error'] and run['error'] in target['error']
        assert run['events'][-1] == ['undo', 0, True]
        assert all(w[9] == 'reverted' and w[4] != '0b'+MARKER for w in tx_writes)
        if bad is not None:
            assert sum(a != b for a, b in zip(code, reference, strict=True)) == 1
            assert run['pc'] == pc and code[pc-1] == 0xeb
            assert run['error'] == 'ThrowAbort(652): VM return failed: nil'
        else:
            assert queries[0]['stop'] in run['error'] and result == ['None']
    names = [q['name'] for q in meta['checks']]
    values = [q['value'] for q in meta['checks']]
    fallbacks = 'publication.miner' in names
    view_count = sum(c['op'] == 'read' for c in meta['checks'])
    invoke_count = sum(c['op'] == 'invoke' for c in meta['checks'])
    mode = ('CALL' if view_count+invoke_count else 'PUBLICATION' if fallbacks
            else 'SETTLEMENT' if 'standalone P.HAC' in names else 'HOLDINGS')
    return dict(mode=mode, predicates=len(names), direct_views=view_count,
                invocations=invoke_count, balance_reads=len(names)-view_count-invoke_count,
                value_controls=len(names), type_controls=view_count+invoke_count,
                dispatch_controls=len(meta['stops']), writes=len(observed), read_cells=cell_checks, blocks=len(jobs),
                verdicts='A'+'R'*(len(jobs)-1), signer=payer, parent=origin,
                paid_gas=gross, names=json.dumps(names), values=json.dumps(values),
                failures=json.dumps([q['stop'] for q in meta['stops']]), hashes=','.join(candidates))


def check(folder, path):
    originals = {obj['id']: (obj, line, digest) for obj, line, digest in inputs(folder)}
    assert len(originals) == 1552
    evidence = {}
    for i, r, raw in journal(source(folder, 'semantic_hvm_probes')):
        k = r['id'].removeprefix('PROBE.')
        assert k in originals and k not in evidence
        obj, line, digest = originals[k]
        try:
            fields = examine(obj, r)
        except Exception as exc:
            raise RuntimeError(f'{k} original {line} probe line {i}') from exc
        evidence[k] = dict(id=k, source_status=obj['meta']['record_status'],
                           source_block=obj['meta']['position'], source_line=line, probe_line=i,
                           source_sha256=digest, probe_sha256=sha256(raw).hexdigest(), **fields)
    assert evidence.keys() == originals.keys()
    tsv(path, [evidence[k] for k in sorted(evidence)])
    print(dict(Counter(e['mode'] for e in evidence.values())))
    print({key: sum(e[key] for e in evidence.values()) for key in
           ('predicates', 'direct_views', 'invocations', 'balance_reads', 'value_controls',
            'type_controls', 'dispatch_controls', 'writes', 'read_cells', 'blocks')})


if __name__ == '__main__':
    if len(sys.argv) != 4 or sys.argv[1] not in ('plan', 'check'):
        sys.exit('usage: hvm_probes.py (plan|check) JOURNALS PATH')
    (plan if sys.argv[1] == 'plan' else check)(Path(sys.argv[2]), Path(sys.argv[3]))
