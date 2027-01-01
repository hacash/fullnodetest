"""Check the fourteen frozen HVM links against the original candidate and overlay journals.

Each rule has fixed input IDs, positions and an independent comparison.
The descriptions of hidden state are deliberately separate from direct observations.
"""
from collections import Counter
from hashlib import sha256, sha3_256
import json
from pathlib import Path
import re
import sys

import accounting
from journals import block, by_id, journal, read, source, tsv
import witnesses

HAC = 10**248
ZHU = 10**240
X = 1025
MODULE = {
    'ledger': 'AST GAS', 'contracts': 'ENV CALL CODE', 'receivers': 'HOOK CHAIN INT',
    'access': 'HOST', 'assets': 'STORE', 'editions': 'EDITION.HOOK'
}
MODULE = {topic: name for name, topics in MODULE.items() for topic in topics.split()}

# Positions and gross receipts or first refusal. The later dependency cases
# have an admitted update at [1] that must be checked before [2].
EXPECTED = {
    'HOOK-030': 'PayableHAC return error code 1', 'HOOK-031': 961, 'HOOK-032': 658,
    'HOOK-033': 740, 'HOOK-034': 'ActDisabled(223)', 'HOOK-035': 'ActDisabled(223)',
    'HOOK-036': 'ActDisabled(223)', 'HOOK-037': 'ActDisabled(223)', 'HOOK-038': 309,
    'HOOK-039': 'signature verification failed', 'HOOK-041': 203,
    'HOOK-042': 'CallOtherInP2sh(329)', 'HOOK-043': 'StorageError(551)', 'HOOK-047': 402,
    'HOOK-050': 964, 'HOOK-051': 629, 'HOOK-052': 'Deferred return error code 1',
    'ENV-036': 870, 'ENV-037': 'CallOtherInP2sh(329)', 'ENV-038': 1153,
    'ENV-039': 661, 'ENV-042': 1651,
    'HOST-001': 148, 'HOST-241': 'ActDisabled(223)', 'HOST-361': 'ActDisabled(223)',
    'HOST-601': 'ActDisabled(223)',
    'AST-034': 195, 'AST-035': 'PayableHAC return error code 1',
    'STORE-031': 2283, 'STORE-032': 2650, 'STORE-039': (399, 470),
    'INT-032': 561,
    'CHAIN-038': (119, 1153), 'CHAIN-043': 'Deferred return error code 1',
    'CHAIN-044': (119, 1771), 'CHAIN-082': (1153, 119), 'CHAIN-088': (1771, 119),
    'CALL-007': 425, 'CALL-008': 697, 'CALL-009': 593, 'CALL-046': 'OutOfLogSize(411)',
    'CODE-039': 'Change return error code 1', 'CODE-040': (309, 114),
    'CODE-044': (174, 114, 174), 'CODE-045': 'CallNotExternal(331)',
    'CODE-046': 'CallArgvTypeFail(332)', 'CODE-047': 'is not external', 'CODE-048': (115, 170),
    'GAS-023': 80, 'GAS-024': 'gas has run out',
    'EDITION.HOOK-037': 'ActDisabled(223)',
}


def position(k):
    if k.startswith('GAS-'):
        return 0
    if k in ('CODE-045', 'CODE-046', 'CODE-047', 'CODE-048', 'STORE-039'):
        return 2
    return 1


def entries(folder, groups):
    found = {}
    for name, wanted in groups.items():
        path = source(folder, name)
        for i, r, raw in journal(path, only=wanted):
            k = r['id']
            assert k not in found and r['status'] == 'MATCH', (path, i, k)
            found[k] = (r, f'{name}:{i}:{sha256(raw).hexdigest()}')
        assert not wanted-found.keys(), (name, wanted-found.keys())
    return found


def amount(value, asset='HAC'):
    if value is None:
        return 0
    reader = accounting.Reader(bytes.fromhex(value))
    d = reader.balance()
    reader.finished()
    return d.get(asset, 0)


def edition(image, rev):
    raw = bytes.fromhex(image)
    assert int.from_bytes(raw[1:3], 'big') == rev
    return (rev.to_bytes(2, 'big')+len(raw).to_bytes(4, 'big')+sha3_256(raw).digest()).hex()


def check_verdict(b, expected):
    if isinstance(expected, str):
        assert b['outcome'] == 'REJECT' and expected in b['error'], (expected, b.get('error'))
    else:
        gas = expected if isinstance(expected, tuple) else (expected,)
        assert b['outcome'] == 'ACCEPT' and b['gas'] == [[0, 0]]+[[v, v] for v in gas], (gas, b['gas'])


class History:
    def __init__(self, k, original, witness, stats):
        r, line = original
        w, seen = witness
        self.key = k
        self.origin = line
        self.replay = seen
        self.i = position(k)
        self.blocks = r['blocks']
        self.notes = r['notes']
        self.block = self.blocks[self.i]
        self.obs = []
        self.output = []
        assert w['level'] == 'OBSERVER' and not w['blocks']
        for j, (b, note) in enumerate(zip(self.blocks, w['notes'], strict=True)):
            block(b, stats, full=True)
            assert note.startswith('OBSERVED ')
            item = json.loads(note[9:])
            dest = {s: [] for s in ('writes', 'transactions', 'checkpoints', 'balances', 'events')}
            collect = {s: lambda *x, s=s: dest[s].append(x[3:]) for s in dest}
            witnesses.observe(k, j, b, item, collect)
            self.obs.append(item)
            self.output.append(dest)
        self.tape = self.obs[self.i]['events']
        self.txs = self.obs[self.i]['input']['txs'][1:]
        self.initial = dict(self.block['publication']['opening'])
        self.final = self.initial.copy()
        for key, _, new in self.block.get('changes', []):
            if new is None:
                self.final.pop(key, None)
            else:
                self.final[key] = new
        check_verdict(self.block, EXPECTED[k])
        for t in self.txs:
            assert t['required'] and sorted(t['supplied']) == sorted(t['required']), (k, t)
        if self.i == 2 and k.startswith('CODE'):
            check_verdict(self.blocks[1], 114)
            assert self.blocks[1]['child'] == self.block['parent']
            assert self.blocks[1]['publication']['after'] == self.block['publication']['before']

    def case(self):
        return dict(id=self.key, block=self.i, source=self.origin, observer=self.replay,
                    hash=self.block['hash'], verdict=self.block['outcome'],
                    events=len(self.tape), gross=self.block.get('gas', [])[1:])

    def ops(self, prefix, op='read'):
        return [(i, field[len(prefix):], value) for i, e in enumerate(self.tape) if e[0] == op
                for _, field, value in (e,) if field.startswith(prefix)]

    def moves(self, asset='HAC', tx=1):
        return [(seq, a, start, end, fate) for slot, seq, a, sym, start, _, end, fate
                in self.output[self.i]['balances'] if slot == tx and sym == str(asset)]

    def accesses(self, addr, asset='HAC', op='read'):
        return [(i, amount(v, asset)) for i, a, v in self.ops('0b', op) if a == addr]

    def receipt(self, namespace, event):
        return [(path, value) for tx, seq, path, a, b, ver, value in self.output[self.i]['events']
                if (a, b) == (namespace, event)]

    def note(self, *parts):
        text = '\n'.join(self.notes)
        assert all(s in text for s in parts), (self.key, parts)

    def signed(self):
        wire = bytes.fromhex(self.block['wire'])
        return [wire[t['start']:t['start']+t['length']] for t in self.txs]

    def closing(self, address, symbol='HAC'):
        return amount(self.final.get('0b'+address), symbol)

    def delta(self, address, symbol='HAC'):
        return self.closing(address, symbol)-amount(self.initial.get('0b'+address), symbol)


def histories(folder, stats):
    regular, observed = {}, {}
    for k in EXPECTED:
        name = MODULE[k.split('-')[0]]
        regular.setdefault('semantic_'+name, set()).add(k)
        prefix = ('links/' if k.startswith(('CHAIN-', 'HOST-')) else
                  'controls/' if name == 'editions' else '')
        observed.setdefault(prefix+'semantic_witnesses', set()).add('WITNESS.'+k)
    rows = entries(folder, regular)
    traces = entries(folder, observed)
    return {k: History(k, row, traces['WITNESS.'+k], stats) for k, row in rows.items()}


def addresses(h):
    return [a for _, a, _ in h.ops('c9')]


def script_payments(h):
    return [(a, before, after) for _, a, before, after, _ in h.moves()
            if a.startswith('05')]


def selection(h, digit=2, count=2):
    assert h.receipt(3, 2) == [('0', f'{count:02x}{digit:02x}')]


def reentry(x, y):
    moves = x.moves()[1:5]
    a, b, b2, u = [m[1] for m in moves]
    assert b == b2 and len({a, b, u}) == 3
    assert [(before, after) for _, _, before, after, _ in moves] == [
        (9*HAC, 6*HAC), (0, 3*HAC), (3*HAC, HAC), (0, 2*HAC)]
    assert x.receipt(2, 1) == [('0', a+b+'01f801030e'), ('0', b+u+'01f801020e')]
    assert addresses(x) == [a, b]
    assert [who for _, who, _ in x.ops('ca')] == [a, b, b]
    assert x.ops('ce', 'write') == [(24, b, '0001016b0201')]
    assert x.ops('ce') == [(23, b, None), (30, b, '0001016b0201')]
    assert '206b9725a2ebef' in x.initial['c9'+b]
    typed, = [n for n in x.notes if n.startswith('HOOK-033 typed')]
    assert re.findall(r'0x\)([a-f0-9]{42})', typed) == [b, a, u]
    c, k = addresses(y)
    assert y.accesses(c, X) == [(16, 9), (22, 5), (26, 5), (28, 5)]
    assert y.accesses(k, X) == [(18, 1), (23, 5), (27, 5), (29, 5)]
    assert y.closing(c, X) == y.closing(k, X) == 5
    y.note('0@47:00+ 9@49:08+', '1@0:08+ 2@3:07+', '5@0:08+ 6@3:07+', 'next [U64(5), U64(5)]')
    return ('HAC reaches 6/1/2. B writes k=1 before the next transfer and reads it in Permit.',
            'Permit, Payable and resumed Main each read 5/5 after the 4-unit transfer.',
            'The HAC case reads status in B.Permit. The explicit resumed Main balance reads are in ENV-038. Live entry count is inferred.')


def dispatch(hook, lock, ext, main, replaced, script, inherited):
    assert len(hook.moves()) == len(lock.moves()) == 3 and len(ext.moves()) == 1
    assert script_payments(lock)[0][1:] == (9*HAC, 6*HAC)
    recipient = hook.moves()[2][1]
    assert hook.moves()[2][2:] == (0, 3*HAC, 'reverted')
    assert addresses(hook) == [recipient] and not addresses(lock)
    assert recipient+'f801030001ef' in ext.ops('c9')[0][2]
    assert recipient not in addresses(ext)
    for h in hook, lock, ext:
        assert 'OutOfCallDepth' not in h.block['error']
    cases = (main, replaced, script, inherited)
    assert [len(addresses(h)) for h in cases] == [0, 1, 0, 2]
    payloads = []
    for h in cases:
        note, = h.notes
        fields = re.findall(r'U8\(119\), Bytes\((\[[0-9, ]+\])\)', note)
        operand, = fields
        payloads.append(bytes(json.loads(operand)).hex())
        assert note.count('pc: 28, operands:') == 1
    assert len(set(payloads)) == 1 and payloads[0].endswith('f00103')
    dst = payloads[0][:-6]
    main.note('resumed: Some([U8(119)])', 'returned: Some(U8(0))')
    assert main.accesses(dst, op='write') == [(18, 3*ZHU)]
    for h in cases[1:]:
        h.note('resumed: None', 'stopped_pc: 28')
        assert not h.accesses(dst) and not h.accesses(dst, op='write')
    replaced.note('code: [40, 18, 2, 0, 0, 0, 80]')
    return ('Payable and script fail after their enclosing transfer is staged. Ext fails before payment.',
            'Only M0 writes 3 zhu. Identical ACTION 1 operands at M6, S0 and A1 halt without a target lookup.',
            'Site isolation uses the HOST quartet. Handler entry is inferred from operand, resume and ledger evidence.')


def depth(regular, standard, model):
    assert regular.signed() == standard.signed()
    assert regular.initial != standard.initial and model.blocks[:2] == standard.blocks[:2]
    assert standard.moves() == regular.moves()
    for h in regular, standard:
        assert 'ActCallError(604): ActDisabled(223)' in h.block['error']
        assert len(h.ops('ca')) == 1
    packets = [json.loads(n[11:]) for n in model.notes if n.startswith('HOST_MODEL ')]
    assert len(packets) == 3
    for p, role, pos, result, local in zip(
            packets, ('focal', 'depth_one', 'no_permit'), (1, 2, 4),
            ('depth 2 exceeded limit 1', 218, 271), ([226, 43], [179, 39], [228, 43]), strict=True):
        block(p, Counter(), full=True)
        ref = model.blocks[pos]
        assert all(p[k] == ref[k] for k in ('wire', 'parent', 'hash', 'height'))
        assert p['publication']['before'] == ref['publication']['before']
        assert p['configuration'] == 'HostPolicyModel' and p['role'] == role
        assert (p['kind'], p['policy'], p['reentry_level']) == (14, 'EditOnly', 1)
        assert p['frames'] == 2 and p['action_sites'] == (1 if pos == 2 else 2)
        assert p['local'] == local+[0, 0]
        check_verdict(p, result)
    assert 'OutOfCallDepth(407)' in packets[0]['error']
    assert packets[1]['receipts'] == model.blocks[2]['receipts']
    assert model.blocks[2]['parent'] == standard.blocks[2]['parent']
    assert model.obs[2]['input']['txs'][1]['actions'] == standard.obs[2]['input']['txs'][1]['actions']
    assert standard.blocks[2]['gas'][1] == [218, 218]
    return ('The same signed Main reaches B.Payable and fails with inner 223 under TopOnly.',
            'Identical HOOK-037 opening and wire under EditOnly reach 407. Depth-one and no-Permit siblings admit 218 and 271.',
            'The depth refusal is conditional on HostPolicyModel. Ordinary execution never reaches the third entry.')


def payer(signed, missing):
    left, right = signed.txs[0], missing.txs[0]
    assert left['main'] == right['main']
    m = left['main']
    guard, transfer = left['actions']
    assert right['actions'] == [transfer] and guard.startswith('04140001')
    u, b = guard[8:], signed.moves()[2][1]
    assert len({m, u, b}) == 3 and transfer.endswith('222d'+u+b+'f80103000eef')
    assert set(left['supplied']) == {m, u} and right['supplied'] == [m]
    assert signed.delta(u) == -3*HAC and signed.delta(b) == 3*HAC
    assert addresses(signed) == [b] and not addresses(missing)
    signed.note('typed frames [[Address(Address(Fixed<21>(0x)'+u)
    assert '2215'+m in signed.initial['c9'+b] and '2215'+u+'0609eb' in signed.initial['c9'+b]
    assert u in missing.block['error'] and len(missing.moves()) == 1
    assert not missing.accesses(u) and not missing.accesses(b)
    return ('Guard binds U. M and U sign. U pays B 3 HAC. B receives U as counterparty.',
            'Same ACTION payload with M alone passes the static set but stops on U before either account access.',
            'The two deployments differ. The denied branch never enters B. The signature and main checks inside B are executable assertions.')


def scripts(view, edit, use, memory, prohibited):
    scripts = [h.txs[0]['actions'][0] for h in (view, edit, use, memory, prohibited)]
    assert all(p.startswith('002e0001aa01') for p in scripts)
    lv, lv2, lv3, lm, lm2 = (p[12:54] for p in scripts)
    assert lv == lv2 == lv3 and lm == lm2
    assert scripts[0].replace('28130c', '281304') == scripts[1]
    assert scripts[2].replace('281305', '281304') == scripts[1]
    for h in view, edit, use:
        assert [p[1:] for p in script_payments(h)] == [(9*HAC, 6*HAC)]
    assert addresses(view) == [lv] == addresses(use)
    assert not addresses(edit) and not addresses(prohibited)
    assert view.ops('ce')[0][1:] == (lv, '0001016b0207')
    assert not use.ops('ce', 'write') and 'address version 5' in use.block['error']
    assert '206b200796' in use.initial['c9'+lv]
    assert addresses(memory) == [lm]
    for h in memory, prohibited:
        assert [(b, a) for _, _, b, a, _ in h.moves(X)] == [(9, 5), (0, 4)]
    script = memory.moves(X)[0][1]
    assert memory.accesses(script, X) == [(16, 9), (20, 5), (23, 5)]
    assert '22016b0951' in scripts[3] and '22016b0951' in memory.initial['c9'+lm]
    assert '281305' in scripts[3] and '2814' in scripts[4]
    assert not memory.ops('ce') and not memory.ops('ce', 'write')
    assert prohibited.moves(X)[0][-1] == 'reverted'
    memory.note('U64(1)', 'Bool(true)', 'Bool(false)', '5@23:13+', '10@19:06+')
    return ('Ext.View reads L.k=7. Ext.Edit stops before loading L. Use.Edit reaches a version-5 status error.',
            'The script and Use library read 5 twice at S. Ext.Edit again stops before lookup.',
            'Library slots agree within each fixture. Script proofs and deployed implementations vary. Volatile initialization results use the typed Rust checks.')


def recover(boolean, number, direct, caught):
    contract = lambda h: h.ops('c9')[-1][2]
    assert contract(boolean) == contract(direct) == contract(caught)
    assert contract(boolean).replace('022aee', '0225ee') == contract(number)
    assert '022aee' in contract(boolean)
    assert boolean.txs[0]['actions'][0][-52:] == number.txs[0]['actions'][0][-52:]
    boolean.note('attempts=2 C/R/S/J=[82, 33, 0, 80]')
    number.note('attempts=1 C/R/S/J=[82, 33, 0, 40]', 'returned: Some(U8(1))')
    for h, size in [(boolean, 3), (caught, 1)]:
        selection(h)
        (path, transfer), = h.receipt(2, 1)
        assert path == '0.1' and transfer.endswith(f'01f801{size:02x}01')
        assert h.delta(transfer[42:84]) == size*HAC
        assert all(a != addresses(h)[-1] for _, a, *_ in h.moves())
    assert [b-a for _, _, a, b, fate in direct.moves() if b > a and fate == 'reverted'] == [HAC, 3*HAC]
    assert not caught.ops('ce', 'write')
    assert not number.receipt(3, 2) and not direct.receipt(3, 2)
    return ('Bool(true) permits fallback 1 paying 3 HAC. U8(1) stops after one attempt.',
            'The uncaught payment rolls back both credits. A nested Main refusal inside Select leaves only the 1 HAC fallback.',
            'The AST branch-local payment exists in a private child layer. The outer tape sees its target lookup and the winning fallback.')


def volatile(lock, deferred, create, retry):
    assert lock.receipt(3, 2) == [('1', '0202')]
    for h in deferred, create, retry:
        selection(h)
    s, = script_payments(lock)
    b, = addresses(lock)
    assert s[1:] == (9*HAC, 7*HAC) and lock.delta(b) == 2*HAC
    assert lock.notes[2].count('U16(14)') == lock.notes[2].count(s[0]) == 2
    assert len(lock.ops('ce')) == 4 and all(value is None for _, _, value in lock.ops('ce'))
    assert lock.ops('ce', 'write') == [(26, b, '0001016b0202')]
    assert 'not found' in lock.blocks[2]['error']
    assert deferred.ops('ce', 'write') == [(26, b, '0001016b0201')]
    assert deferred.delta(b) == 2*HAC
    assert [who for _, who, _ in deferred.ops('ca')] == [b]*3
    assert '28090142' in deferred.initial['c9'+b]
    assert len(create.ops('cd')) == 2 and all(value is None for _, _, value in create.ops('cd'))
    (_, slot, payload), = create.ops('cd', 'write')
    assert payload.endswith('08000c'+'5a'*12) and all(s == slot for _, s, _ in create.ops('cd'))
    assert not create.receipt(2, 1)
    create.note('meter=[408, 58, 2104, 80] rebate=0')
    c, k = addresses(retry)
    assert retry.accesses(c, X) == [(16, 9), (22, 9)] and retry.accesses(k, X) == [(17, 1), (23, 1)]
    assert retry.closing(c, X) == 9 and retry.closing(k, X) == 1
    retry.note('Bool(true) [1@3:09+]', 'Bool(true) [5@3:09+]', 'next [U64(1), Bool(true)]')
    return ('Two locks reuse one proof. The successful retry writes 2. Duplicate registration yields one deferred write of 1.',
            'Both slot checks return absent before Y survives. Memory initialization returns true twice and retry reads 9/1.',
            'Deduplication is inferred. ENV-039 has no ACTVIEW inside the rejected Payable. Its temporary 5 follows from 1+4.')


def chain_state(h, revision, fallback=False, reject=False):
    # U and T are signed separately. Inspect the transfer action and bind
    # the event addresses to the actual contract, status and edition rows.
    transfer = h.txs[revision]['actions'][0]
    assert transfer.startswith('0019010102002c')
    args = transfer.split('222d')[1]
    a, b, f = args[:42], args[42:84], transfer[-48:-6]
    assert args[84:94] == 'f80103000e' and transfer.endswith('f0010b')
    value = 11+revision*11
    queue = [(112, 7), (107, value)] + ([] if fallback else [(100, value), (100, 33)])
    trace = ', '.join(f'({k}, U8({v}))' for k, v in queue)
    h.note(f'revision used {revision}, provisional [{trace}], reached {len(queue)} reserved entries')
    (code_at, edited, new), = h.ops('c9', 'write')
    assert edited == b and h.ops('ca', 'write') == [(code_at+1, b, edition(new, 1))]
    transfer_at, = [j for j, who, _ in h.ops('c9') if who == a]
    assert (code_at < transfer_at) == bool(revision)
    before = h.initial['c9'+b]
    assert h.initial['ca'+b] == edition(before, 0)
    assert h.final['c9'+b] == (before if reject else new)
    if not reject:
        selection(h, 2 if fallback else 1)
    if fallback:
        assert not h.ops('ce', 'write')
        assert [h.closing(x) for x in (a, b, f)] == [9*HAC, 0, 11*ZHU]
    else:
        by_role = {x: [v for _, who, v in h.ops('ce', 'write') if who == x] for x in (a, b)}
        assert by_role[a] == ['000101700207', '00020164022101700207']
        assert by_role[b] == [f'0001016b02{value:02x}', f'0002016402{value:02x}016b02{value:02x}']
        assert [addr for _, addr, _ in h.ops('ce', 'write')][-2:] == [b, a]
        final = [9*HAC, 0, 0] if reject else [6*HAC, 3*HAC, 0]
        assert [h.closing(x) for x in (a, b, f)] == final
    return a, b, f


def finalization(success, refusal, env, chain):
    a, b = addresses(success)
    assert [who for _, who, _ in success.ops('ca')] == [a, b, b, a]
    assert [who for _, who, _ in success.ops('ce', 'write')] == [b, a]
    assert all('08012590206b2596ef' in success.initial['c9'+who] for who in (a, b))
    fallback = success.txs[0]['actions'][1][4:46]
    assert success.accesses(fallback, op='write') == [(26, HAC)]
    assert success.ops('ca')[2][0] > 26
    assert all(not refusal.accesses(fallback, op=op) for op in ('read', 'write'))
    assert refusal.moves()[-1][2:] == (0, 3*HAC, 'reverted')
    refusal.note('[181, 41, 0, 40]')
    c, k = addresses(env)
    dest = env.moves(X)[3][1]
    assert [who for _, who, _ in env.ops('ca')] == [c, k, k, k, c]
    for who, value, at in [(c, 5, 31), (k, 3, 32), (dest, 2, 33)]:
        assert env.accesses(who, X)[-2:] == [(at, value), (at+4, value)]
        assert env.closing(who, X) == value
    chain_state(chain, 1, reject=True)
    assert chain.tape[-1] == ['undo', 0, True]
    assert not chain.receipt(3, 2)
    return ('B and A status writes follow the separate payment in reverse order. A late failure skips fallback.',
            'Both K and C read 5/3/2. CHAIN-043 stages both Deferred writes, then rejects the whole candidate.',
            'Registration order follows code, frame and lookup traces. Ordinary receipts omit VM log payloads.')


def ownership(use, external, combo, inherited, chain):
    assert use.signed() == external.signed()
    a, parent, q = addresses(use)
    assert addresses(external) == [a, parent, q]
    for h, opc in ((use, '13'), (external, '14')):
        assert '01'+q in h.initial['c9'+parent] and '02'+parent+q in h.initial['c9'+a]
        assert h.initial['c9'+q] == use.initial['c9'+q]
        h.note('1@1:'+opc+'+', '2@4:96+U8(31)/U8(107)', '3@9:90+')
    def writes(h):
        return [(who, int(value[-2:], 16)) for _, who, value in h.ops('ce', 'write')]
    assert writes(use) == [(a, 31)] and writes(external) == [(q, 31), (a, 11)]
    assert external.ops('ce')[1][1:] == (a, '0001016b020a')
    a2, library, b, q2 = addresses(combo)
    assert (a2, q2) == (a, q)
    assert library+b in combo.initial['c9'+a] and q in combo.initial['c9'+b]
    assert [(who, value[-2:]) for _, who, value in combo.ops('ce')] == [
        (a, '0a'), (b, '32'), (a, '0a')]
    assert writes(combo) == [(a, 60)]
    combo.note('1@3:16+', '3@10:15+', '2@2:97+U8(10)', '4@2:97+U8(50)')
    state, owner, lib = addresses(inherited)
    assert owner+lib in inherited.initial['c9'+state] and lib in inherited.initial['c9'+owner]
    assert writes(inherited) == [(state, 7)]
    _, new_owner, _ = chain_state(chain, 1)
    assert chain.final['ce'+new_owner] == '000201640216016b0216'
    return ('Use writes A=31. Ext writes Q=31 then A=11. The paired views read 10 and 50, producing A=60.',
            'Inherited Payable uses its library and writes B=7. The upgraded chain writes B.k=22 and B.done=22.',
            'The receiver state is directly visible. Code ownership follows the library address table and lookups. LOG1 order comes from frames.')


def upgrade(no, yes, store, chain):
    a, = [who for _, who, _ in no.ops('ce', 'write')]
    no.note('-> Bool(true)')
    assert '022bee' in no.txs[0]['actions'][0]
    assert not no.ops('ca', 'write') and no.final == no.initial and no.tape[-1][0] == 'undo'
    assert '022aee' in yes.txs[0]['actions'][0]
    yes.note('-> Bool(false)', '-> U8(3)')
    check_verdict(yes.blocks[2], 'Change return error code 1')
    assert yes.blocks[2]['parent'] == yes.block['child']
    for h in yes, store:
        (j, who, status), = h.ops('ce', 'write')
        (l, dst, raw), = h.ops('c9', 'write')
        assert who == dst and j < l and status.endswith('0201')
        assert h.initial['ca'+who] == edition(h.initial['c9'+who], 0)
        assert h.final['ca'+who] == edition(raw, 1)
        assert h.ops('ca')[-1][0] > l and h.ops('ca')[-1][1:] == (who, edition(raw, 1))
        assert h.final['ce'+who] == status
    assert yes.ops('ce', 'write')[0][1] == a
    first, second = store.ops('cd')
    assert first[0] < l < second[0] and first[1] == second[1] and who in first[1]
    assert first[2][26:] == second[2][26:] == '08000441424344'
    assert second[0] < store.ops('ce')[-1][0] and store.ops('ce')[-1][2] == status
    chain_state(chain, 0)
    return ('Old Change rejects despite proposed false. Old approval writes k=1 before revision 1 and the new function returns 3.',
            'The recovered slot retains ABCD and status 1. CHAIN-088 keeps old-version writes despite the following upgrade.',
            'Old and new code, digest and status are independently checked. Hook selection follows frame and edition order.')


def dependencies(dynamic, internal, argv, bad, fixed):
    caller, lib = addresses(dynamic)[:2]
    assert addresses(dynamic) == [caller, lib, lib, lib, caller, lib]
    assert dynamic.initial['ca'+caller] == dynamic.final['ca'+caller]
    assert dynamic.initial['ca'+lib] != dynamic.final['ca'+lib]
    dynamic.note('-> U8(3)', '-> U8(8)')
    assert internal.signed() == argv.signed()
    assert internal.initial['c9'+lib] == bad.initial['c9'+lib]
    assert bad.initial['c9'+caller].replace(lib+'0102', lib+'0101') == fixed.initial['c9'+caller]
    assert lib+'0102' in bad.initial['c9'+caller]
    for h in internal, argv, bad, fixed:
        assert lib in h.initial['c9'+caller]
        assert h.initial['ca'+caller] == edition(h.initial['c9'+caller], 0)
        assert h.initial['ca'+lib] == edition(h.initial['c9'+lib], 1)
        assert addresses(h)[:2] == [caller, lib]
        assert not any(who == lib for _, who, _ in h.ops('c9', 'write'))
    assert '00000000200000032000ee' in internal.initial['c9'+lib]
    assert '00000080211000000224ee' in argv.initial['c9'+lib]
    argv.note('(Bool(true)) -> U8(0)')
    bad.note('gas=[0, 0, 0, 0]', 'userfn 0x00000004: target function 0x00000001')
    assert not bad.ops('ca') and not bad.ops('c9', 'write')
    assert fixed.ops('ca', 'write')[0][1:] == (caller, edition(fixed.final['c9'+caller], 1))
    assert '28140000000001ee' in fixed.initial['c9'+caller]
    assert '28150000000001ee' in fixed.final['c9'+caller]
    assert '00000000200000032004ee' in fixed.initial['c9'+lib]
    fixed.note('frame 0 len=1 pc=1 (Nil) -> Nil', '-> U8(4)')
    return ('L changes while A stays at revision 0. A reads 3 then 8. Later calls fail on visibility or a Bool input.',
            'Caller validation fails at zero gas before approval. A corrected Ext.View reaches old approval and returns 4.',
            'The two callers authorize Append and Change respectively. The library constant differs. Both new functions have internal visibility.')


def lifetime(log, low, high):
    image = log.ops('c9')[0][2]
    one = '20072303bf' + '00'*959 + '90'
    assert one*10+'2aee' in image and '206b200b962007200b90' in image
    frame = log.notes[2]
    assert re.findall(r'@(\d+):90\+', frame) == [str(965*n-1) for n in range(1, 11)]
    log.note('-> Bool(true)', '12@4:96+U8(11)/U8(107) 13@9:90-',
             'gas=[521, 486, 9664, 80]', '-> U8(10)')
    assert '9602 > 9600' in log.block['error']
    assert log.blocks[2]['parent'] == log.block['parent']
    assert low.signed() == high.signed() and high.txs[0]['gas_tier'] == 1
    for n, h in enumerate((low, high), 1):
        sender = h.txs[0]['main']
        assert h.accesses(sender, X)[0][1] == n == h.closing(sender, X)
        assert h.initial['112401'].startswith(f'2401{n:02x}')
        assert h.moves()[0][2]-h.moves()[0][3] == 147*500*ZHU
    selection(low, 2, 3)
    assert low.receipt(2, 1)[0][0] == '0.1'
    assert len(high.moves()) == 1 and high.moves()[0][-1] == 'reverted'
    low.note('budget tier 1, charged gross [0, 0, 0, 80]')
    high.note('budget tier 1, charged gross [0, 0, 0, 40]')
    assert high.obs[1]['input']['txs'][1]['gas_tier'] == 11
    assert high.blocks[1]['parent'] == high.block['parent']
    check_verdict(high.blocks[1], 274)
    return ('Ten LOG1 operations use 9600 bytes. The next 2-byte log fails after attempted SPUT 11. A later read returns 10.',
            'Same tier-1 wire with one asset selects fallback after 80. With two units only 40 is spent. Tier 11 permits 274.',
            '107 remains before the failed 234 charge. No positive rebate occurs in these cases. This link does not test retaining an accrued rebate.')


def order(a, b, c, d):
    assert a.initial == b.initial == c.initial == d.initial
    assert a.signed() == b.signed()[::-1] and c.signed() == d.signed()[::-1]
    assert a.signed()[0] == c.signed()[0]
    roles = chain_state(a, 1, fallback=True)
    assert roles == chain_state(b, 0, fallback=True) == chain_state(c, 1) == chain_state(d, 0)
    _, receiver, _ = roles
    assert a.final == b.final
    assert c.final.keys() == d.final.keys()
    assert {k for k in c.final if c.final[k] != d.final[k]} == {'ce'+receiver}
    return ('Reversing the two signed transactions changes provisional B.k from 22 to 11. F receives 11 zhu on both. Closing states coincide.',
            'Both primary payments close at A=6 and B=3. The sole differing row is B status, with k/done at 22/22 versus 11/11.',
            'Transaction IDs and signatures are compared in reverse order. The fallback branch uses the recorded provisional VM writes.')


def current(store, intent):
    owner, = addresses(store)
    x, y = '08000441424344', '08000c'+'5a'*12
    writes = store.ops('cd', 'write')
    reads = store.ops('cd')
    assert all(slot == '00'+owner+'01' for _, slot, _ in writes+reads)
    assert [v[26:] for _, _, v in writes] == [x, x, y, y]
    assert [v[26:] if v else None for _, _, v in reads] == [None, x, y]
    assert store.ops('ce', 'write') == [(32, owner, '00010101'+y)]
    assert store.delta(owner) == HAC
    assert '25220441424344259d28090142ef' in store.initial['c9'+owner]
    a, = addresses(intent)
    assert intent.delta(a) == 2*HAC
    assert [who for _, who, _ in intent.ops('ca')] == [a]*4
    body = intent.initial['c9'+a]
    # Inspect the exact instructions in Payable, the subsequent mutation,
    # and Deferred. The private intent map has no persistent StateLayer row.
    assert '220178091509174222016b2002266a093042280902422bee' in body
    assert '22017809184222016b2007266a093042280919422bee' in body
    assert '22016b093c4228091a422bee' in body
    transfer, main = intent.txs[0]['actions']
    assert transfer == '0001'+a+'f80102' and main.endswith('28140100000001422bee')
    assert not intent.ops('ce', 'write') and not intent.ops('cd', 'write')
    intent.note('[422, 139, 0, 0] gross 561')
    return ('Payable writes X. Main changes it to Y. Deferred reads Y and writes that exact value into status.',
            'Payable binds x and sets 2. The signed Main calls the mutation setting 7. Deferred consumes k.',
            'INT-032 relies on the Rust NTCTL assertions for U8(7) and successful destruction. Private map identity is absent from the ledger.')


# The order is part of the frozen table. A moved or incomplete side fails
# independently of whether its new observations also pass.
PAIRS = [
    (reentry, 'HOOK-033', 'ENV-038'),
    (dispatch, 'HOOK-034,HOOK-035,HOOK-036', 'HOST-001,HOST-241,HOST-361,HOST-601'),
    (depth, 'HOOK-034', 'HOOK-037'),
    (payer, 'HOOK-038', 'HOOK-039'),
    (scripts, 'HOOK-041,HOOK-042,HOOK-043', 'ENV-036,ENV-037'),
    (recover, 'AST-034,AST-035', 'HOOK-030,HOOK-032'),
    (volatile, 'HOOK-031,HOOK-051', 'STORE-032,ENV-039'),
    (finalization, 'HOOK-050,HOOK-052', 'ENV-042,CHAIN-043'),
    (ownership, 'CALL-007,CALL-008,CALL-009', 'HOOK-047,CHAIN-044'),
    (upgrade, 'CODE-039,CODE-040', 'STORE-039,CHAIN-088'),
    (dependencies, 'CODE-044,CODE-045,CODE-046', 'CODE-047,CODE-048'),
    (lifetime, 'CALL-046', 'GAS-023,GAS-024'),
    (order, 'CHAIN-038,CHAIN-082', 'CHAIN-044,CHAIN-088'),
    (current, 'STORE-031', 'INT-032'),
]


def run(folder, out):
    stats = Counter()
    histories_by_id = histories(folder, stats)
    evidence = by_id('catalog/cases') | by_id('hvm/chains') | by_id('hvm/permissions')
    rules = list(read('hvm/links'))
    assert len(rules) == len(PAIRS) == 14
    rows = []
    seen = set()
    for n, (rule, pair) in enumerate(zip(rules, PAIRS, strict=True), 1):
        compare, left, right = pair
        assert [rule['left'], rule['right']] == [left, right]
        names = [*left.split(','), *right.split(',')]
        for k in names:
            item = evidence[k]
            h = histories_by_id[k]
            verdict = h.block['outcome']
            if k.startswith('HOST'):
                assert item['family'] == 'ACTION' and item['kind'] == '1'
                assert item['permission'] == ('DISPATCH' if verdict == 'ACCEPT' else 'DENY')
            else:
                assert item['decision'] == verdict
        if compare is depth:
            names.append('EDITION.HOOK-037')
        cases = [histories_by_id[k] for k in names]
        a, b, limits = compare(*cases)
        seen.update(names)
        mode = ('MODEL' if compare is depth else
                'QUALIFIED' if compare in (reentry, dispatch, scripts, recover, volatile,
                                           finalization, ownership, lifetime, current) else 'CHECKED')
        rows.append(dict(line=n+1, **rule, mode=mode, left_observed=a, right_observed=b,
                         limits=limits, refs=json.dumps([h.case() for h in cases], separators=(',', ':'))))
    assert seen == EXPECTED.keys()
    tsv(out, rows)
    print(f'{len(rows)} links. {len(seen)-1} distinct endpoints plus EDITION.HOOK-037.')
    print(f"{stats['reconstructed']} ordinary candidates plus 3 separate model packets.")
    print(dict(Counter(row['mode'] for row in rows)))


if __name__ == '__main__':
    if len(sys.argv) != 3:
        raise SystemExit('Usage: python3 -B tests/semantic/evidence/links.py JOURNALS OUT.tsv')
    run(Path(sys.argv[1]), Path(sys.argv[2]))
