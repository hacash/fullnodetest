"""Locate first stops in the assets domain from the frozen histories.

Build expectations without opening the result files. A stop is the first
decisive failure. Earlier recoverable refusals may have run and been restored.
"""
from collections import Counter, defaultdict
import csv
from dataclasses import dataclass
from hashlib import sha256
import json
from pathlib import Path
import re
import sys

import journals as j


TABLE = dict(zip(
    'LSE NET GAT BUD HLD FRC RBT CLR DUE VST TTL ATM RDM RXP'.split(),
    ('catalog/leases hvm/rounding catalog/gates hvm/budget hvm/custody hvm/fractions '
     'hvm/rebates hvm/clearing hvm/due hvm/vintage hvm/titles hvm/atomic-edges '
     'hvm/redemption hvm/rent-sequence').split(), strict=True))

# The left part names a barrier. The right part separates business predicates
# reached at that barrier, even when they may produce one generic code.
DIRECT = {
    'ASSET': {
        1: 'issue.activation', 3: 'issue.serial-low', 4: 'issue.serial-high',
        6: 'issue.duplicate', 8: 'issue.price', 10: 'issue.price-encoding',
        11: 'settle.fee', 13: 'issue.funds', 14: 'tree.unique',
        15: 'tree.scope', 16: 'sign.inherent', 18: 'issue.reserved',
        20: 'issue.decimals', 21: 'issue.supply', 22: 'issue.readable',
        24: 'floor.asset', 26: 'asset.registration', 27: 'asset.funds',
        29: 'issue.duplicate', 31: 'asset.slots',
    },
    'CHN': {
        2: 'sign.inherent', 3: 'open.id', 4: 'close.absent', 5: 'open.zero',
        7: 'open.width', 8: 'open.right-funds', 9: 'open.alignment',
        10: 'close.authorization', 11: 'sign.count', 13: 'reserve.funds',
        14: 'tree.scope', 16: 'open.in-use', 17: 'close.status', 18: 'open.parties',
        20: 'open.right-funds', 29: 'settle.fee',
    },
    'DIA': {
        8: 'post.position', 9: 'post.bid', 11: 'mint.height',
        12: 'mint.number', 13: 'mint.predecessor', 14: 'mint.declaration',
        15: 'mint.existing', 16: 'mint.type', 17: 'tree.only',
        18: 'identity.duplicate', 19: 'mint.number', 20: 'mint.version',
        21: 'mint.reserved', 23: 'diamond.reserved', 27: 'sign.inherent',
        29: 'decode.batch-size', 31: 'diamond.unminted', 32: 'local.read',
    },
    'INS': {
        2: 'inscribe.price', 3: 'inscribe.full', 5: 'inscribe.cooldown',
        9: 'inscribe.empty', 10: 'inscribe.cooldown', 13: 'inscribe.index',
        15: 'inscribe.readable', 17: 'inscribe.length', 18: 'inscribe.owner',
        20: 'inscribe.authorization', 21: 'inscribe.cooldown',
        23: 'inscribe.authorization', 25: 'inscribe.full', 27: 'tree.scope',
        29: 'inscribe.cooldown', 31: 'action.depth', 32: 'policy.width',
    },
    'STORE': {
        3: 'SPUT.557', 5: 'SNEW.552', 7: 'SPUT.551', 10: 'SDEL.InstDisabled',
        11: 'SSTAT.InstDisabled', 13: 'call.CallOtherInP2sh', 15: 'SLOAD.559',
        16: 'SNEW.560', 21: 'SRENT.553', 24: 'SRENT.556', 26: 'SNEW.storage-budget',
        28: 'SPATCH.562', 30: 'Main.U8', 33: 'Deferred.true',
        35: 'deploy.quota', 37: 'deploy.price', 40: 'Change.true',
    },
    'MIX': {
        3: 'tex.satoshi', 4: 'clear.coin', 5: 'clear.asset', 6: 'tree.segment',
        7: 'diamond.owner', 8: 'delivery.owner', 10: 'tex.hac', 12: 'tex.self',
        17: 'asset.overflow', 19: 'asset.slots', 21: 'clear.asset', 23: 'asset.slots',
        25: 'issue.duplicate', 26: 'issue.duplicate', 27: 'asset.registration',
        31: 'charge.bundle', 32: 'charge.bundle', 33: 'charge.repeat', 34: 'tex.projected',
        35: 'clear.diamonds', 36: 'identity.duplicate', 38: 'identity.duplicate',
        39: 'sign.inherent', 41: 'settle.fee', 47: 'inscribe.authorization',
        49: 'inscribe.price', 50: 'inscribe.cooldown', 51: 'inscribe.cooldown',
        54: 'tex.hac', 55: 'floor.hac', 57: 'close.authorization', 60: 'floor.hac',
    },
    'GAT': {
        37: 'reserve.funds', 39: 'settle.fee', 41: 'settle.fee', 43: 'settle.fee',
        47: 'floor.asset', 48: 'floor.asset', 50: 'floor.asset', 52: 'floor.asset',
        53: 'floor.asset', 54: 'floor.asset', 56: 'sign.inherent',
    },
}


@dataclass
class Plan:
    id: str
    at: str             # decisive semantic predicate
    path: str           # frozen first-stop path, independent of diagnostic wording
    ref: str            # additional fixture, when present
    height: int
    tx: int = 1         # 1-based ordinary transaction, coinbase = 0
    size: int = 1       # full requested block, excluding coinbase
    prefix: tuple = ()  # confirmed (height, ordinary transaction count) pairs
    units: str = ''     # local gross usage, unpublished
    debit: str = ''     # minimum or failing charge / available
    role: str = ''      # owner or hook identified in the frozen path
    steps: str = ''     # hooks / operations in order in the failing transaction

    def cut(self, order, marks, k, heights=None):
        """Publications strictly before k survive. Keep skipped later TXs."""
        assert 0 <= k < len(order) == len(marks) + 1 and set(marks) <= set('01CJ')
        cuts = [0] + [i+1 for i, m in enumerate(marks) if m in '1C'] + [len(order)]
        ci = next(i for i, c in enumerate(cuts[1:]) if k < c)
        if heights is None:
            heights = range(self.height, self.height + len(cuts)-1)
        self.prefix = tuple((heights[i], cuts[i+1]-cuts[i]) for i in range(ci))
        self.height, self.tx, self.size = heights[ci], k+1-cuts[ci], cuts[ci+1]-cuts[ci]

    def debit_at(self, need, have):
        assert need > have >= 0, self.id
        self.debit = f'{need}/{have}'


def direct(p, r, g, n):
    p.at = DIRECT[g][n]
    if g == 'ASSET':
        h = re.match('h=([0-9]+)', r['pre'])
        if h:
            p.height = int(h[1])
    elif g in ('CHN', 'STORE'):
        h = re.match(r'H\+(\d+)', r['sequence'])
        if h:
            p.height += int(h[1])
    elif g == 'DIA':
        p.height = int(re.match('h=([0-9]+)', r['sequence'])[1])
    if p.id in {'ASSET-006', 'ASSET-027', 'CHN-017', 'CHN-020', 'DIA-008',
                'DIA-019', 'INS-021', 'STORE-028', 'STORE-035', 'MIX-021',
                'MIX-036', 'MIX-039', 'MIX-057', 'GAT-053'}:
        p.tx = p.size = 2
    elif p.id in {'ASSET-026', 'CHN-029'}:
        p.size = 2
    elif p.id in {'MIX-025', 'MIX-050'}:
        p.tx = p.size = 3
    elif p.id in {'MIX-026', 'MIX-038', 'MIX-051', 'MIX-060', 'GAT-054'}:
        p.prefix = ((p.height, 2 if n in (26, 51) else 1),)
        p.height += {51: 199, 60: 10000}.get(n, 1)
    if g == 'MIX' and n in (31, 32, 33):
        demand, rem, budget = {31: (1287, 278, 2708), 32: (1287, 1181, 2531),
                               33: (1350, 1244, 2531)}[n]
        p.units = str(budget-rem)
        p.debit_at(demand, rem)
    if g == 'STORE' and n == 26:
        p.debit_at(721024, 111911)
    if g == 'GAT' and n not in (53, 54, 56):
        p.units = re.search(r'U=(\d+)', r['cost'])[1]


def gates(p, f):
    """GAT-R02 cumulative schedule, including edges skipped on the false arm."""
    b, x, q, budget = (int(f[s]) for s in ('b', 'x', 'q', 'budget'))
    y = b+x >= q
    group = 'Y' if y else 'Z'
    charges = [('I.edge', 40), ('condition.edge', 40), ('X.edge', 40),
               ('X.charge', 234+9*(x >= 32)), ('first.floor', 40),
               (group+'.group', 40), (group+'.edge', 40)]
    if y:
        charges.append(('Y.charge', 234))
    charges.append((group+'.floor', 40))
    if (y and b+x == q) or (not y and b == 0):
        charges.append(('W.edge', 40))
    paid = 0
    for name, amount in charges:
        if paid+amount > budget:
            assert f['stop'] == name and int(f['paid_prefix']) == paid
            p.at = 'charge.'+name
            p.units = str(paid)
            p.debit_at(amount, budget-paid)
            return
        paid += amount
    raise AssertionError(p.id)


def redemption(p, r, f):
    """RDM-R03..06. A failed entry base after a fault need not be decisive."""
    n = int(re.match(r'F\((\d+)\)', r['sequence'])[1])
    assert int(f['lo']) <= n <= int(f['hi']) and f['profile'] in r['pre']
    c, r0, s, j0, b = (int(f[k]) for k in ('C', 'R0', 'S', 'J', 'budget'))
    p.units = str(c+n+r0+s+j0)
    clash, retry = f['profile'] == 'CLASH', f['profile'] not in ('TOKEN', 'LAPSE')
    x = b-n-(438 if retry else 495)
    if n > 6066:
        stop, need, have = 'T.load', 34, 6100-n
    elif n > 6058:
        stop, need, have = 'T.NTCTL', 8, 6100-n-34
    elif retry and n > 6050:
        stop, need, have = 'H.NTCTL', 8, 6100-n-42
    elif x < 0:
        assert not retry
        stop, need, have = 'T.extra9', 234, x+234
    elif x < 3:
        stop, need, have = ('D.key', 'D.value', 'D.period')[x], 1, 0
    elif clash and x >= 67:
        stop, need, have = 'D.SNEW.560', None, None
    elif x < 1112:
        stop, need, have = 'D.SNEW', 64 if clash else 1109, x-3
    elif x == 1112:
        stop, need, have = 'D.END', 1, 0
    elif x < 1193:
        stop, need, have = 'D.base', 80, x-1113
    else:
        stop = 'P.fee'
        have = (9999 if retry else 0) + 500*(b-max(0, int(p.units)-int(f['rebate'])))
        need = 10000
    assert stop == f['stop'], (p.id, n, stop, f['stop'])
    p.at = {'P.fee': 'settle.fee', 'D.SNEW.560': 'SNEW.560'}.get(stop, 'charge.'+stop)
    p.role = stop
    if need is not None:
        p.debit_at(need, have)


def project(p, r, g, f, nodes):
    assert f['decision'] == 'REJECT'
    if g == 'GAT':
        gates(p, f)
    elif g == 'LSE':
        p.height += 1+int(f['age'])
        p.steps = ''.join(f[k] for k in ('first', 'second'))
        if f['stop'] == 'guard':
            assert f['boundary'] == 'LATE'
            p.at = 'floor.hac'
        else:
            k = ('first', 'second').index(f['stop'])
            op = dict(K='SSTAT', V='SLOAD', L='SRENT', R='SRECV', E='SEDIT',
                      N='SNEW', D='SDEL')[p.steps[k]]
            code = f['out'+str(k+1)]
            assert re.fullmatch('F(553|559|560)', code)
            p.at = op+'.'+code[1:]
            if f['boundary'] == 'SPLIT':
                p.cut(p.steps, '1', k)
                p.steps = p.steps[k]
            else:
                p.steps = p.steps[:k+1]
    elif g == 'NET':
        parts = list(map(int, f['parts'].split('+')))
        assert sum(parts) == 6 and f['rounding'] == 'Exact'
        mode, layout = f['program'], f['layout']
        assert layout != 'ONE' or mode != 'TX'
        odd = next(i for i, x in enumerate(parts) if
                   (sum(parts[:i+1]) if mode == 'TOTAL' else x) % 2)
        assert odd+1 == int(f['fault_leg'])
        p.at = 'FIN3.inexact'
        p.role = 'Deferred' if mode == 'TX' else 'Payable'
        p.steps = '68' * (odd+1 if layout == 'ONE' else 1)
        if mode == 'TX':
            p.steps += '50'
        if layout == 'ONE':
            p.size = 2
        else:
            p.cut(parts+[0], ('1' if layout == 'BLOCKS' else '0')*(len(parts)-1)+'0', odd)
    elif g in ('VST', 'BUD'):
        p.cut(f['order'], f['cuts'], f['order'].index(f['stop'][0]))
        p.at = {'U price': 'edit.price', 'U approval': 'Change.true',
                'T deferred': 'Deferred.true', '1 receiver': 'Payable.U8',
                '1 Deferred': 'Deferred.true', '2 Deferred': 'Deferred.true',
                'R Change': 'Change.true'}[f['stop']]
        p.role = f['stop']
    elif g == 'HLD':
        pos = f['position']
        if pos in ('SAME', 'NEXT'):
            p.cut('TJ', str(int(pos == 'NEXT')), int(f['stop'] != 'late refusal'))
        p.at = {'contract owner': 'inscribe.contract', 'cooldown': 'inscribe.cooldown',
                'missing B': 'inscribe.authorization', 'late refusal': 'Deferred.true'}[f['stop']]
        p.steps, p.role = f['path'], pos
        if f['stop'] != 'late refusal':
            assert f['path'].endswith('E')
            eligible = int(f['age']) + (pos == 'NEXT') >= 200
            assert p.at == ('inscribe.contract' if f['edit_owner'] == 'C'
                            else 'inscribe.cooldown' if not eligible
                            else 'inscribe.authorization')
            if p.at == 'inscribe.authorization':
                assert f['edit_owner'] == 'B' and f['B_signed'] == 'no'
    elif g == 'FRC':
        p.height = 1000000+int(f['age'])
        p.cut('CT', str(int(f['layout'] == 'NEXT')), 1)
        p.role = 'Payable' if f['site'] == 'NOW' else 'Deferred'
        p.at = {'host fault': 'ACTVIEW.fraction', 'native fault': 'native.fraction',
                'late refusal': 'Deferred.true'}[f['result']]
        gain = g0 = (1 if f['bill'] == 'COARSE' else 10)*10**8
        for _ in range(int(f['age'])//10000):
            gain += gain//1000
        ticks = (gain-g0)*(10**9//g0)+int(f['gift_tick'])
        assert ticks == int(f['probe_tick']) and ticks % 10 == int(f['tail_tick']) != 0
    elif g == 'RBT':
        p.at = {'fee': 'settle.fee', 'X surcharge': 'charge.X.charge'}[f['stop']]
        p.units = f['U_paid']
        if p.at == 'settle.fee':
            p.debit_at(10000, int(f['pre_fee_zhu']))
        else:
            p.debit_at(234, 1050-int(p.units))
        p.role = f['path']
    elif g == 'CLR':
        if f['layout'] != 'JOIN':
            p.cut('12', str(int(f['layout'] == 'CUT')), int(f['first_stop'][1])-1)
        p.at = 'Payable.U8' if f['first_stop'].endswith('!') else 'Deferred.true'
        p.role = f['first_stop'].split('.')[1][0]
        hooks, drain = [f[k].split('/')[-1] for k in ('hooks', 'D_writes')]
        p.steps = hooks + ('' if drain == '-' else '>' + '>'.join(
            role[0]+'50' for role in drain.split('>')))
    elif g == 'DUE':
        p.cut('XV', str(int(f['gap'] != '0')), 1, (int(f['x_height']), int(f['v_height'])))
        assert p.height == int(f['v_height'])
        p.at = {'D.SLOAD.559': 'SLOAD.559', 'B.Deferred.true': 'Deferred.true'}[f['stop']]
        p.role = 'Permit' if p.at == 'SLOAD.559' else 'Deferred'
    elif g == 'TTL':
        p.cut('TJ', f['cut'], int(f['first_stop'] == 'J Permit'))
        p.at = {'J Permit': 'Permit.U8', 'T Deferred': 'Deferred.true',
                'TEX residual': 'clear.coin'}[f['first_stop']]
        p.role = f['booking']
    elif g == 'ATM':
        ops = nodes[f['source']]['witness']
        for _ in ([] if ops == '-' else ops.split(',')):
            p.prefix += ((p.height, 1),)
            p.height += 1
        p.at = 'Deferred.true'
        p.role = f['result'].removeprefix('late')
        assert f['drain'].endswith(p.role+'!')
        p.steps = f['hooks']+'>' + '>'.join(role+'50' for role in f['drain'][:-1])
    elif g == 'RDM':
        redemption(p, r, f)
    elif g == 'RXP':
        k = int(f['step'])-1
        p.cut(f['order'], f['cuts'], k)
        assert f['height'] == str(p.height)
        role, op, code = f['stop'].split('.')
        assert role == f['order'][k]
        p.at = op.rstrip('0123')+'.'+code
        p.role = f['stop']
        p.units = str(sum(int(f[x]) for x in 'CRSJ'))
    else:
        raise ValueError(g)


def plans():
    rows = j.by_id('catalog/cases')
    nodes = j.by_id('hvm/atomic-nodes')
    result = {}
    for g in sorted(set(DIRECT) | set(TABLE)):
        fixtures = j.by_id(TABLE[g]) if g in TABLE else {}
        for r in j.read('topics/'+g):
            key = r['id']
            assert r == rows[key] and key not in result
            if r['decision'] == 'ACCEPT':
                continue
            assert r['decision'] == 'REJECT' or key in ('DIA-032', 'INS-032')
            n = int(key.split('-')[1])
            ref = r['observe'].split(',')[0]
            f = fixtures.get(ref)
            h = 1000000 if g in ('CHN', 'INS', 'MIX', 'HLD') else 900000
            p = Plan(key, '', r['path'], '' if f is None else ref, h)
            if f is None:
                direct(p, r, g, n)
            else:
                project(p, r, g, f, nodes)
            assert p.at and p.height > 0 and 0 < p.tx <= p.size
            result[key] = p
    return result



# First publication is the blocker in a split history. A gap after the last
# reached step in RXP and an unsubmitted J in HLD are explicitly out of scope.
def submission(p):
    if p.id.startswith('HLD-') and p.at == 'Deferred.true' and p.role == 'SAME':
        return p.tx, 'HLD-R04 no J'
    if p.id.startswith('RXP-') and p.tx < p.size:
        return p.tx, 'RXP-R01 reached letters only'
    return p.size, ''


def expansion(p):
    if p.id.startswith(('NET-', 'BUD-', 'VST-')) and p.tx < p.size:
        return 'ORIGIN.'+p.ref
    return ''


def lines(path):
    assert path.is_file()
    with path.open(encoding='utf8') as stream:
        for r in csv.DictReader(stream, delimiter='\t'):
            yield r


def select(path, ids):
    table = {}
    for r in lines(path):
        k = r['id']
        if k in ids:
            assert k not in table
            table[k] = r
    assert table.keys() == set(ids), path
    return table


def traces(checks, positions):
    """Join only by ID and block index. Never zip independent captures."""
    traces = defaultdict(lambda: defaultdict(list))
    for sub, name in [('witnesses', 'checkpoints'), ('frames', 'transactions'),
                      ('frames', 'frames'), ('frames', 'sites')]:
        path = checks/sub/(name+'.tsv.zst')
        assert path.is_file()
        with j.contents(path) as stream:
            fields = next(stream).decode().rstrip().split('\t')
            assert fields[:2] == ['id', 'block']
            for line in stream:
                key, ix, _ = line.split(b'\t', 2)
                k = key.decode()
                if k in positions and int(ix) == positions[k]:
                    x = dict(zip(fields, line.decode().rstrip('\n').split('\t'), strict=True))
                    traces[k][name].append(x)
    for groups in traces.values():
        for name, field in [('transactions', 'tx'), ('frames', 'frame'), ('sites', 'yield_index')]:
            groups[name].sort(key=lambda x: (int(x['tx']), int(x[field])))
    return traces


def observers(folder, positions):
    only = {'WITNESS.'+k for k in positions}
    seen = {}
    for _, rec, _ in j.journal(j.source(folder, 'semantic_witnesses'), only):
        k = rec['id'][8:]
        assert k in positions and k not in seen and rec['status'] == 'MATCH'
        notes = rec['notes']
        if k == 'DIA-032':
            assert 'local read fault' in notes[0]
            notes = notes[1:]
        tag, packet = notes[positions[k]].split(' ', 1)
        assert tag in ('OBSERVED', 'ADMISSION')
        seen[k] = json.loads(packet)
    assert seen.keys() == positions.keys()
    return seen


def signed_count(b):
    return int(b['wire'][150:158], 16) - 1


def links(p, seq, i):
    # Setup packets are different from retained business transactions.
    # Classify the edges actually present, including branches and seeded state.
    separate = {'STORE-003': 'sibling', 'STORE-013': 'seeded script balance',
                'INS-031': 'installed contract', 'RDM-066': 'prepared tier balance'}
    observations = Counter()
    for old, new in zip(seq[:i], seq[1:i+1], strict=True):
        assert old['outcome'] == 'ACCEPT' and old['publication']['status'] == 'COMMIT_REOPEN'
        if old['publication']['after'] == new['publication']['before']:
            if new['height'] == old['height']+1:
                assert new['parent'] == old['child']
                observations['tip'] += 1
            else:
                assert new['height'] > old['height']+1
                observations['synthetic height gap'] += 1
        else:
            assert p.id in separate
            observations[separate[p.id]] += 1
    return ', '.join(f'{key} x{count}' for key, count in sorted(observations.items())) or '-'


def prefix(p, seq, i):
    if not p.prefix:
        return '-'
    # The six longer DUE gaps include signed reward-only blocks. MIX-R08,R09
    # advance a synthetic header over exactly the unchanged state digest.
    start = p.prefix[0][0]
    earlier = [j0 for j0 in range(i) if seq[j0]['height'] == start]
    assert earlier
    path = seq[earlier[-1]:i]
    assert tuple((v['height'], signed_count(v)) for v in path if signed_count(v)) == p.prefix
    jumps = []
    for first, nxt in zip(path, path[1:]+[seq[i]], strict=True):
        assert first['outcome'] == 'ACCEPT'
        assert first['publication']['status'] == 'COMMIT_REOPEN'
        assert first['publication']['after'] == nxt['publication']['before']
        if nxt['height'] != first['height']+1:
            assert p.id in ('MIX-051', 'MIX-060')
            jumps.append(nxt['height']-first['height'])
        else:
            assert first['child'] == nxt['parent']
    if jumps:
        assert jumps == [199 if p.id == 'MIX-051' else 10000]
        return 'same state, synthetic height jump +'+str(jumps[0])
    return f'{len(path)} confirmed blocks, {len(path)-len(p.prefix)} reward only'


def confirm_tail(p, shorter, case, prefix_blocks):
    assert case['status'] == 'MATCH' and case['id'] == expansion(p)
    blocks = [q for q in case['blocks'] if q['height'] >= 900000]
    assert len(blocks) == 1+len(p.prefix)
    if p.prefix:
        assert len(p.prefix) == 1 and blocks[0]['wire'] == prefix_blocks[-1]['wire']
        assert blocks[0]['publication'] == prefix_blocks[-1]['publication']
    b = blocks[-1]
    j.block(b, Counter(), full=True)
    assert b['outcome'] == 'REJECT' and signed_count(b) == p.size
    for field in ('publication', 'height', 'parent', 'error'):
        assert b[field] == shorter[field], field
    assert b['wire'][:86] == shorter['wire'][:86]
    assert b['wire'][158:].startswith(shorter['wire'][158:])
    t, = (json.loads(n[5:]) for n in case['notes'] if n.startswith('TAIL '))
    assert b['wire'][262:] == ''.join(t['txs']) and len(t['txs']) == p.size
    assert t['attempted'] == len(t['work']) == p.tx
    assert t['events'].count(['save', 0]) == p.tx+1
    assert not any(e[0] == 'freeze' for e in t['events'])
    return b['hash']


def packet(p, r, index, ref, record, line, raw):
    assert index['journal'] in ('semantic_assets.jsonl', 'semantic_assets.jsonl.zst')
    assert int(index['line']) == line and sha256(raw).hexdigest() == index['line_sha256']
    assert record['id'] == p.id == index['id']
    assert index['expected'] == r['decision'] and index['reach'] == r['reach']
    assert index['basis'] == r['basis'] and index['rule'] == r['rule']
    if p.id == 'DIA-019':
        assert index['actual'] == 'UNBOUND' and index['focal'] == '-'
        assert index['status'] == 'INCOMPLETE' and ref is None
        i = 0  # distinct declarations control only
    else:
        i = int(index['focal'])
        assert index['status'] == ('INCOMPLETE' if p.id == 'INS-032' else 'MATCH')
        assert ref['decision'] == index['actual'] == ('ABORT' if p.id == 'DIA-032' else 'REJECT')
        assert ref['sha256'] == index['line_sha256']
        for name in ('journal', 'line', 'focal', 'evidence', 'status', 'code'):
            assert ref[name] == index[name], name
    seq = record['blocks']
    # Choose the first submission at the independently derived terminal
    # height, before any repairs or counterfactuals at that same height.
    assert i == next(k for k, q in enumerate(seq) if q['height'] == p.height)
    b = seq[i]
    assert b['height'] == p.height and b['outcome'] == 'REJECT'
    j.block(b, Counter(), full=True)
    if ref:
        assert b.get('hash', '-') == index['block_hash']
        assert b.get('stage', 'execute') == index['stage']
        assert int(index['height']) == p.height
        assert b['publication']['before'] == index['before'] == index['after']
    submitted, omission = submission(p)
    short = submitted - (1 if expansion(p) else 0)
    assert signed_count(b) == short
    assert int(b['wire'][2:12], 16) == p.height
    return i, b, prefix(p, seq, i), omission


def attempts(p, b, observed, groups, ref):
    """Read the transaction starts and rollbacks from the passive overlay."""
    source = observed['input']
    txs = source['txs']
    assert source['height'] == p.height and source['hash'] == b['hash']
    assert observed['outcome'] == 'REJECT' and len(txs) == signed_count(b)+1
    assert [t['tx'] for t in txs] == list(range(len(txs)))
    raw = bytes.fromhex(b['wire'])
    offset = 89
    for t in txs:
        assert t['start'] == offset
        offset += t['length']
        piece = raw[t['start']:offset]
        assert len(piece) == t['length'] and piece[0] == t['kind']
        assert bytes.fromhex(''.join(t['actions'])) in piece
    assert offset == len(raw)
    es = observed['events']
    check_starts(p, es)
    assert not any(e[0] == 'freeze' for e in es)
    assert es[-1] == ['undo', 0, True]
    local = es[max(i for i, e in enumerate(es) if e == ['save', 0])+1:-1]
    cp, = groups['checkpoints']
    assert cp['hash'] == b['hash'] and cp['height'] == str(p.height)
    assert cp['decision'] == 'REJECT' and int(cp['tx_count']) == len(txs)
    assert int(cp['attempts']) == p.tx+1 and int(cp['frozen']) == 0
    counts = Counter(e[0] for e in es)
    for k in ('write', 'delete', 'read', 'fault', 'commit', 'undo', 'save'):
        assert int(cp[k]) == counts[k], (k, cp[k], counts[k])
    assert int(cp['reverted'])+int(cp['unpublished']) == counts['write']+counts['delete']
    if ref:
        assert int(ref['attempted']) == p.tx+1 and int(ref['tx']) == p.tx
        assert int(ref['unattempted']) == len(txs)-p.tx-1
    tx = groups['transactions']
    assert [int(a['tx']) for a in tx] == list(range(p.tx+1))
    assert all(a['failure'] == a['exit'] == '-' for a in tx[:-1])
    assert all(int(a['tx']) <= p.tx for k in ('frames', 'sites') for a in groups[k])
    for row in tx:
        frames = [v for v in groups['frames'] if v['tx'] == row['tx']]
        sites = [v for v in groups['sites'] if v['tx'] == row['tx']]
        assert [int(v['frame']) for v in frames] == list(range(int(row['frames'])))
        assert [int(v['yield_index']) for v in sites] == list(range(int(row['yields'])))
        assert sum(v['resume'] == '-' for v in sites) == int(row['pending'])
        for frame in frames:
            assert sha256(bytes.fromhex(frame['bytecode'])).hexdigest() == frame['code_sha256']
    return txs[p.tx], local, tx[-1], frames, sites


FAULT = re.compile(r'^Error \{ kind: Fault, code: (\d+), origin: (\d+), msg: "(.*)", extra_class:')


def diagnostic(error, ref, trace):
    match = FAULT.match(error)
    assert match
    code, origin, reason = match.groups()
    fail = None if trace['failure'] == '-' else json.loads(trace['failure'])
    exit_ = None if trace['exit'] == '-' else json.loads(trace['exit'])
    if fail:
        assert fail == error
    if ref:
        assert (ref['code'], ref['origin'], ref['cause']) == (code, origin, reason)
        assert ref['returned'] == ((exit_ and exit_['returned']) or '-')
        boundary = 'FAULT' if exit_ else ('NO_EXIT' if fail else 'NO_VM_FAILURE')
        assert ref['boundary'] == boundary
    if exit_:
        assert fail and exit_['kind'] == 'Fault'
        assert exit_['code'] == exit_['chain'][-1]['code'] == int(code)
    return int(code), reason, exit_



# Observation vocabulary. This translates a recorded diagnostic, never chooses
# a stop from the result. None of these phrases is a new consensus requirement.
WORDS = {
    'issue.activation': r'issuance has not yet begun',
    'issue.serial-low': r'serial cannot be less than 1025',
    'issue.serial-high': r'serial overflow',
    'issue.duplicate': r'asset serial \d+ already exists',
    'issue.price': r'protocol fee must be 5:248 but got 8:248',
    'issue.price-encoding': r'protocol fee must be 8:248 but got 80:247',
    'issue.reserved': r'issuer cannot be system address',
    'issue.decimals': r'decimal cannot exceed 16',
    'issue.supply': r'supply must be greater than zero',
    'issue.readable': r'name must be .*readable',
    'asset.registration': r'asset <\d+> does not exist',
    'asset.slots': r'balance asset item quantity cannot exceed 20',
    'asset.funds': r'asset is insufficient, at least 21$',
    'asset.overflow': r'Fold64 value 2305843009213693952 exceeds max 2305843009213693951',
    'floor.asset': r'asset \d+:\d+ is lower than floor',
    'floor.hac': r'hacash \d+:\d+ is lower than floor',
    'tree.only': r'action 4 must be the only top action',
    'tree.unique': r'action 16 must be unique',
    'tree.scope': r'action (?:16|3|36) with scope .*not allowed from AST',
    'tree.segment': r'TEX cell actions must form one contiguous segment.*index 3',
    'identity.duplicate': r'already exists in height',
    'sign.count': r'length 2 != deterministic signer count 1',
    'sign.inherent': r'signature verification failed|length 1 != deterministic signer count 2',
    'close.authorization': r'signature verification failed',
    'close.absent': r'channel not found',
    'close.status': r'channel is not open',
    'open.id': r'channel id format failed',
    'open.zero': r'left or right amount must be positive',
    'open.width': r'left amount bytes too long',
    'open.alignment': r'amount computing size overflow',
    'open.in-use': r'channel is opening or cannot be reused',
    'open.parties': r'channel is opening or cannot be reused',
    'post.position': r'diamond mint transaction must be the first tx in block',
    'post.bid': r'diamond bidding fee 7:248 cannot be less than 8:248 after number 107000',
    'mint.height': r'divisible by 5',
    'mint.number': r'diamond number expected',
    'mint.predecessor': r'diamond prev hash expected',
    'mint.declaration': r'diamond name expected',
    'mint.existing': r'diamond already exists',
    'mint.type': r'HacdMint can only be executed in tx type 2',
    'mint.version': r'diamond mint address must be PRIVAKEY type',
    'mint.reserved': r'cannot transfer to system address',
    'diamond.reserved': r'cannot transfer diamond to system address',
    'diamond.unminted': r'diamond status [A-Z]{6} not found',
    'decode.batch-size': r'diamonds quantity cannot exceed 200',
    'local.read': r'read failed',
    'inscribe.price': r'inscription (?:move )?cost expected',
    'inscribe.full': r'maximum inscriptions .*200|inscriptions full .*200',
    'inscribe.empty': r'cannot find any inscriptions',
    'inscribe.cooldown': r'inscription cooldown not met, need 200 blocks',
    'inscribe.index': r'index 2 out of range.*has 2 inscriptions',
    'inscribe.readable': r'content must be a readable string',
    'inscribe.length': r'content size cannot exceed 64 bytes',
    'inscribe.owner': r'diamond [A-Z]{6} does not belong to address',
    'inscribe.authorization': r'signature verification failed',
    'inscribe.contract': r'owner .*must be privakey address',
    'action.depth': r'ActDisabled\(223\)',
    'policy.width': r'protocol cost amount size cannot exceed 4 bytes',
    'diamond.owner': r'diamond [A-Z]{6} does not belong to address',
    'delivery.owner': r'diamond [A-Z]{6} does not belong to address',
    'tex.self': r'directed cell endpoint cannot be the authorizer itself',
    'tex.satoshi': r'satoshi 0 is insufficient, at least 3',
    'tex.projected': r'cell condition projected dia check failed',
    'clear.coin': r'coin settlement check failed',
    'clear.diamonds': r'coin settlement check failed',
    'clear.asset': r'asset <1025> settlement check failed',
    'deploy.quota': r'quota exhausted.*8193 bytes.*8192 left',
    'deploy.price': r'fee 64:244 .*minimum: at least 128:244.*20-period.*bytes=128',
    'edit.price': r'fee 64:244 .*minimum: at least 128:244.*20-period.*bytes=128',
    'Deferred.true': r'\.Deferred return error code 1$',
    'Change.true': r'\.Change return error code 1$',
    'Main.U8': r'main call return error code 1$',
    'Payable.U8': r'\.Payable(?:Asset|HAC) return error code 1$',
    'Permit.U8': r'\.PermitHAC return error code 1$',
    'FIN3.inexact': r'Arithmetic\(521\).*mul_div_exact',
    'ACTVIEW.fraction': r'precision below unit 240',
    'native.fraction': r'NativeFuncError\(601\).*precision below unit 240',
    'SNEW.storage-budget': r'OutOfGas\(401\).*storage gas limit exceeded.*721024 > limit 111911',
    'SDEL.InstDisabled': r'InstDisabled\(222\)',
    'SSTAT.InstDisabled': r'InstDisabled\(222\)',
    'call.CallOtherInP2sh': r'CallOtherInP2sh\(329\)',
}

HAC, ZHU = 10**248, 10**240
Reader = j.accounting.Reader


def amount(h):
    return Reader(bytes.fromhex(h)).amount() if h else 0


def balance(h):
    if h is None:
        return {}
    stream = Reader(bytes.fromhex(h))
    parsed = stream.balance()
    stream.finished()
    return parsed


def values(local, key, op='read'):
    return [v[2] for v in local if v[0] == op and v[1].startswith(key)]


def changes(events):
    """Ordered booked increments in a single transaction's outer overlay."""
    current, out = {}, []
    for event in events:
        if event[0] not in ('read', 'write') or not event[1].startswith('0b'):
            continue
        a = event[1][2:]
        b = balance(event[2])
        if event[0] == 'write':
            old = current[a]
            for asset in sorted(old.keys() | b.keys(), key=str):
                delta = b.get(asset, 0)-old.get(asset, 0)
                if delta:
                    out.append((a, asset, delta))
        current[a] = b
    return out


def diagnose(p, code, reason, exit_):
    cause = p.at
    if cause in WORDS:
        assert re.search(WORDS[cause], reason, re.I), (cause, reason)
    elif cause in ('settle.fee', 'reserve.funds', 'issue.funds', 'tex.hac', 'open.right-funds'):
        assert re.search(r'balance \d+:\d+ is insufficient, at least \d+:\d+$', reason)
    elif cause.startswith('charge.'):
        if p.role in ('H.NTCTL', 'T.NTCTL', 'T.load'):
            need, room = map(int, p.debit.split('/'))
            assert f'resource gas limit exceeded: used {6100+need-room} > limit 6100' in reason
        elif cause == 'charge.I.edge':
            assert 'gas not initialized' in reason
        else:
            assert 'gas has run out' in reason
    else:
        assert re.fullmatch(r'S[A-Z]+\.\d{3}', cause)
        assert '('+cause.split('.')[1]+')' in reason
    # With an action wrapper the outer 604 is insufficient. Inspect the cause
    # at the failing entry and require the prescribed return type separately.
    if cause.startswith(('post.', 'decode.')):
        return
    vm = {'action.depth': 223, 'SDEL.InstDisabled': 222, 'SSTAT.InstDisabled': 222,
          'call.CallOtherInP2sh': 329, 'SNEW.storage-budget': 401, 'FIN3.inexact': 521,
          'ACTVIEW.fraction': 604, 'native.fraction': 601}
    if cause.endswith(('.true', '.U8')):
        vm[cause] = 0
    elif re.fullmatch(r'S[A-Z]+\.\d{3}', cause):
        vm[cause] = int(cause.split('.')[1])
    elif p.id.startswith('RDM-') and cause.startswith('charge.') and p.role != 'T.extra9':
        vm[cause] = 401
    elif p.id.startswith('HLD-') and p.role in ('BEFORE', 'HELD', 'AFTER'):
        vm[cause] = 604
    if cause not in vm:
        assert exit_ is None and code == (581 if cause == 'local.read' else 0)
        return
    assert exit_ and exit_['chain'][0]['code'] == vm[cause]
    wrapped = ((p.id.startswith('FRC-') and p.role == 'Payable')
               or (p.id.startswith('DUE-') and p.role == 'Permit')
               or (p.id.startswith(('TTL-', 'VST-')) and cause.endswith('.U8')))
    assert len(exit_['chain']) == 1+wrapped
    if wrapped:
        assert code == 604 and exit_['chain'][-1]['entry'] == 'Main'
    ret = 'Bool(true)' if cause.endswith('.true') else ('U8(1)' if cause.endswith('.U8') else None)
    assert exit_['returned'] == (None if wrapped else ret)


def funds(p, tx, local, reason):
    if p.at not in ('settle.fee', 'reserve.funds', 'issue.funds', 'open.right-funds', 'tex.hac'):
        return
    # Check numerical values in the trace as well as the diagnostic. The last
    # balance read is at the unsuccessful debit, after all preceding effects.
    a, scale, b, unit = map(int, re.search(r'balance (\d+):(\d+) is insufficient, at least (\d+):(\d+)', reason).groups())
    have, need = a*10**scale, b*10**unit
    last = [v for v in local if v[0] == 'read' and v[1].startswith('0b')][-1]
    assert balance(last[2]).get('HAC', 0) == have < need
    if p.at in ('settle.fee', 'reserve.funds', 'issue.funds'):
        assert last[1] == '0b'+tx['main']
    if p.at == 'settle.fee':
        assert need == amount(tx['fee'])
    if p.debit:
        expected, available = map(int, p.debit.split('/'))
        assert (need, have) == (expected*ZHU, available*ZHU)
    elif p.id == 'CHN-013':
        # Budget byte 1 buys 147. CHN uses a high fee per billable byte.
        assert tx['gas_tier'] == 1 and amount(tx['fee']) == 10**246 and have == 0
        assert need == ((10**8*147+tx['length']-1)//tx['length'])*10**238
    else:
        req, room = {
            'ASSET-011': (10**8, 0), 'ASSET-013': (8*10**8, 10**8),
            'CHN-008': (3*10**8, 2*10**8), 'CHN-020': (300400000, 300300000),
            'CHN-029': (10**6, 0), 'MIX-010': (5, 0), 'MIX-041': (166001, 166000),
            'MIX-054': (200200000, 200000000), 'GAT-037': (400500, 400499),
        }.get(p.id, (10000, 9999))
        assert (need, have) == (req*ZHU, room*ZHU)


def barriers(p, tx, local, reason):
    """Whole-tree, identity, and authorization are different stop points."""
    req, supplied = set(tx['required']), set(tx['supplied'])
    if p.at.startswith(('tree.', 'sign.')):
        assert local == []
        if p.at == 'sign.count':
            assert len(supplied) == 2 and len(req) == 1 and req < supplied
        elif p.at == 'sign.inherent':
            missing, = req-supplied
            assert tx['main'] in supplied
            if tx['kind'] == 2:
                assert missing in reason
            else:
                assert len(supplied) == 1 and len(req) == 2
        return
    key = '0a'+tx['id']
    if p.at == 'identity.duplicate':
        seen = 900000 if p.id == 'DIA-018' else 1000000
        assert local == [['read', key, seen.to_bytes(5, 'big').hex()]]
        assert f"{tx['id']} already exists in height {seen}" in reason
        return
    assert req <= supplied
    assert local[:2] == [['read', key, None], ['write', key, p.height.to_bytes(5, 'big').hex()]]
    if p.at.endswith('.authorization'):
        missing = re.search(r'\(0x\)([a-f0-9]{42})\) signature verification failed', reason)[1]
        assert missing not in supplied and missing not in req
        if p.at == 'close.authorization':
            channel, = values(local, '0c')
            assert missing in channel
        elif not p.id.startswith('HLD-') or p.role in ('SAME', 'NEXT'):
            records = values(local, '0d')
            which = -2 if p.id == 'MIX-047' else -1
            assert records[which][2:44] == missing




def tree_input(p, row, f, n, tx, opening):
    """Read GAT-R01's AST before using its schedule. Check the skipped W too."""
    if n == 54:
        return
    m = re.search(r'b=(\d+), x=(\d+), m=(\d+)', row['pre'])
    b, x, tier = map(int, m.groups())
    q = int(re.search(r'T\((\d+)\)', row['sequence'])[1])
    if f:
        assert [int(f[k]) for k in ('b', 'x', 'm', 'q')] == [b, x, tier, q]
    assert tx['gas_tier'] == tier
    r = Reader(bytes.fromhex(tx['actions'][0]))
    pair = bytes.fromhex('0019020202')

    def floor(address, need):
        assert r.number(2) == 1043 and r.take(21) == address
        assert r.take(14) == bytes(13)+b'\x01'
        assert (r.folded(), r.folded()) == (1025, need)

    assert r.take(7) == bytes.fromhex('0019010102001a')
    assert r.take(5) == pair and r.number(2) == 17
    recipient = r.take(21)
    assert (r.folded(), r.folded()) == (1025, x)
    floor(recipient, q)
    assert r.take(5) == pair and r.number(2) == 17
    other = r.take(21)
    assert (r.folded(), r.folded()) == (1025, 1)
    floor(recipient, q+1)
    assert r.take(5) == pair and r.number(2) == 1
    assert r.take(21) == other and r.amount() == ZHU
    floor(recipient, 1)
    assert r.number(2) == (13 if n == 56 else 1)
    d = r.take(21).hex()
    assert r.amount() == 2*ZHU
    r.finished()
    a = tx['main']
    assert len({a, recipient.hex(), other.hex(), d}) == 4
    if n == 56:
        assert set(tx['required'])-set(tx['supplied']) == {d}
    assert balance(opening.get('0b'+recipient.hex())).get(1025, 0) == b
    sender = balance(opening['0b'+a])
    cash = re.search(r'A=(\d+) zhu', row['pre'])
    assert sender[1025] == 100-b and sender['HAC'] == (int(cash[1])*ZHU if cash else 10*HAC)


def root_actions(g, n, p, f, tx):
    """The expected signed top-level sequence, including unentered actions."""
    if g == 'ASSET':
        wanted = {11: [16, 17], 13: [16, 13], 14: [16, 16], 15: [25], 16: [16, 19],
                  20: [16, 1043], 24: [16, 19, 1043], 26: [18], 27: [17],
                  31: [16, 17]}.get(n, [16])
    elif g == 'CHN':
        wanted = {3: [1, 2], 4: [3, 2], 10: [3], 11: [3], 13: [1044, 3],
                  14: [1044, 25], 16: [2, 2], 17: [3]}.get(n, [2])
    elif g == 'DIA':
        wanted = {17: [4, 5], 23: [5], 27: [6, 8], 31: [25], 32: [25]}.get(n, [4])
    elif g == 'INS':
        wanted = {9: [33], 10: [36, 32], 13: [36, 34], 15: [34], 18: [1044, 5, 32],
                  20: [5, 34], 23: [1044, 35], 25: [1044, 35], 27: [25], 29: [25],
                  31: [1044, 44], 32: [34]}.get(n, [32])
    elif g == 'STORE':
        wanted = {11: [25], 13: [46, 13], 15: [25], 30: [44, 25], 33: [25],
                  35: [40], 37: [40], 40: [41]}.get(n, [44])
    elif g == 'MIX':
        wanted = {3: [22, 22, 22, 1043], 4: [22, 22, 22, 1043], 5: [22, 22, 22, 1043],
                  6: [22, 22, 1043, 22], 7: [22, 22, 22, 1043, 6], 8: [22, 22, 22, 1043],
                  23: [16, 22, 22, 1043], 25: [16], 26: [16], 27: [22, 22, 16, 1043],
                  31: [22, 22, 22, 1043], 32: [23, 22], 33: [22, 23], 34: [23, 22],
                  35: [23, 22], 39: [22, 22, 19], 47: [1044, 22, 22, 35],
                  49: [1044, 22, 22, 35], 50: [32], 51: [32],
                  54: [3, 22, 22, 1043, 2], 55: [3, 22, 22, 2, 1043],
                  57: [1044, 3, 22, 22], 60: [1044, 3, 22, 22, 1043]}.get(n, [22, 22])
    elif g == 'GAT':
        wanted = [1043, 1] if n in (53, 54) else ([25, 1043] if p.at == 'floor.asset' else [25])
    elif g == 'VST':
        wanted = [1025, 41 if p.at == 'Change.true' else 25]
    elif g == 'BUD':
        wanted = [25] if p.at == 'Deferred.true' else [41]
    elif g == 'LSE':
        wanted = {'DROP': [25], 'LATE': [44, 1043]}.get(f['boundary'], [44])
    elif g == 'NET':
        parts = list(map(int, f['parts'].split('+')))
        coins = parts if f['layout'] == 'ONE' else [parts[int(f['fault_leg'])-1]]
        wanted = [17]*len(coins)
        for raw, count in zip(tx['actions'], coins, strict=True):
            move = Reader(bytes.fromhex(raw))
            assert move.number(2) == 17 and move.take(21)[0] == 1
            assert (move.folded(), move.folded()) == (1025, count)
            move.finished()
    elif g == 'HLD':
        edit = p.role in ('NEXT', 'SAME') and p.at != 'Deferred.true'
        wanted = [1044, 34 if edit else 25]
        assert len(tx['supplied']) == 2+int(f['B_signed'] == 'yes')
    elif g == 'RXP':
        wanted = [25] if p.role.startswith('B.') else [44]
    elif g == 'TTL':
        if p.at == 'Permit.U8':
            wanted = [1025] + ([6] if f['move'] == 'inJ' else []) + [25]
        else:
            early = p.role == 'early'
            wanted = [46] + ([25, 22, 22, 22] if early else [22, 22, 22, 25])
            if f['move'] == 'inT':
                wanted.append(6)
    else:
        wanted = {'DUE': [1025, 25], 'FRC': [1044, 25], 'ATM': [1025, 25],
                  'CLR': [1025, 25], 'RDM': [44, 25], 'RBT': [25, 44, 17]}[g]
    assert [int(h[:4], 16) for h in tx['actions']] == wanted


def check_assets(p, n, tx, local, reason):
    acts = tx['actions']
    if n not in (15, 26, 27):
        issue = Reader(bytes.fromhex(acts[0]))
        assert issue.number(2) == 16
        serial, q, dec = issue.folded(), issue.folded(), issue.number(1)
        owner = issue.take(21)
        ticket, name = (issue.take(issue.number(1)) for _ in range(2))
        fee = issue.b[issue.p:].hex()
        assert serial == {1: 1025, 3: 1024, 4: 135594, 8: 1102}.get(n, 1101)
        assert fee == ('f70150' if n == 10 else 'f80108')
        assert dec == {20: 17, 21: 0}.get(n, 2)
        assert q == {20: 1, 21: 0, 29: 1}.get(n, 100)
        assert (ticket, name) == ((b'A', b'A\x7f') if n == 22 else (b'TK', b'Token'))
        assert (owner == bytes(21)) == (n == 18)
        if n == 10:
            assert amount(fee) == 8*HAC
    if n in (14, 15):
        if n == 14:
            assert [a[:4] for a in acts] == ['0010', '0010']
        else:
            assert acts[0].startswith('00190101010010') and 'action 16 ' in reason
    reads = values(local, '11')
    writes = values(local, '11', 'write')
    moves = [(s, v) for _, s, v in changes(local)]
    if n in (6, 29):
        assert reads[0] and '1101' in reason
        assert moves == [('HAC', -8*HAC)]
    elif n in (11, 24):
        v = 100 if n == 11 else 40
        assert moves == [('HAC', -8*HAC), (1101, 100), (1101, -v), (1101, v)]
        assert reads == [None, writes[0]]
        if n == 24:
            assert '1101:60 is lower than floor 1101:61' in reason
            assert balance(values(local, '0b')[-1])[1101] == 60
    elif n == 26:
        assert reads == [None] and '<1101>' in reason and not moves
    elif n == 27:
        assert reads[0] and balance(values(local, '0b')[-1])[1101] == 20 and not moves
    elif n == 31:
        assert moves == [('HAC', -8*HAC)]
        assert list(balance(values(local, '0b')[-1]))[3:] == list(range(1025, 1045))
    else:
        assert not reads and not moves
    assert len(writes) == int(n in (11, 24, 31))


def check_channels(n, tx, local, reason):
    acts = tx['actions']
    channels = values(local, '0c')
    created = values(local, '0c', 'write')
    moves = changes(local)
    if n in (2, 11, 14):
        if n == 14:
            assert acts[-1].startswith('00190001010003') and 'action 3 ' in reason
        return
    if n == 3:
        assert acts[1][34:36] == '00' and [v for _, _, v in moves] == [-HAC, HAC]
    if n == 4:
        assert channels == [None]
    if n in (5, 7, 8, 9, 16, 18, 20, 29):
        act = Reader(bytes.fromhex(acts[0]))
        assert act.take(18) == b'\x00\x02'+bytes([1])*16
        left, a, right, b = act.take(21).hex(), act.amount(), act.take(21).hex(), act.amount()
        act.finished()
        assert left != right and {left, right} <= set(tx['supplied'])
        if n == 5:
            assert a == b == 0
        elif n == 7:
            assert len(act.b) == 18+42+7+2 and a == 2**32*ZHU
        elif n in (8, 20):
            assert moves == [(left, 'HAC', -a)]
            assert local[-1][1] == '0b'+right
        elif n == 9:
            assert (a, b) == (2*HAC, 10**229) and (a+b)//10**229 >= 2**64
            assert moves == [(left, 'HAC', -a), (right, 'HAC', -b)]
        else:
            assert moves[:2] == [(left, 'HAC', -a), (right, 'HAC', -b)]
        if n == 16:
            assert channels == [None, created[0]] and channels[1][:2] == '00'
            assert moves[-1] == (left, 'HAC', -4*HAC)
        elif n == 18:
            closed, = channels
            assert closed.startswith('02') and closed.index(right) < closed.index(left)
    if n in (10, 17):
        bill, = channels
        assert bill.startswith('00' if n == 10 else '02') and not moves
    if n == 13:
        assert not channels and not moves
    if n in (5, 7):
        assert not moves
    assert len(created) == int(n in (16, 29))


def check_inscriptions(n, tx, local, reason, frames, sites):
    recs = values(local, '0d')
    heights = [int(x[44:54], 16) for x in recs]
    counts = [int(x[54:56], 16) for x in recs]
    if n == 2:
        assert counts == [9, 10, 40] and 'byte: [69]' in reason and 'byte: [7]' in reason
    if n in (3, 25):
        assert counts == [9 if n == 3 else 1, 200]
    if n in (5, 10, 21, 29):
        assert heights[-1] == 1000000-{5: 199, 29: 1}.get(n, 0)
    if n == 9:
        assert counts == [2, 0]
    if n == 13:
        assert counts == [3, 2]
    if n in (10, 13):
        assert values(local, '0d', 'write') == [recs[-1]]
    if n in (15, 17):
        raw = bytes.fromhex(tx['actions'][0])
        k, size = (100, 64) if n == 15 else (101, 65)
        assert raw.endswith(bytes([k, size])+bytes(size)) and not recs
    if n in (18, 20):
        owner = recs[1][2:44]
        assert recs[0][2:44] == tx['main'] != owner
        assert (owner in tx['supplied']) == (n == 18)
    if n == 23:
        assert recs[0][2:44] in tx['supplied'] and recs[1][2:44] not in tx['supplied']
    if n == 27:
        assert 'action 36 ' in reason and tx['actions'][0].startswith('00190101020022')
    if n == 31:
        assert len(frames) == 2 and not recs
        assert sites[-1]['frame'] == '1' and sites[-1]['resume'] == '-'
        assert bytes.fromhex(frames[1]['bytecode'])[int(frames[1]['pc']):][:2] == b'\0\x22'
    if n == 32:
        assert bytes.fromhex(tx['actions'][0])[9:14] == bytes.fromhex('f603010001')
        assert not recs


def admission(p, b, seq, stage, ref):
    assert stage == b['stage'] and ref['boundary'] == 'ADMISSION'
    assert ref['cause'] == b['error'] and ref['attempted'] == '0' and ref['tx'] == '-'
    diagnose(p, None, b['error'], None)
    control = seq[1]
    assert control['outcome'] == 'ACCEPT' and b['parent'] == control['parent']
    assert b['publication']['before'] == control['publication']['before']
    raw, other = (bytes.fromhex(x['wire'])[131:] for x in (b, control))
    # These packets have one 42-byte reward, inline type 2 primary, one
    # three-byte fee and standard one-signature mint/transfer bodies.
    assert raw[0] == 2 and raw[30:32] == b'\0\1'
    if p.at == 'decode.batch-size':
        assert stage == 'block decoding' and raw[32:34] == b'\0\7' and raw[55] == 201
        assert len(set(raw[i:i+6] for i in range(56, 56+201*6, 6))) == 201
        assert other[30:34] == b'\0\2\0\7' and other[55] == 200
        assert other[56:56+1200] == raw[56:56+1200]
    else:
        assert stage == 'post-execution LEDGER_RULE'
        position = p.at == 'post.position'
        if position:
            assert raw[32:34] == b'\0\5' and raw[162:]+raw[:162] == other
        else:
            assert raw[:27] == other[:27] and raw[30:137] == other[30:137]
            assert other[27:30] == bytes.fromhex('f80108')
        mint = raw[162:] if position else raw
        assert mint[27:34] == bytes.fromhex('f8010700010004')
        assert int.from_bytes(mint[40:43], 'big') == (107000 if position else 107001)


def diamonds(n, tx, local, reason, seq, obs):
    act = tx['actions'][0]
    latest = values(local, '02')
    if n in (12, 13, 14, 15, 19):
        prev, = latest
        declared = int(act[16:22], 16)
        expect = int(prev[12:18], 16)+1
        predecessor = act[22:86]
        if n in (12, 19):
            assert declared != expect and f'expected {expect} but got {declared}' in reason
        else:
            assert declared == expect
        if n in (12, 13):
            assert predecessor != prev[28:92]
            if n == 13:
                assert predecessor in reason and prev[28:92] in reason
        if n in (14, 15):
            assert predecessor == prev[28:92]
        if n == 14:
            assert bytes.fromhex(act[4:16]).decode() in reason and not values(local, '0d')
        if n == 15:
            assert any(e[:2] == ['read', '0d'+act[4:16]] and e[2] for e in local)
        if n == 19:
            first = obs['input']['txs'][1]
            assert first['id'] != tx['id'] and first['main'] != tx['main']
            assert first['actions'][0][102:144] != act[102:144]
            assert (amount(first['fee']), amount(tx['fee'])) == (10*HAC, 11*HAC)
            assert all(x['outcome'] == 'ACCEPT' and x['publication']['before'] ==
                       seq[0]['publication']['before'] for x in seq[2:4])
            solo_a, solo_b = (bytes.fromhex(x['wire'])[131:] for x in seq[2:4])
            assert solo_a[32:137] == solo_b[32:137] != bytes.fromhex(act)
            assert declared == 110001 and expect == 110002
            assert first['actions'][0][4:16] == prev[:12] != act[4:16]
            assert values(obs['events'], '02', 'write') == [prev]
            assert prev[28:92] == seq[0]['hash']
    else:
        assert not latest
    if n == 11:
        assert seq[0]['height'] == 900001
    if n == 16:
        assert tx['kind'] == 3
    if n == 17:
        assert [a[:4] for a in tx['actions']] == ['0004', '0005']
        assert act[102:144] == tx['main']
    if n == 18:
        prior, repeat = (bytes.fromhex(q['wire'])[131:] for q in seq[:2])
        assert prior[:27] == repeat[:27] and prior[30:137] == repeat[30:137]
        assert prior[27:30] == bytes.fromhex('f90101') and repeat[27:30] == bytes.fromhex('f8010b')
        assert prior[137:] != repeat[137:]
    if n in (20, 21):
        assert act.startswith('0004')
        if n == 20:
            assert act[102:104] == '01'
        else:
            assert int(act[102:144], 16) == 1
    if n == 23:
        assert act.startswith('0005') and act[-42:] == '00'*21
    if n in (31, 32):
        batch = [(e[0], bytes.fromhex(e[1][2:]).decode()) for e in local
                 if e[0] in ('read', 'fault') and e[1].startswith('0d')]
        a, b, u = ('TWWWWW', 'YWWWWW', 'UWWWWW')
        expected = [('read', a), ('read', b), ('read', u)] if n == 31 else [
            ('read', a), ('read', u), ('fault', b)]
        assert batch == expected
        assert ['read', '0d'+u.encode().hex(), None] in local
        assert ['read', '0f'+u.encode().hex(), None] in local
        if n == 31:
            assert u in reason and values(local, '0d')[1][2:44] != tx['main']
        else:
            first, healthy = seq[:2]
            assert first['wire'] == healthy['wire'] and first['publication'] == healthy['publication']
            assert 'code: 581,' in first['error'] and 'code: 0,' in healthy['error']
            assert healthy['outcome'] == 'REJECT' and f'diamond status {u} not found' in healthy['error']



def mixed(p, n, row, tx, local, notes, error, reason):
    # Costs in MIX are block totals. A previously committed trade is separate.
    attempts = [s for s in notes if s.startswith('mix index=')]
    first = sum(n for _, n in p.prefix)
    observed = attempts[first:first+p.tx]
    assert error in observed[-1]
    for pos, m in enumerate(observed, 1):
        assert m.startswith(f'mix index={pos} attempted=') and ('error=None' in m) == (pos < p.tx)
    work = re.search(r'work (\d+)', row['cost'])
    gross = sum(int(re.search(r'attempted=(\d+)', m)[1]) for m in observed)
    assert gross == (int(work[1]) if work else 0)
    if p.units:
        assert gross == int(p.units)
        need, rem = map(int, p.debit.split('/'))
        assert f'refused {need}' in row['cost']
        assert gross+rem == {43: 2531, 44: 2708}[tx['gas_tier']]
    delta = changes(local)
    cash = [v for _, asset, v in delta if asset == 'HAC']
    serial = [(s, v) for _, s, v in delta if isinstance(s, int)]
    title = values(local, '0d', 'write')
    if n in (3, 4, 5, 7, 8):
        assert len(title) == {7: 2, 8: 1}.get(n, 0)
        if n in (4, 5):
            moved = Counter()
            for _, symbol, v in delta[1:]:
                moved[symbol] -= v
            assert (moved['HAC'], moved['SAT'], moved[1025], moved[1026]) == (
                (ZHU, 0, 1, 0) if n == 4 else (0, 0, 1, -1))
        elif n == 3:
            assert serial == [(1025, 4), (1026, -3)] and cash[-1] == 5*ZHU
        elif n == 7:
            assert 'TWWWWW' in reason
        elif n == 8:
            assert 'YWWWWW' in reason
    if n == 6:
        assert [a[:4] for a in tx['actions']] == ['0016', '0016', '0413', '0016']
    if n == 12:
        assert tx['main'] == tx['actions'][1][4:46] and cash[1:] == [-5*ZHU, 5*ZHU]
    if n in (17, 19, 23):
        last = balance(values(local, '0b')[-1])
        if n == 17:
            assert last[1025] == 2**61-1 and not serial
        else:
            target = 1025 if n == 19 else 1026
            assert last[target] == 1 and len([a for a in last if isinstance(a, int)]) == 20
            assert (1026 if n == 19 else 1025) not in last
    if n == 21:
        assert sum(v for sym, v in serial if sym == 1025) == 1
        assert sum(v for sym, v in serial if sym == 1026) == 0
    if n in (25, 26, 27):
        assert '1025' in reason
        assert bool(values(local, '11')[0]) == (n != 27)
    if 31 <= n <= 35:
        count = {31: 2, 32: 2, 33: 0, 34: 3, 35: 3}[n]
        assert serial == [(1025, 2), (1026, -1)]*count+(
            [] if n == 34 else [(1025, -4), (1026, 2)])
        assert not title and len(values(local, '0d')) == (0 if n == 34 else 2)
    if n in (47, 49):
        assert len(title) == 1
        assert int(values(local, '0d')[-1][54:56], 16) == 10
        if n == 49:
            assert 'byte: [2]' in reason and 'byte: [19]' in reason
    if n in (50, 51):
        assert int(values(local, '0d')[0][44:54], 16) == 1000000
    if n in (54, 55, 57, 60):
        assert len(values(local, '0c', 'write')) == {54: 1, 55: 2, 57: 0, 60: 1}[n]
        if n == 54:
            assert cash[1:] == [2*HAC, HAC]
        elif n in (55, 60):
            floor = '0:0 is lower than floor 3003:245' if n == 55 else '3003:242 is lower than floor 300301:240'
            assert floor in reason
    return f'block work {gross}'


def vector(p, row, f, tx, local, trace, notes, error):
    if not p.units:
        return '-'
    m, = (v for v in notes if v.startswith('meter=') and error in v)
    raw, rebate = re.search(r'meter=(\[[^]]+\]) rebate=(\d+)', m).groups()
    measured = json.loads(raw)
    assert sum(measured) == int(p.units)
    assert measured[:3] == [int(trace[z]) for z in ('compute', 'resource', 'storage')]
    if p.id.startswith('GAT-'):
        assert measured == [0, 0, 0, int(p.units)]
        if f:
            assert int(f['budget']) == int(p.units) + int(p.debit.split('/')[1])
            # After X, a failed Y surcharge sees a second registry read. A
            # failed edge into Y never tries that transfer.
            reached = f['stop'] in ('Y.charge', 'Y.floor', 'W.edge') and 'Y' in f['route_if_funded']
            assert len(values(local, '11')) == int(f['stop'] != 'I.edge')+reached
            assert not any(s == 1025 for _, s, _ in changes(local))
    else:
        n = int(re.match(r'F\((\d+)\)', row['sequence'])[1]) if 'R0' in f else 0
        expected = [int(f['C']), n+int(f.get('R0', f.get('R'))), int(f.get('S', 0)), int(f['J'])]
        assert measured == expected
        if 'R0' in f:
            expected_b = f['b_H'] if f['b_H'] != '-' else f['b_T']
            assert rebate == ('0' if expected_b == '-' else expected_b)
            assert tx['gas_tier'] == int(f['m'])
        elif 'b_retained' in f:
            assert rebate == f['b_retained'] and tx['gas_tier'] == 30
    return '/'.join(map(str, measured))+' b='+rebate


def gate_floor(n, local, reason):
    want = {47: (1, 2), 48: (0, 1), 50: (1, 31), 52: (33, 34), 53: (1, 2), 54: (1, 2)}
    have, floor = want[n]
    assert f'1025:{have} is lower than floor 1025:{floor}' in reason
    assert balance(values(local, '0b')[-1]).get(1025, 0) == have


def rebate(p, tx, local, frames, sites):
    assert [a[:4] for a in tx['actions']] == ['0019', '002c', '0011']
    keys = [json.loads(q['operands'])[-1] for q in sites if q['opcode'] == 'SDEL']
    assert keys == ['U8(1)'] + {'KEEP': [], 'SAME': ['U8(1)'], 'MISS': ['U8(2)']}[p.role]
    assert [a['result'] for a in frames] == ['Bool(false)'] + (
        [] if p.role == 'KEEP' else ['Bool(true)']) + ['Bool(false)', 'Nil']
    transfers = changes(local)
    assert [(s, v) for _, s, v in transfers if s == 1025] == [(1025, -31), (1025, 31)]
    assert tx['main'] == transfers[0][0] and transfers[0][-1] == -525000*ZHU
    if p.at.startswith('charge.'):
        assert transfers[-1][1:] == (1025, 31)
    else:
        assert local[-1][1] == '0b'+tx['main']


def redeem(p, row, f, local, frames, sites):
    stop = p.role
    first, last = frames[0], frames[-1]
    n = int(re.match(r'F\((\d+)\)', row['sequence'])[1])
    assert first['bytecode'] == f'fd{n:04x}ef' and first['result'] == 'Nil'
    retry = f['profile'] not in ('TOKEN', 'LAPSE')
    if stop == 'T.load':
        assert len(frames) == 1 and not sites and not values(local, 'cd')
        return
    assert frames[1]['bytecode'] == '259c28090142'+('2a' if retry else '2b')+'ee'
    assert 'U64(1025), U64(5)' in frames[1]['argv']
    assert [s['opcode'] for s in sites[:2]] == ['SDEL', 'NTCTL']
    if stop.endswith('.NTCTL'):
        assert len(frames) == (3 if stop == 'H.NTCTL' else 2)
        assert sites[-1]['opcode'] == 'NTCTL' and sites[-1]['resume'] == '-'
        assert last['pc'] == '3' and last['stop'] == 'interrupted'
        return
    assert frames[1]['result'] == ('Bool(true)' if retry else 'Bool(false)')
    if stop == 'T.extra9':
        assert len(frames) == 2 and len(sites) == 2 and all(x['resume'] != '-' for x in sites)
        return
    assert len(frames) == 3+retry
    if retry:
        assert frames[2]['result'] == 'Bool(false)'
        assert [s['opcode'] for s in sites[2:4]] == ['SDEL', 'NTCTL']
    d = '26' if f['profile'] in ('COPY', 'TOPUP') else '25'
    assert last['bytecode'] == d+'26259def' and last['argv'] == '["Nil"]'
    pc, state = {'D.key': (1, 'error'), 'D.value': (2, 'error'), 'D.period': (3, 'error'),
                 'D.SNEW': (3, 'interrupted'), 'D.SNEW.560': (3, 'interrupted'),
                 'D.END': (5, 'error'), 'D.base': (5, 'return'), 'P.fee': (5, 'return')}[stop]
    assert int(last['pc']) == pc and last['stop'] == state
    if state == 'error':
        assert 'OutOfGas' in last['result']
    writes = values(local, 'cd', 'write')
    if stop in ('D.key', 'D.value', 'D.period'):
        assert sites[-1]['opcode'] == 'NTCTL' and not writes
    else:
        assert sites[-1]['opcode'] == 'SNEW'
        assert (sites[-1]['resume'] == '-') == stop.startswith('D.SNEW')
        # Differentiate an occupied 01 whose primary 560 can be superseded
        # from a successful NEW whose charge alone failed, even at equal gas.
        live, digit = (21, 3) if f['profile'] == 'CLASH' else (2100, 2)
        assert writes == [f'{900000:010x}{live:08x}0000000002{digit:02x}']



def callbacks(local, frames):
    """Recognize the raw reserved bodies in on-demand contract record reads."""
    codes = {e[1][2:]: e[2] for e in local if e[0] == 'read' and e[1][:2] == 'c9' and e[2]}
    invoked = []
    for frame in frames:
        body = frame['bytecode']
        signature = '00000000'+format(len(body)//2, '04x')+body
        # Exact selector, raw mode, length and body. TOKEN and LAPSE can
        # have identical PermitAsset and PermitHAC code. Use typed arguments.
        match = {(a, selector) for a, contract in codes.items()
                 for selector in (1, 50, 55, 57, 58, 65, 67, 68)
                 if format(selector, '02x')+signature in contract}
        if len(match) > 1 and 'U64(1025), U64(5)' in frame['argv']:
            assert {n for _, n in match} == {55, 58}
            match = {(a, n) for a, n in match if n == 58}
        if match:
            (owner, selector), = match
            invoked.append((selector, owner, frame['result']))
    return invoked


def hook_path(p, tx, f, local, frames, exit_):
    g = p.id.split('-')[0]
    calls = callbacks(local, frames)
    selectors = [n for n, _, _ in calls]
    if g in ('ATM', 'CLR'):
        # The first inline transfer pins caller and peer independently of the
        # rejection. The frozen roles orient them on H, X and refund legs.
        tokens = p.steps.split('>')
        lead = tokens[0][0]
        act = tx['actions'][-1]
        matched = re.match(r'(?:0019[0-9a-f]{6})+(000e|0013)(01[0-9a-f]{40})(01[0-9a-f]{40})', act)
        assert matched and matched[2] != matched[3]
        assert matched[1] == ('0013' if tokens[0][1:3] == '58' else '000e')
        address = {lead: matched[2], 'AB'.replace(lead, ''): matched[3]}
        expected = [(int(s[1:3]), address[s[0]],
                     'Bool(true)' if s.endswith('~') else 'Nil') for s in tokens]
        expected[-1] = (*expected[-1][:2], 'U8(1)' if p.at == 'Payable.U8' else 'Bool(true)')
        assert calls == expected and address[p.role] == exit_['chain'][0]['contract']
        for i, (selector, owner, _) in enumerate(calls):
            if selector == 50:
                assert frames[i]['argv'] == '["Nil"]'
            else:
                peer, = {matched[2], matched[3]}-{owner}
                assert peer in frames[i]['argv']
        return p.steps
    if g == 'HLD':
        where = p.role
        want = ([67, 57, 50] if p.at == 'Deferred.true' else
                {'BEFORE': [], 'HELD': [67], 'AFTER': [67, 57],
                 'SAME': [], 'NEXT': []}[where])
    elif g == 'VST':
        want = {'Change.true': [1], 'Payable.U8': [55, 65], 'Deferred.true': [55, 65, 50]}[p.at]
    elif g == 'BUD':
        want = {'Change.true': [1], 'edit.price': [], 'Deferred.true': [65, 50]}[p.at]
    elif g == 'TTL':
        want = {'Deferred.true': [65, 50], 'Permit.U8': [55],
                'clear.coin': [65] if p.role == 'early' else []}[p.at]
    elif g == 'FRC':
        want = [65] if p.role == 'Payable' else [65, 50]
    elif g == 'NET':
        want = [int(p.steps[i:i+2]) for i in range(0, len(p.steps), 2)]
    elif g == 'DUE':
        want = [58]*int(f['V_permits']) + ([50] if p.role == 'Deferred' else [])
        if len(want) == 3:
            assert calls[0][2] == 'Bool(true)' and calls[1][2] == 'Nil'
    elif g == 'STORE':
        want = {'Deferred.true': [65, 50], 'Change.true': [1]}.get(p.at, [])
    elif g == 'RDM':
        if p.role == 'T.load':
            want = []
        else:
            want = [58]
            if f['profile'] not in ('TOKEN', 'LAPSE') and p.role != 'T.NTCTL':
                want.append(55)
            if p.role.startswith('D.') or p.role == 'P.fee':
                want.append(50)
    else:
        return '-'
    assert selectors == want, (selectors, want)
    if p.at.endswith('.true') or p.at in ('Permit.U8', 'Payable.U8'):
        assert calls[-1][2] == ('Bool(true)' if p.at.endswith('.true') else 'U8(1)')
    if calls and exit_ and exit_['chain'][0]['entry'] == 'Abst':
        assert calls[-1][1] == exit_['chain'][0]['contract']
    return '>'.join(map(str, selectors)) or '-'


def puts(sites):
    return [tuple(json.loads(s['operands'])[-2:]) for s in sites if s['opcode'] == 'SPUT']


def storage(p, n, frames, sites, local):
    g = p.id.split('-')[0]
    op = [s['opcode'] for s in sites]
    if g == 'STORE':
        want = {3: 'CALLEXT SPUT', 5: 'CALLEXT SPUT SNEW', 7: 'SNEW SPUT',
                10: 'CALLEXTVIEW CODE_CALL SSTAT SDEL', 11: 'CALL SSTAT', 13: 'CALLEXT',
                15: 'CALLEXT SSTAT SLOAD', 16: 'CALLEXT SNEW', 21: 'CALLEXT SRENT',
                24: 'CALLEXT SRENT', 26: 'CALLEXT SNEW', 28: 'CALLEXT SPATCH',
                30: 'CALLEXT SPUT CALLEXT SPUT SDEL', 33: 'ACTION SNEW NTCTL SDEL',
                35: '', 37: '', 40: 'SRENT SPUT'}[n]
        assert op == want.split()
        if n in (10, 15):
            assert f'U64({90 if n == 10 else 0}), U64(100)' in sites[-2]['resumed_stack']
        elif n == 13:
            assert len(frames) == 1
        elif n == 30:
            assert [fr['result'] for fr in frames] == ['Nil', 'U8(0)', 'U8(1)', 'U8(0)']
        elif n in (35, 37):
            assert not frames
        if n in (30, 33, 35, 37, 40):
            return
    elif g == 'LSE':
        sym = dict(K='SSTAT', V='SLOAD', L='SRENT', R='SRECV', E='SEDIT', N='SNEW', D='SDEL')
        assert op == ['CALLEXT']+[sym[x] for x in p.steps]
        if p.at == 'floor.hac':
            assert all(v['resume'] != '-' for v in sites)
            assert not balance(values(local, '0b')[-1]).get('HAC')
            return
    else:
        pin = p.role.split('.')[1]
        seq, i, key = {'SNEW03': ('SLOAD SNEW', -3, 3), 'SRENT': ('SRENT', -2, 1),
                       'SNEW02': ('SDEL SNEW SNEW', -3, 2),
                       'SEDIT01': ('SLOAD SNEW SDEL SEDIT', -2, 1),
                       'SLOAD02': ('SLOAD', -1, 2)}[pin]
        assert op == ['CALLEXT']+seq.split()
        operands = json.loads(sites[-1]['operands'])
        assert operands[i] == f'U8({key})'
        if pin == 'SNEW03':
            assert operands[-2] == 'Nil' and 'Nil' in sites[-2]['resumed_stack']
    assert sites[-1]['resume'] == '-' and frames[-1]['stop'] == 'interrupted'
    assert sites[-1]['pc'] == frames[-1]['pc']
    if n != 13 or g != 'STORE':
        assert sites[-1]['opcode'] == p.at.split('.')[0]


def rounding(f, frames, sites, reason):
    parts = list(map(int, f['parts'].split('+')))
    leg = int(f['fault_leg'])
    x = sum(parts[:leg]) if f['program'] == 'TOTAL' else parts[leg-1]
    assert x % 2 == 1
    args = f'U64({x}), U64(1) and U64(2)'
    assert args in reason and args in frames[-1]['result']
    end = int(frames[-1]['pc'])*2
    assert frames[-1]['bytecode'][end-4:end] == 'ce00'
    assert frames[-1]['stop'] == 'error'
    reached = parts[:leg] if f['layout'] == 'ONE' else [parts[leg-1]]
    for q, frame in zip(reached, frames[:len(reached)], strict=True):
        assert f'U64(1025), U64({q})' in frame['argv']
    assert not any(s['resume'] == '-' for s in sites)
    assert len(puts(sites)) == len(reached)-1
    if f['program'] == 'TOTAL':
        quote = [int(json.loads(v['handler'])['value'], 16) for v in sites if v['kind'] == '1539']
        assert quote == [sum(parts[:i]) for i in range(leg-len(reached)+1, leg+1)]
    if f['program'] == 'TX':
        assert [s['opcode'] for s in sites] == ['MGET', 'MPUT', 'NTCTL', 'MGET']
        assert frames[0]['result'] == 'Nil' and frames[-1]['argv'] == '["Nil"]'


def fractions(p, f, sites, reason):
    assert not puts(sites)
    assert sites[0]['kind'] == '14'
    assert (sites[0]['resume'] != '-') == (p.role == 'Deferred')
    ticks = int(f['probe_tick'])
    quote, = [s for s in sites if s['opcode'] == 'ACTVIEW']
    handler = json.loads(quote['handler'])
    if p.at == 'ACTVIEW.fraction':
        assert quote['kind'] == '1539' and 'error' in handler and quote['resume'] == '-'
        assert sites[-1] == quote
    else:
        assert quote['kind'] == '1537' and quote['resume'] != '-'
        payload = handler['value']
        assert payload[:24] == '00'*12 and amount(payload[24:]) == ticks*10**239
        native = sites[-1]
        assert native['opcode'] == 'NTFUNC'
        assert json.loads(native['operands'])[-1] == 'Bytes('+payload[24:]+')'
        if p.at == 'native.fraction':
            assert native['resume'] == '-'
        else:
            assert json.loads(native['resumed_stack'])[-1] == 'Bool(false)'
    if p.at != 'Deferred.true':
        assert f'{ticks}:239' in reason



def custody(p, f, tx, local, sites, groups, reason):
    # A completed T is a separate transaction in SAME, a separate block in NEXT.
    if p.role in ('SAME', 'NEXT') and p.at != 'Deferred.true':
        assert not sites and tx['actions'][-1].startswith('0022')
        record = values(local, '0d')[-1]
        if p.at == 'inscribe.cooldown':
            assert p.height - int(record[44:54], 16) == 199
        else:
            assert record[2:44] not in tx['supplied']
        if p.role == 'SAME':
            prior = [a['result'] for a in groups['frames'] if a['tx'] == '1']
            assert prior == {'permit': ['-', 'Nil', 'Bool(true)'],
                             'resume': ['Bool(true)', 'Nil', 'Nil'],
                             'ok': ['Nil']*4}[f['mode']]
            assert groups['transactions'][1]['storage'] == f['local_status_s']
        return
    host = [a for a in sites if a['opcode'] == 'ACTION']
    assert [a['kind'] for a in host] == ['34' if step == 'E' else '6'
                                         for step in p.steps.split('→') if step in ('X', 'Y', 'E')]
    moves = [a['input'] for a in host if a['kind'] == '6']
    owners = [json.loads(v['handler'])['value'] for v in sites if v['kind'] == '1556']
    assert owners[:len(moves)] == [v[42:84] for v in moves]
    if p.at == 'Deferred.true':
        assert host[-1]['resume'] != '-' and owners[-1] == moves[1][42:84]
        assert puts(sites)[-1] == ('Bytes(7a)', 'U8(1)' if p.role in ('BEFORE', 'AFTER') else 'U8(0)')
    else:
        assert host[-1]['kind'] == '34' and host[-1]['resume'] == '-'
        assert 'error' in json.loads(host[-1]['handler']) and host[-1] == sites[-1]
        if p.at in ('inscribe.contract', 'inscribe.authorization'):
            assert owners[-1] in reason and owners[-1] not in tx['supplied']
    assert len(puts(sites))*64 == int(f['local_status_s'])


def status_values(g, p, f, tx, local, frames, sites, trace):
    """Check the sequence of provisional status operations before refusal."""
    writes = puts(sites)
    host = [q for q in sites if q['opcode'] == 'ACTION']
    storage_cost = trace['storage']
    if g == 'BUD':
        if p.at == 'edit.price':
            assert not frames and not writes
        elif p.at == 'Change.true':
            assert writes == [('U8(103)', 'U8(1)')]
        else:
            assert writes == [(f'U8({key})', 'U8('+f['seen_at_T']+')') for key in (113, 100)]
            assert any(q['opcode'] == 'NTCTL' for q in sites)
    if g == 'VST':
        if p.at == 'Change.true':
            assert not writes and len(frames) == 1 and f['signal'] == 'veto'
            return
        m = re.fullmatch(r'([CD])(\d+)/(late|fault)', f['local_routes'].split()[-1])
        q = int(m[2])
        keys = [120 if m[1] == 'C' else 121, 115] + ([98] if m[3] == 'late' else [])
        assert writes == [(f'U8({key})', f'U8({q})') for key in keys]
        assert len(host) == 1 and host[0]['kind'] == '14'
        assert host[0]['input'].endswith(f'f001{q:02x}')
        assert (host[0]['resume'] == '-') == (m[3] == 'fault')
        assert any(q['opcode'] == 'NTCTL' and q['resume'] != '-' for q in sites)
    if g == 'TTL':
        if p.at == 'clear.coin':
            assert not values(local, '0d', 'write')
            delta = [v for _, sym, v in changes(local) if sym == 'HAC']
            bids = [8] + [-3 if name == 'C' else -4 for name in f['buyers']]
            assert delta[-3:] == [q*ZHU for q in bids] and sum(bids) == 1
            if p.role == 'early':
                assert writes == [('Bytes(6b)', 'U8(0)')]
                assert (frames[-1]['result'] == 'Bool(true)') == (f['policy'] in ('COUNT', 'NAME'))
            else:
                assert not sites and not frames
        elif p.at == 'Deferred.true':
            assert f['policy'] == 'VETO' and writes[-1] == ('Bytes(64)', 'U8(0)')
            assert len(values(local, '0d', 'write')) >= 2
        else:
            r = {'C': 1, 'S': 2}[f['release_attempt']]
            assert writes == [('Bytes(72)', f'U8({r})')] and tx['actions'][0] == '04010102'
            assert len(host) == 1 and host[0]['kind'] == '14' and host[0]['resume'] == '-'
    if g == 'DUE':
        assert storage_cost == f['V_S']
        assert len(host) == int(f['V_permits']) and all(a['kind'] == '19' for a in host)
        assert all(a['input'].endswith('240105') for a in host)
        assert host[0]['input'][42:84] != tx['main']
        if len(host) == 2:
            assert host[0]['resume'] == '-' and host[-1]['input'][42:84] == tx['main']
        if p.at == 'SLOAD.559':
            assert len(host) == 1 and not writes
            assert sites[-1]['opcode'] == 'SLOAD' and sites[-1]['resume'] == '-'
        else:
            assert host[-1]['resume'] != '-'
            assert writes == [('Bytes(72)', f'U8({v})') for v in f['local_r'].split('>')]
            assert sum(s['opcode'] == 'NTCTL' for s in sites) == int(f['V_reg'])
    if g == 'CLR':
        assert storage_cost == f['S'].split('/')[-1]
        per_tx = f['D_writes'].split('/')[-1]
        expected = [] if per_tx == '-' else [f'U8({w[1:].rstrip("!")})' for w in per_tx.split('>')]
        assert [v for k, v in writes if k == 'Bytes(77)'] == expected
        hooks = f['hooks'].split('/')[-1].split('>')
        for mark, (k, v) in zip(hooks, writes[:len(hooks)], strict=True):
            h = mark[1:3] in ('55', '65')
            assert k == ('Bytes(68)' if h else 'Bytes(78)')
            assert v == 'U8('+f['h' if h else 'x']+')'
    if g == 'ATM':
        assert storage_cost == f['local_S']
        assert writes == [(f'Bytes({ord(w[1]):02x})', 'U8('+w[3:]+')') for w in f['writes'].split('>')]
        reads = f['D_reads'].split('>')
        for i, v in enumerate(reads, len(frames)-len(reads)):
            got = [json.loads(s['resumed_stack'])[-1] for s in sites
                   if int(s['frame']) == i and s['opcode'] == 'SGET']
            assert got == [f'U8({d})' for d in v[1:]]



def detects(test):
    """Only an assertion counts as detection. Parser errors are test failures."""
    try:
        test()
    except AssertionError:
        return
    raise AssertionError('changed-data control passed')


def controls(p, g, n, f, row, record, tx, ev, trace, frames, sites, reason, code, exit_, b, obs):
    # Keep a realistic refusal in each mutated packet. Change only one claim
    # or observation at a time after the originals have passed.
    controls = []
    if g == 'DIA' and n in (8, 9, 29):
        detects(lambda: diagnose(p, None, 'diamond already exists', None))
        return 'business refusal in admission'
    if p.at.endswith(('.true', '.U8')):
        x = {**exit_, 'returned': 'U8(1)' if p.at.endswith('.true') else 'Bool(true)'}
        detects(lambda: diagnose(p, code, reason, x))
        controls.append('changed result')
    elif p.at in ('settle.fee', 'reserve.funds', 'issue.funds', 'tex.hac', 'open.right-funds'):
        # Keep the right error class and a short balance, corrupt the quoted minimum.
        fake = re.sub(r'at least \d+:\d+$', 'at least 999:248', reason)
        detects(lambda: funds(p, tx, ev, fake))
        controls.append('changed minimum')
    elif p.at == 'FIN3.inexact':
        fake = re.sub(r'with U64\(\d+\)', 'with U64(2)', reason)
        detects(lambda: rounding(f, frames, sites, fake))
        controls.append('even numerator')
    elif p.at in ('ACTVIEW.fraction', 'native.fraction'):
        detects(lambda: fractions(p, f, sites, reason.replace(':239', ':240')))
        controls.append('changed scale')
    elif g in ('STORE', 'RXP', 'LSE') and sites:
        corrupt = sites[:-1]+[dict(sites[-1], opcode='POP')]
        detects(lambda: storage(p, n, frames, corrupt, ev))
        controls.append('different final operation')
    elif p.at == 'identity.duplicate':
        detects(lambda: barriers(p, tx, [['read', '0a'+tx['id'], None]], reason))
        controls.append('missing previous identity')
    elif g == 'CHN' and n == 9:
        changed = [e for e in ev if e[0] != 'write' or e[1][:2] != '0b']
        detects(lambda: check_channels(n, tx, changed, reason))
        controls.append('missing provisional debits')
    elif p.id == 'DIA-032':
        detects(lambda: diamonds(n, tx, [e for e in ev if e[0] != 'fault'],
                                 reason, record['blocks'], obs))
        controls.append('missing read interruption')
    else:
        # Same admission/decision, incompatible mechanism. Neither a code
        # match alone nor an arbitrary rejection meets this predicate.
        other = 'channel not found' if p.at != 'close.absent' else 'channel is not open'
        detects(lambda: diagnose(p, code, other, exit_))
        controls.append('different cause')
    if g in ('ATM', 'CLR'):
        # Leave the faulting body intact but substitute a different principal.
        wrong = {'chain': [dict(exit_['chain'][0], contract='01'+'00'*20)]}
        detects(lambda: hook_path(p, tx, f, ev, frames, wrong))
        controls.append('changed refusing contract')
    if g == 'RDM' and p.role.startswith('D.'):
        corrupt = frames[:-1]+[dict(frames[-1], pc=str(int(frames[-1]['pc'])+1))]
        detects(lambda: redeem(p, row, f, ev, corrupt, sites))
        controls.append('shifted charge location')
    if p.units and g != 'MIX':
        bad = dict(trace, compute=str(int(trace['compute'])+1))
        detects(lambda: vector(p, row, f, tx, ev, bad, record['notes'], b['error']))
        controls.append('added one paid unit')
    if p.tx > 1 or p.size > 1:
        tags = [list(e) for e in obs['events']]
        at = max(i for i, e in enumerate(tags) if e == ['save', 0])
        tags[at:at] = [['save', 0], ['commit', 0]]
        detects(lambda: check_starts(p, tags))
        controls.append('extra attempted transaction')
    return ', '.join(controls)


def check_starts(p, events):
    tags = [e[0] for e in events if e[0] in ('commit', 'undo', 'save') and e[1] == 0]
    assert tags == ['save', 'commit']*p.tx+['save', 'undo']


def limits(p, row):
    scope = {
        'DIA-008': 'Post-execution position rule. No passive trace of the private execution product.',
        'DIA-009': 'Post-execution minimum bid rule. No passive trace of the private execution product.',
        'DIA-017': 'Placement only. No matching proof for a standalone mint rewarding P.',
        'DIA-018': 'Identity at the earlier height. No replay of intervening headers.',
        'DIA-019': 'Order control only. The second declaration does not have its own valid birth proof.',
        'DIA-029': 'Malformed batch stopped during decoding, before a transaction attempt.',
        'DIA-032': 'Injected local read interruption only. A healthy reread of the same wire refuses the missing name.',
        'INS-032': 'Open width rule. Only the current whole-encoding refusal is observed here.',
        'GAT-013': 'Zero budget has no initialized meter. First positive charge inferred from the tree.',
        'MIX-035': 'Coin-class refusal. The diamond residual follows from request counts, not a distinct error code.',
        'CHN-018': 'One reuse error. The prior closed bill and reversed party order distinguish this predicate.',
        'CHN-016': 'One reuse error. The prior provisional open distinguishes this predicate.',
    }
    notes = []
    if row['reach'] == 'HIST':
        notes.append('Historical rules on a detached parent.')
    if row['reach'] == 'MODEL':
        notes.append('Conditional on the specified model and prepared parent.')
    if p.id.startswith('DIA-') and int(p.id[-3:]) <= 21:
        notes.append('Prepared predecessor. Unreached proof predicates remain untested.')
    if p.id in scope:
        notes.append(scope[p.id])
    if p.at.startswith('charge.') and not p.id.startswith('RDM-'):
        notes.append('Charge site inferred from signed order, paid prefix and available budget.')
    if expansion(p):
        notes.append('Full same-block suffix checked in a separate signed submission.')
    return ' '.join(notes) or '-'


def audit(p, row, f, index, ref, rec, line, raw, obs, groups, tails):
    g, i = p.id.split('-')
    n = int(i)
    ix, b, previous, omission = packet(p, row, index, ref, rec, line, raw)
    tail_hash = '-'
    if expansion(p):
        tail_hash = confirm_tail(p, b, tails[expansion(p)], rec['blocks'][:ix])
    seq = rec['blocks']
    tx, ev, trace, frames, sites = None, [], None, [], []
    code, reason, exit_ = None, b['error'], None
    measure = hook_order = typed = '-'
    if isinstance(obs, str):
        admission(p, b, seq, obs, ref)
        assert not groups
    else:
        tx, ev, trace, frames, sites = attempts(p, b, obs, groups, ref)
        code, reason, exit_ = diagnostic(b['error'], ref, trace)
        diagnose(p, code, reason, exit_)
        root_actions(g, n, p, f, tx)
        if g == 'GAT':
            tree_input(p, row, f, n, obs['input']['txs'][1], dict(b['publication']['opening']))
        funds(p, tx, ev, reason)
        barriers(p, tx, ev, reason)
        if g == 'ASSET':
            check_assets(p, n, tx, ev, reason)
        elif g == 'CHN':
            check_channels(n, tx, ev, reason)
        elif g == 'INS':
            check_inscriptions(n, tx, ev, reason, frames, sites)
        elif g == 'DIA':
            diamonds(n, tx, ev, reason, seq, obs)
        if g == 'MIX':
            measure = mixed(p, n, row, tx, ev, rec['notes'], b['error'], reason)
            if n == 4:
                repair = seq[ix+1]
                assert repair['publication']['before'] == b['publication']['before']
                assert repair['parent'] == b['parent'] and repair['outcome'] == 'REJECT'
                assert 'asset <1025> settlement check failed' in repair['error']
        else:
            measure = vector(p, row, f, tx, ev, trace, rec['notes'], b['error'])
        if g == 'GAT' and p.at == 'floor.asset':
            gate_floor(n, ev, reason)
        elif g == 'RBT':
            rebate(p, tx, ev, frames, sites)
        elif g == 'RDM':
            redeem(p, row, f, ev, frames, sites)
        elif g in ('STORE', 'RXP', 'LSE'):
            storage(p, n, frames, sites, ev)
        elif g == 'NET':
            rounding(f, frames, sites, reason)
        elif g == 'FRC':
            fractions(p, f, sites, reason)
        elif g == 'HLD':
            custody(p, f, tx, ev, sites, groups, reason)
        hook_order = hook_path(p, tx, f, ev, frames, exit_)
        status_values(g, p, f, tx, ev, frames, sites, trace)
        if p.at.endswith(('.true', '.U8')):
            typed = exit_['returned'] or callbacks(ev, frames)[-1][2]
    negatives = controls(p, g, n, f, row, rec, tx, ev, trace, frames, sites, reason, code, exit_, b, obs)
    steps = '>'.join(q['opcode']+(q['kind'] if q['kind'] != '-' else '')+
                     ('!' if q['resume'] == '-' else '') for q in sites)
    pub = b['publication']
    submitted = submission(p)[0]
    return dict(
        id=p.id, rule=row['rule'], basis=row['basis'], reach=row['reach'], fixture=p.ref or '-',
        expected=row['decision'], observed=index['actual'], primary_status=index['status'],
        scope={'DIA-019': 'ORDER_CONTROL_ONLY', 'DIA-032': 'LOCAL_ABORT',
               'INS-032': 'OPEN_OBSERVATION'}.get(p.id, 'ADMISSION' if trace is None else 'EXECUTION'),
        stop=p.at, path=p.path, role=p.role or '-', charge_or_fee=p.debit or '-', history=previous,
        links=links(p, seq, ix), height=p.height, block=ix, expected_ordinal=p.tx, submitted=submitted, primary=signed_count(b),
        attempted=p.tx if trace else '-', skipped=submitted-p.tx if trace else '-', omitted=omission or '-',
        expanded=expansion(p) or '-', expanded_hash=tail_hash, actions=(
            ','.join(str(int(a[:4], 16)) for a in tx['actions']) if tx else '-'),
        stage=b.get('stage', 'execute'), prior_comparison=ref['comparison'] if ref else '-',
        code=code if code is not None else '-', diagnosis=reason, typed=typed, callback_order=hook_order,
        sites=steps or '-', local_work=measure, local_reads=sum(v[0] == 'read' for v in ev) if trace else '-',
        local_writes=sum(v[0] in ('write', 'delete') for v in ev) if trace else '-',
        publication=pub['status'], before=pub['before'], wire_sha256=sha256(bytes.fromhex(b['wire'])).hexdigest(),
        controls=negatives, qualification=limits(p, row))


def main(journals, checks, output):
    predictions = plans()
    rows = j.by_id('catalog/cases')
    assert Counter(rows[k]['decision'] for k in predictions) == {'REJECT': 515, 'ABORT': 1, 'OPEN': 1}
    data = {g: j.by_id(t) for g, t in TABLE.items()}
    index = select(checks/'results.tsv', predictions)
    refs = select(checks/'refusals.tsv', predictions.keys()-{'DIA-019'})
    positions = {k: 0 if k == 'DIA-019' else int(v['focal']) for k, v in index.items()}
    witness = observers(journals, positions)
    tape = traces(checks, positions)
    full = {expansion(p) for p in predictions.values() if expansion(p)}
    tails = {}
    for _, rec, _ in j.journal(j.source(journals/'origin', 'semantic_assets'), full):
        assert rec['id'] not in tails
        tails[rec['id']] = rec
    assert tails.keys() == full and len(tails) == 28
    out = {}
    for line, rec, raw in j.journal(j.source(journals, 'semantic_assets'), predictions):
        k = rec['id']
        assert k not in out
        p = predictions[k]
        f = data.get(k.split('-')[0], {}).get(p.ref)
        try:
            out[k] = audit(p, rows[k], f, index[k], refs.get(k), rec, line, raw, witness[k], tape[k], tails)
        except Exception as exc:
            raise AssertionError(f'{k} [{p.at}] {p.path}') from exc
    assert out.keys() == predictions.keys()
    j.tsv(output, (out[k] for k in sorted(out)))
    print(f'asset stops: {len(out)} records', dict(sorted(Counter(q['scope'] for q in out.values()).items())))


if __name__ == '__main__':
    if len(sys.argv) != 4:
        raise SystemExit('usage: asset_stops.py JOURNALS CHECKS OUTPUT.tsv')
    main(*map(Path, sys.argv[1:]))

