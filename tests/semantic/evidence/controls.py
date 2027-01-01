"""Bind review/controls.tsv to two preselected observations per anchor.

Run with assertions enabled. Five journals provide the original pairs.
Additional signed histories and observer replays are indexed separately.
Positions follow the constructors of the experiments. Neither
the case ID nor the position is inferred from a verdict, trace or receipt.
"""
from collections import Counter
from dataclasses import dataclass
from hashlib import sha256
import json
from pathlib import Path
import re
import sys

from journals import asset, block, contracts, journal, read, source, tsv


@dataclass(frozen=True)
class Side:
    case: str
    start: int
    height: int
    # Each successive candidate advances one height. Integers denote accepted
    # gross gas, strings identify the first rejection and stop the history.
    expected: tuple
    kind: str = 'BLOCK'


def b(case, pos, *expected, h=900000, kind='BLOCK'):
    return Side(case, pos, h, expected, kind)


def ctl(case, pos, *expected, **kw):
    return b('CONTROL.' + case, pos, *expected, **kw)


def draft(case, pos):
    return Side(case, pos, 0, (), 'DRAFT')


# The anchor is the left ID without CONTROL. These selectors refer to
# *ordinary* blocks, except for the explicitly parsed drafts and model.
LEDGER = {
    'AST-R02': (b('AST-027', 0, 'cannot be all GUARD'), b('AST-028', 0, 40)),
    'GAS-R09': (ctl('GAS-004', 1, 0, h=810000), ctl('GAS-004', 3, 0, h=810000)),
    'TX-R03': (ctl('TX-023', 0, 'address version 2 invalid'), ctl('TX-023', 1, 0)),
    'TX-R04': (ctl('TX-030', 0, 'is duplicated'), ctl('TX-030', 1, 0)),
    'TX-R06': (ctl('TX-059', 0, 'cannot be all GUARD'), ctl('TX-059', 1, 40)),
    'TX-R08': (ctl('TX-071', 1, 'already exists in height 63447', h=63449),
               ctl('TX-071', 2, 0, h=63449)),
    'TEX-R05': (ctl('TEX-026', 0, 'cell condition projected dia check failed', h=802500),
                ctl('TEX-026', 1, 0, h=802500)),
    'PAY-R03': (ctl('PAY-017', 1, 'balance floor asset serial 1025 is duplicated', h=810001),
                ctl('PAY-017', 2, 0, h=810001)),
    'PAY-R04': (ctl('PAY-024', 2, 'cannot transfer HAC to self', h=810001),
                ctl('PAY-024', 3, 203, h=810001)),
    'PAY-R05': (ctl('PAY-032', 1, 0, h=810002), ctl('PAY-032', 2, 0, h=810002)),
    'PAY-R06': (ctl('PAY-040', 1, 0, h=810001),
                ctl('PAY-040', 3, '1208925819614629174706176:224 size exceeds max 12', h=810001)),
    'ERA-R03': (ctl('ERA-017', 0, 'InstDisabled(222)', h=800000), ctl('ERA-017', 1, 291, h=800000)),
    'ERA-R04': (ctl('ERA-033', 0, 'not allowed from AST', h=799999),
                ctl('ERA-033', 1, 'TexCellRepeat not enabled at height 800000', h=800000)),
    'ERA-R05': (ctl('ERA-040', 1, 'asset serial overflow', h=1599999),
                ctl('ERA-040', 3, 0, h=1599999)),
}
ACCOUNTS = {
    'AST-R05': (ctl('AST-018', 0, 120), ctl('AST-018', 1, 'must succeed at least 2 but only 1', h=900001)),
    'BLK-R03': (ctl('BLK-016', 1, 0, h=57599), ctl('BLK-016', 2, 'system address', h=57600)),
}
CONTRACTS = {
    'CODE-R04': (b('CODE-022', 1, 'call target function 0x00000001 not found'), b('CODE-022', 2, 0)),
    'CODE-R10': (draft('CODE-052', 1), draft('CODE-052', 2)),
    'CALL-R08': (b('CALL-049', 5, 'CallInAbst(325)'), b('CALL-049', 7, 377)),
    'ENV-R02': (b('ENV-005', 0, 363, h=812542), b('ENV-005', 2, 323, h=812542)),
    'ENV-R06': (b('ENV-023', 2, 204, h=812542), b('ENV-023', 0, 204, h=812542)),
    'IR-R03': (b('IR-014', 1, 'jump at 0 bypasses an IR boundary at 4'), b('IR-014', 0, 53)),
    'IR-R06': (b('IR-024', 1, 'main call return error code 1'), b('IR-023', 1, 413)),
    'IR-R08': (b('IR-033', 3, 'CalcTrap(801)'), b('IR-033', 1, 198)),
    'IR-R09': (draft('IR-034', 5), draft('IR-034', 1)),
    'LNK-R06': (b('LNK-030', 1, 'cannot cast U16(256) to U8'), b('LNK-030', 4, 2085)),
    'XIT-R03': (b('XIT-047', 1, 'PayableHAC return error code 1'), b('XIT-039', 1, 497)),
    'CAP-R04': (b('CAP-026', 1, 'OutOfGas(401)'), b('CAP-024', 1, 434)),
}
RECEIVERS = {
    'HOOK-R01': (b('HOOK-010', 5, 'NotFindContract(102)'), b('HOOK-010', 8, 'p2sh transfer authorize')),
    'HOOK-R05': (b('HOOK-034', 1, 'ActDisabled(223)'), b('HOOK-034', 4, 351)),
    'HOOK-R06': (b('HOOK-043', 1, 'StorageError(551)'), b('HOOK-043', 3, 177)),
    'HOOK-R07': (b('HOOK-048', 4, 641), b('HOOK-048', 6, 'IntentNotFound(711)')),
    'INT-R01': (b('INT-004', 1, 'IntentCreationLimit(717)'), b('INT-004', 3, 5915)),
    'INT-R02': (b('INT-007', 1, 'IntentBindDepth(714)'), b('INT-007', 3, 505)),
    'INT-R06': (b('INT-033', 1, 388), b('INT-034', 1, 'IntentNotFound(711)')),
    'CBK-R04': (b('CBK-028', 1, 'IntentNotFound(711)'), b('CBK-029', 1, 2633)),
    'CBK-R08': (b('CBK-059', 1, 'used 18041 > limit 18009'), b('CBK-060', 1, 22624)),
    'SET-R01': (b('SET-055', 0, 1656, 'PermitAsset return error code 1'), b('SET-020', 2, 489, 174)),
    'SET-R04': (b('SET-022', 0, 'PermitAsset return error code 1'),
                b('SET-023', 0, 1656, 'PermitAsset return error code 1')),
}
ASSETS = {
    'ASSET-R01': (b('ASSET-001', 0, 'issuance has not yet begun', h=765431),
                  b('ASSET-001', 1, 0, h=765432)),
    'ASSET-R02': (b('ASSET-010', 0, 'Protocol fee must be 8:248 but got 80:247'), b('ASSET-010', 1, 0)),
    'CHN-R02': (b('CHN-009', 0, 'amount computing size overflow', h=1000000),
                b('CHN-009', 1, 0, h=1000000)),
    'CHN-R04': (b('CHN-024', 1, 0, h=1030000), b('CHN-024', 3, 0, h=1030000)),
    'DIA-R01': (b('DIA-016', 0, 'HacdMint can only be executed in tx type 2'), b('DIA-016', 3, 0)),
    'DIA-R02': (b('DIA-011', 0, 'divisible by 5', h=900001), b('DIA-011', 1, 0, h=900005)),
    'INS-R05': (b('INS-013', 6, 'inscription index 2 out of range', h=1000200),
                b('INS-013', 7, 0, h=1000200)),
    'NET-R01': (b('NET-002', 0, 3562), b('NET-002', 1, 3942)),
    'MIX-R01': (b('MIX-004', 0, 'coin settlement check failed', h=1000000),
                b('MIX-004', 1, 'asset <1025> settlement check failed', h=1000000)),
    'MIX-R02': (b('MIX-011', 0, 2376, h=1000000), b('MIX-011', 1, 2304, h=1000000)),
    'MIX-R03': (b('MIX-015', 0, 2394, h=1000000), b('MIX-015', 1, 2322, h=1000000)),
    'MIX-R04': (b('MIX-027', 0, 'asset <1025> does not exist', h=1000000),
                b('MIX-027', 1, 2430, h=1000000)),
    'STORE-R06': (b('STORE-042', 0, 114, kind='PARAMETER'),
                  b('STORE-042', 1, 'protocol fee 0:0 is below the storage fee minimum')),
}
GROUPS = {'ledger': LEDGER, 'accounts': ACCOUNTS, 'contracts': CONTRACTS,
          'assets': ASSETS, 'receivers': RECEIVERS}
PAIRS = {k: (module, *sides) for module, cases in GROUPS.items() for k, sides in cases.items()}


def extract(folder):
    found = {}
    for module, pairs in GROUPS.items():
        wanted = {s.case for sides in pairs.values() for s in sides}
        path = source(folder, 'semantic_' + module)
        for index, result, raw in journal(path.resolve(), only=wanted):
            key = result['id']
            if key in wanted:
                assert key not in found, ('duplicate', path, index, key)
                assert result['status'] == 'MATCH', (key, result['status'], result['failure'])
                found[key] = (index, sha256(raw).hexdigest(), result)
        assert not (wanted - found.keys()), (module, 'missing', sorted(wanted - found.keys()))
    return found


def wire(x):
    return bytes.fromhex(x['wire'])


def body(x):
    # In these cases the fixed header and canonical coinbase occupy 89 + 42
    # bytes. All remaining bytes include the complete ordinary signatures.
    w = wire(x)
    assert w[89] == 0 and w[112] == 1 and w[130] == 0
    assert int.from_bytes(w[75:79], 'big') >= 2
    assert int.from_bytes(w[1:6], 'big') == x['height']
    assert w[131] in (1, 2, 3)
    return w[131:]


def next_tip(first, second):
    assert first['height'] + 1 == second['height']
    assert first['child'] == second['parent']
    assert first['publication']['after'] == second['publication']['before']


def opening(x):
    return x['publication']['before']


def history(spec, record):
    packets = asset.model_blocks(record) if spec.kind == 'PARAMETER' else record['blocks']
    result = []
    for i, expected in enumerate(spec.expected):
        packet = packets[spec.start+i]
        assert packet['height'] == spec.height+i, (spec, packet['height'])
        if i:
            next_tip(result[-1], packet)
        if isinstance(expected, str):
            assert packet['outcome'] == 'REJECT' and expected in packet['error'], (spec, packet.get('error'))
        else:
            assert packet['outcome'] == 'ACCEPT' and 'receipts' in packet, spec
            assert sum(gross for gross, _ in packet['gas']) == expected, (spec, packet['gas'])
        result.append(packet)
    return result


def relation(key, a, b):
    x, y = a[0], b[0]
    u, v = (b''.join(map(body, group)) for group in (a, b))
    same_opening = opening(x) == opening(y)
    same_parent = x['parent'] == y['parent']
    if key == 'STORE-R06':
        assert same_opening and same_parent and wire(x) == wire(y)
        return 'same opening and wire, different parameters'
    if key == 'SET-R04':
        assert same_opening and same_parent and u == v and len(a) == 1 and len(b) == 2
        return 'same opening and ordinary bytes, one block versus two'
    if key in ('TX-R08', 'CHN-R04'):
        assert not same_opening and not same_parent and wire(x) == wire(y)
        return 'same wire, different opening'
    if key in ('AST-R05', 'BLK-R03', 'ASSET-R01', 'DIA-R02'):
        assert same_opening and x['height'] != y['height'] and u == v
        return 'same opening and ordinary bytes, different height'
    if key == 'ERA-R04':
        assert same_opening and x['height'] != y['height'] and u != v
        return 'same opening, different placement and height'
    if key in ('CALL-R08', 'IR-R06', 'IR-R08', 'XIT-R03', 'CAP-R04',
               'INT-R02', 'INT-R06', 'HOOK-R07', 'CBK-R04'):
        assert not same_opening and not same_parent and u == v
        return 'same ordinary bytes, different deployments'
    if key in ('HOOK-R01', 'HOOK-R05', 'HOOK-R06', 'INT-R01', 'SET-R01'):
        assert not same_opening and not same_parent and u != v
        return 'different program or lock and corresponding requests'
    assert same_opening and same_parent and u != v, key
    return 'same parent and opening, different ordinary bytes'


def local(key, record):
    assert record['level'] == 'MODEL'
    assert contracts.focal(record['id'], record['blocks']) == []
    ns = record['notes']
    if key == 'CODE-R10':
        lines = [ns[i] for i in (0, 1, 2, 3, 5)]
        assert all(n.startswith(f'draft main {i} gas=') for i, n in enumerate(lines))
        editions = [n.split('ledger edition ')[1] for n in lines]
        assert editions[0] == editions[1] != editions[2] == editions[3] == editions[4]
        assert len(set(e.split('hash:')[0] for e in editions)) == 1
        hashes = [re.search(r'Fixed<32>\(0x\)([0-9a-f]{64})', e)[1] for e in editions]
        assert hashes[1] != hashes[2]
        size = int(re.search(r'raw_size: Uint4\((\d+)\)', editions[0])[1])
        gas = [json.loads(n.split('gas=')[1].split(', ledger')[0]) for n in lines]
        assert gas[1] == gas[3] == [80, 1, 0, 0]
        assert gas[2] == [80, 1+32+(size+63)//64, 0, 0] and gas[4][1:] == gas[1][1:]
        return 'same revision and length, digest change in a disposable draft'
    assert key == 'IR-R09'
    assert 'call r=19' in ns[5] and 'OutOfResource' in ns[5] and 'cycles_used: 0, resource: 0' in ns[5]
    assert 'call r=20' in ns[1] and 'Ok([' in ns[1] and 'cycles_used: 196, resource: 19' in ns[1]
    assert 'calc resource budget exhausted' in ns[6] and 'actual 4c 19r' in ns[2]
    tx = bytes.fromhex(ns[6].split('wire=')[1].split()[0])
    assert tx == bytes.fromhex(ns[2].split('signed draft ')[1].split()[0]) and len(tx) > 100
    return 'same signed Main in two disposable drafts, artificial resource headroom'


def events(packet, selector):
    from journals import receipts
    r = receipts.Record(bytes.fromhex(packet['receipts']))
    r.take(33)
    selected = {(r.var(), r.var()) for _ in range(r.var())}
    count = r.var()
    result = []
    for i in range(count+1):
        if i < count and (0, 0) in selected:
            r.gas()
        for path, kind, version, payload in r.paths(selected):
            if kind == selector:
                assert version == 1
                result.append((i, path, payload.b))
    return result


def changes(x):
    return {bytes.fromhex(k): tuple(None if v is None else bytes.fromhex(v) for v in (a, b))
            for k, a, b in x['changes']}


def recon(x):
    from journals import accounting
    return accounting.difference(changes(x), accounting.RECON, (0,)*4)


def balances(x, symbol):
    from journals import accounting
    return [(k[1:], *(accounting.Reader(v).balance().get(symbol, 0) if v else 0 for v in pair))
            for k, pair in changes(x).items() if k[0] == 11]


HAC = 10**248
ZHU = 10**240
EPS = 10**224
U238 = 10**238


def positions(x, symbol):
    return sorted((old, new) for _, old, new in balances(x, symbol) if old or new)


def ledger_checks(key, a, b, left, right):
    x, y = a[0], b[0]
    u, v = body(x), body(y)
    s = left['blocks']
    notes = ' '.join(left['notes'])
    if key in ('AST-R02', 'TX-R06'):
        count = 2 if key == 'AST-R02' else 1
        assert u[:36] == v[:36] and (u[36], v[36]) == (count, count+1)
        assert events(y, (3, 2)) == [(1, (0,), bytes((count+1, 1)))]
        assert not events(y, (2, 1))
        if count == 2:
            assert wire(s[1]) == wire(y) and s[1]['changes'] == y['changes']
        else:
            next_tip(y, s[2])
    elif key == 'AST-R05':
        assert bytes.fromhex('001902020304110100000007041200000dbba000000dbba0') in u
        assert notes.count('B=0 J=120') == 3 and 'at least 2 but only 1' in notes
        assert y['parent'] == s[2]['parent'] and s[2]['gas'][1] == [120, 120]
        for packet, mask in ((x, 6), (s[2], 4)):
            assert events(packet, (3, 2)) == [(1, (0,), bytes((3, mask)))]
            assert [p for _, p, _ in events(packet, (2, 1))] == [(0, 2)]
            assert (0, 2*HAC) in positions(packet, 'HAC')
    elif key == 'BLK-R03':
        assert all(wire(t)[90:114] == bytes(21)+bytes.fromhex('f80101') for t in s)
        assert s[0]['parent'] == x['parent'] and len(wire(s[0])) == 131
        assert recon(s[0])[2] == HAC and recon(x)[2] == HAC+10**246
        assert (0, HAC) in positions(x, 'HAC')
        # The two zero-address burns carry different source indices.
        burns = events(x, (1, 5))
        assert burns[:1] == events(s[0], (1, 5))
        assert burns == [(i, (), bytes(21)+bytes.fromhex(hexadecimal))
                         for i, hexadecimal in ((0, '01f80101feff03'), (2, '01f60101ffff03'))]
    elif key == 'GAS-R09':
        assert recon(x)[3] == EPS and recon(y)[3] == 0
        assert body(s[2]) == body(s[4])
        for p, probe, residual, dust in ((x, s[2], 0, 0), (y, s[4], 10**246, EPS)):
            next_tip(s[0], p)
            miner = wire(p)[90:111]
            assert probe['height'] == p['height']+1 and wire(probe)[90:111] != miner
            assert (2*EPS, dust) in positions(p, 'HAC') and (0, EPS) in positions(p, 'HAC')
            assert (miner, 0, 8*HAC+residual) in balances(p, 'HAC')
            assert (miner, 8*HAC+residual, residual) in balances(probe, 'HAC')
    elif key in ('TX-R03', 'TX-R04'):
        next_tip(y, s[2])
        assert any(end-start == HAC for start, end in positions(y, 'HAC')) and len(events(y, (2, 1))) == 1
        if key == 'TX-R03':
            assert x.get('stage') == 'decode' and (u[28], v[28]) == (2, 0)
            assert u[:28] == v[:28] and u[29:-101] == v[29:-101]
        else:
            assert u[:80] == v[:80] and u[80:106] == bytes.fromhex('04140002')+u[28:49]+bytes([21])
            assert v[80:85] == bytes.fromhex('0414000115')
            assert 'RequiredSigners' in x['error']
    elif key == 'TX-R08':
        next_tip(s[0], x)
        assert body(s[3]) == v+v and 'already exists in height 63449' in s[3]['error']
        marker, = [k for k in changes(y) if k[0] == 10]
        for block, h in ((x, 63447), (y, 63448)):
            assert int(dict(block['publication']['opening'])[marker.hex()], 16) == h
    elif key == 'TEX-R05':
        next_tip(y, s[2])
        assert len(events(y, (8, 1))) == 2 and len(events(y, (8, 3))) == 1
        assert positions(y, 'HACD') == [(0, 1), (1, 0)] and 'P=-1' in notes
    elif key == 'PAY-R03':
        next_tip(s[0], x)
        next_tip(y, s[3])
        assert (3, 3) in positions(y, 1025) and (0, 6*HAC) in positions(y, 'HAC')
    elif key == 'PAY-R04':
        next_tip(s[1], x)
        next_tip(y, s[4])
        assert 'permit=false gas=[0, 0, 0, 0] frames=[]' in notes
        assert 'permit=true gas=[157, 46, 0, 0]' in notes and (0, HAC) in positions(y, 'HAC')
    elif key == 'PAY-R05':
        next_tip(s[0], x)
        k = 21_000_000 * 10**8
        assert positions(x, 'SAT') == [(0, k), (k, 0)] and positions(y, 'SAT') == [(0, k-1), (k, 1)]
    elif key == 'PAY-R06':
        next_tip(s[0], x)
        assert ((2**80-2)*EPS, (2**80-1)*EPS) in positions(x, 'HAC')
        assert (HAC, HAC-EPS) in positions(x, 'HAC')
        assert s[2]['error'] == y['error'] and s[4]['outcome'] == 'ACCEPT'
    elif key == 'ERA-R03':
        next_tip(y, s[2])
        assert 'paid [52, 0, 0, 240]' in notes and 'paid [51, 0, 0, 240]' in notes
        assert (1, (0,), bytes([3, 2])) in events(y, (3, 2))
    elif key == 'ERA-R04':
        assert s[2]['parent'] == x['parent'] and s[2]['gas'][1] == [61, 61]
        assert '[0, 0, 0, 0]' in notes
    elif key == 'ERA-R05':
        assert s[2]['parent'] == x['parent'] and 'Protocol fee must be 8:248 but got 5:248' in s[2]['error']
        assert positions(y, 1101) == [(0, 40), (0, 60)] and recon(y)[1] == 89*HAC//10
        assert any(k[0] == 12 and a[0] == 0 and b[0] != 0 for k, (a, b) in changes(y).items())
    else:
        raise AssertionError(key)


def contracts_checks(key, a, b, left, right):
    x, y = a[0], b[0]
    s, t = left['blocks'], right['blocks']
    before, after = (' '.join(r['notes']) for r in (left, right))
    if key == 'CODE-R04':
        next_tip(y, t[3])
        assert 'CALLUSEVIEW L.k=2 P.k=9' in before and 'CALLEXTVIEW L.k=2 P.k=9' in after
        assert recon(y)[1] == 65*HAC//10 and t[3]['gas'][1] == [275, 275]
    elif key == 'CALL-R08':
        assert positions(y, 'SAT') == [(100, 93), (100, 107)]
        assert body(s[1]) == body(s[3]) and 'CallInAbst(325)' in s[1]['error']
        assert s[3]['gas'][1] == [376, 376] and not positions(s[3], 'SAT')
    elif key == 'ENV-R02':
        next_tip(x, s[1])
        next_tip(y, t[3])
        assert events(x, (3, 2)) == [(1, (2,), bytes([1, 1]))]
        assert events(y, (3, 2)) == [(1, (2,), bytes([1, 0]))]
    elif key == 'ENV-R06':
        next_tip(x, s[3])
        next_tip(y, t[1])
        # Compare the actual concatenated name lists and the owner write.
        def pages(z):
            holders = {k[1:]:v[4:] for k, (_, v) in changes(z).items() if k[0] == 16}
            title, = [(k[1:], v[1:22]) for k, (_, v) in changes(z).items() if k[0] == 13]
            assert holders[title[1]] == title[0] and positions(z, 'HACD') == [(0, 1), (5, 4)]
            return sorted(holders.values(), key=len)
        q, ptrs = pages(x)
        t_name, pqrs = pages(y)
        assert len(q) == len(t_name) == 6 and len(ptrs) == len(pqrs) == 24
        names, = [old[4:] for k, (old, _) in changes(x).items() if k[0] == 16 and old]
        assert len(names) == 30 and names[6:12] == q and names[24:] == t_name
        assert q != t_name and ptrs[6:12] == t_name and pqrs[6:12] == q
        assert ptrs[:6] == pqrs[:6] and ptrs[12:] == pqrs[12:]
    elif key == 'IR-R03':
        assert 'frame 0 len=9 pc=9 () -> Nil' in after and 'gas=[0, 0, 0, 0]' in before
    elif key in ('IR-R06', 'XIT-R03'):
        assert '-> U8(1)' in before and '-> Bool(true)' in after
        assert ', 40] error=Some(' in before and ', 80] error=None' in after
        assert events(y, (3, 2)) == [(1, (0,), bytes([2, 2]))]
        if key == 'XIT-R03':
            assert 'ActCallError(604)' in x['error']
        expected = HAC if key == 'IR-R06' else ZHU
        assert any(end-start == expected for start, end in positions(y, 'HAC'))
    elif key == 'IR-R08':
        assert 'cycles_used: 196, resource: 18, exit_code: 1' in before
        assert 'cycles_used: 196, resource: 19, exit_code: 0' in after
        assert events(y, (3, 2)) == [(1, (0,), bytes([2, 1]))]
    elif key == 'LNK-R06':
        assert s[2]['parent'] == x['parent'] and s[2]['outcome'] == 'ACCEPT'
        next_tip(y, t[5])
        assert all(f'LNK-R06 continuation B(255) reads {n}' in before for n in (11, 21))
    elif key == 'CAP-R04':
        assert s[2]['parent'] == x['parent'] and s[2]['outcome'] == 'ACCEPT'
        next_tip(y, t[2])
        assert 'gas=[114, 34, 0, 240]' in before and 'gas=[160, 34, 0, 240]' in after
        assert 'activation bytes 21, unused method 57' in before
        assert 'activation bytes 20, unused method 58' in after
        assert sum(len(v) for k, (_, v) in changes(s[0]).items() if k[0] == 201) == 128
        assert sum(len(v) for k, (_, v) in changes(t[0]).items() if k[0] == 201) == 128
    else:
        raise AssertionError(key)


def assets_checks(key, a, b, left, right):
    x, y = a[0], b[0]
    u, v = body(x), body(y)
    s = left['blocks']
    if key in ('ASSET-R01', 'ASSET-R02'):
        assert recon(y)[1] == 8*HAC
        serial = 1025 if key == 'ASSET-R01' else 1101
        assert (0, 100) in positions(y, serial)
        if serial == 1101:
            assert bytes.fromhex('f70150') in u and bytes.fromhex('f80108') in v
    elif key == 'CHN-R02':
        channel, = [new for k, (_, new) in changes(y).items() if k[0] == 12]
        assert channel[39:42] == bytes.fromhex('f80101') and channel[66:69] == bytes.fromhex('e50101')
        assert HAC in [a-b for a, b in positions(y, 'HAC')]
        assert 10**229 in [a-b for a, b in positions(y, 'HAC')]
    elif key == 'CHN-R04':
        for packet, bill, interest in ((x, 'f7010a', 60060010), (y, 'f80101', 60060000)):
            channel, = [old for k, (old, _) in changes(packet).items() if k[0] == 12]
            assert channel[66:69] == bytes.fromhex(bill) and recon(packet)[0] == interest*U238
    elif key in ('DIA-R01', 'DIA-R02'):
        assert all(any(k[0] == kind and old is None for k, (old, _) in changes(y).items())
                   for kind in (13, 14, 15))
        if key == 'DIA-R01':
            assert (u[0], v[0]) == (3, 2) and len(u) == 237
            assert 'HacdMint can only' in s[2]['error'] and 'insufficient' in s[1]['error']
    elif key == 'INS-R05':
        assert s[5]['outcome'] == 'ACCEPT' and 'cooldown' in s[8]['error']
        assert s[8]['height']+1 == s[9]['height'] == 1000400 and s[9]['outcome'] == 'ACCEPT'
        assert recon(y)[1] == HAC
    elif key == 'NET-R01':
        assert v.startswith(u) and y['gas'] == x['gas']+[[380, 380]]
        for n, z in ((3, x), (6, y)):
            assert (0, n*ZHU) in positions(z, 'HAC')
        assert [w for k, w in changes(x).items() if k[0] == 206] == [
            w for k, w in changes(y).items() if k[0] == 206]
    elif key == 'MIX-R01':
        # The failed histories have no published event stream. Compare the
        # directed receipts on the solvent sibling and retain that distinction.
        assert [p for _, p, payload in events(s[2], (8, 1)) if payload.endswith(bytes([2])+bytes(7)+bytes([3]))] == [(0,), (1,)]
    elif key in ('MIX-R02', 'MIX-R03'):
        for serial in (1025, 1026):
            assert balances(x, serial) == balances(y, serial)
        if key == 'MIX-R02':
            assert positions(x, 1025) == [(3, 3)] and positions(x, 1026) == [(2, 2)]
            assert s[2]['outcome'] == 'ACCEPT'
        else:
            assert positions(x, 1025) == positions(x, 1026) == [(0, 1), (1, 0)]
    elif key == 'MIX-R04':
        assert positions(y, 1025) == [(0, 6)] and positions(y, 'HACD') == [(0, 1), (1, 0)]
        assert recon(y)[1] == 8*HAC+2430*500*ZHU
    elif key == 'STORE-R06':
        assert recon(x)[1] == 32000000*U238 + 114*500*ZHU
        assert s[2]['outcome'] == 'REJECT' and s[3]['outcome'] == 'ACCEPT'
        assert recon(s[3])[1] == 96000000*U238
    else:
        raise AssertionError(key)


def receivers_checks(key, a, b, left, right):
    x, y = a[0], b[0]
    s = left['blocks']
    first, second = (' '.join(r['notes']) for r in (left, right))
    if key == 'HOOK-R01':
        assert '[146, 0, 0, 0] gross 146' in first and '[66, 0, 0, 0] gross 66' in second
        assert 'NotFindContract(102)' in s[6]['error']
        assert s[9]['gas'][1] == [146, 146] and events(s[9], (3, 2)) == [(1, (1,), bytes([2, 2]))]
    elif key == 'HOOK-R05':
        assert 'ActCallError(604)' in x['error'] and len(events(y, (2, 1))) == 2
        assert (0, HAC) in positions(y, 'HAC') and (0, 2*HAC) in positions(y, 'HAC')
    elif key == 'HOOK-R06':
        next_tip(y, s[4])
        assert body(y) != body(s[4]) and s[4]['gas'][1] == [177, 177]
        assert 'reads Nil before MPUT and 7 afterward' in second
    elif key == 'HOOK-R07':
        assert 'A.live=true, A.kind=Some' in first and 'A.live=false, A.kind=None' in second
        assert (0, 3*HAC) in positions(x, 'HAC') and (9*HAC, 6*HAC) in positions(x, 'HAC')
    elif key == 'INT-R01':
        assert '127 live before final attempt 129' in first and '126 live before final attempt 128' in second
    elif key == 'INT-R02':
        assert '10/11, subtotal C176/R80' in first and '10/10, subtotal C160/R80' in second
        assert s[5]['gas'][1] == [557, 557]
    elif key == 'INT-R06':
        assert all('destroyed 1 and recreated x as 2' in n for n in (first, second))
        assert len(events(x, (2, 1))) == 1
    elif key == 'CBK-R04':
        assert all('x reopened as 4. A memory counter 1 then 2' in n for n in (first, second))
        assert 'Some(Bytes([122])), None]' in first and '(120, U8(9))' in second
    elif key == 'CBK-R08':
        assert '144 END frames, 143 bases settled, C demand 18041, unpaid 80' in first
        assert '144 END frames, 144 bases settled, C demand 17600, unpaid 0' in second
        assert len(events(y, (2, 1))) == 8
    elif key in ('SET-R01', 'SET-R04'):
        assert 'W Permit count 1, attempted writes [(114, U8(2))]' in first
        if key == 'SET-R01':
            assert positions(x, 1025) == [(0, 2), (0, 4)]
            assert positions(y, 1025) == [(0, 6)]
            assert 'W Permit count 0, attempted writes []' in second
            assert 'kept IUT, revision 1' in first and 'kept IUTW, revision 1' in second
        else:
            assert 'W Permit count 1, attempted writes [(114, U8(2))]' in second
            assert positions(y, 1025) == [(0, 2), (0, 4)]
            assert 'kept , revision 0' in first and 'kept ITU, revision 1' in second
    else:
        raise AssertionError(key)


SETTLE = {'SET-R01': ('SETTLE-028', 'SETTLE-020'), 'SET-R04': ('SETTLE-132', 'SETTLE-148')}
CHECKS = {'accounts': ledger_checks, 'ledger': ledger_checks, 'contracts': contracts_checks,
          'assets': assets_checks, 'receivers': receivers_checks}
# Record the reach of the paired experiment separately from the level of the
# containing record. CALL-049 has both SAT and ordinary HAC experiments.
QUALIFIERS = {
    'AST-R05': 'Tentative payment on failure is inferred from the paid attempts, one success and threshold-1 sibling.',
    'BLK-R03': 'Historical author exception. Reward-only sibling and both burn receipts checked.',
    'GAS-R09': 'The later debit probes add the independent sponsor balance on a fork of each closing state.',
    'TX-R03': 'Signed malformed bytes fail decoding before execution.',
    'TX-R04': 'No receipt from the failed candidate. Provisional P1 follows from action order.',
    'TX-R08': 'Synthetic opening marker and historical request. No new preimage or historical reach claimed.',
    'TEX-R05': 'A and B are the first and second cell owners. M is the sponsor.',
    'PAY-R05': 'Positive SAT opening is an endowment. Both returns are signed.',
    'ERA-R05': 'Age 9999 is supplied by advancing the opening after a signed channel open.',
    'CODE-R10': 'Local only. The draft substitutes the digest. Cache occupancy is inferred from reload charges.',
    'CALL-R08': 'Positive SAT opening is conditional. Separate HAC siblings at 1 and 3.',
    'ENV-R06': 'Requires the holding index. Both the raw name vectors and signed later reads are checked.',
    'IR-R08': 'D09 trap pricing remains open. The installed implementation charges 18 resource on trap.',
    'IR-R09': 'Local only. The signed Main has artificial resource limits. D09 remains open.',
    'HOOK-R01': 'Single requests both reject. Fallback siblings are at 6 and 9.',
    'HOOK-R07': 'Liveness is tested by a handle lookup.',
    'INT-R01': 'Live count follows from created IDs and deletions.',
    'INT-R02': 'Use subtotals are computed from reached operations. Gross gas is measured separately.',
    'INT-R06': 'Binding and lookup observations expose the stale slot indirectly.',
    'CBK-R04': 'Slot identity follows from registrations, recreation and lookup.',
    'CBK-R08': 'Unpaid base follows from reached END frames, measured compute and instruction costs.',
    'SET-R01': 'The right pair is auxiliary SETTLE-020 under SET-020. Each lock has its own address.',
    'SET-R04': 'The attempted write on rejection comes from the trace. The signed transaction sequence is identical.',
    'CHN-R02': 'Only the admitted side publishes both debits. The rejection gives no provisional debit receipt.',
    'DIA-R01': 'Uses a supplied valid proof. Escrow controls are at 1 and 2.',
    'DIA-R02': 'Uses the same supplied proof with independently bound heights.',
    'MIX-R01': 'Temporary SAT on failure is inferred. The solvent sibling at 2 publishes both directed movements.',
    'STORE-R06': 'Left uses explicit positive free allowances. Right uses the ordinary zero allowances.',
}
CONDITIONAL = {'CALL-R08', 'PAY-R05', 'TX-R08'}


def evidence(rule, index, spec, group, entry):
    n, digest, record = entry
    key = rule['rule']
    fields = dict(case=spec.case, line=n, line_sha256=digest, record_level=record['level'],
                  mode='CONDITIONAL' if key in CONDITIONAL else spec.kind,
                  coordinates='', note='', heights='', result='', gross_charged='',
                  first_error='', publication='', wire_sha256='')
    if spec.kind == 'DRAFT':
        notes = record['notes']
        fields.update(coordinates=f'notes[{spec.start}]', note=notes[spec.start],
                      result='DRAFT_ONLY')
        if key == 'IR-R09':
            fields['coordinates'] += f',notes[{spec.start+1}]'
            fields['wire_sha256'] = sha256(bytes.fromhex(
                notes[spec.start+1].split('wire=' if index == 0 else 'signed draft ')[1].split()[0])).hexdigest()
        return fields
    if key in RECEIVERS:
        side = ('left', 'right')[index]
        label = f"CONTROL {key} {rule['anchor']} {side.upper()}: {rule[side]}"
        notes = record['notes']
        assert notes.count(label) == 1, (key, side, spec.case)
        i = notes.index(label)
        fields['note'] = f'notes[{i}]'
        if key in SETTLE:
            assert i > 0 and notes[i-1] == SETTLE[key][index]
            fields['note'] += ' ' + notes[i-1]
    prefix = 'model_blocks' if spec.kind == 'PARAMETER' else 'blocks'
    fields['coordinates'] = ','.join(f'{prefix}[{spec.start+j}]' for j in range(len(group)))
    fields['heights'] = ','.join(str(z['height']) for z in group)
    fields['result'] = ','.join(z['outcome'] for z in group)
    def gas(z):
        if 'gas' not in z:
            return '-'
        gross, charged = zip(*z['gas'])
        return f'{sum(gross)}/{sum(charged)}'

    fields['gross_charged'] = ','.join(gas(z) for z in group)
    fields['first_error'] = next((z.get('stage', 'execution')+' '+z['error'] for z in group if 'error' in z), '')
    fields['publication'] = ','.join(z['publication']['status'] for z in group)
    fields['wire_sha256'] = ','.join(sha256(wire(z)).hexdigest() for z in group)
    return fields


# Supplemental streams are optional in small reproductions. Every preselected
# record must be present if its stream is supplied. Never choose a replacement
# block on the basis of its verdict or cost.
PROVISIONAL = ('CHN-R02', 'MIX-R01', 'MIX-R02', 'MIX-R03', 'MIX-R04')
LEDGER_OBSERVED = {k for k, (_, first, _) in PAIRS.items() if first.case.startswith('CONTROL.')}
EXTRA = {
    'semantic_kernel': {'IR-R09': ('KERNEL.IR-034', 'KERNEL.IR-034.R20')},
    'semantic_editions': {'CODE-R10': ('EDITION.CODE-052',) * 2},
    'semantic_provisional': {k: tuple('PROVISIONAL.'+ASSETS[k][0].case+'.'+s
                                      for s in ('left', 'right')) for k in PROVISIONAL},
    'semantic_witnesses': {'AST-R02': ('WITNESS.AST-027', 'WITNESS.AST-028')},
    'controls/semantic_witnesses': {k: tuple('WITNESS.'+s.case for s in PAIRS[k][1:])
                                    for k in sorted(LEDGER_OBSERVED)},
}


def supplements(folder, stats):
    extra = {}
    for name, selectors in EXTRA.items():
        try:
            path = source(folder, name)
        except FileNotFoundError:
            extra.update((k, (name, None)) for k in selectors)
            continue
        wanted = {case for pair in selectors.values() for case in pair}
        found = {}
        for n, r, raw in journal(path.resolve(), only=wanted):
            if r['id'] not in wanted:
                continue
            assert r['status'] == 'MATCH' and r['id'] not in found, (name, n, r['id'])
            assert r['level'] == ('OBSERVER' if name.endswith('witnesses') else 'BLOCK')
            for candidate in r['blocks']:
                block(candidate, stats, full=True)
            found[r['id']] = n, sha256(raw).hexdigest(), r
        assert found.keys() == wanted, (name, sorted(wanted - found.keys()))
        for key, ids in selectors.items():
            assert key not in extra
            extra[key] = name, [found[case] for case in ids]
    return extra


def reservation(i, supplement, draft_record):
    setup, calibration, request = supplement['blocks']
    next_tip(setup, calibration)
    next_tip(setup, request)
    ns = supplement['notes']
    assert ns[4] == 'FOCAL 2' and calibration['gas'] == [[0, 0], [24675, 24675]]
    base = [17767, 6039-i, 869+i, 0]
    assert ns[1] == f'calibration gas={base} rebate=0'
    cost = [base[0]+42, base[1]+42, base[2], 0]
    remaining = [25259-sum(cost), 18009-cost[0], 6100-cost[1]]
    assert remaining == [500, 200, 19+i]
    assert ns[2] == f'call cost={cost} remaining g/c/r={remaining} output_max=17'
    assert 'reserve=20 ' in ns[3]
    expected = 'cycles_used: 196, resource: 19' if i else 'Err(OutOfResource), cycles_used: 0, resource: 0'
    assert expected in ns[3]
    # Recover the original signed draft's 34-byte Main after the action
    # count. The equivalent signed block has a padding action before it.
    draft_note = draft_record['notes'][2 if i else 6]
    tx = bytes.fromhex(draft_note.split('signed draft ' if i else 'wire=')[1].split()[0])
    action = bytes.fromhex('002c00000001001aee1401000000022211') + bytes(17)
    assert tx.count(action) == body(request).count(action) == 1 and action not in body(calibration)
    if i:
        assert request['outcome'] == 'ACCEPT' and request['gas'] == [[0, 0], [24833, 24833]]
        assert 'candidate gas=[17864, 6099, 870, 0] error=None' in ns[5]
        assert 'CALLSELFPURE resumed=true Main returned=true' in ns[6]
    else:
        assert request['outcome'] == 'REJECT' and 'calc resource budget exhausted' in request['error']
        assert 'candidate gas=[17857, 6081, 869, 0]' in ns[5]
        assert 'CALLSELFPURE resumed=false Main returned=false' in ns[6]
    return 2, 'SIGNED', ns[2] + ' ' + expected


def edition(i, supplement):
    from hashlib import sha3_256
    s = supplement['blocks']
    assert len(s) == 7
    at = 2+3*i
    edited, lookup, fresh = s[at-1:at+2]
    next_tip(s[0], edited)
    next_tip(edited, lookup)
    next_tip(lookup, fresh)
    assert [b['gas'][1] for b in (edited, lookup, fresh)] == [[123, 123], [1897, 1897], [123, 123]]
    expected = (8, 3)[i]
    def exact(b):
        delta = changes(b)
        (address, image), = [(k[1:], data[1]) for k, data in delta.items() if k[0] == 201]
        pair = delta[bytes([202])+address]
        assert int.from_bytes(pair[0][:2], 'big') == 0
        assert pair[1] == bytes.fromhex('000100000265') + sha3_256(image).digest()
        assert len(image) == 613
        return address, image
    (left, a), (right, b) = exact(s[1]), exact(s[4])
    assert left == right and [(u, v) for u, v in zip(a, b) if u != v] == [(8, 3)]
    assert body(s[2]) == body(s[5]) and opening(s[2]) != opening(s[5])
    digest = sha3_256((a, b)[i]).hexdigest()
    summary = (f'EDITION.CODE-052 revision=1 size=613 digest={digest} '
               f'resumed=[U8(0), U8({expected}), U8({expected}), U8(0)] peer_calls=38 cold=42')
    assert supplement['notes'].count(summary) == 1
    return at, 'FRESH_SIBLING', summary


def provisional(i, key, supplement, original):
    from journals import accounting
    from itertools import groupby
    packet, = supplement['blocks']
    # Rebuilding the opening in a single overlay changes lineage IDs.
    # All state rows, publication data, bytes, receipts and errors must agree.
    def execution(p):
        return {k: v for k, v in p.items() if k not in ('parent', 'child')}
    assert execution(packet) == execution(original)
    ns = supplement['notes']
    assert ns[0] == f'source={ASSETS[key][0].case} block={i}'
    roles = {n.split('=')[0][-1]: n.split('=')[1] for n in ns[-4:]}
    opening_rows = dict(packet['publication']['opening'])
    assert len(roles) == len(set(roles.values())) == 4
    data = opening_rows.copy()
    writes = {label: [] for label in roles}
    who = {v: k for k, v in roles.items()}
    def decode(v):
        parser = accounting.Reader(bytes.fromhex(v))
        amounts = parser.balance()
        parser.finished()
        return amounts
    tape = [line.split(' ') for line in ns[1:-5]]
    for ordinal, (op, k, v) in enumerate(tape):
        if op == 'get':
            assert data.get(k, '') == v
        elif op == 'set':
            data[k] = v
            if k in who:
                writes[who[k]].append((ordinal, decode(v)))
        else:
            assert op == 'del'
            data.pop(k, None)
    def lists(label):
        return [xs for xs, _ in groupby([[(s, v) for s, v in row.items() if isinstance(s, int)]
                                       for _, row in writes[label]])]
    a, b, m = (writes[label] for label in 'ABM')
    x, y = 1025, 1026
    if key == 'CHN-R02':
        assert len(a) == len(b) == 1 and a[0][0] < b[0][0]
        debits = []
        for label in 'AB':
            assert decode(opening_rows[roles[label]])['HAC'] == 100*HAC
            amount = 100*HAC-writes[label][0][1]['HAC']
            assert amount % 10**229 == 0
            debits.append(amount // 10**229)
        assert debits == [(2-i)*10**19, 1] and (sum(debits) >= 2**64) == (i == 0)
        summary = f'ordered_debits_229={debits} aligned={sum(debits)} published_deposit_238={10**10*i}'
    elif key == 'MIX-R01':
        assert [v['SAT'] for _, v in m] == [0, 3, 0]
        assert a[-1][0] < m[1][0] < m[2][0] < b[-2][0]
        assert all(op == 'get' for op, k, _ in tape if k.startswith('0d'))
        def residual(symbol):
            return sum(decode(opening_rows[roles[h]]).get(symbol, 0)-writes[h][-1][1].get(symbol, 0)
                       for h in 'ABC')
        assert [residual(s) for s in ('HAC', x, y)] == [(1-i)*ZHU, 1, 0]
        summary = f'staged_M_sat=[0, 3, 0] derived_Z_X_Y_residual={[1-i, 1, 0]} diamond_writes=0'
    elif key == 'MIX-R02':
        assert not b and lists('A') == ([[(x, 3), (y, 4)], [(y, 4)]] if not i else []) + [
            [(y, 2)], [(y, 2), (x, 3)]]
        peak = max(v[y] for _, v in a)
        assert peak == 4-2*i and opening_rows['112402'].startswith('240202')
        summary = f"Y_peak={peak} supply=2 implied_Y_escrow={2-peak} ordered_lists={lists('A')}"
    elif key == 'MIX-R03':
        assert a[-1][0] < b[0][0]
        assert lists('A') == ([[(x, 2)]] if not i else []) + [[], [(y, 1)]]
        assert lists('B') == [[(y, 1), (x, 1)], [(x, 1)]]
        if not i:
            t = a[0][0]
            assert tape[t+1] == ['get', roles['A'], tape[t][2]]
        implied = [1-v.get(x, 0) for _, v in a+b[:1]]
        summary = f"A_lists={lists('A')} implied_X_escrow={[n for n, _ in groupby(implied)]}"
    else:
        assert key == 'MIX-R04'
        registry = [(j, op, value) for j, (op, k, value) in enumerate(tape) if k == '112401']
        assert registry[0][1:] == ('get', '')
        if i:
            assert [op for _, op, _ in registry] == ['get', 'set', 'get', 'get']
            assert registry[1][0] < a[0][0] < registry[2][0] < a[1][0]
            assert lists('A') == [[(x, 6)], [], [(y, 1)]]
            assert lists('B') == [[(y, 1), (x, 6)], [(x, 6)]]
            name = '0d555757575757'
            j, = [j for j, (op, k, _) in enumerate(tape) if op == 'set' and k == name]
            assert j < a[-1][0] and a[-1][1]['HACD'] == 1
            assert opening_rows[name][2:44] == roles['B'][2:] and data[name][2:44] == roles['A'][2:]
            assert tape[a[-1][0]+1] == ['get', roles['A'], data[roles['A']]]
        else:
            assert len(registry) == 1 and not a and not b
        summary = (f"X_first_lookup=absent registry_accesses={len(registry)} "
                   f"A_lists={lists('A')} issue_burn_238={i*8*10**10}")
    assert ns[-5] == summary, (ns[-5], summary)
    return 0, 'LEDGER_TRACE', summary


def witness(i, key, supplement, original, spec):
    from journals import accounting
    slot = spec.start
    ns = supplement['notes']
    assert not supplement['blocks'] and len(ns) == len(original['blocks'])
    request = original['blocks'][slot]
    if 'stage' in request:
        assert ns[slot] == 'ADMISSION ' + json.dumps(request['stage'])
        return slot, 'ADMISSION', 'Stops before execution. No ledger trace.'
    assert ns[slot].startswith('OBSERVED ')
    obs = json.loads(ns[slot][9:])
    info = obs['input']
    assert (info['height'], info['hash'], obs['outcome']) == (
        request['height'], request['hash'], request['outcome'])
    txs = info['txs']
    assert len(txs) == 2 and txs[1]['start'] == 131 and txs[1]['length'] == len(body(request))
    assert b''.join(map(bytes.fromhex, txs[1]['actions'])) in body(request)
    initial = dict(request['publication']['opening'])
    state = initial.copy()
    stack = []
    tape = obs['events']
    assert tape[0] == ['fork']
    ok = obs['outcome'] == 'ACCEPT'
    assert tape[-1] == (['freeze', True] if ok else ['undo', 0, True])
    entries = []
    for j, e in enumerate(tape[1:], 1):
        op, item = e[:2]
        if op == 'read':
            assert state.get(item) == e[2], (key, slot, j)
        elif op == 'write':
            if item.startswith('0b'):
                value = accounting.Reader(bytes.fromhex(e[2]))
                entries.append((j, item, value.balance()))
                value.finished()
            state[item] = e[2]
        elif op == 'delete':
            state.pop(item, None)
        elif op == 'save':
            stack.append((item, state.copy()))
        elif op in ('commit', 'undo'):
            saved, before = stack.pop()
            assert saved == item and e[2] is True
            if op == 'undo':
                state = before
        else:
            assert op == 'freeze' and item is True and j == len(tape)-1
    assert not stack
    if ok:
        after = initial.copy()
        for k, old, new in request['changes']:
            assert after.get(k) == old
            if new is None:
                after.pop(k, None)
            else:
                after[k] = new
        assert state == after
    summary = f'events={len(tape)} balance_writes={len(entries)} final={tape[-1][0]}'
    if key in ('AST-R05', 'TX-R04', 'PAY-R03'):
        if key == 'AST-R05':
            action = txs[1]['actions'][0][-52:]
            start, credit = 0, 2
        elif key == 'TX-R04':
            action = txs[1]['actions'][0]
            start, credit = 100, 1
        else:
            action = txs[1]['actions'][0]
            start, credit = 0, 6
        assert action.startswith('0001') and len(action) == 52, action
        who = '0b' + action[4:46]
        def amount(table):
            return accounting.Reader(bytes.fromhex(table[who])).balance()['HAC'] if who in table else 0
        assert amount(initial) == start*HAC and amount(state) == (start + (credit if ok else 0))*HAC
        (at, value), = [(j, value) for j, dst, value in entries if dst == who]
        assert value['HAC'] == (start+credit)*HAC
        summary += f', recipient {start} to {start+credit} HAC at event {at}'
        if key == 'PAY-R03':
            assert value[1025] == 3
            assert [j for j, e in enumerate(tape) if j > at and e[:2] == ['read', who]] == (
                [at+1] if i else [])
            summary += f', 3 units of 1025, later balance reads={i}'
    elif key == 'TX-R08':
        marker = '0a'+txs[1]['id']
        values = [int(e[2], 16) for e in tape if e[:2] == ['read', marker]]
        assert values == [63447+i]
        summary += f', marker read at {values[0]}'
    elif key == 'PAY-R04':
        seen = [entry for entry in tape if entry[0] == 'read' and entry[1].startswith('0b01')]
        assert [accounting.Reader(bytes.fromhex(e[2])).balance()['HAC'] for e in seen] == [[], [2*HAC, HAC]][i]
        summary += f', {len(seen)} contract balance reads'
    elif key == 'PAY-R06':
        end = (2**80-1)*EPS
        assert entries[1][2]['HAC'] == HAC-EPS and entries[2][2]['HAC'] == end
        if i:
            assert len(entries) == 4 and entries[3][2]['HAC'] == HAC-2*EPS
            assert entries[3][1] == entries[1][1]
            assert tape[-2] == ['read', entries[2][1], tape[entries[2][0]][2]]
        summary += f', source debits={1+i}, recipient reached 2^80-1 units at 224'
    elif key == 'ERA-R05':
        delivered = [(j, v[1101]) for j, _, v in entries if 1101 in v]
        if i:
            closed, = [j for j, e in enumerate(tape) if e[0] == 'write' and e[1].startswith('0c')]
            assert [v for j, v in delivered if j < closed][:3] == [100, 60, 40]
            summary += f', issuance split 60/40 before close at event {closed}'
        else:
            assert not delivered
    return slot, 'OVERLAY', summary


EXTRA_LIMIT = {
    'AST-R05': 'Observer replay shows the 2 HAC credit in both branches and undo on refusal.',
    'TX-R04': 'The 1 HAC credit is directly observed. The rejected candidate undoes it.',
    'CHN-R02': 'Both provisional debits appear in each replay. Only the admitted side publishes them.',
    'MIX-R01': 'M reaches 3 SAT then 0 on both failed branches. Residuals are derived from holdings.',
    'MIX-R02': 'Y peak comes from writes. The temporary clearing liability follows from supply.',
    'MIX-R03': 'X peak comes from writes. The temporary clearing liability follows from supply.',
    'MIX-R04': 'Registry access and delivery order come from writes. Burn comes from the closing state.',
    'IR-R09': 'Signed siblings realize both headrooms. Cycles come from isolated K. D09 remains open.',
    'CODE-R10': 'Fresh signed siblings reproduce the two results. Only the draft tests hot replacement.',
}


def extension(key, i, spec, record, extra):
    name, entries = extra.get(key, ('', None))
    out = dict(journal=name, case='', line='', line_sha256='', mode='', coordinates='',
               wire_sha256='', result='', observation='')
    if not entries:
        if name:
            out['mode'] = 'NOT_SUPPLIED'
        return out
    n, digest, data = entries[i]
    if key == 'IR-R09':
        assert entries[0][2]['blocks'][0] == entries[1][2]['blocks'][0]
        pos, mode, text = reservation(i, data, record)
    elif key == 'CODE-R10':
        pos, mode, text = edition(i, data)
    elif key in PROVISIONAL:
        assert entries[0][2]['blocks'][0]['parent'] == entries[1][2]['blocks'][0]['parent']
        pos, mode, text = provisional(i, key, data, record['blocks'][spec.start])
    else:
        pos, mode, text = witness(i, key, data, record, spec)
    observer = mode in ('OVERLAY', 'ADMISSION')
    packet = (record if observer else data)['blocks'][pos]
    out.update(case=data['id'], line=n, line_sha256=digest, mode=mode, result=packet['outcome'],
               coordinates=('notes' if observer else 'blocks') + f'[{pos}]',
               wire_sha256=sha256(wire(packet)).hexdigest(), observation=text)
    return out


def run(folder, output):
    rules = list(read('review/controls'))
    assert len(rules) == len(PAIRS) == sum(len(group) for group in GROUPS.values()) == 52
    assert {r['rule'] for r in rules} == PAIRS.keys()
    records = extract(folder)
    stats = Counter()
    for _, _, r in records.values():
        for packet in r['blocks'] + list(asset.model_blocks(r)):
            block(packet, stats, full=True)
    extra = supplements(folder, stats)
    observations = Counter()
    rows = []
    counts = Counter()
    for rule in rules:
        key = rule['rule']
        module, l, r = PAIRS[key]
        assert rule['anchor'] == l.case.removeprefix('CONTROL.') and l != r
        left, right = records[l.case][2], records[r.case][2]
        a, b = history(l, left), history(r, right)
        if l.kind == 'DRAFT':
            assert l.case == r.case and r.kind == 'DRAFT' and not a and not b
            comparison = local(key, left)
        else:
            assert a and b and (l.case, l.kind, l.start) != (r.case, r.kind, r.start)
            comparison = relation(key, a, b)
            CHECKS[module](key, a, b, left, right)
        row = dict(rule=key, anchor=rule['anchor'], journal='semantic_'+module,
                   comparison=comparison, qualification=QUALIFIERS.get(key, ''),
                   frozen_limit=rule['limit'])
        for i, (side, spec, group) in enumerate((('left', l, a), ('right', r, b))):
            observed = evidence(rule, i, spec, group, records[spec.case])
            row[side+'_input'] = rule[side]
            row.update({side+'_'+k:v for k, v in observed.items()})
            counts[observed['mode']] += 1
            addition = extension(key, i, spec, records[spec.case][2], extra)
            row.update({side+'_extra_'+k: v for k, v in addition.items()})
            if addition['mode']:
                observations[addition['mode']] += 1
        if key in EXTRA_LIMIT and extra[key][1]:
            row['qualification'] = EXTRA_LIMIT[key]
        rows.append(row)
    assert sum(counts.values()) == 2*len(rows)
    tsv(output, rows)
    print(f'{len(rows)} paired controls from {len(records)} records. Evidence sides {dict(counts)}')
    print(f"Additional evidence by side {dict(observations)}")
    print(f"Reconstructed {stats['reconstructed']} candidates including setup and siblings.")


if __name__ == '__main__':
    if len(sys.argv) != 3:
        raise SystemExit('Usage: python3 -B tests/semantic/evidence/controls.py JOURNAL_DIR OUT.tsv')
    run(Path(sys.argv[1]), Path(sys.argv[2]))
