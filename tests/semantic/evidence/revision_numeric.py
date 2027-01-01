"""Counterfactual signed NUM continuations and private arithmetic checks."""
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import sys

from contract_traces import P, ZHU, amount, close, status
from journals import block, by_id, journal, source, tsv
from revision import split_image, WRONG

A = P
B = '00a5171ae0c82270617efcd22b023a83efb79f429c'
C = '01f58e48992e5a5c3929af064bb874500d40e1f9a8'
ISSUER = '009fe468635735d33bcae6d44849bdd01fe6a31bb5'
DEPLOYER_MINER = '00c444c69e7f8b8aabd3e91e2af43399b105085e2d'
PAYMENT_MINER = '00d3cc20a5d6645a6192c13afef501d37874c3b66f'
L, W = 1 << 127, 1 << 64
M = 2*L-1
# Post-payment vectors in slot order. Tuples give explicit widths. A bare
# integer is a byte. Boolean status and Boolean data remain distinct.
VECTORS = [
    [(16, 256), True, (32, 1)], [(16, 256)], [255, 255], [(16, 256)],
    [2, (16, 385), 1], [64], [(16, 256), (32, 0xf80107), 0], [77],
    [True, True], [(128, i) for i in (6, 2, M)], [(64, 1)], [2, 3, 3, 2, 4, 3],
    [3, 3], [(128, i) for i in (M-2, M-1, M)], [(16, i) for i in (0, 250, 260)],
    [(16, 250), (16, 260), 255, (16, 261), (16, 0)],
    [(128, M), 11, 10, 10], [12, 13, 12, 14, 15, 8, 7],
    [(128, i) for i in (M-1, M, 0, 1, 0)], [(128, L-1), (128, L), 9, 10],
    [0], [254], [(16, 256), (128, W+7)], [(128, i) for i in (2, 3, 1, 2, W)],
    [(128, M-2), (128, M-1), 9, 8], [7], [True, False, False, True, True],
    [None], [None], [True, False, False], [53, (64, 10), 10], [10],
]

# The third positive recipe uses a zero addend. Its overflow sibling uses 1.
ANSWERS = [
    (16, 511), (16, 256), 255, (16, 256), 1, 64, (32, 0xf80107-256), 77,
    True, (128, 1), (64, 1), 1, True, (128, 2), (16, 260), (16, 10),
    True, 1, True, True, 0, 254, (128, 7), (128, 2), True, 7, False,
    True, True, True, 2, 10,
]
FIXES = {2, 4, 6, 8, 9, 11, 13, 15, 21, 22, 26, 29, 32}


def tagged(v):
    if v is None:
        return [0, '0']
    if isinstance(v, bool):
        return [1, str(int(v))]
    bits, n = v if isinstance(v, tuple) else (8, v)
    assert 0 <= n < 2**bits
    return [{8:2, 16:3, 32:4, 64:5, 128:6}[bits], str(n)]


def plans(folder):
    rows = by_id('topics/NUM')
    seen = set()
    for index, r, raw in journal(source(folder, 'semantic_contracts'), only=rows):
        k = r['id']
        assert k not in seen and r['status'] == 'MATCH'
        seen.add(k)
        n = int(k[-3:])
        setup, payment = r['blocks'][:2]
        assert setup['height'] == 899999 and payment['height'] == 900000
        assert payment['outcome'] == rows[k]['decision'] == ('REJECT' if n in FIXES else 'ACCEPT')
        cells = [None if n in (28, 29) else 1]+VECTORS[n-1]
        meta = dict(id=k, n=n, cells=[tagged(x) for x in cells], answer=tagged(ANSWERS[n-1]),
                    source_hash=setup['hash'], payment_hash=payment['hash'], next=rows[k]['next'])
        yield dict(meta=meta, setup=setup, payment=payment), index, sha256(raw).hexdigest()
    assert seen == rows.keys() and len(rows) == len(VECTORS) == len(ANSWERS) == 32


def plan(folder, out):
    out.parent.mkdir(parents=True, exist_ok=True)
    with out.open('w', encoding='utf8') as stream:
        for obj, _, _ in plans(folder):
            print(json.dumps(obj, separators=(',', ':'), ensure_ascii=False), file=stream)
    print('planned 32 numeric histories')


def literal(item, flip=False):
    tag, x = item
    v = int(x)^int(flip)
    if tag == 1:
        return bytes((0x2a if v else 0x2b,))
    if tag == 2:
        return bytes((0x20, v))
    assert 3 <= tag <= 6
    width = 1 << (tag-2)
    return bytes((0x22, width))+v.to_bytes(width, 'big')+bytes((0x2e+tag,))


def shown(item):
    tag, x = item
    if tag == 0:
        return 'Nil'
    if tag == 1:
        return ('Bool(false)', 'Bool(true)')[int(x)]
    return f'U{8 << (tag-2)}({x})'


def revised_image(setup, n):
    from accounting import Reader
    raw = bytes.fromhex(setup['wire'])
    assert raw[163:165] == bytes.fromhex('0028')
    r = Reader(raw[165:-101])
    price = r.amount()
    assert r.take(10) == bytes.fromhex('00000001000000000000')
    image = r.b[r.p:]
    assert price == (len(image)+64)*5_000_000*ZHU
    assert close(setup)['c9'+C] == image.hex()
    head, hooks, functions = split_image(image)
    assert head == bytes(12) and len(hooks) == 1
    assert hooks[0][0] == 65 and functions[-1][:4] == bytes.fromhex('0000000f')
    # Match old operands too. Keep all unaffected ABI and method bytes.
    changes = {
        2: [(1,'20ff2001b0','20ff2202000131b0')],
        6: [(1,'20812210'+(W+1).to_bytes(16,'big').hex()+'34ab',
               '20812210'+(1).to_bytes(16,'big').hex()+'34ab')],
        8: [(1,'200b80264a2ace01','200b80264a2a30ce01')],
        9: [(2,'802001a2','80302001a2')],
        11: [(1,'20012208000000010000000033b5','2001220800000000ffffffff33b5')],
        13: [(1,'20052002cf04','20062002cf04'), (2,'20052002cf00','20062002cf00')],
        15: [(1,'80264a200acf0a','80264a2202000a31cf0a'),
             (2,'20fb200acf07','20fb2202000a31cf07'),
             (3,'20fb200acf08','20fb2202000a31cf08')],
        21: [(1,'200080264a80264ace14','200080264a2008ce14')],
        22: [(1,'20fa220800000000000000033322040000000232ce16',
               '20fa220800000000000000023322040000000232ce16')],
        26: [(1,'80264a200080264a2000cd13','80264a200180264a2000cd13')],
        32: [(1,'200020002000ca00','20002000200aca00')],
    }
    assert set(changes) | {4, 29} == FIXES
    if n == 4:
        assert functions[0][8:10] == bytes.fromhex('2180')
        functions[0] = functions[0][:8]+bytes.fromhex('31')+functions[0][9:]
    if n == 29:
        assert hooks[0].endswith(bytes.fromhex('259730ee'))
        body = hooks[0][7:-2]+bytes([0xee])
        hooks[0] = hooks[0][:5]+len(body).to_bytes(2, 'big')+body
    for slot, prior, target in changes.get(n, []):
        f = functions[slot-1]
        assert f[:4] == slot.to_bytes(4, 'big')
        assert f[13:] == bytes.fromhex('7f017c00'+prior+'ee')
        body = bytes.fromhex('7f017c00'+target+'ee')
        functions[slot-1] = f[:11]+len(body).to_bytes(2,'big')+body
    functions.append(bytes.fromhex('00000010000000800000000297ee'))
    return head+b'\x01'+hooks[0]+len(functions).to_bytes(2,'big')+b''.join(functions)+bytes(10)


def deploy(image):
    cost = (len(image)+64)*5_000_000
    unit, number = 240, cost
    while number % 10 == 0:
        number //= 10
        unit += 1
    digits = number.to_bytes((number.bit_length()+7)//8, 'big')
    fee = bytes((unit, len(digits)))+digits
    return bytes.fromhex('0028')+fee+bytes.fromhex('00000001000000000000')+image, cost


def program(m, stage):
    n = m['n']
    code = bytearray()
    reads = []

    def fetch(index):
        key = index or 112
        code.extend((0x20, key, 0x15, 1, 0, 0, 0, 16))
        reads.append((key, shown(m['cells'][index])))

    def compare(item, error=''):
        tag = item[0]
        if not tag:
            assert not error
            code.extend((0x38, 0xeb))
            return
        actual = tag if error != 'type' else 2 if tag == 1 else 1
        code.extend((0x40, 0x3b, actual, 0xeb))
        after_type = len(code)
        code.extend(literal(item, error == 'wrong'))
        code.extend((0xa2, 0xeb))
        return after_type

    for index, value in enumerate(m['cells']):
        fetch(index)
        compare(value)

    # Integer entries fetch Ki. Hex strings are literal bytecode.
    recipes = [
        [1,'20ffb0'], [1], [1,'2001b0' if stage == 'overflow' else '2000b0'],
        [1], [1,'2001ab'], [1], [2,1,'b1'], [1], [2], [1,2,'2007c0'],
        [1], [3,4,'b1'], [1,2,'a2'], [3,1,'b1'], [3], [2,1,'b1'],
        [2,3,'b12001a2',3,4,'a2a0'], [6,7,'b1'], [2,1,'b1',4,'a2'],
        [2,1,'b1',4,3,'b1a2'], [1], [1], [2,'2210'+W.to_bytes(16,'big').hex()+'34b1'],
        [2,3,'b1'], [2,1,'b1',3,4,'b1a2'], [1], [5,'a8'], [1,'38'], [1,'38'],
        [3,'38a8'], [1,'2033b1'], [1],
    ]
    for item in recipes[n-1]:
        if isinstance(item, int):
            fetch(item)
        else:
            code.extend(bytes.fromhex(item))
    formula_end = len(code)
    type_end = compare(m['answer'], stage)
    code.append(0xef)
    stop = {'read': len(code), 'type': type_end, 'wrong': len(code)-1, 'overflow': formula_end}
    action = bytes.fromhex('002c00000000')+len(code).to_bytes(2,'big')+code
    return action, stop[stage], reads


def observed(k, index, b, run, action, parent, cost=0, credit=0):
    import witnesses

    stage = run['stage']
    wire = bytes.fromhex(b['wire'])
    time = 1_700_000_000
    setup = stage == 'deploy'
    signer, miner = (ISSUER, DEPLOYER_MINER) if setup else (A, PAYMENT_MINER)
    assert wire[11:43].hex() == parent and run['signer'] == signer
    assert wire[89:131] == bytes.fromhex('00'+miner+'f80108')+bytes(17)
    stamp = time-(2000 if setup else 177 if stage == 'payment' else 176)
    addresses = ISSUER if setup else '16'+A+C
    prefix = bytes([3])+stamp.to_bytes(5,'big')+bytes.fromhex(addresses+'f401010001')
    assert run['action'] == action.hex()
    assert wire[131:-99] == prefix+action+bytes.fromhex('0001')
    assert wire[-99] in (2, 3) and wire[-2:] == bytes((99, 0))
    txs = [dict(tx=0, id=run['coinbase'], length=42, start=89, main=miner, kind=0,
                reward='f80108', fee='', gas_tier=0, addresses=[miner],
                required=[], supplied=[], actions=[]),
           dict(tx=1, id=run['txid'], length=len(wire)-131, start=131, main=signer, kind=3,
                reward=None, fee='f40101', gas_tier=99, addresses=[ISSUER] if setup else [A,C],
                required=[signer], supplied=[signer], actions=[action.hex()])]
    packet = dict(input=dict(txs=txs, time=time, parent_hash=parent, hash=b['hash'], height=b['height']),
                  events=run['events'], outcome=b['outcome'])
    tabs = {name: [] for name in ('transactions', 'events', 'balances', 'writes', 'checkpoints')}
    consume = {name: lambda *x, table=name: tabs[table].append(x[3:]) for name in tabs}
    stats = witnesses.observe(k, index, b, packet, consume)
    assert stats['attempts'] == 2 and not stats['fault']
    gross = sum(run['cost'])
    rejected = stage in ('wrong', 'type', 'overflow')
    prior = dict(b['publication']['opening'])
    if rejected:
        assert b['outcome'] == 'REJECT' and run['error'] in b['error']
        assert run['events'][-1] == ['undo', 0, True]
        assert all(w[9] == 'reverted' for w in tabs['writes'] if w[0] == 1)
    else:
        assert b['outcome'] == 'ACCEPT' and run['error'] is None
        assert b['gas'] == [[0, 0], [gross, gross]]
        closing = close(b)
        assert amount(prior, signer)-amount(closing, signer) == (cost+credit+500*gross+10_000)*ZHU
        assert amount(closing, miner)-amount(prior, miner) == 800_010_000*ZHU
    return [w for w in tabs['writes'] if w[0] == 1]


def payment(m, image, run, b):
    n = m['n']
    backup = n in (28, 29)
    prior = dict(b['publication']['opening'])
    after = close(b)
    assert amount(prior, C) == amount(prior, B) == 0
    assert amount(after, C) == (0 if backup else 700_000_000)*ZHU
    assert amount(after, B) == (300_000_000 if backup else 0)*ZHU
    expected = {f'{i or 112:02x}': shown(v) for i,v in enumerate(m['cells']) if v[0]}
    assert status(after.get('ce'+C)) == expected
    assert run['cost'][3] == (80 if backup else 40)
    # The private writes are visible on the separate instruction meter even
    # when the hook's true result discards its entire journal.
    writes = [(args[-2],args[-1]) for _,op,args,_ in run['cells'] if op == 150]
    assert writes == [('U8(112)','U8(1)')]+[
        (f'U8({i})', 'Bool(true)' if backup else shown(v))
        for i,v in enumerate(m['cells'][1:], 1)]
    assert 'Bytes([248, 1, 7])' in run['cells'][0][2][0] and A in run['cells'][0][2][0]
    gets = [(args[-1], val) for _,op,args,val in run['cells'] if op == 151]
    assert gets == ({9:[('U8(1)','Bool(true)')], 28:[('U8(1)','Bool(true)')],
                     29:[('U8(1)','Bool(true)')], 30:[('U8(3)','Bool(false)')]}).get(n, [])
    _, hooks, functions = split_image(image)
    hook = run['frames'][0]
    value = 'true' if backup else 'false'
    assert hook == dict(result=f'Some(Bool({value}))', pc=len(hooks[0])-7, code=hooks[0][7:].hex())
    for i, (frame, method, v) in enumerate(zip(run['frames'][1:], functions[:-2],
                                               m['cells'][1:], strict=True), 1):
        assert frame['code'] == method[13:].hex() and frame['pc'] == len(method)-13
        result = 'Bool(true)' if backup else shown(v)
        if n in (3,4) and i == 1:
            result = 'U32(255)' if n == 3 else 'U32(256)'
        assert frame['result'] == 'Some('+result+')', (n, i, result, frame)
    return len(writes)


def validate(obj, rec):
    from contract_traces import editions
    m = obj['meta']
    k, n = m['id'], m['n']
    setup, original = obj['setup'], obj['payment']
    blocks = rec['blocks']
    stats = Counter()
    for b in [setup,original,*blocks]:
        block(b,stats,full=True)
    assert rec['id'] == 'NUMERIC.'+k and rec['status'] == 'MATCH'
    assert rec['notes'][0].startswith('NUMERIC ') and json.loads(rec['notes'][0][8:]) == m
    image = revised_image(setup,n)
    deploy_action, price = deploy(image)
    primary, focal = blocks[:2]
    prior = dict(setup['publication']['opening'])
    presale = dict(original['publication']['opening'])
    opening = dict(primary['publication']['opening'])
    assert amount(presale,A) == 11_000_000_000*ZHU
    assert opening == prior | {'0b'+A:presale['0b'+A]}
    assert presale == close(setup) | {'0b'+A:presale['0b'+A]}
    assert original['wire'][22:86] == setup['hash']
    assert primary['height'] == 899999 and focal['height'] == 900000
    assert focal['wire'][178:] == original['wire'][178:]
    assert primary['wire'][22:86] == setup['wire'][22:86]
    assert dict(focal['publication']['opening']) == close(primary)
    assert editions(close(primary)) == {C:0}
    assert close(primary)['c9'+C] == image.hex() and 'ce'+C not in close(primary)
    stages = ['deploy','payment','read','wrong','type']+(['overflow'] if n == 3 else [])
    paid = close(focal)
    if n not in FIXES:
        old = close(original)
        assert paid.get('ce'+C) == old.get('ce'+C)
        assert all(amount(paid,addr) == amount(old,addr) for addr in (B,C))
    if n == 31:
        assert (2*15**4+10**3)//(2*10**3) == 51
    control = None
    reads_total = 0
    for index,(stage,b,msg) in enumerate(zip(stages, blocks, rec['notes'][1:], strict=True)):
        assert msg.startswith('STEP ')
        run = json.loads(msg[5:])
        assert run['stage'] == stage
        if stage == 'deploy':
            observed(k,index,b,run,deploy_action,setup['wire'][22:86],cost=price)
            assert not run['frames'] and not run['cells']
            continue
        if stage == 'payment':
            # Existing NUM candidates encode the same transfer from A
            # explicitly in both children of the selective payment.
            action = bytes.fromhex('0019010102000e'+A+C+'f80107000e'+A+B+'f80103')
            credit = 300_000_000 if n in (28,29) else 700_000_000
            observed(k,index,b,run,action,primary['hash'],credit=credit)
            count = payment(m,image,run,b)
            continue
        assert b['height'] == 900001 and dict(b['publication']['opening']) == paid
        action,pc,reads = program(m,stage)
        if stage == 'read':
            control = action
        else:
            assert sum(a!=c for a,c in zip(action, control, strict=True)) == 1
        writes = observed(k,index,b,run,action,focal['hash'])
        assert not any(w[4].startswith(('ce','c9','ca','cd')) for w in writes)
        root,*access = run['frames']
        assert root == dict(code=action[8:].hex(),pc=pc,
                            result='Some(Nil)' if stage == 'read' else 'None')
        if stage == 'overflow':
            assert run['error'] == 'Arithmetic(521): arithmetic add check failed with U8(255) and U8(1)'
        elif stage != 'read':
            assert run['error'] == WRONG
        assert run['cells'] == [[2*i+1,151,[f'U8({key})'],value] for i,(key,value) in enumerate(reads)]
        assert access == [dict(pc=2,code='97ee',result='Some('+value+')') for _,value in reads]
        observed_status = [q[2] for q in run['events'] if q[:2] == ['read','ce'+C]]
        assert observed_status == [paid.get('ce'+C)]*len(reads)
        reads_total += len(reads)
    assert len({b['hash'] for b in blocks}) == len(blocks)
    return dict(next=m['next'],original=original['outcome'],deployment_price_zhu=price,
                payee='B' if n in (28,29) else 'C',payment_writes=count,
                persisted_cells=len(status(paid.get('ce'+C))), signed_reads=reads_total,
                read_result=shown(m['answer']),
                recipe_result='Arithmetic(521)' if n == 3 else shown(m['answer']),
                stages=','.join(stages),
                outcomes=''.join(b['outcome'][0] for b in blocks),
                hashes=','.join(b['hash'] for b in blocks))


def check(folder, out):
    expected = {o['meta']['id']:(o,index,digest) for o,index,digest in plans(folder)}
    results = {}
    for index,rec,raw in journal(source(folder, 'semantic_revision_numeric')):
        k = rec['id'].removeprefix('NUMERIC.')
        assert k not in results
        obj,line,digest = expected[k]
        try:
            fields = validate(obj,rec)
        except Exception as exc:
            raise RuntimeError((k,index)) from exc
        results[k] = dict(id=rec['id'],primary=k,source_line=line,source_sha256=digest,
                          numeric_line=index,numeric_sha256=sha256(raw).hexdigest(),**fields)
    assert results.keys() == expected.keys()
    rows = [results[k] for k in sorted(results)]
    tsv(out,rows)
    print('groups',len(rows),'candidates',Counter(c for r in rows for c in r['outcomes']))
    print({k:sum(r[k] for r in rows) for k in ('payment_writes','persisted_cells','signed_reads')})


if __name__ == '__main__':
    if len(sys.argv) != 4 or sys.argv[1] not in ('plan', 'check'):
        sys.exit('usage: revision_numeric.py (plan|check) JOURNALS PATH')
    (plan if sys.argv[1] == 'plan' else check)(Path(sys.argv[2]), Path(sys.argv[3]))
