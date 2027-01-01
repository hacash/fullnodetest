"""Bind every byte to an independent signed positive/negative conformance pair."""
import argparse
from collections import Counter
import csv
from hashlib import sha256, new
import json
from pathlib import Path
import re

import frames
import journals as j
from accounting import Reader
from contracts_scope import image
from ledger_next import state
from receiver_cases import balance, contract, publication
from receipts import Record
from replay import compare

FIXTURES = Path(__file__).resolve().parent.parent / 'opcode_identity'
CATALOG = {int(x['byte'], 16): x for x in j.read('catalog/opcodes')}
BY_NAME = {x['name']: code for code, x in CATALOG.items()}
PAYER = '00d5ffe64834ea86463b7d6a78c757a511c4e6c9cb'
SINK = '00f063dd4d1dec004d343629437aa5f5a7dedf28d9'
EXTRA = '00f150c2ebae36f38cae7ac8f07be3ba392470e0d2'
PARENT, LIB, A = (contract(PAYER, n) for n in (1, 2, 3))
H = 900_000
ZHU = 10**240
TYPES = {'u8': 2, 'u16': 3, 'u32': 4, 'u64': 5, 'u128': 6}
MARGINAL = {'BURN': [1, 67, 0, 0], 'NOP': [1, 0, 0, 0], 'ROLL0': [1, 1, 0, 0]}


def vectors():
    out = {}
    for file, count in [('values', 144), ('control', 25), ('contracts', 21)]:
        with (FIXTURES/(file+'.tsv')).open() as stream:
            entries = list(csv.DictReader(stream, delimiter='\t'))
        assert len(entries) == count
        for entry in entries:
            code = BY_NAME[entry['name']]
            assert code not in out
            out[code] = (file, entry)
    assert set(out) == set(CATALOG) and len(BY_NAME) == len(out) == 190
    return out


def asm(text, target=None):
    """Assemble from the frozen byte column, checking each marked instruction."""
    program = bytearray()
    pc = None
    for word in text.split():
        if word.startswith('@'):
            assert pc is None and word[1:] == target
            pc, word = len(program), word[1:]
        program.append(int(word) if word.isdecimal() else BY_NAME[word])
    return bytes(program), pc


# Fixed immediate sizes. Both buffer opcodes also carry the specified
# number of payload bytes. Never count a match inside an immediate.
WIDTH = {name: size for size, names in {
    1: 'ACTION ACTVIEW ACTENV NTENV NTCTL NTFUNC PU8 PBUF CTO TIS DUPN POPN ROLL REV JOIN '
       'LEFT RIGHT LDROP RDROP XLG XOP GET PUT ALLOC HREADU HWRITEX HGROW INC DEC FINPOW3 '
       'FINP4 FINP3 FIN4 FIN3 FIN2 JMPS BRS',
    2: 'PU16 PBUFL HREADUL HWRITEXL JMPL JMPSL BRL BRSL BRSLN BURN',
    4: 'CALLTHIS CALLSELF CALLSUPER CALLSELFVIEW CALLSELFPURE',
    5: 'CODE_CALL CALLEXT CALLEXTVIEW CALLUSEVIEW CALLUSEPURE',
    6: 'CALL',
}.items() for name in names.split()}


def boundaries(code):
    sites = {}
    pos = 0
    while pos < len(code):
        name = CATALOG[code[pos]]['name']
        assert not name.startswith('IR')
        width = WIDTH.get(name, 0)
        param = code[pos+1:pos+1+width]
        size = int.from_bytes(param, 'big') if name in ('PBUF', 'PBUFL') else 0
        sites[pos] = (name, param)
        pos += 1 + width + size
    assert pos == len(code)
    return sites


def finance():
    selected = {}
    for row in j.read('catalog/finance'):
        if row['id'] in {'FIN-002', 'FIN-013', 'FIN-036', 'FIN-060', 'FIN-061', 'FIN-065'}:
            selected[row['family']] = row
    assert len(selected) == 6
    return selected


FINANCE = finance()


def coverage(byte, primary, row, pc, method_code, want):
    if byte not in CATALOG or CATALOG[byte]['topic'] == 'IR':
        return '-'
    name = CATALOG[byte]['name']
    code = method_code or primary
    sites = boundaries(code)
    assert sites[pc][0] == name
    if 'program' in row:
        # The test prefix has no control transfer that could skip the
        # marked opcode. No assumption about arbitrary branches is needed.
        assert all(not n.startswith(('BR', 'JMP')) and n not in ('RET', 'END', 'ABT', 'ERR')
                   for i, (n, _) in sites.items() if i < pc)
    if name not in FINANCE:
        return '-'
    fact = FINANCE[name]
    inputs = []
    for i, (n, param) in sites.items():
        if i == pc:
            break
        assert n in ('PU8', 'P0', 'P1', 'P2', 'P3')
        inputs.append(str(param[0]) if n == 'PU8' else n[1:])
    assert ','.join(inputs) == fact['args'] and int(fact['sub']) == sites[pc][1][0]
    assert result(want)[0] == fact['value']
    return fact['id']


def result(token):
    """Render the typed observer value and an independent comparison fragment."""
    if token == 'n':
        return 'Nil', bytes([0x38])
    if token in ('t', 'f'):
        tag = 1
        compare_to = bytes([0x2a if token == 't' else 0x2b])
        rendered = 'Bool(true)' if token == 't' else 'Bool(false)'
    else:
        ty, val = token.split(':')
        if ty == 'b':
            raw = bytes.fromhex(val)
            compare_to = bytes([0x22, len(raw)]) + raw
            rendered, tag = f'Bytes({val})', 8
        else:
            tag = TYPES[ty]
            n = int(val)
            assert 0 <= n < (1 << int(ty[1:]))
            rendered = f'{ty.upper()}({n})'
            if ty == 'u8':
                compare_to = bytes([0x20, n])
            elif ty == 'u16':
                compare_to = b'\x21'+n.to_bytes(2, 'big')
            else:
                width = max(1, (n.bit_length()+7)//8)
                compare_to = bytes([0x22, width])+n.to_bytes(width, 'big')+bytes([0x37, tag])
    # DUP, TIS, tag, AST, constant, EQ
    return rendered, bytes([0x40, 0x3b, tag, 0xeb]) + compare_to + b'\xa2'


def checked(prefix, stack, false=False):
    checks = [result(s)[1]+b'\xeb' for s in stack.split(',')]
    if false:
        checks[0] = checks[0][:-1]+b'\xa8\xeb'
    return prefix + b'\x07\x02\x42' + b''.join(reversed(checks)) + b'\xef'


def lowered(name, good):
    """Reference lowering for the eleven concrete IR fragments only."""
    # Branch distances are calculated from labels following the immediate.
    true_branch = 'PTRUE' if good else 'PFALSE'
    match name:
        case 'IRBYTECODE':
            words = 'P3 '+('P3' if good else 'P2')+' EQ AST END'
        case 'IRLISTR' | 'IRBLOCKR':
            words = 'NOP P3 '+('P3' if good else 'P2')+' EQ AST END'
        case 'IRBLOCK' | 'IRLIST':
            words = f'NOP {true_branch} AST END'
        case 'IRIF':
            words = f'{true_branch} BRSL +then ABT then. NOP END'
        case 'IRIFR':
            words = 'PTRUE BRSL +then P1 JMPSL +end then. P3 end. '+('P3' if good else 'P2')+' EQ AST END'
        case 'IRLEAVE':
            words = 'P3 JMPSL +end POP P1 end. '+('P3' if good else 'P1')+' EQ AST END'
        case 'IRWHILE' | 'IRBREAK' | 'IRCONTINUE':
            if name == 'IRCONTINUE':
                words = 'ALLOC 2 P0 PUT 0 P0 PUT 1 '
                body = 'GET0 P3 LT BRSL +skip NOP JMPSL +next skip. JMPSL +start next. GET1 P1 ADD PUT 1 '
                check = 'GET1 '+('P1' if good else 'P3')
            else:
                words = 'ALLOC 1 P0 PUT 0 '
                if name == 'IRBREAK':
                    body, check = 'JMPSL +end ', 'GET0 '+('P1' if good else 'P3')
                else:
                    body, check = '', 'GET0 '+('P3' if good else 'P2')
            words += 'start. GET0 P3 LT BRSLN +end GET0 P1 ADD PUT 0 '
            words += body+'JMPSL +start end. '+check+' EQ AST END'
        case _:
            raise ValueError(name)
    code, labels, refs = bytearray(), {}, []
    for w in words.split():
        if w.startswith('+'):
            refs.append((len(code), w[1:]))
            code.extend(b'\0\0')
        elif w.endswith('.'):
            labels[w[:-1]] = len(code)
        else:
            code.extend(asm(w)[0])
    for pos, label in refs:
        code[pos:pos+2] = (labels[label]-pos-2).to_bytes(2, 'big', signed=True)
    return bytes(code)


def wire(block, byte, body, ir, method):
    """Read the whole candidate's ordinary envelope without a node codec."""
    r = Reader(bytes.fromhex(block['wire']))
    assert r.number(1) == 1 and r.number(5) == H and r.number(5) == 1_700_000_000
    r.take(64)
    assert r.number(4) == 2
    r.take(10)
    assert r.number(1) == 0
    miner = r.take(21).hex()
    assert r.amount() == 8*10**248 and r.take(17) == bytes(17)
    assert r.number(1) == 3 and r.number(5) == 1_699_999_999
    if method:
        assert r.number(1) == 22
    assert r.take(21).hex() == PAYER
    if method:
        assert r.take(21).hex() == A
    assert r.amount() == 10_000*ZHU and r.number(2) == 2
    assert r.number(2) == 1 and r.take(21).hex() == SINK
    assert r.amount() == (byte+1)*ZHU
    assert r.number(2) == 44 and r.number(3) == 0 and r.number(1) == int(ir)
    assert r.take(r.number(2)) == body
    assert r.number(2) == 1
    public = r.take(33)
    assert public[0] in (2, 3) and '00'+new('ripemd160', sha256(public).digest()).hexdigest() == PAYER
    assert any(r.take(64)) and r.take(2) == bytes([99, 0])
    r.finished()
    return miner


def deployment(setup, ready, entry):
    assert setup['height'] == H-1 and setup['outcome'] == 'ACCEPT' and len(setup['gas']) == 4
    assert ready['parent'] == setup['child'] and state(ready) == state(setup, True)
    assert ready['wire'][22:86] == setup['hash']
    opening = state(ready)
    for account, value in ((PARENT, 31), (LIB, 43), (A, 17)):
        parents, libs, hooks, funcs = image(opening['c9'+account])
        assert parents == ((PARENT,) if account == A else ())
        assert libs == ((LIB,) if account == A else ()) and not hooks
        wanted = {2: (True, 0, bytes([0x20, value, 0xee]))}
        if account == A and entry['frame'] == 'A':
            wanted[1] = True, 0, asm(entry['program'], entry['name'])[0]
        assert funcs == wanted


def retained_cell(byte, block):
    ledger = state(block, True)
    status, key = 'ce'+A, 'cd00'+A+'01'
    assert status not in state(block) and key not in state(block)
    if byte in (0x96, 0x97):
        assert ledger[status] == '000101010213' and key not in ledger
        return 'status[01]=U8(19)'
    assert status not in ledger
    if byte == 0x9c:
        assert key not in ledger
        return 'removed'
    data = {0x9a: b'AxyC!D', 0x9b: b'EFGH'}.get(byte, b'ABCD')
    live = 4800 if byte == 0x9f else 2400
    revive = 2400 if byte == 0x9e else 0
    cell = H.to_bytes(5, 'big') + live.to_bytes(4, 'big') + revive.to_bytes(4, 'big')
    assert ledger[key] == (cell+b'\x08'+len(data).to_bytes(2, 'big')+data).hex()
    return f'{data.hex()} live={live} revive={revive}'



def accounting(byte, b, miner, cost, method):
    opening, final = state(b), state(b, True)
    assert balance(opening, SINK) == 0
    if not method:
        assert balance(opening, PAYER) == 10_000_000_000
    if b['outcome'] == 'REJECT':
        assert opening == final and b['publication']['status'] == 'UNCHANGED'
        return
    assert b['publication']['status'] == 'COMMIT_REOPEN'
    # STORE-R04. The single same-height deletion returns the base and
    # the unused one-period rent for a four-byte value.
    net = sum(cost) - (1024+24 if byte == 0x9c else 0)
    assert b['gas'] == [[0, 0], [sum(cost), net]]
    credit = byte+1
    transfers = []
    votes, _ = publication(b, PAYER, transfers)
    expected = [(PAYER, SINK, 1, credit, 1)]
    assert balance(final, SINK) == credit
    if byte == 0:
        expected.append((PAYER, EXTRA, 1, 100_000_000, 1))
        credit += 100_000_000
        assert balance(final, EXTRA) == 100_000_000
    assert not votes and transfers == [expected]
    assert balance(opening, PAYER)-balance(final, PAYER) == 10_000+credit+500*net
    assert balance(final, miner)-balance(opening, miner) == 800_010_000


def logs(byte, full, alternate):
    for field in ('wire', 'hash', 'parent', 'child', 'changes', 'outcome', 'publication'):
        assert full[field] == alternate[field]
    r = Record(bytes.fromhex(alternate['receipts']))
    assert r.number(1) == 3 and r.take(32).hex() == full['hash']
    selected = {(r.var(), r.var()) for _ in range(r.var())}
    assert selected == {(4, 1), (4, 2)} and r.var() == 2
    rows = [(i, path, kind, v, bytes(d.b)) for i in range(3) for path, kind, v, d in r.paths(selected)]
    count = byte-0x90+1
    payload = bytes.fromhex(PAYER)
    for i in range(1, 5):
        payload += bytes([2, i]) if i <= count else bytes(1)
    assert rows == [(1, (1,), (4, 1), 1, payload+b'\x02\x4d'), (1, (1,), (4, 2), 1, b'\x00')]
    r.finished()


def frame(tx, report):
    """Compare actual full block execution with the separate transaction draft."""
    assert tx['cost']+[0] == report['cost']
    emit = dict.fromkeys(frames.FIELDS, lambda *args: None)
    sites = frames.transaction(tx, (), Counter(), emit)
    prepared = [bytes.fromhex(e[2]) for e in tx['events'] if e[0] == 'prepare']
    assert prepared == [bytes.fromhex(f['program']) for f in report['frames']]
    returned = {}
    for e in tx['events']:
        if e[0] == 'return':
            returned[e[1]] = e[3]
    for i, f in enumerate(report['frames']):
        stops = [e[2] for e in tx['events'] if e[0] in ('yield', 'error', 'return') and e[1] == i]
        assert stops[-1] == f['stop']
        assert [e[0] for e in f['sites']] == [s['pc'] for s in sites if s['frame'] == i]
        value = returned.get(i)
        local = f['returned']
        assert local == ('None' if value is None else 'Some('+debug(value)+')')
    return prepared, sites, returned


def debug(value):
    if value.startswith('Bytes('):
        return 'Bytes('+str(list(bytes.fromhex(value[6:-1])))+')'
    return value


def check_exit(tx, block, code, reason):
    err = tx['error']
    if reason == 'ok':
        assert block['outcome'] == 'ACCEPT' and err is None and tx['exit'] is None
        return 'ok'
    assert block['outcome'] == 'REJECT'
    if reason == 'True':
        # Main interprets a true result as a Revert. The outer transaction
        # has no selection that could catch it and returns Fault to the block.
        assert err.startswith('Error { kind: Revert,')
        assert block['error'] == err.replace('kind: Revert,', 'kind: Fault,', 1)
    else:
        assert err == block['error']
    if reason == 'invalid':
        assert 'code: 221,' in err and 'InstInvalid' in err and tx['exit'] is None
        assert not tx['frames'] and not tx['events'] and sum(tx['cost']) == 0
        return 'InstInvalid(221)'
    exit = tx['exit']
    if reason == 'True':
        assert exit['code'] == 0 and exit['kind'] == 'Revert' and exit['returned'] == 'Bool(true)'
        assert 'main call return error code 1' in err
        return 'Revert(true)>Fault(0)'
    if reason == 'Never':
        assert exit['code'] == 224 and 'InstNeverTouch' in err and code[0] == 0xff
        assert tx['events'][-1][:3] == ['error', 0, 1]
        return 'InstNeverTouch(224)'
    expected = 651 if reason == 'Require' else 652
    assert exit['kind'] == 'Fault' and exit['code'] == expected
    assert f'kind: {reason}, code: {expected},' in exit['trap']
    if reason in ('Require', 'Throw'):
        assert 'value: Some(U8(73))' in exit['trap']
    else:
        assert 'value: None' in exit['trap']
    pc = int(re.search(r'pc: (\d+) \}', exit['trap'])[1])
    assert code[pc] == {'Assert': 0xeb, 'Throw': 0xec, 'Require': 0xea, 'Abort': 0xed}[reason]
    assert tx['events'][-1][:3] == ['error', 0, pc+1]
    return f'{reason}({expected})@{pc}'


def observation(byte, name, candidate, tx, report, raw, ir, reason, method):
    assert report['code'] == raw.hex() and report['byte'] == byte and report['ir'] == ir
    miner = wire(candidate, byte, raw, ir, method)
    accounting(byte, candidate, miner, report['cost'], method)
    programs, sites, returned = frame(tx, report)
    effective = lowered(name, reason == 'ok') if ir else raw
    outcome = check_exit(tx, candidate, effective, reason)
    if reason == 'invalid':
        expected = (f'IR bytecode {name} is not allowed' if byte in CATALOG else
                    f'bytecode 0x{byte:02x} is invalid')
        assert expected in tx['error'] and not programs
    else:
        assert programs[0] == effective
        if reason == 'ok':
            assert returned[0] == ('Bool(false)' if name == 'RET' else 'Nil')
        elif reason == 'True':
            assert returned[0] == 'Bool(true)'
        else:
            assert 0 not in returned
    return programs, sites, returned, outcome


def target_site(byte, prefix, expect, report, observed, contract_code, pc):
    programs, sites, returned, outcome = observed
    # Check the pre-comparison stack at the injected read-only ACTENV.
    mark = sites[-1]
    wanted = [result(token)[0] for token in expect.split(',')]
    assert mark['frame'] == 0 and mark['pc'] == len(prefix) and mark['kind'] == 0x702
    assert mark['before'] == wanted and mark['after'] == wanted+[f'Address({PAYER})']
    assert mark['handler']['value'] == PAYER
    assert report['frames'][0]['sites'][-1] == [len(prefix), '['+', '.join(map(debug, wanted))+']']
    if outcome != 'ok':
        assert outcome == f'Assert(652)@{len(programs[0])-2}'
    role = int(bool(contract_code))
    if role:
        assert programs[1] == contract_code
    assert programs[role][pc] == byte
    if byte in (0, 6, 7, 8, 9, 10) or 0x12 <= byte <= 0x1c or 0x70 <= byte <= 0x76 or 0x90 <= byte <= 0x9f:
        site, = [s for s in sites if s['frame'] == role and s['pc'] == pc]
        assert site['op'] == byte and (site['after'] is None) == (byte == 0x12)
        if 0x12 <= byte <= 0x1c:
            marker = int(expect.split(':')[1])
            assert programs[-1] == bytes([0x20, marker, 0xee])
            assert returned[len(programs)-1] == wanted[0]
            assert sites[0]['after'] == wanted
        if 0x96 <= byte <= 0x9f:
            assert returned[1] == wanted[0] and sites[0]['after'] == wanted
        if 0x90 <= byte <= 0x93:
            assert site['before'] == [f'U8({i})' for i in range(1, byte-0x90+2)]+['U8(77)']
            assert site['after'] == [] and report['cost'][2] == byte-0x90+2
        if byte == 0:
            assert site['kind'] == 1 and site['input'] == EXTRA+'f80101'
            assert site['handler']['value'] == '' and site['after'] == []
        if byte in (6, 7, 8, 9, 10):
            assert site['after'] == ([f'Address({PAYER})'] if byte == 8 else wanted)
        if byte == 0x76:
            assert site['after'] == ['Bytes('+sha256(b'aXc').hexdigest()+')']
        return 'yield'
    return 'result'



def cases_for(byte, variant):
    if not variant:
        return 'reserved', 0, '-', b'', None, [(b'\xfe\xef', False, 'ok'),
                                                 (bytes([byte, 0xef]), False, 'invalid')]
    kind, entry = variant
    name = entry['name']
    if kind == 'control':
        yes, pc = asm(entry['accepted'], name)
        no, second = asm(entry['rejected'], name)
        assert pc is not None or second is not None
        ir = name.startswith('IR')
        runs = [(yes, ir, 'ok'), (no, ir, entry['failure'])]
        if ir:
            runs.append((bytes([byte, 0xef]), False, 'invalid'))
        return 'lowered' if ir else 'flow', pc if pc is not None else second, '-', b'', None, runs
    code, pc = asm(entry['program'], name)
    assert pc is not None and code[pc] == byte
    method_code = code if entry.get('frame') == 'A' else None
    prefix = bytes.fromhex('28140100000001') if method_code else code
    stack = entry['stack']
    runs = [(checked(prefix, stack), False, 'ok'), (checked(prefix, stack, True), False, 'Assert')]
    if name in MARGINAL:
        omit = prefix[:pc]+prefix[pc+(3 if name == 'BURN' else 1):]
        runs.append((checked(omit, stack), False, 'ok'))
    return kind, pc, stack, prefix, method_code, runs


def reconcile(original, observed, copies):
    assert original['level'] == 'BLOCK' and original['status'] == 'MATCH'
    assert observed['level'] == 'OBSERVER' and observed['status'] == 'MATCH' and not observed['blocks']
    traces, paired = [], []
    for i, (b, note) in enumerate(zip(original['blocks'], observed['notes'], strict=True)):
        j.block(b, Counter(), full=True)
        assert note.startswith('FRAME ')
        full = json.loads(note[6:])
        assert full['hash'] == b['hash'] and full['result'] == b['outcome']
        attempts = full['attempts']
        assert len(attempts) == int(b['wire'][150:158], 16) and not attempts[0]['events']
        traces.append(attempts[1:])
        for tag in 'QE':
            ix, row, _ = copies.pop(f"{tag}.{original['id']}.{i}")
            assert row['status'] == 'MATCH' and row['level'] == 'BLOCK'
            clone, = row['blocks']
            compare(b, clone, tag, False)
            paired.append(str(ix))
    return traces, ','.join(paired)


def check(byte, variant, config, sample, observer, copies):
    name = CATALOG.get(byte, {}).get('name', 'unassigned')
    cfg_line, cfg, _ = config
    assert cfg['level'] == 'CONFIG' and not cfg['blocks'] and cfg['status'] == 'MATCH'
    assert cfg['notes'] == [name]
    origin, record, digest = sample
    frame_line, obs, frame_digest = observer
    traces, paired = reconcile(record, obs, copies)
    kind, pc, want, prefix, method_code, plan = cases_for(byte, variant)
    method = kind == 'contracts'
    with_logs = 0x90 <= byte <= 0x93
    blocks = record['blocks']
    reports = [json.loads(x[8:]) for x in record['notes'] if x.startswith('PROGRAM ')]
    assert len(reports) == len(plan) and len(blocks) == len(plan)+int(method)+int(with_logs)
    if method:
        deployment(blocks[0], blocks[1], variant[1])
    if with_logs:
        logs(byte, blocks[0], blocks[1])
        assert traces[0] == traces[1]
    positions = [i for i in range(int(method), len(blocks)) if not (i == 1 and with_logs)]
    first, second = (blocks[p] for p in positions[:2])
    assert first['wire'] != second['wire']
    results = []
    mode = kind
    for index, report, args in zip(positions, reports, plan, strict=True):
        b = blocks[index]
        assert b['parent'] == first['parent'] and state(b) == state(first)
        attempted, = traces[index]
        out = observation(byte, name, b, attempted, report, *args, method)
        if kind in ('contracts', 'values') and index in positions[:2]:
            mode = target_site(byte, prefix, want, report, out, method_code, pc)
        if kind == 'flow' and args[2] == 'ok':
            assert out[0][0] == args[0] and not out[1]
        results.append(out[3])
    if name in MARGINAL:
        assert [v-w for v, w in zip(reports[0]['cost'], reports[2]['cost'])] == MARGINAL[name]
    if kind == 'reserved':
        assert reports[0]['cost'] == [50, 0, 0, 0] and results == ['ok', 'InstInvalid(221)']
        mode = 'static-rejection'
    if name in ('NT', 'ERR', 'ABT'):
        mode = 'terminal-rejection'
    if name in ('NOP', 'ROLL0', 'BURN'):
        mode = 'result+meter'
    if with_logs:
        mode = 'yield+log'
    if 0x96 <= byte <= 0x9f:
        post = retained_cell(byte, first)
    elif name == 'ACTION':
        post = 'extra recipient +100000000 zhu'
    elif name in MARGINAL:
        post = 'C/R/S/J increment '+','.join(map(str, MARGINAL[name]))
    elif with_logs:
        post = f'{byte-0x90+1} topics, U8(77)'
    else:
        post = '-'
    primary = int(mode in ('static-rejection', 'terminal-rejection'))
    fin = coverage(byte, plan[primary][0], variant[1] if variant else {}, pc, method_code, want)
    return dict(byte=f'0x{byte:02x}', name=name, finance=fin, topic=CATALOG.get(byte, {}).get('topic', '-'),
                observation=mode, program=kind, target_role='A' if method_code else 'Main',
                target_position=positions[primary], target_pc=pc, stack=want, retained_extra=post,
                accepted=positions[0], rejected=positions[1], control=results[1],
                extra=positions[2] if len(positions) == 3 else ('1 LOG' if with_logs else '-'),
                accepted_zhu=byte+1, rejected_zhu=0, gross_gas=first['gas'][1][0], net_gas=first['gas'][1][1],
                accepted_crsj=','.join(map(str, reports[0]['cost'])),
                rejected_crsj=','.join(map(str, reports[1]['cost'])),
                accepted_hash=first['hash'], rejected_hash=second['hash'],
                lowered_accept=reports[0]['frames'][0]['program'] if kind == 'lowered' else '-',
                lowered_reject=reports[1]['frames'][0]['program'] if kind == 'lowered' else '-',
                id=record['id'], blocks=len(blocks), config_line=cfg_line, original_line=origin,
                frames_line=frame_line, qe_lines=paired, original_sha256=digest, frames_sha256=frame_digest)


def load(directory, source, only=None):
    out = {}
    for number, row, raw in j.journal(j.source(directory, source), only):
        k = row['id']
        assert k not in out
        out[k] = number, row, sha256(raw).hexdigest()
    return out


def run(frozen, supplement, output):
    recipes = vectors()
    config = load(frozen, 'semantic_access', {f'OPCODE.{b:02x}' for b in range(256)})
    samples = load(supplement, 'opcode_identity')
    observers = load(supplement/'frames/opcode_identity', 'semantic_frames')
    copies = load(supplement/'recheck/opcode_identity', 'semantic_envelopes')
    rows = []
    for byte in range(256):
        name = f'OPCODE.{byte:02x}'
        k = 'CONTROL.'+name
        try:
            rows.append(check(byte, recipes.get(byte), config.pop(name), samples.pop(k),
                              observers.pop('FRAMES.'+k), copies))
        except Exception:
            print('At', k, CATALOG.get(byte, {}).get('name', 'unassigned'), flush=True)
            raise
    assert not (config or samples or observers or copies)
    count = sum(r['blocks'] for r in rows)
    assert count == 2*256 + 11 + 21 + 4 + 3
    j.tsv(output, rows)
    print(f"{len(rows)} bytes, {len(CATALOG)} named, {count} signed candidates, {count*2} Q/E controls",
          dict(Counter(r['observation'] for r in rows)))


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    for arg in ('frozen', 'supplement', 'output'):
        cli.add_argument(arg, type=Path)
    run(**vars(cli.parse_args()))

