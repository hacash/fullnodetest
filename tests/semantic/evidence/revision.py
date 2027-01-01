"""Independent plans and checks for revision, pricing and approval controls."""
from collections import Counter
from functools import lru_cache
from hashlib import sha256
import json
from pathlib import Path
import re
import sys

from contract_traces import C, P, ZHU, amount, close, editions, status
from journals import block, by_id, contracts, journal, source, tsv

MISSING = 'CallNotExist(321)'
DENY_J = 'Append return error code 1'
DENY_G = 'Change return error code 1'


@lru_cache(maxsize=1)
def space():
    return by_id('hvm/status-space')


def prepare(k, row):
    prefix, num = k.split('-')
    n = int(num)
    text, seq, pre = row['commit'], row['sequence'], row['pre']
    tasks = []

    def trial(owner, rev=0, mode='append', stop=MISSING, *, inspect=None, changes=None,
              issuer=False, suffix='', nonce=None):
        cells = []
        if not stop:
            for key, value in (inspect or {'k': None}).items():
                key = key if isinstance(key, int) else ord(key)
                if value in (None, '∅', '-'):
                    cells.append([key, 0, 0])
                elif isinstance(value, str) and value.startswith('U'):
                    width, v = re.fullmatch(r'U(\d+)\((\d+)\)', value).groups()
                    cells.append([key, {'8': 2, '16': 3, '64': 5}[width], int(v)])
                else:
                    cells.append([key, 2, int(value)])
        tasks.append(dict(id=k+suffix, primary=k, mode=mode, address=owner, next=int(rev)+1,
                          stop=stop, issuer=issuer, cells=cells, changes=changes or {}, nonce=nonce))

    def reuse(i):
        trial(C[i], -1, 'deploy', '', issuer=True, nonce=i)

    if prefix == 'CODE':
        if n <= 29 and n not in (6, 7) and row['decision'] == 'REJECT':
            reuse(1)
        elif n in (6, 7, 33, 37, 42, 43):
            trial(C[1], 2 if n == 42 else 0, 'append', '')
        elif n in (30, 31, 32, 34, 36, 39, 40, 41, 48):
            rev = int(n in (34, 36, 40, 41, 48))
            changes = {'k': 1} if n == 34 else {}
            trial(C[1], rev, 'change', DENY_G if n in (39, 40, 41) else '',
                  inspect={'k': changes.get('k')}, changes=changes)
        elif n == 35:
            trial(C[1], 1, 'append', '', inspect={'k': 2}, changes={'k': 2})
            trial(C[1], 1, 'change', DENY_G, suffix='.CHANGE')
        elif n == 38:
            trial(C[1], 0, 'append', DENY_J)
            trial(C[1], 0, 'change', '', suffix='.CHANGE')
        elif n in (44, 45, 46, 47):
            trial(C[4], 1, 'change', '')
        else:
            assert n < 52
            trial(C[1])
        if n in (34, 36):
            trial(C[1], 1, 'append', DENY_J, suffix='.APPEND')
        if n == 48:
            trial(C[4], 1, 'change', '', suffix='.LIBRARY')
    elif prefix == 'MAP':
        r = space()[row['observe'].split(',')[0]]
        remove = r['strategy'] == 'APPROVE'
        trial(C[3], r['A_rev'], 'change', '', issuer=True,
              inspect={'r': None if remove else r['r'], 'q': r['q'], 'd': r['d']},
              changes={'r': None} if remove else {})
    elif prefix == 'EVO':
        a, lib = map(int, re.search(r'A(\d+)/L(\d+)', text).groups())
        quote = re.search(r'quote=(miss|\d+)', text)[1]
        memo = re.search(r'\(k,a,m\)=\([^,]+,[^,]+,([^)]+)\)', text)[1]
        error = MISSING if quote == 'miss' else DENY_J if quote == '9' and pre.startswith('Strict') else ''
        trial(C[4], a, 'append', error, inspect={'k': 7, 'm': memo, 'a': quote},
              changes={} if error else {'a': int(quote)})
        lib_stop = DENY_G if lib and pre.startswith('Sealed') else ''
        trial(C[3], lib, 'change', lib_stop, inspect={'k': 5}, suffix='.LIBRARY')
    elif prefix == 'PRV':
        a, lib = map(int, re.search(r'A/L r(\d+)/(\d+)', text).groups())
        _, t, v, d = re.search(r'A\(u,t,v,d\)=\(([^)]+)\)', text)[1].split(',')
        parents, sources = re.search(r'inherits ([RQ]{2}), rates (\w+)', pre).groups()
        providers = [r for r in parents if sources in (r, 'both')]
        quote = (1 if lib == 0 else 4 if a else {'Q': 3, 'R': 2}[providers[0]] if providers else 0)
        trial(C[4], a, 'append', '' if quote else MISSING,
              inspect={'u': 10+quote, 't': t, 'v': v, 'd': d},
              changes={'u': 10+quote} if quote else {})
        trial(C[1], lib, 'change', '', inspect={'v': 71}, suffix='.LIBRARY')
    elif prefix == 'FUS':
        trial(C[1], re.search(r'L r(\d+)', text)[1], 'change', '', inspect={'k': 72})
    elif prefix == 'RCL':
        trial(C[1], int('-new-' in pre), 'change', '', inspect={1: None})
    elif prefix in ('EDT', 'HND'):
        rev, q, d, _ = map(int, re.search(r'X(\d+)\.Q(\d+)\.D(\d+)\.G(\d+)', text).groups())
        if prefix == 'EDT':
            changed = int(re.search(r'\.q=(\d+)', row['next'])[1]) + 1
        else:
            new = rev and pre.split(',')[1].strip() != 'ADD'
            p = int(re.search(r'P=(\d+)', text)[1])
            low, high = (40_000_000, 700_000_000) if new else (600_000_000, 1_200_000_000)
            changed = 4 + int(p >= low) + int(p >= high)
        trial(C[2], rev, 'append', '', inspect={1: q, 2: d, 3: changed}, changes={'\x03': changed})
    elif prefix == 'UPR':
        form, count, hold = re.search(r'(A[0CJ]) \(k,h,m\)=\((\d+),(\d+),', text).groups()
        remaining = int(count)-int(hold)
        trial(C[2], int(form != 'A0'), 'append', DENY_J if form == 'AC' else '', issuer=True,
              inspect={'k': remaining, 'h': 0, 'm': remaining},
              changes={} if form == 'AC' else {'k': remaining, 'h': 0, 'm': remaining})
    elif prefix == 'LNK':
        if n <= 2:
            reuse(5)
        else:
            kept = seq if row['decision'] == 'ACCEPT' else seq.rpartition(' // ')[0]
            calls = re.findall(r'U\(A,([^)]+)\)', kept)
            tag = 1
            for op in calls:
                if 'b' in op.split('+'):
                    tag = 2
                if 'c' in op.split('+'):
                    tag = 3
            trial(C[5], len(calls), 'append', DENY_J if n in (7, 15) else '',
                  inspect={'s': 52 if n == 12 else 51, 'j': tag},
                  changes={} if n in (7, 15) else {'j': tag})
    elif prefix == 'CALL':
        trial(C[5])
    elif prefix in ('DBL', 'RDR', 'RQA', 'ALS') or prefix == 'XIT' and n >= 35:
        trial(C[2])
    elif prefix == 'CLM':
        trial(C[1])
    elif prefix == 'RNT':
        trial(C[4])
    elif prefix == 'NUM':
        trial('01f58e48992e5a5c3929af064bb874500d40e1f9a8')
    elif prefix == 'ENV' and (n == 13 or n >= 32):
        trial(C[1 if n == 13 else 3])
    elif prefix == 'ENT':
        if text.endswith('Deployments 1'):
            trial(C[1])
        else:
            assert text.endswith('Deployments 0')
            reuse(1)
    elif prefix == 'IR' and 22 <= n <= 28:
        trial(C[2])
    elif k == 'IR-029':
        reuse(2)
    elif k == 'IR-030':
        reuse(1)
    elif prefix == 'IR' and n in (31,32,33,36):
        trial(C[1])
    return tasks


def plans(folder):
    topics = set(contracts.TOPICS.split())
    rows = {k: r for k, r in by_id('catalog/cases').items() if k.split('-')[0] in topics}
    seen = set()
    for line, r, raw in journal(source(folder, 'semantic_contracts'), only=rows):
        k = r['id']
        assert k not in seen
        seen.add(k)
        b = r['blocks']
        chosen = contracts.focal(k, b)
        if not chosen:
            continue
        candidate, = chosen
        for metadata in prepare(k, rows[k]):
            metadata.update(position=next(i for i, v in enumerate(b) if v is candidate),
                            hash=candidate['hash'], original_status=r['status'])
            yield dict(meta=metadata, source=candidate), line, sha256(raw).hexdigest()
    assert seen == set(rows)


def plan(folder, out):
    out.parent.mkdir(parents=True, exist_ok=True)
    records = Counter()
    with out.open('w', encoding='utf8') as f:
        for obj, _, _ in plans(folder):
            records[obj['meta']['mode']] += 1
            print(json.dumps(obj, separators=(',', ':'), ensure_ascii=False), file=f)
    print('planned', records)


AUDITOR = '00a7539635f737cb54c8ac7dc5a65a9efe4a8fce8e'
GETTER = bytes.fromhex('000000f5000000800000000297ee')
DENIAL = bytes.fromhex('010000000000022aee')
DEPLOYED = bytes(12)+b'\x01'+DENIAL+b'\0\1'+GETTER+bytes(10)
WRONG = 'ThrowAbort(652): VM return failed: nil'


def split_image(data):
    """Read the exact hook and function slices, preserving every ABI byte."""
    from accounting import Reader
    r = Reader(data)
    r.take(10)
    for _ in range(2):
        r.take(21*r.number(1))
    preamble = data[:r.p]
    hooks = []
    for _ in range(r.number(1)):
        start = r.p
        r.take(5)
        r.take(r.number(2))
        hooks.append(data[start:r.p])
    functions = []
    for _ in range(r.number(2)):
        start = r.p
        r.take(8)
        r.take(((r.number(1) & 15)+1)//2)
        r.take(1)
        r.take(r.number(2))
        functions.append(data[start:r.p])
    assert r.take(10) == bytes(10)
    r.finished()
    return preamble, hooks, functions


def updated(prior, revision, change):
    prefix, hooks, funcs = split_image(prior)
    assert not any(v[:4] == GETTER[:4] for v in funcs)
    if change:
        assert sum(h[0] == 1 for h in hooks) == 1
        hooks = [DENIAL if h[0] == 1 else h for h in hooks]
    header = prefix[:1]+revision.to_bytes(2, 'big')+prefix[3:]
    funcs.append(GETTER)
    return header+bytes([len(hooks)])+b''.join(hooks)+len(funcs).to_bytes(2, 'big')+b''.join(funcs)+bytes(10)


def update(address, revision, change, low=False):
    edit = revision.to_bytes(2, 'big')+bytes(4)
    edit += b'\1'+DENIAL if change else b'\0'
    edit += b'\0\1'+GETTER+b'\0\0'
    assert len(edit) == (34 if change else 25)
    cost = 'f00101' if low else 'f70111' if change else 'f6017d'
    payload = bytes.fromhex('0029'+cost+address)+bytes(2)+edit
    return payload, 1 if low else len(edit)*5_000_000


def deployment(nonce):
    assert len(DEPLOYED) == 48
    return (bytes.fromhex('0028f70138')+nonce.to_bytes(4, 'big')+bytes(6)+DEPLOYED,
            (len(DEPLOYED)+64)*5_000_000)


def get_status(cells, wrong):
    code = bytearray()
    for pos, (key, ty, n) in enumerate(cells):
        flip = int(wrong and pos+1 == len(cells))
        code.extend((0x20, key, 0x15, 1, 0, 0, 0, 245))
        if ty == 0:
            code.extend((0x38, 0xa8 if flip else 0xfe, 0xeb))
            continue
        code.extend((0x40, 0x3b, ty, 0xeb))
        x = n^flip
        if ty == 2:
            code.extend((0x20, x))
        elif ty == 3:
            code.extend((0x21, x>>8, x%256))
        else:
            assert ty == 5
            code.extend((0x22, 8))
            code.extend(x.to_bytes(8, 'big'))
            code.append(0x33)
        code.extend((0xa2, 0xeb))
    code.append(0xef)
    return bytes.fromhex('002c00000000')+len(code).to_bytes(2, 'big')+code, 0


def stages(m):
    next_rev = m['next']
    address = m['address']
    change = m['mode'] != 'append'
    if m['mode'] == 'deploy':
        yield 'absent', 0, update(address, 1, True), 'does not exist'
        yield 'reuse', 1, deployment(m['nonce']), ''
        yield 'collision', 2, deployment(m['nonce']), 'already exists'
    else:
        for stage, nr in (('stale', next_rev-1), ('skip', next_rev+1)):
            reason = f'contract revision mismatch: requested new_revision {nr} but next revision must be {next_rev}'
            yield stage, 0, update(address, nr, change), reason
        yield 'one_zhu', 0, update(address, next_rev, change, True), 'below the storage fee minimum'
        yield 'full', 0, update(address, next_rev, change), m['stop']
        if m['stop']:
            return
    yield 'read', 3, get_status(m['cells'], False), ''
    yield 'wrong', 3, get_status(m['cells'], True), WRONG
    if change:
        yield 'new_authorizer', 0, update(address, next_rev+1, True), DENY_G


def reobserve(k, i, m, b, run, action, parent, serial):
    import witnesses

    signer = P if m['issuer'] else AUDITOR
    wire = bytes.fromhex(b['wire'])
    assert run['signer'] == signer and run['action'] == action.hex(), (run['action'], action.hex())
    assert wire[11:43].hex() == parent
    assert wire[89:131] == bytes.fromhex('00'+AUDITOR+'f80108')+bytes(17)
    time = 1_700_000_000
    prefix = bytes([3])+(time-500+serial).to_bytes(5, 'big')
    prefix += bytes.fromhex('16'+signer+m['address']+'f401010001')
    assert wire[131:-99] == prefix+action+bytes.fromhex('0001')
    assert wire[-99] in (2, 3) and wire[-2:] == bytes((57, 0))
    txs = [dict(tx=0, id=run['coinbase'], length=42, start=89, main=AUDITOR, kind=0,
                reward='f80108', fee='', gas_tier=0, addresses=[AUDITOR],
                required=[], supplied=[], actions=[]),
           dict(tx=1, id=run['txid'], length=len(wire)-131, start=131, main=signer, kind=3,
                reward=None, fee='f40101', gas_tier=57, addresses=[signer, m['address']],
                required=[signer], supplied=[signer], actions=[action.hex()])]
    packet = dict(input=dict(txs=txs, time=time, parent_hash=parent, hash=b['hash'], height=b['height']),
                  events=run['events'], outcome=b['outcome'])
    tabs = {name: [] for name in ('transactions', 'events', 'balances', 'writes', 'checkpoints')}
    consume = {name: lambda *x, table=name: tabs[table].append(x[3:]) for name in tabs}
    stats = witnesses.observe(k, i, b, packet, consume)
    assert stats['attempts'] == 2 and not stats['fault']
    return tabs


def check_output(m, before, child):
    address = m['address']
    changes = (before.keys() | child.keys())
    changes = {key for key in changes if before.get(key) != child.get(key)}
    releases = {key for key in changes if key.startswith(('c9', 'ca', 'cd', 'ce'))}
    predicted = DEPLOYED if m['mode'] == 'deploy' else updated(
        bytes.fromhex(before['c9'+address]), m['next'], m['mode'] == 'change')
    assert child['c9'+address] == predicted.hex()
    assert editions(child)[address] == m['next']
    old = status(before.get('ce'+address))
    expected = dict(old)
    for key, value in m['changes'].items():
        if value is None:
            expected.pop(key.encode().hex(), None)
        else:
            expected[key.encode().hex()] = f'U8({value})'
    assert status(child.get('ce'+address)) == expected, (expected, status(child.get('ce'+address)))
    assert releases == {'c9'+address, 'ca'+address} | ({'ce'+address} if old != expected else set())
    return sum(old.get(key) != expected.get(key) for key in old.keys() | expected.keys())


def validate(obj, rec):
    m = obj['meta']
    k, address = m['id'], m['address']
    assert rec['id'] == 'REVISION.'+k and rec['status'] == 'MATCH'
    assert rec['notes'][0].startswith('REVISION ') and json.loads(rec['notes'][0][9:]) == m
    src = obj['source']
    stats = Counter()
    block(src, stats, full=True)
    old = close(src)
    present = m['mode'] != 'deploy'
    if present:
        assert editions(old)[address]+1 == m['next']
    else:
        assert address not in editions(old)
    base = (old, src['hash'] if src['outcome'] == 'ACCEPT' else src['wire'][22:86],
            src['height'] + (src['outcome'] == 'ACCEPT'))
    release = None
    paid = touched = 0
    inherited, reader, changed = '', 0, 0
    times, outcomes, hashes = [], [], []
    for i, ((stage, serial, (action, cost), reason), b, msg) in enumerate(
            zip(stages(m), rec['blocks'], rec['notes'][1:], strict=True)):
        assert msg.startswith('STEP ')
        run = json.loads(msg[5:])
        assert run['stage'] == stage and b['outcome'] == ('REJECT' if reason else 'ACCEPT')
        block(b, stats, full=True)
        before, parent, height = release if stage in ('collision', 'read', 'wrong', 'new_authorizer') else base
        assert dict(b['publication']['opening']) == before and b['height'] == height
        tabs = reobserve(k, i, m, b, run, action, parent, serial)
        frames = run['frames']
        times.append(stage)
        outcomes.append(b['outcome'][0])
        hashes.append(b['hash'])
        tx_writes = [w for w in tabs['writes'] if w[0] == 1]
        # Escrow precedes every attempted operation. Full and replacement
        # authorizations observe the protocol burn even on rollback.
        escrow = 500 * (138 * 107**57 // 100**57)
        debits = [-escrow]
        if stage in ('full', 'reuse', 'new_authorizer'):
            debits.append(-cost)
        if not reason:
            debits += [escrow-500*sum(run['cost']), -10_000]
        assert [(x[2], x[3], x[5], x[7]) for x in tabs['balances'] if x[0] == 1] == [
            (run['signer'], 'HAC', delta*ZHU, 'reverted' if reason else 'frozen')
            for delta in debits if delta]
        reads = [q[1] for q in run['events'] if q[0] == 'read']
        assert 'c9'+address in reads
        if reason:
            assert reason in run['error'] and run['error'] in b['error'].replace('\\"', '"')
            assert run['events'][-1] == ['undo', 0, True]
            assert all(w[9] == 'reverted' for w in tx_writes)
        else:
            gross = sum(run['cost'])
            assert run['error'] is None and b['gas'] == [[0, 0], [gross, gross]]
            end = close(b)
            signer = run['signer']
            expected = amount(before, signer)//ZHU - cost - 500*gross - 10_000
            if signer == AUDITOR:
                expected += 800_010_000
            assert amount(end, signer) == expected*ZHU
            if stage in ('full', 'reuse'):
                release = (end, b['hash'], height+1)
                touched = check_output(m, before, end)
                paid = cost
        if stage in ('stale', 'skip', 'one_zhu', 'collision', 'absent'):
            if stage == 'one_zhu':
                length, low, price = ((25, '125:243', '125:246') if m['mode'] == 'append'
                                      else (34, '17:244', '17:247'))
                assert run['error'] == (
                    f'protocol fee 1:240 is below the storage fee minimum: at least {low} '
                    f'at the current 10-period discount, or {price} at full price (bytes={length})')
            assert run['cost'] == [0]*4 and not frames
            assert not any(w[4].startswith(('ca', 'c9', 'ce', 'cd')) for w in tx_writes)
            continue
        if stage in ('full', 'new_authorizer'):
            # Operation 41 has already priced and booked the full protocol
            # burn on the provisional ledger when the authorization starts.
            assert sum(w[4] == '01' for w in tx_writes) >= 2
            assert 'ca'+address in reads
            _, hooks, _ = split_image(bytes.fromhex(before['c9'+address]))
            sig = 2 if m['mode'] == 'append' else 1
            active = [h for h in hooks if h[0] == sig]
            if not active:
                assert not frames and 'abst call Append not found' in run['error']
                inherited = 'missing'
            else:
                assert len(active) == 1 and frames[0]['code'] == active[0][7:].hex()
                if stage == 'full':
                    inherited = 'Change' if sig == 1 else 'Append'
                    result = frames[0]['result']
                    if reason == MISSING:
                        assert result == 'None'
                    elif reason in (DENY_G, DENY_J):
                        assert result == 'Some(Bool(true))'
                    else:
                        assert not reason and result in ('Some(Bool(false))', 'Some(Nil)')
                else:
                    assert active[0] == DENIAL and frames[0]['result'] == 'Some(Bool(true))'
            continue
        if stage == 'reuse':
            assert not frames
            continue
        assert stage in ('read', 'wrong') and 'ce'+address in reads
        assert frames[0]['code'] == action[8:].hex()
        assert frames[0]['pc'] == len(action)-8-(stage == 'wrong')
        assert frames[0]['result'] == ('None' if reason else 'Some(Nil)')
        values = status(before.get('ce'+address))
        prev = status(old.get('ce'+address))
        for (key, tag, n), frame in zip(m['cells'], frames[1:], strict=True):
            value = 'Nil' if not tag else f'U{8 << (tag-2)}({n})'
            assert values.get(f'{key:02x}', 'Nil') == value
            assert frame == dict(pc=2, code='97ee', result='Some('+value+')')
            if not reason:
                reader += 1
                changed += int(prev.get(f'{key:02x}', 'Nil') != value)
        assert not any(w[4].startswith(('ce', 'c9', 'ca', 'cd')) for w in tx_writes)
    assert len(set(hashes)) == len(hashes)
    return dict(target=address, mode=m['mode'], next_revision=m['next'], authorizer=inherited,
                verdict=m['stop'] or 'APPROVED', burn_zhu=paid, edited_cells=touched,
                read_cells=reader, changed_read_cells=changed, stages=','.join(times),
                results=''.join(outcomes), hashes=','.join(hashes))


def check(folder, out):
    expected = {}
    for obj, idx, digest in plans(folder):
        k = obj['meta']['id']
        assert k not in expected
        expected[k] = (obj, idx, digest)
    assert len(expected) == 1589
    results = {}
    for index, r, raw in journal(source(folder, 'semantic_revision')):
        k = r['id'].removeprefix('REVISION.')
        assert k not in results
        obj, line, digest = expected[k]
        m = obj['meta']
        try:
            fields = validate(obj, r)
        except Exception as exc:
            raise RuntimeError((r['id'], index)) from exc
        results[k] = dict(id=r['id'], primary=m['primary'], source_status=m['original_status'],
                          source_block=m['position'], source_hash=m['hash'],
                          source_outcome=obj['source']['outcome'], source_line=line,
                          source_sha256=digest, revision_line=index,
                          revision_sha256=sha256(raw).hexdigest(), **fields)
    assert results.keys() == expected.keys(), (len(expected), len(results))
    rows = [results[k] for k in sorted(results)]
    tsv(out, rows)
    print('groups', len(rows), 'primaries', len({r['primary'] for r in rows}),
          'candidates', Counter(ch for r in rows for ch in r['results']))
    print('modes', Counter(r['mode'] for r in rows),
          'verdicts', Counter(r['verdict'] for r in rows))
    print('authorizers', Counter(r['authorizer'] or 'deployed' for r in rows))
    print('cells', {name: sum(r[name] for r in rows) for name in (
        'edited_cells', 'read_cells', 'changed_read_cells')})


if __name__ == '__main__':
    if len(sys.argv) != 4 or sys.argv[1] not in ('plan', 'check'):
        sys.exit('usage: revision.py (plan|check) JOURNALS PATH')
    (plan if sys.argv[1] == 'plan' else check)(Path(sys.argv[2]), Path(sys.argv[3]))
