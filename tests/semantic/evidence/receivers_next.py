"""Check exact receiver follow-ups and conditional deployments with readers."""

from collections import Counter
import json
from pathlib import Path
import re
import sys

import receiver_cases as rc
from journals import block, journal, source, tsv

HAC = rc.HAC
H = rc.H
COMPARISONS = {3: 1, 11: 10, 15: 11, 27: 26, 28: 29, 29: 25,
               34: 33, 39: 33, 48: 49, 50: 48, 55: 54}


def selected(k):
    prefix, number = k.split('-')
    follow = {'CBK': rc.CBK_PLAN, 'INT': rc.INT_PLAN, 'HOOK': rc.HOOK_PLAN}
    return prefix in ('SIG', 'RLY') or prefix in follow and int(number) not in follow[prefix]


def plan(c):
    """Expected guards from the frozen role assignments and postconditions."""
    topic, n, m = c.topic, c.n, c.commit
    p, c1, c2 = c.p, c.a(), c.a(2)
    to = rc.who(c, 'O')
    checks = []

    def coin(address, amount):
        checks.append(['coin', address, amount])

    def delivery(index, quantity):
        coin(c.a(index), int(quantity)*HAC)

    def script(quantity):
        owner, = (k[2:] for k in c.initial if k.startswith('0b05'))
        coin(owner, int(quantity)*HAC)

    def slot(index, key, value=None):
        checks.append(['status', c.a(index), ord(key), value])

    if topic == 'SIG':
        val, f, v = re.fullmatch(r'Probe B.k=(.), F=(\d+) zhu, V=(\d+) HAC', c.row['next']).groups()
        coin(to, int(f))
        coin(rc.who(c, 'N'), int(v)*HAC)
        checks.extend([['unsigned', rc.who(c, party)] for party in 'IN'])
        slot(1, 'k', None if val == '∅' else int(val))
    elif topic == 'RLY':
        assert c.row['next'] == 'Read A.k and A.z together and check S balance from the surviving head'
        s, a, k, z = re.search(r'S=(\d+), A=(\d+) HAC. A.k=(.), A.z=(.)', m).groups()
        script(s)
        delivery(4, a)
        slot(4, 'k', None if k == '∅' else int(k))
        slot(4, 'z', None if z == '∅' else int(z))
    elif topic == 'HOOK':
        if n in (9, 27):
            checks.append(['asset', c1, 9])
            slot(1, 'k')
            if n == 27:
                slot(2, 'k')
        elif n in (12, 49):
            delivery(1, 9)
        elif n in (18, 41, 42):
            script(6 if n == 41 else 9)
            if n != 18:
                slot(1, 'k', 7 if n == 41 else None)
        elif n == 26:
            coin(to, HAC)
            delivery(1, 9)
            slot(1, 'k')
        elif n == 30:
            coin(to, 0)
        elif n == 32:
            coin(rc.who(c, 'I'), 0)
            coin(to, HAC)
        elif n in (45, 47):
            receiver = 2 if n == 45 else 3
            delivery(receiver, 3)
            slot(receiver, 'k', 1 if n == 45 else 7)
        elif n == 50:
            delivery(1, 6)
            delivery(2, 3)
            slot(1, 'k', 1)
            slot(2, 'k', 1)
        else:
            assert n == 52
            delivery(2, 0)
            coin(to, 0)
    else:
        assert topic == 'CBK'
        if n <= 8:
            amount = {2: 0, 3: 5, 4: 3, 5: 7, 8: 0}[n]
            script({2: 9, 3: 6, 4: 8, 5: 4, 8: 9}[n])
            if n == 5:
                checks.append(['existing', c2, 107, amount])
            else:
                slot(2, 'k', amount or None)
        elif n <= 15:
            delivery(4, re.search(r'B\+(\d+)', m)[1])
            for idx, name in ((3, 'A'), (4, 'B')):
                for key in 'vd':
                    slot(idx, key, int(re.search(name+r'\.'+key+r'=(\d+)', m)[1]))
            for i in (1, 2):
                slot(i, 'd')
        elif n in (18, 24):
            delivery(2, 6 if n == 18 else 3)
        elif n <= 30:
            if c.ok:
                delivery(2, 6)
            else:
                coin(to, 0)
                delivery(1, 9)
                delivery(2, 0)
            for index, key, val in [(1, 'y', 6), (2, 'z', 7), (1, 'x', 9)]:
                slot(index, key, val if c.ok else None)
        elif n <= 42:
            delivery(2, re.search(r'B\+(\d+)', m)[1])
            slot(1, 'x', 4)
            slot(1, 'y', 9)
            slot(2, 'z', int(re.search(r'B.z=(\d+)', m)[1]))
        elif n <= 50:
            if n in (44, 47):
                delivery(2, 8)
            elif n == 49:
                script(1)
                delivery(2, 15)
            else:
                delivery(2, 0)
                delivery(1, 9)
                script(9)
            checks.append(['storage', c2, 114, None])
        else:
            delivery(1, 1)
            delivery(2, {54: 2, 55: 0, 56: 3}[n])
            if n == 56:
                delivery(19, 1)
                delivery(20, 2)
            slot(2, 'd', 1 if c.ok else None)
    assert checks and all(q[1] != p for q in checks)
    return checks


def program(payer, checks, wrong):
    """Independently encode the exact guarded Main and its assertion offsets."""
    code = bytearray()
    addresses = [payer]
    expected = []
    failure = None
    for i, (op, address, *args) in enumerate(checks):
        flip = i == wrong
        if op in ('coin', 'asset'):
            suffix = '01' if op == 'coin' else '2401'
            raw = bytes.fromhex(address+suffix)
            code.extend((0x22, len(raw)))
            code.extend(raw)
            code.extend(bytes.fromhex('0603403b05eb2208'))
            code.extend((args[0] ^ flip).to_bytes(8, 'big'))
            code.extend((0x33, 0xa2))
            value = f'U64({args[0]})'
        elif op == 'unsigned':
            code.extend(bytes.fromhex('2215'+address+'0609'))
            if not flip:
                code.append(0xa8)
            value = 'Bool(false)'
        else:
            key, number = args
            if address not in addresses:
                addresses.append(address)
            if op == 'existing':
                code.append(0x28)
            else:
                code.extend((0x20, key))
            code.extend((0x15, addresses.index(address), 0, 0, 0, 1 if op == 'existing' else 254))
            if number is None:
                code.append(0x38)
                if flip:
                    code.append(0xa8)
                value = 'Nil'
            else:
                code.extend((0x40, 0x3b, 2, 0xeb, 0x20, number ^ flip, 0xa2))
                value = f'U8({number})'
        code.append(0xeb)
        if flip:
            failure = len(code)
        if failure is None or flip:
            expected.append(value)
    code.append(0xef)
    return bytes(code), addresses, failure or len(code), expected


def guard_wire(b, body, addresses):
    raw = bytes.fromhex(b['wire'])
    assert raw[75:79] == bytes.fromhex('00000002')
    prefix = bytes([3]) + (1_700_000_000 - 3).to_bytes(5, 'big')
    if len(addresses) > 1:
        prefix += bytes([20 + len(addresses)])
    prefix += bytes.fromhex(''.join(addresses)+'f401010001002c00000000')
    assert raw[131:-99] == prefix + len(body).to_bytes(2, 'big') + body + b'\0\1'
    assert raw[-99] in (2, 3) and raw[-2:] == bytes([99, 0])


def linked(b, nxt):
    rc.linked(b, nxt)
    parent = b['hash'] if b['outcome'] == 'ACCEPT' else b['wire'][22:86]
    assert nxt['wire'][22:86] == parent


def guard(c, base, b, msg, checks, scope, wrong):
    linked(base, b)
    assert msg['queries'] == checks and msg['scope'] == scope and msg['wrong'] == wrong
    body, addresses, pc, expected = program(c.p, checks, wrong)
    assert body.hex() == msg['body']
    guard_wire(b, body, addresses)
    if scope == 'missing-export':
        assert b['outcome'] == 'REJECT' and msg['replies'] == [None]
        assert 'CallNotExist(321)' in b['error'] or '0x000000fe not found' in b['error']
        return
    assert msg['pc'] == pc and msg['replies'] == expected
    keys = dict(b['publication']['opening'])
    visited = set()
    for kind, key, value in msg['reads']:
        assert kind == 'read'
        if key.startswith(('cd', 'ce')):
            assert keys.get(key) == value
        visited.add(key)
    for q in checks[:len(expected)]:
        op, addr = q[:2]
        if op == 'unsigned':
            continue
        if op in ('coin', 'asset'):
            assert '0b'+addr in visited
            assert rc.balance(keys, addr, 'HAC' if op == 'coin' else 1025) == q[2]
        elif op == 'storage':
            assert any(k.startswith('cd') for k in visited)
            assert not any(k.startswith('cd') for k in keys)
        else:
            assert 'ce'+addr in visited
            seen = rc.slots(keys, addr).get(chr(q[2]))
            assert seen == (None if q[3] is None else (2, q[3]))
    if wrong is not None:
        assert b['outcome'] == 'REJECT' and 'ThrowAbort(652)' in b['error']
    else:
        assert b['outcome'] == 'ACCEPT'
        assert b['gas'][1] == [sum(msg['cost'])]*2
        assert any(k == '0a'+msg['txid'] and int(y, 16) == b['height'] for k, _, y in b['changes'])
        for key, old, new in b['changes']:
            assert not key.startswith(('c9', 'ca', 'cd', 'ce', '11'))
            assert not key.startswith('0b') or key[2:] in (c.p, c.miner)



def projection(b):
    return {key: value for key, value in b.items() if key not in ('parent', 'child')}


def augmented(c, setup, staged, result, meta, qs):
    assert staged['height'] == H-1 and staged['outcome'] == 'ACCEPT'
    assert staged['publication']['opening'] == setup['publication']['opening']
    assert setup['hash'] == meta['setup'] == c.final['wire'][22:86]
    assert staged['wire'][22:86] == setup['wire'][22:86]
    assert result['height'] == H and result['wire'][22:86] == staged['hash']
    assert result['wire'][178:] == c.final['wire'][178:]
    assert result['outcome'] == c.final['outcome']
    assert result.get('error') == c.final.get('error')
    old, new = rc.close(setup), rc.close(staged)
    opening = dict(result['publication']['opening'])
    def differs(u, v):
        return {k for k in u.keys() | v.keys() if u.get(k) != v.get(k)}

    wanted = {q[1]: (151 if q[0]=='status' else 153) for q in qs if q[0] in ('status','storage')}
    assert {c.a(n): op for n, op in meta['methods']} == wanted
    assert {k[2:] for k in differs(old,new) if k.startswith('c9')} == set(wanted)
    for addr, op in wanted.items():
        # The old image is identical except for one additional user function
        # before the 10-byte trailer and the function count increased by one.
        base = bytes.fromhex(old['c9'+addr])
        changed = bytes.fromhex(new['c9'+addr])
        method = bytes.fromhex('000000fe0000008000000002') + bytes((op, 238))
        k = next(i for i,pair in enumerate(zip(base,changed)) if pair[0]!=pair[1])
        assert base[k] in (0, 1) and changed[k] == base[k]+1 and base[k-1] == 0
        assert changed[k+1:] == base[k+1:-10] + method + base[-10:]
        assert rc.edition(new, addr) == rc.edition(old, addr) == 0
    assert {k[:2] for k in differs(old,new)} <= {'01','0a','0b','c9','ca','5f'}
    declared = {k: rc.balance(c.initial,k[2:]) for k in differs(old,c.initial)}
    assert all(k.startswith('0b') for k in declared)
    assert declared == dict(meta['funding'])
    assert differs(new, opening) == set(declared)
    assert all(c.initial[k] == opening[k] for k in declared)

    # A previous deployment can cold-load its receiver during setup.
    # Reconcile that difference separately from the focal payer's charges.
    extra = sum(v[1] for v in staged['gas']) - sum(v[1] for v in setup['gas'])
    assert extra == meta['setup_gas_delta']
    changed_balances = {k[2:] for k in differs(c.initial,opening) if k.startswith('0b')}
    assert len(changed_balances) == int(extra != 0)
    terminal = rc.close(result)
    for owner in changed_balances:
        assert owner not in {q[1] for q in qs} | {c.p, c.miner}
        assert rc.balance(c.initial,owner) - rc.balance(opening,owner) == 500*extra
        assert rc.balance(c.end,owner) - rc.balance(terminal,owner) == 500*extra
    changed_slots = differs(terminal,c.end)
    assert not any(k.startswith(('cd','ce','11')) for k in changed_slots)
    assert {k[2:] for k in changed_slots if k.startswith('0b')} <= changed_balances | {c.p}
    charged = sum(v[1] for v in result.get('gas',[])) - sum(v[1] for v in c.final.get('gas',[]))
    assert c.bal(c.p) - rc.balance(terminal,c.p) == 500*charged
    if c.ok:
        transfers = []
        votes,_ = rc.publication(result,c.p,transfers)
        assert transfers == c.transfers and [v[2] for v in votes] == c.ballots
    return charged


def trace_info(trace, block):
    if trace['error'] is not None:
        assert trace['error'] in block['error']
    else:
        assert sum(trace['cost']) == block['gas'][1][0]
    seq = [v[2] for v in trace['events']]
    assert sorted(set(seq)) == seq
    assert all(0 <= v[1] < len(trace['frames']) for v in trace['events'])


def values(trace, key):
    return [v[3] for v in trace['events'] if v[0] == key]


def intent(c, fresh, renewed, original, later):
    assert renewed['outcome'] == 'ACCEPT'
    linked(fresh, renewed)
    # Same payer, address list, actions, gas and fee. Fresh timestamp and signature.
    left, right = (bytes.fromhex(b['wire']) for b in (fresh, renewed))
    assert left[131] == right[131] == 3 and left[137:-99] == right[137:-99]
    assert left[132:137] != right[132:137] and left[-99:-2] != right[-99:-2]
    assert left[-2:] == right[-2:]
    trace_info(original, fresh)
    trace_info(later, renewed)
    assert dict(original, scope='renewed') == later
    assert original['scope'] == 'original'
    x = ['bytes','78']
    terms = {
        1: {'N55': 'U8(7)', 'N31': 'Bool(true)'},
        3: {'N60': 'U8(1)', 'N38': 'Nil'}, 5: {'N28': x},
        8: {'N38': 'U8(3)'}, 11: {'N33': 'U64(0)', 'N27': 'Bool(true)'},
        12: {'N55': 'U16(255)'}, 15: {'N46': 'Bool(true)'},
        16: {'N37': ['Nil',[['bytes','63']]]},
        17: {'GGET': 'Nil', 'MGET': 'U8(5)'}, 19: {'MGET': 'Nil'},
        22: {'MGET': 'Nil'}, 31: {'N28': x, 'N38': 'U8(7)'},
        32: {'N60': 'U8(7)', 'N26': 'Bool(true)'}, 33: {'N26':'Bool(true)'},
        37: {'N26': 'Bool(false)', 'N28':x},
    }
    for test,want in terms[c.n].items():
        assert values(later,test)[-1] == want
    if c.n == 19:
        assert values(later,'MGET') == ['U8(2)','U8(3)','Nil']
    if c.n == 33:
        assert len(later['frames']) == 2 and values(later,'N1') == ['Nil']
        assert values(later,'N21') == [['id',1],['id',2]]
        assert [v[4] for v in later['events'] if v[0]=='N1'] == [['id',1]]
    if c.n == 37:
        assert values(later,'N26') == ['Bool(true)','Bool(false)']
    assert fresh['gas'] == renewed['gas']
    return json.dumps(terms[c.n], separators=(',',':'))



def compare(c, here, alt, item, sibling, packets):
    target = f'CBK-{COMPARISONS[c.n]:03}'
    other = packets[target]
    same = here['publication']['before'] == other.final['publication']['before']
    assert item == dict(to=target, same_opening=same, original_tx=not same)
    assert same == (c.n not in {27,28,29,48})
    assert alt['wire'][178:] == (other.final if same else c.final)['wire'][178:]
    if c.n == 48:
        # The unwrapped comparison omits a selection, but must agree on the
        # final business state after the original callback deletes the slot.
        assert alt['publication']['opening'] == other.final['publication']['opening']
        assert alt['outcome'] == 'ACCEPT'
        def business(state):
            return {k:v for k,v in state.items() if k.startswith(('0b01','0b05','cd','ce'))}
        assert business(rc.close(alt)) == business(other.end)
        assert not any(k.startswith('cd') for k in rc.close(alt))
    else:
        assert projection(alt) == projection(other.final)
    assert sibling['scope'] == 'sibling'
    trace_info(sibling, alt)
    if c.n == 3:
        # The extra two Main entries and one lock are bound by the original
        # signed test's frame checks. This archive also exports the sibling frames.
        more = rc.numbers(c.cost)
        original = rc.numbers(other.cost)
        assert [x-y for x,y in zip(more,original,strict=True)] == [2,1,0,0,1,2]
        assert sibling['frames'].count(0) == original[0]
        assert len(sibling['frames']) == sum(original[:4])
        assert c.local[0][3] - sibling['cost'][3] == 80
        assert rc.slots(c.end,c.a(2)) == rc.slots(other.end,c.a(2))
        for a in [c.a(), c.a(2), *rc.scripts(c)]:
            assert c.bal(a) == other.bal(a)
    elif c.n in (11, 15):
        assert {c.state(4)['d'][1], rc.slots(other.end, c.a(4))['d'][1]} == {22,32}
    elif c.n == 27:
        assert 'IntentNotFound' in here['error'] and 'IntentMissingKey' in alt['error']
    elif c.n == 28:
        assert rc.slots(rc.close(alt), c.a())['x'] == (2, 9)
        assert len(values(sibling, 'N24')) == 2
    elif c.n in (29, 39):
        if c.n == 39:
            assert list(c.local[0][:3]) == sibling['cost'][:3]
            assert c.local[0][3] == sibling['cost'][3]+40
        else:
            assert len(values(sibling,'N24')) == 1
        for addr in [c.a(), c.a(2)]:
            assert rc.slots(c.end, addr) == rc.slots(rc.close(alt), addr)
    elif c.n == 34:
        assert c.state(2)['z'] == (2, 7) and rc.slots(rc.close(alt), c.a(2))['z'] == (2, 8)
    elif c.n == 50:
        assert 'StorageKeyExists' in here['error'] and 'duplicate deferred cleanup' in alt['error']
    elif c.n == 55:
        assert rc.slots(rc.close(alt), c.a(2)) == {'d':(2, 1)}
        assert rc.balance(rc.close(alt), c.a(2)) == 2*HAC


def audit(c, line, number, packet, packets, setups, counts):
    assert packet['id'] == 'RNEXT.'+c.key and packet['level'] == 'BLOCK' and packet['status'] == 'MATCH'
    bs = packet['blocks']
    for b in bs:
        block(b, counts, full=True)
    notes = [(label, json.loads(value)) for label,value in (note.split(' ',1) for note in packet['notes'])]
    kinds = Counter(label for label,_ in notes)
    counts.update(kinds)
    focus = bs[0]
    assert notes[0] == ('FOCUS', dict(id=c.key, pos=c.offsets[-1], hash=focus['hash'], next=c.row['next']))
    assert projection(focus) == projection(c.final)
    exact, with_view, negative, points = 0, 0, 0, 0
    ordinal = 1
    sibling = details = '-'
    delta = setup_delta = 0
    if c.topic == 'INT':
        assert [label for label,_ in notes] == ['FOCUS','TRACE','TRACE'] and len(bs)==2
        details = intent(c,focus,bs[1],notes[1][1],notes[2][1])
        counts['fresh'] += 1
        category = 'same-transaction'
    else:
        queries = plan(c)
        first = [x for x in queries if x[0] not in ('status','storage')]
        added = queries[len(first):]
        assert first == queries[:len(first)]
        category = 'exact'
        queue = iter(notes[1:])

        def take(what):
            name, data = next(queue)
            assert name == what, (what,name)
            return data

        for wrong in [None,*range(len(first))]:
            guard(c,focus,bs[ordinal],take('GUARD'),first,'exact',wrong)
            ordinal += 1
        exact = len(first)
        negative = len(first)
        if added:
            category = 'separate-view'
            guard(c,focus,bs[ordinal],take('GUARD'),added[:1],'missing-export',None)
            ordinal += 1
            meta = take('VIEWS')
            joined = bs[ordinal+1]
            delta = augmented(c, setups[meta['setup']], bs[ordinal], joined, meta, queries)
            setup_delta = meta['setup_gas_delta']
            ordinal += 2
            for wrong in [None,*range(len(first),len(queries))]:
                guard(c,joined,bs[ordinal],take('GUARD'),queries,'with-view',wrong)
                ordinal += 1
            with_view = len(added)
            negative += len(added)
        details = json.dumps(queries,separators=(',',':'))
        if c.topic == 'CBK':
            if c.n in (2,3,4,8):
                report = take('TRACE')
                assert report['scope'] == 'increment'
                trial = bs[ordinal]
                linked(focus,trial)
                assert trial['outcome'] == 'ACCEPT'
                trace_info(report,trial)
                prev = rc.slots(c.end, c.a(2)).get('k')
                assert values(report,'SGET') == ['Nil' if prev is None else f'U8({prev[1]})']
                assert rc.slots(rc.close(trial), c.a(2)) == {'k': (2, 1 + (prev[1] if prev else 0))}
                assert rc.balance(rc.close(trial),c.a(2)) == c.bal(c.a(2))+HAC
                ordinal += 1
                points += 1
                counts['increment'] += 1
            if c.n in (18,24,27,28,29,39,40,44,46,47,48,49,50):
                report = take('TRACE')
                assert report['scope'] == 'original'
                trace_info(report, focus)
                if c.n in (18,24):
                    a,b = c.a(),c.a(2)
                    assert values(report,'NTENV') == ([a,b,a] if c.n==18 else [b,a,b])
                    assert values(report,'N26')[-3:] == (
                        ['Bool(false)','Bool(true)','Bool(true)'] if c.n==18 else
                        ['Bool(false)','Bool(false)','Bool(true)'])
                    assert values(report,'N28')[-1] == ['bytes','78']
                elif c.n == 29:
                    assert len(values(report,'N24')) == 2
                elif c.n == 40:
                    assert c.transfers[0].count((c.a(),c.a(2),1,5*HAC,14)) == 1
                elif c.n == 44:
                    gross, net = focus['gas'][1]
                    assert gross - net == 2111
                elif c.n in (47,49):
                    assert not any(key.startswith('cd') for key in c.end)
            if c.n in COMPARISONS:
                item = take('SIBLING')
                compare(c,focus,bs[ordinal],item,take('TRACE'),packets)
                ordinal += 1
                sibling = item['to']+('=opening' if item['same_opening'] else '=payload')
        assert not list(queue) and ordinal == len(bs)
    counts.update(positive_clauses=exact+with_view, exact_clauses=exact, added_clauses=with_view,
                  negative_literals=negative, adjusted_focal=int(delta!=0), adjusted_setup=int(setup_delta!=0))
    return dict(id=c.key, source_line=line, line=number, focal=c.offsets[-1],
                decision=focus['outcome'], scope=category, blocks=len(bs), exact_clauses=exact,
                existing_hook=points, added_view_clauses=with_view, false_controls=negative,
                setup_gas_delta=setup_delta, focal_gas_delta=delta, sibling=sibling,
                evidence=details)


def run(folder, out):
    rows = rc.catalog()
    expected = {k for k in rows if selected(k)}
    assert len(expected) == 195
    cases, lines, setups = {}, {}, {}
    include = expected | {'CBK-001','CBK-026'}
    for i, record, _ in journal(source(folder,'semantic_receivers'), only=include):
        k = record['id']
        assert k not in cases
        c = rc.Case(record, rows[k])
        rc.result(c,i)
        cases[k],lines[k] = c,i
        for b in record['blocks']:
            if b['height'] == H-1:
                setups[b['hash']] = b
    assert set(cases) == include
    counts, results = Counter(), {}
    for n, packet, _ in journal(source(folder,'semantic_receivers_next')):
        k = packet['id'].removeprefix('RNEXT.')
        assert k in expected and k not in results
        try:
            results[k] = audit(cases[k], lines[k], n, packet, cases, setups, counts)
        except Exception as error:
            raise ValueError((k,n)) from error
    assert set(results) == expected and counts['fresh']==15
    assert counts['reconstructed']==counts['blocks']
    tsv(out, (results[k] for k in rows if k in expected))
    print('Receiver postconditions', len(results), 'histories')
    print(dict(sorted(counts.items())))


if __name__ == '__main__':
    if len(sys.argv) != 3:
        raise SystemExit('usage: receivers_next.py JOURNALS OUT.tsv')
    run(Path(sys.argv[1]), Path(sys.argv[2]))
