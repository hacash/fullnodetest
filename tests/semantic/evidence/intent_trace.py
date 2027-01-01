"""Independent typed event expectations for INT, ORD and GRT focal blocks."""
import argparse
from collections import Counter
from copy import deepcopy
import csv
from hashlib import sha256
import json
from pathlib import Path
from struct import pack

import frames
import journals as j
from contracts_scope import image
from ledger_next import state
from receiver_cases import balance, contract, slots, publication, who


PAYERS = {
    "INT": "001290785ed25790c1ce9c82edef68ec2d331a0dc7",
    "ORD": "00b1897aeb52a90bf3b27bdd0a763135d6431ec7a0",
    "GRT": "00fbc13832c9cb047a73fd3300584c9a0eea33f75f",
}
CASES = {k: v for k, v in j.by_id("catalog/cases").items() if k[:3] in PAYERS}
EDGES = {**j.by_id("hvm/order-edges"), **j.by_id("hvm/grant-edges")}
NODES = {**j.by_id("hvm/order-nodes"), **j.by_id("hvm/grant-nodes")}
F, T, Z, H = 'Bool(false)', 'Bool(true)', 'Nil', 'Handle(Handle(..))'
VOID, STOP = '', None
UNIT = 100_000_000


def u(i, bits=8):
    return f'U{bits}({i})'


def b(value):
    raw = value.encode() if isinstance(value, str) else value
    return 'Bytes(' + raw.hex() + ')'


def addr(address):
    return 'Address(' + address + ')'


def nest(x):
    if x.startswith("Bytes("):
        return f"Bytes({list(bytes.fromhex(x[6:-1]))})"
    if x.startswith("Address("):
        return f"Address(Address(Fixed<21>(0x){x[8:-1]}))"
    return x


def tup(*items):
    return 'Tuple(TupleItem { items: [' + ', '.join(map(nest, items)) + '] })'


def array(*items):
    return ('Compo(CompoItem { inner: Mutex { data: CompoInner { list: Some([' +
            ', '.join(map(nest, items)) + ']), map: None }, poisoned: false, .. } })')


def amount(i):
    return bytes([248, 1, i])


def transfer(a, i):
    return tup(addr(a), b(amount(i)))


def witness(w, a, i):
    return tup(b(bytes([w])), u(14, 16), addr(a), b(amount(i)), Z)


def frame(role, argument, result, *steps):
    return role, [] if argument is None else [argument], result, steps


def main(*steps, result=F):
    return frame("Main", None, result, *steps)


def step(op, args, out=VOID, *children, immediate=b'', handler=None):
    operands = [args] if isinstance(args, str) else list(args)
    return op, operands, out, children, immediate, handler


def nt(n, x=Z, y=Z):
    return step("NTCTL", x, y, immediate=bytes([n]))


def invoke(op, index, arg, result, child, *, mode=None):
    # Calls to the deployed functions in this fixture use selectors 1, 2, 3.
    name, argv, _, _ = child
    assert argv == [arg]
    selector = int(name[1:]).to_bytes(4, "big")
    operands = ([] if mode is None else [mode]) + ([] if index is None else [index])
    return step(op, arg, result, child, immediate=bytes(operands) + selector)


def ext(role, *steps, arg=Z, result=F):
    return invoke("CALLEXT", 2 if role[0] == 'B' else 1, arg, result,
                  frame(role, arg, result, *steps))


def view(n, argument, result):
    raw = result[6:-1] if result.startswith('Bytes(') else (
        '01' if result == T else int(result[4:-1]).to_bytes(8, "big").hex())
    return step("ACTVIEW", argument, result, immediate=bytes([n]), handler=raw)


def payer(p):
    return step("ACTENV", [], addr(p), immediate=b'\x02', handler=p)


def action(a, dest, value, *children, result=VOID, kind=14, disabled=False):
    data = bytes.fromhex((a if kind == 14 else '') + dest) + amount(value)
    record = (f"Some(Transfer(ResolvedTransfer {{ from: Address(Fixed<21>(0x){a}), "
              f"to: Address(Fixed<21>(0x){dest}), asset: Hac(Amount {{ unit: 248, "
              f"dist: 1, byte: [{value}] }}), action_kind: {kind} }}))")
    return step('ACTION', b(data), result, *children, immediate=bytes([kind]),
                handler=None if disabled else record)


def short(x):
    if x is None:
        return "!"
    if x in (Z, F, T, H, VOID):
        return {Z: 'nil', F: 'f', T: 't', H: 'H', VOID: '_'}[x]
    if len(x) > 100:
        return f"{x[:5]}#{sha256(x.encode()).hexdigest()[:12]}"
    return x


class Trace:
    """Match the complete expected event grammar, including nested return order."""

    def __init__(self, key, block):
        self.key = key
        self.block = block
        self.pre, self.post = state(block), state(block, True)
        self.p = PAYERS[key[:3]]
        self.accounts = {a: contract(self.p, i) for i, a in enumerate(
            {'INT': 'LBA', 'ORD': 'A', 'GRT': 'BL'}[key[:3]], 1)}
        self.codes = {}
        for label, account in self.accounts.items():
            parents, libs, hooks, functions = image(self.pre['c9'+account])
            self.codes.update({label+'h'+str(n): v for n, v in hooks.items()})
            self.codes.update({label+str(n): v[2] for n, v in functions.items()})
            if key == 'INT-031':
                if label == 'A':
                    assert list(parents) == [self.accounts['B'], self.accounts['L']]
                    assert 65 not in hooks
                if label == 'B':
                    assert list(libs) == [self.accounts['L']]
            if key.startswith('GRT-') and label == 'L':
                assert list(libs) == [self.accounts['B']]
        self.entry_c = 0
        self.calls, self.stops, self.log, self.callbacks, self.exits = [], [], [], [], []
        self.counts = Counter()
        self.inferred = []
        self.reference = '-'

    def event(self, tag, fid):
        event = self.events[self.pos]
        self.pos += 1
        assert event[:2] == [tag, fid], (self.key, self.pos-1, tag, fid, event[:3])
        return event

    def enter(self, spec):
        role, argv, result, steps = spec
        fid = self.fid
        self.fid += 1
        code = bytes.fromhex(self.event("prepare", fid)[2])
        if role in ('Main', 'S'):
            assert code and code.hex() in self.block['wire']
            self.entry_c += 48 if role == 'Main' else 64
        else:
            assert self.codes[role] == code, (self.key, role, fid)
            if role[1] == 'h':
                self.entry_c += 80
            if role.endswith('h50'):
                self.callbacks.append(f"{self.tx}:{fid}:{role}={short(result)}")
        self.calls.append(f"{self.tx}:{fid}:{role}={short(result)}")
        assert self.event("enter", fid)[2:] == [0, argv], (self.key, role, argv)
        for op, args, out, children, imm, handler in steps:
            _, _, pc, byte, stack = self.event('yield', fid)
            assert frames.OPS[byte] == op and code[pc:pc+len(imm)+1] == bytes([byte])+imm, (
                self.key, fid, pc, op, frames.OPS[byte], imm.hex())
            title = (f"N{imm[0]}" if op == "NTCTL" else
                     op + (str(imm[0]) if byte in frames.HOST else ""))
            self.counts[title] += 1
            base = len(stack) - len(args)
            assert base >= 0 and stack[base:] == args, (self.key, fid, pc, title, stack, args)
            if handler is not None:
                kind = (byte << 8) | imm[0]
                data = '' if not args or args[0] == Z else args[0][6:-1]
                packet = self.event('handler', kind)
                assert packet[2] == data and packet[3] == dict(
                    gas=0, op=handler if byte == 0 else 'None', value='' if byte == 0 else handler
                ), (self.key, fid, pc, packet)
            if byte not in frames.HOST and 'CALL' not in op:
                self.log.append(f"{self.tx}:{fid}:{title}({','.join(map(short,args))})={short(out)}")
            for child in children:
                self.enter(child)
            if out is STOP:
                self.stops.append(f"{self.tx}:{fid}:{pc}:{title}")
                assert result is STOP and steps[-1][0] == op
                continue
            resume = self.event('enter', fid)
            assert resume[2] == pc + len(imm) + 1
            expected = stack[:base] + ([out] if out else [])
            assert resume[3] == expected, (self.key, fid, pc, title, resume[3], expected)
        if result is not STOP:
            _, _, pc, actual = self.event("return", fid)
            assert actual == result and 0 < pc <= len(code), (self.key, role, result, actual)

    def transaction(self, index, tx, roots, fault=None):
        self.tx, self.events, self.fid, self.pos = index, tx["events"], 0, 0
        for root in roots:
            self.enter(root)
        assert self.pos == len(self.events) and self.fid == tx["frames"], self.key
        exit = tx["exit"]
        if fault is None:
            assert exit is None and tx["error"] is None, (self.key, exit)
            self.exits.append('ok')
        else:
            chain = [fault] if isinstance(fault, int) else fault
            assert exit['kind'] == 'Fault' and exit['code'] == chain[-1]
            assert [x['code'] for x in exit['chain']] == chain
            assert all(x['kind'] == 'Fault' for x in exit['chain'])
            assert f'code: {chain[-1]},' in tx['error']
            if fault == 0:
                assert exit['returned'] == T and roots[-1][2] == T
            if fault == [223, 604]:
                assert 'kind: 1, code: 223,' in exit['host']
            self.exits.append('>'.join(map(str, chain)))


# Steps for the frozen single-transaction intent fixtures, in execution order.
# An unresumed operation has STOP, including the successful tail switch.
K, X = b('k'), b('x')
NEW, BIND, POP, OPEN = nt(21, X, H), nt(23, H), nt(25), nt(24, X)
CTX = (NEW, BIND)


def put(value, key=K):
    return nt(48, tup(key, u(value)))


def patch(original, edits, *, stale=False):
    code = bytes([len(edits)])
    position, result, valid = 0, b'', not stale
    for start, remove, replacement in edits:
        code += pack('>HHH', start, remove, len(replacement)) + replacement
        valid &= position <= start and start + remove <= len(original)
        result += original[position:start] + replacement
        position = start + remove
    result += original[position:]
    return step('MPATCH', [K, b(original), b(code)], b(sha256(result).digest()) if valid else STOP)


def simple(n):
    def single(*steps, result=F):
        return [main(ext("A1", *steps, result=result), result=result)]

    if n == 1:
        return [main(ext('A1', NEW, nt(26, Z, F), BIND, put(7), POP)),
                main(ext('A2', nt(26, Z, F), OPEN, nt(55, K, u(7)), nt(31, Z, T)))]
    if n in (2, 4):
        if n == 2:
            first, kind = [*CTX, put(1), nt(32)], X
        else:
            kind = b(b'\1')
            first = [nt(21, b(bytes([i])), H) for i in range(1, 128)]
            first += [nt(24, kind), nt(30), POP]
        return [main(ext('A1', *first), ext('B1', NEW),
                     ext('A2', nt(21, kind, STOP), result=STOP), result=STOP)]
    if n == 3:
        return single(*CTX, put(1), nt(31, Z, F), nt(60, K, u(1)), NEW,
                      nt(26, Z, T), nt(27, H, F), POP, BIND, nt(38, K))
    if n == 5:
        child = frame('A3', Z, T, nt(26, Z, F), OPEN, nt(26, Z, T))
        return single(*CTX, nt(23), invoke('CALLSELF', None, Z, T, child),
                      nt(26, Z, F), POP, nt(26, Z, T), nt(28, Z, X))
    if n in (6, 7):
        child = (frame('A3', Z, STOP, nt(26, Z, T), nt(25, Z, STOP)) if n == 6 else
                 frame('A3', H, STOP, *([nt(23)]*10), nt(26, Z, F), nt(23, H, STOP)))
        return single(*CTX, invoke('CALLSELF', None, Z if n == 6 else H, STOP, child), result=STOP)
    if n == 8:
        switch = invoke('CODE_CALL', 0, Z, STOP, frame('L1', Z, F, POP, put(3)))
        return [main(invoke('CALLEXT', 1, Z, F, frame('A1', Z, STOP, *CTX, nt(23), switch)),
                     ext('A2', OPEN, nt(38, K, u(3))))]
    if n == 9:
        return [main(ext('A1', NEW, result=H),
                     ext('B1', nt(27, H, F), BIND, nt(26, Z, T), nt(28, Z, STOP),
                         arg=H, result=STOP), result=STOP)]
    if n == 10:
        return single(NEW, result=H)
    if n == 11:
        return single(*CTX, put(7), nt(50, tup(K, u(7, 16)), F),
                      nt(57, tup(K, u(8)), tup(F, u(7))),
                      nt(53, tup(K, u(7), u(9)), T), nt(57, tup(K, u(9)), tup(T, u(9))),
                      nt(33, Z, u(0, 64)), nt(27, H, T))
    if n in (12, 13):
        init = nt(66, tup(K, u(255)), u(255))
        if n == 13:
            return [main(ext('A1', *CTX)), main(ext('A2', OPEN, init,
                    nt(67, tup(K, u(1)), STOP), result=STOP), result=STOP)]
        return single(*CTX, init, nt(67, tup(K, u(1, 16)), u(256, 16)),
                      nt(68, tup(K, u(1)), u(255, 16)), nt(55, K, u(255, 16)))
    if n == 14:
        return single(*CTX, nt(51, array(u(1, 16), u(7), b(b'\1'), u(8)), STOP), result=STOP)
    if n == 15:
        return single(*CTX, *(put(i, u(i)) for i in range(1, 33)), put(9, u(1)),
                      nt(54, tup(u(32), u(33))), nt(58, array(u(33), u(1)), array(u(32), u(9))),
                      nt(51, array(u(32), u(5), u(34), u(6))), nt(46, array(u(32), u(34)), T))
    if n == 16:
        a, c, d = map(b, 'abc')
        return single(*CTX, *(put(1, key) for key in (d, a, c)),
                      nt(36, tup(u(0), u(1)), tup(u(1, 32), array(a))), nt(62, a),
                      nt(36, tup(u(1), u(1)), tup(Z, array(d))),
                      nt(37, tup(a, u(1)), tup(c, array(c))),
                      nt(37, tup(c, u(1)), tup(Z, array(d))))
    if n == 17:
        def reads(g, m):
            return step('GGET', K, g), step('MGET', K, m)

        return [main(ext('A1', step('GPUT', [K, u(4)]), step('MPUT', [K, u(5)]),
                         invoke('CALL', 0, Z, F, frame('L1', Z, F, *reads(u(4), u(5))), mode=13),
                         invoke('CALLEXTVIEW', 1, Z, F, frame('B1', Z, F, *reads(u(4), Z))),
                         step('GPUT', [K, Z])), ext('A2', *reads(Z, u(5))))]
    if n == 18:
        return [main(ext('A1', *(step('GPUT', [u(i), u(1)]) for i in range(1, 41))),
                     ext('B1', step('GPUT', [u(1), u(2)]), step('GPUT', [u(2), Z]),
                         step('GPUT', [u(41), u(1)]), step('GPUT', [u(42), u(1)], STOP),
                         result=STOP), result=STOP)]
    if n == 19:
        return [main(ext('A1', *(step('MPUT', [u(i), u(1)]) for i in range(1, 25))),
                     ext('B1', step('MONCE', [u(1), u(2)]), step('MGET', u(1), u(2))),
                     ext('A2', step('MTAKE', u(1), u(1)), step('MONCE', [u(1), u(3)]),
                         step('MPUT', [u(2), Z]), step('MGET', u(1), u(3)), step('MGET', u(2), Z)))]
    if n == 20:
        return single(nt(81, K, T), nt(81, K, F), step('MONCE', [K, u(9)], STOP), result=STOP)
    if n == 21:
        return single(step('MPUT', [K, u(7)]), step('MPUT', [K, Z]), step('MGET', K, Z),
                      step('MTAKE', K, STOP), result=STOP)
    if n in (22, 23, 24):
        original = {22: b'abcdef', 23: b'abc', 24: b'abcd'}[n]
        start = step('MPUT', [K, b(original)])
        if n == 22:
            return single(start, patch(original, [(1, 2, b'XYZ'), (4, 1, b'Q')]),
                          step('MTAKE', K, b('aXYZdQf')), step('MGET', K, Z))
        if n == 23:
            return single(start, patch(original, [(1, 1, b'X')]),
                          patch(original, [(2, 1, b'Y')], stale=True), result=STOP)
        return single(start, patch(original, [(1, 2, b'X'), (2, 1, b'Y')]), result=STOP)
    if n == 25:
        body = frame('L1', Z, STOP, step('MGET', K, u(3)), step('MTAKE', K, STOP))
        return single(step('MPUT', [K, u(3)]), invoke('CALL', 0, Z, STOP, body, mode=13), result=STOP)
    assert n == 26
    pure = frame('L1', Z, STOP, nt(26, Z, STOP))
    return single(*CTX, invoke('CALL', 0, Z, STOP, pure, mode=21), result=STOP)



def callbacks(r, n, tx):
    p, a, other = r.p, r.accounts['A'], r.accounts['B']
    user = '004ea40261df0a915054c8f9ce8c44d80838e00c09'

    def pay(i, *ops, result=F):
        return frame('Ah65', transfer(p, i), result, *ops)

    def deferred(*ops, result=F):
        return frame('Ah50', Z, result, *ops)

    if n == 27:
        return [pay(2, *CTX, nt(1), nt(2), POP),
                deferred(nt(26, Z, T)), deferred(nt(26, Z, F))]
    if n == 28:
        return [pay(2, *CTX, nt(1, H), nt(2, Z, STOP), result=STOP)]
    if n == 29:
        return [pay(1, nt(23), nt(2, Z, STOP), result=STOP)]
    if n == 30:
        return [pay(1, nt(1)), main(ext("A1", NEW, nt(1, H, STOP), result=STOP), result=STOP)]
    if n == 31:
        lib = frame('L1', Z, F, *CTX, put(7), nt(2))
        return [frame('Bh65', transfer(p, 3), F, invoke('CALL', 0, Z, F, lib, mode=5)),
                deferred(nt(38, K, u(7)), nt(28, Z, X))]
    if n == 32:
        return [pay(2, *CTX, put(2), nt(2)), main(ext('A1', OPEN, put(7), POP)),
                deferred(nt(60, K, u(7)), nt(26, Z, T))]
    if n in (33, 34):
        flag = nt(26, Z, T)
        return [pay(1, *CTX, nt(1, H), nt(30), NEW),
                deferred(flag) if n == 33 else deferred(flag, nt(28, Z, STOP), result=STOP)]
    if n == 35:
        ops = [item for key in 'xyz' for item in (nt(21, b(key), H), nt(1, H))]
        return [pay(4, *ops), deferred(nt(28, Z, b('z'))), deferred(nt(28, Z, b('y')), result=T)]
    if n == 36:
        return [pay(1, nt(1)), deferred(NEW, nt(1, H, STOP), result=STOP)]
    if n == 37:
        permit = frame('Ah55', transfer(other, 3), F, nt(2), nt(23))
        payable = frame('Bh65', transfer(a, 3), F, nt(26, Z, T), nt(1))
        return [main(ext('A1', NEW, result=H), BIND, action(a, other, 3, permit, payable), POP),
                frame('Bh50', Z, F, nt(26, Z, F)), deferred(nt(28, Z, X))]
    if n == 38:
        return [frame('Ah55', transfer(other, 2), STOP,
                      step('CALLEXTVIEW', Z, STOP, immediate=bytes([0, 0, 0, 0, 1])))]
    if n == 39:
        nested = pay(2, action(p, user, 1, result=STOP, kind=1, disabled=True), result=STOP)
        return [main(action(p, a, 2, nested, result=STOP, kind=1), result=STOP)]
    if n == 40:
        script, = [key[2:] for key in r.pre if key.startswith('0b05')]
        body = frame('L1', Z, F, step('MONCE', [K, u(1)]))
        return [frame('S', witness(0x77, other, i), verdict, invoke('CALL', 0, Z, F, body, mode=5))
                for i, verdict in ((2, T), (1, F))] + [
                    frame('Bh65', transfer(script, 1), F, step("MGET", K, Z))]
    if n == 41:
        return [frame('S', witness(0x77, other, 1), STOP,
                      step('CALLEXT', Z, STOP, immediate=bytes([0, 0, 0, 0, 1])))]
    empty = step('GGET', K, Z), step('MGET', K, Z)

    def save(i):
        return step('GPUT', [K, u(i)]), step('MPUT', [K, u(i)])

    if n == 42:
        def attempt(i):
            return pay(i, *empty, *CTX, nt(2), *save(i), step('LOG1', [K, u(i)]))

        return [attempt(2), main(result=T), attempt(1), deferred(nt(28, Z, X))]
    if n == 43:
        key = 'cd00'+a+'73'
        assert key not in r.pre
        cell = r.post[key]
        assert int(cell[:10], 16) == r.block['height'] and int(cell[10:18], 16) == 2100
        assert cell[18:] == '000000000207'
        return [pay(1, *CTX, put(5), nt(2), step('SNEW', [b('s'), u(7), u(1)])),
                pay(2, OPEN, nt(30), nt(21, b('y'), H), nt(1, H), step('SDEL', b('s')), result=T),
                deferred(nt(28, Z, X), nt(38, K, u(5)))]
    if n in (44, 45):
        large = b(b'\xab' * 1099)
        return [main(*(step('LOG1', [u(1), large]) for _ in range(8)), result=T),
                main(step('LOG1', [u(1), b(b'\xab' * (799 if n == 44 else 800))],
                          VOID if n == 44 else STOP), result=F if n == 44 else STOP)]
    assert n == 46
    if tx == 1:
        return [pay(1, *empty, NEW, nt(1), *save(1)), deferred()]
    return [pay(2, *empty, NEW)]


FAULT = {2: 704, 4: 717, 6: 715, 7: 714, 9: 712, 10: 509, 13: 728, 14: 703, 18: 406,
         20: 428, 21: 425, 23: 425, 24: 425, 25: 222, 26: 707, 28: 653, 29: 653,
         30: 653, 34: 711, 35: 0, 36: 653, 38: 325, 39: [223, 604], 41: 329, 45: 411}
INT_ENTRY = [96, 48, 48, 48, 48, 48, 48, 48, 48, 48, 48, 48, 96, 48, 48, 48,
             48, 48, 48, 48, 48, 48, 48, 48, 48, 48, 240, 80, 80, 128, 160, 208,
             160, 160, 240, 160, 368, 80, 128, 208, 64, 288, 240, 96, 96, 240]


def intent(r, attempts):
    n = int(r.key[4:])
    assert len(attempts) == (2 if n == 46 else 1)
    for index, attempt in enumerate(attempts, 1):
        roots = simple(n) if n <= 26 else callbacks(r, n, index)
        r.transaction(index, attempt, roots, FAULT.get(n))
    assert r.entry_c == INT_ENTRY[n-1], (r.key, r.entry_c)
    assert r.block['outcome'] == ('REJECT' if n in FAULT else 'ACCEPT')
    if n in (40, 42, 43, 44, 45, 46):
        r.inferred.append({
            40: 'MONCE succeeds twice after script refusal. Recipient sees nil.',
            42: 'After losing ballot the second trial sees nil twice and recreates x. One D.',
            43: 'SDEL and y registration lose ballot. Surviving D reads x and 5. Cell retained.',
            44: 'Reverted 8800 still charged. The 800-byte log resumes.',
            45: 'Reverted 8800 still charged. The 801-byte log does not resume.',
            46: 'Fresh G/M reads and creation after a transaction boundary in the same block.',
        }[n])
    return ({13: 40, 28: 40, 40: 80, 42: 160, 43: 80, 44: 80, 45: 80}.get(n, 0),
            {42: 4, 43: 1045, 44: 9600, 45: 8800}.get(n, 0))



def edge(r):
    code = r.reference if r.reference != '-' else CASES[r.key]['observe'].split(',')[0]
    r.reference = code
    e = EDGES[code]
    assert e['decision'] == r.block['outcome']
    return e, NODES[e['source']], NODES[e['target']]


def get(key, value):
    return step("SGET", u(ord(key)), u(value) if isinstance(value, int) else value)


def set_status(key, value):
    return step("SPUT", [u(ord(key)), u(value)])


def qbyte(digits):
    return int(digits or '0', 4)


def equal_fields(row, **values):
    for name, value in values.items():
        assert row[name] == str(value), (row['id'], name, row[name], value)


def order(r, attempts):
    attempt, = attempts
    e, src, dst = edge(r)
    profile, op = src['profile'], e['op']
    opcode, digits = op[0], op[1:]
    p, a = r.p, r.accounts['A']
    before = int(src['enrolled']), src['queue'].replace('-', '')
    m, q = before
    equal_fields(src, q_byte=qbyte(q))
    assert slots(r.pre, a) == {'m': (2, m), 'q': (2, qbyte(q))}
    funds = int(src['A_HAC'])
    assert balance(r.pre, a) == funds * UNIT
    message = view(34, Z, b(bytes([ord(opcode), int(digits[0]), int(digits[1:] or '0')])))
    roots, calls, registrations, working = [], [], [], []
    staged = drain = ''
    fault, fallback, ballot = None, False, '01'

    def write_q():
        working.append(str(qbyte(q)))
        return set_status('q', qbyte(q))

    if opcode in 'PC':
        who = int(digits)
        check = view(3, b(bytes.fromhex(a+'01')), u(funds*UNIT, 64))
        if funds < who:
            roots.append(main(check, result=T))
            calls.append('low')
            fallback = True
        else:
            dest = (p if opcode == 'C' else {
                1: '00745409c810a4d12519764d852b39b6b1a1739b0c',
                2: '00faf36ee70895dbb7a1ac95e7f208873d95992936',
                3: '007a03383b4ac06fa8ad8c42106790d1c900dec121'}[who])
            staged = op
            ops = [payer(p), message, get('m', m), get('q', qbyte(q))]
            fallback = digits not in q if opcode == 'C' else not q.startswith(digits)
            calls.append(op + ('~' if fallback else ''))
            if not fallback:
                q = q.replace(digits, '')
                ops.append(write_q())
                if opcode == 'C':
                    m &= ~(1 << (who-1))
                    ops.append(set_status('m', m))
                funds -= who
            permit = frame('Ah55', transfer(dest, who), T if fallback else Z, *ops)
            status = STOP if fallback else Z
            roots.append(main(check, action(a, dest, who, permit,
                                           result=STOP if fallback else VOID), result=status))
        ballot = '02' if fallback else '01'
        ast = 1 + int(fallback)
    else:
        assert opcode in 'JRL'
        rounds = [digits, digits[::-1]] if opcode == 'R' else [digits]
        ast = 0
        for index, group in enumerate(rounds):
            pending = ''
            accepted = True
            # The first R group loses its vote, so the retry gets the original
            # mask and queue and a fresh volatile merge flag.
            m, q = before
            ast += int(len(group) > 1)
            for digit in group:
                i = int(digit)
                ast += 1
                staged += 'J'+digit
                ops = [get('m', m)]
                if (1 << (i-1)) & m:
                    roots.append(frame('Ah65', transfer(p, i), T, *ops))
                    accepted = False
                    calls.append('B'+digit+'~')
                    continue
                m |= 1 << (i-1)
                ops.append(set_status('m', m))
                if profile in ('MERGE', 'SHARED'):
                    ops.append(get('q', qbyte(q)))
                    q += digit
                    ops.append(write_q())
                    if profile == 'MERGE':
                        ops.append(nt(81, u(1), F if pending else T))
                    if not pending:
                        ops.append(nt(1))
                        pending = 'n'
                    elif profile == 'SHARED':
                        ops.append(nt(1, Z, STOP))
                        pending += '!'
                        fault = 653
                else:
                    ops.extend((nt(21, b(bytes([i])), H), nt(1, H)))
                    pending += digit
                calls.append('B'+digit+('!' if fault else ''))
                roots.append(frame('Ah65', transfer(p, i), STOP if fault else Z, *ops))
                if fault:
                    break
            registrations.append(pending)
            if fault:
                ballot = '-'
                break
            if index == 0 and opcode == 'R':
                roots.append(main(result=T))
                calls.append('vote~')
                ast += 1
                continue
            if not accepted:
                ast += 1
                fallback = True
                ballot = '04' if index else '02'
                m, q = before
                break
            ballot = '02' if index else '01'
            drain = pending[::-1]
            for count, digit in enumerate(drain):
                if digit == 'n':
                    ops = [get('m', m), get('q', qbyte(q))]
                else:
                    ops = [nt(28, Z, b(bytes([int(digit)]))), get('q', qbyte(q))]
                    if profile == 'SUFFIX':
                        ops.extend((step('MGET', u(1), u(count) if count else Z),
                                    step('MPUT', [u(1), u(count+1)])))
                        pos = len(q) - count
                    else:
                        assert profile in ('APPEND', 'FRONT')
                        pos = len(q) if profile == 'APPEND' else 0
                    q = q[:pos]+digit+q[pos:]
                    ops.append(write_q())
                veto = opcode == 'L' and count == len(drain)-1
                roots.append(frame('Ah50', Z, T if veto else Z, *ops, message))
                if veto:
                    fault = 0
            if fault is None:
                funds += sum(map(int, group))
    if fault is not None:
        m, q = before
    assert r.block['outcome'] == ('ACCEPT' if fault is None else 'REJECT')
    r.transaction(1, attempt, roots, fault)
    assert slots(r.post, a) == {'m': (2, m), 'q': (2, qbyte(q))}
    assert balance(r.post, a) == funds * UNIT
    equal_fields(dst, enrolled=m, queue=q or '-', q_byte=qbyte(q), A_HAC=funds)
    get_count, set_count = r.counts['SGET'], r.counts['SPUT']
    storage = 8*get_count + 64*set_count
    equal_fields(e, staged=staged or '-', calls='>'.join(calls), registrations='/'.join(registrations) or '-',
                 ballot=ballot, drain=drain or '-', working_q='>'.join(working) or '-',
                 F_zhu=int(fallback), ast_n=ast, entry_C=r.entry_c, SGET=get_count, SPUT=set_count,
                 local_S=storage, kept_S=storage if fault is None else 0)
    r.inferred.append(f"{profile} {op} registrations {e['registrations']} drain {e['drain']} "
                      f"q writes {e['working_q']} final {qbyte(q)}")
    return 40*ast, storage



ISSUER = '001c916c16e20feda7d4cf9a90a259425af3415735'
SIGNERS = {1: '00f150c2ebae36f38cae7fc4be3ba392470e0d2655',
           2: '00388929a887a6a9a419fb3e6af4ddda11adf776fe'}


def grant(r, attempts):
    attempt, = attempts
    e, src, dst = edge(r)
    op, profile = e['op'], src['profile']
    p, merchant, library = r.p, r.accounts['B'], r.accounts['L']
    marker = int(src['status_b'])
    script = slots(r.pre, merchant)['s'][1]
    assert script.startswith('05')
    opening = marker
    roots, reads, statuses, ballot = [], [], [], []
    deferred = admin = tried = '-'
    paid = fallback = 0
    fault = None
    effect = 'keep'
    signers = 'I'

    def signature(a):
        return view(9, b(bytes.fromhex(a)), T)

    if op in ('revoke', 'renew'):
        change = 0 if op == 'revoke' else 2
        ok = marker in (1, 3) if op == 'revoke' else marker == 0
        ops = [payer(p), signature(ISSUER), get('e', marker)]
        if ok:
            effect = {0: 'grantN', 1: 'cancelO', 3: 'closeOld'}[marker]
            marker = tried = change
            ops.append(set_status('e', marker))
        else:
            fallback = 4 if op == 'revoke' else 5
        ret = F if ok else T
        admin = 'false' if ok else 'true'
        ballot.append('01' if ok else '02')
        body = frame('B2', u(change), ret, *ops)
        roots.append(main(invoke('CALLEXT', 1, u(change), ret, body), result=ret))
    else:
        orders = {'old': [1], 'fresh': [2], 'batch': [1, 2]}[op]
        signers = '+'.join('O' if i == 1 else 'N' for i in orders)
        for i in orders:
            ok = (marker == 1 or (marker == 2 and profile == 'UNION')) if i == 1 else marker == 2
            reads.append(str(marker))
            ret = F if ok else T
            statuses.append('false' if ok else 'true')
            ballot.append('01' if ok else '02')
            read = frame('B3', Z, u(marker), get('e', marker))
            check = frame('L1', u(i), ret, signature(SIGNERS[i]),
                          invoke('CALLEXTVIEW', 0, Z, u(marker), read))
            lock = frame('S', witness(0xaa, merchant, i), ret, payer(p),
                         invoke('CALLUSEVIEW', 0, u(i), ret, check))
            children = [lock]
            if ok:
                ops = [get('s', addr(script)), get('e', marker), set_status('e', marker+2)]
                if i == 2:
                    ops.append(nt(1))
                children.append(frame('Bh65', transfer(script, i), Z, *ops))
                assert not paid
                paid = i
                effect = 'useN' if i == 2 else ('useO' if marker == 1 else 'breachO')
                marker = tried = marker+2
            else:
                fallback += i
            roots.append(main(action(script, merchant, i, *children, result=VOID if ok else STOP),
                              result=Z if ok else STOP))
        if paid == 2:
            batch = op == 'batch'
            deferred = 'true' if batch else 'false'
            roots.append(frame('Bh50', Z, T if batch else F, get('e', marker),
                               view(34, Z, b(bytes([int(batch)])))))
            if batch:
                fault = 0
                effect = 'keep'
                marker = opening
    r.transaction(1, attempt, roots, fault)
    assert r.block['outcome'] == ('ACCEPT' if fault is None else 'REJECT')
    retained = paid if fault is None else 0
    for state, node in ((r.pre, src), (r.post, dst)):
        assert slots(state, merchant) == {'e': (2, int(node['status_b'])), 's': (9, script)}
        assert slots(state, library) == {'e': (2, 7)}
        assert balance(state, merchant) == UNIT*int(node['receiver_hac'])
        assert balance(state, script) == UNIT*int(node['script_hac'])
    arrived = int(src['receiver_hac']) + retained
    old = int(src['old_hac']) + int(effect == 'useO')
    fresh = int(src['fresh_hac']) + 2*int(effect == 'useN')
    stale = int(src['stale_hac']) + int(effect == 'breachO')
    phase = ('revoked' if effect in ('cancelO', 'closeOld') else
             'renewed' if effect == 'grantN' else src['phase'])
    # The issuer's liability is separate from the program's consumed marker.
    holder = 'O' if phase == 'old' and not old else ('N' if phase == 'renewed' and not fresh else '-')
    assert arrived == old + fresh + stale
    equal_fields(dst, status_b=marker, script_hac=5-arrived, receiver_hac=arrived,
                 phase=phase, old_hac=old, fresh_hac=fresh, stale_hac=stale,
                 valid=int(not stale), goal=int(bool(fresh)), holder=holder,
                 open_hac={'O': 1, 'N': 2, '-': 0}[holder])
    ast = len(ballot) + ballot.count('02')
    storage = 8*r.counts['SGET'] + 64*r.counts['SPUT'] + 160*int(bool(paid))
    equal_fields(e, extra_signers=signers, admin_return=admin, lock_reads='/'.join(reads) or '-',
                 lock_returns='/'.join(statuses) or '-', payable_hac=paid, tried_b=tried,
                 selection='/'.join(ballot), deferred=deferred, attempted_f_zhu=fallback,
                 retained_f_zhu=fallback if fault is None else 0, paid_hac=retained,
                 rights_effect=effect, attempts=ast, entry_c=r.entry_c, status_s=storage,
                 retained_status_s=storage if fault is None else 0)
    r.inferred.append(f"{profile} {op} reads {e['lock_reads']} proposed e {tried} "
                      f"retained e {marker} effect {effect} owed {holder}")
    return 40*ast, storage



def alternate(r, n, pos):
    """Ordinary variants and typed next-step probes. Setup blocks stay separate."""
    if n == 2:
        return [main(ext('A1', *CTX, put(1), nt(30)), ext('B1', NEW), ext('A2', NEW))]
    if n == 4:
        one = b(b'\1')
        return [main(ext('A1', *(nt(21, b(bytes([i])), H) for i in range(1, 128)),
                         nt(24, one), nt(30), POP), ext('A2', nt(21, one, H),
                                                       nt(24, one), nt(28, Z, one)))]
    if n == 6:
        callee = frame('A3', Z, F, nt(26, Z, T), nt(23), POP, nt(28, Z, X))
        return [main(ext('A1', *CTX, invoke('CALLSELF', None, Z, F, callee)))]
    if n == 7:
        depth = 9 if pos == 3 else 10
        callee = frame('A3', H, F, *([nt(23)]*depth), nt(26, Z, F), *([POP] if depth == 10 else []), BIND)
        return [main(ext('A1', *CTX, invoke('CALLSELF', None, H, F, callee), nt(28, Z, X)))]
    if n == 9:
        return [main(ext('A1', NEW, result=H),
                     ext('A2', nt(27, H, T), BIND, nt(26, Z, T), nt(28, Z, X), arg=H))]
    if n == 10:
        return [main(ext('A1', NEW, result=H))]
    if n == 13:
        init = tup(K, u(255))
        second = (main(ext('A2', nt(66, init, STOP), result=STOP), result=STOP) if pos == 5 else
                  main(ext('A2', OPEN, nt(66, init, u(255)), nt(67, tup(K, u(1, 16)), u(256, 16)))))
        return [main(ext('A1', *CTX)), second]
    if n == 14:
        return [main(ext('A1', *CTX, nt(51, array(u(1, 16), u(7), b(b'\0\1'), u(8))),
                         nt(33, Z, u(2, 64))))]
    if n == 18:
        return [main(ext('A1', *(step('GPUT', [u(i), u(1)]) for i in range(1, 41))),
                     ext('B1', step('GPUT', [u(1), u(2)]), step('GPUT', [u(2), Z]),
                         step('GPUT', [u(41), u(1)]), step('GGET', u(1), u(2)),
                         step('GGET', u(41), u(1))))]
    if n == 20:
        return [main(ext('A1', nt(81, K, T), nt(81, K, F), step('MTAKE', K, T),
                         step('MONCE', [K, u(9)]), step('MGET', K, u(9))))]
    if n == 21:
        return [main(ext('A1', step('MPUT', [K, u(7)]), step('MPUT', [K, Z]),
                         step('MGET', K, Z), step('MGET', K, Z)))]
    if n in (23, 24):
        original = b'abc' if n == 23 else b'abcd'
        patches = ([patch(original, [(1, 1, b'X')]), patch(b'aXc', [(2, 1, b'Y')])]
                   if n == 23 else [patch(original, [(1, 2, b'X'), (3, 1, b'Y')])])
        return [main(ext('A1', step('MPUT', [K, b(original)]), *patches, step('MGET', K, b('aXY'))))]
    if n == 25:
        callee = frame('L1', Z, F, step('MGET', K, u(3)), step('MTAKE', K, u(3)))
        return [main(ext('A1', step('MPUT', [K, u(3)]), invoke('CALL', 0, Z, F, callee, mode=5)))]
    if n == 26:
        callee = frame('L1', Z, F, nt(26, Z, T))
        return [main(ext('A1', *CTX, invoke('CALL', 0, Z, F, callee, mode=13)))]
    p, a, other = r.p, r.accounts['A'], r.accounts['B']

    def pay(i, *ops):
        return frame('Ah65', transfer(p, i), F, *ops)

    def deferred(*ops):
        return frame('Ah50', Z, F, *ops)

    yes, no = deferred(nt(26, Z, T)), deferred(nt(26, Z, F))
    if n == 28:
        return [pay(2, *CTX, nt(1, H), nt(1)), no, yes]
    if n == 29:
        return [pay(1, nt(23), nt(1)), no]
    if n == 30:
        return [pay(1, nt(1), NEW, nt(1, H)), main(ext('A1')), yes, no]
    if n == 34:
        return [pay(1, *CTX, nt(30), NEW, nt(1, H)), deferred(nt(26, Z, T), nt(28, Z, X))]
    if n == 35:
        ops = [item for key in 'xyz' for item in (nt(21, b(key), H), nt(1, H))]
        return [pay(4, *ops), *(deferred(nt(28, Z, b(key))) for key in 'zyx')]
    if n == 36:
        return [pay(1, nt(1)), deferred(NEW)]
    if n == 38:
        read = frame('B1', Z, F, step('NTENV', [], addr(a), immediate=b'\1'))
        return [frame('Ah55', transfer(other, 2), F, invoke('CALLUSEVIEW', 0, Z, F, read)),
                frame('Bh65', transfer(a, 2), F)]
    if n == 39:
        return [main(action(p, a, 2, pay(2), kind=1))]
    if n in (40, 41):
        return callbacks(r, 40, 1)[1:]
    if n == 42:
        return callbacks(r, 42, 1)
    if n == 43:
        if pos == 2:
            return [main(ext('A2', step('SLOAD', b('s'), u(7)), result=u(7)))]
        return [pay(1, *CTX, put(5), nt(2), step('SNEW', [b('s'), u(7), u(1)])),
                frame('Ah65', transfer(p, 2), STOP, nt(30, Z, STOP))]
    if n in (44, 45):
        roots = callbacks(r, 44, 1)
        if pos == 4:
            roots[1] = main(*roots[1][3], step('LOG1', [u(1), u(1)], STOP), result=STOP)
        return roots
    assert n == 46
    return [main(ext('A1', step('GGET', K, Z), step('MGET', K, Z)))]


def control_positions(n):
    if n in (7, 13):
        return [3, 5]
    if n in (43, 44):
        return [2, 4]
    if n == 42 or n == 46:
        return [2]
    if n in FAULT or n == 40:
        return [3]
    return []



def service(r):
    """Follow winning reservations independently from the encoded program queue."""
    e, src, dst = edge(r)
    owed = src['owed'].replace('-', '')
    valid = int(src['valid'])
    op = e['op']
    kind, seq = op[0], op[1:]
    if e['decision'] == 'REJECT':
        result = 'duplicate' if r.exits == ['653'] else 'late'
    elif e['F_zhu'] == '1':
        result = 'fallback'
    elif kind in 'JR':
        owed += seq[::-1] if kind == 'R' else seq
        result = 'book'
    else:
        assert seq in owed and kind in 'PC'
        if kind == 'C':
            result = 'refund'
        elif owed[0] == seq:
            result = 'pay'
        else:
            result, valid = 'overtake', 0
        owed = owed.replace(seq, '')
    equal_fields(e, result=result)
    equal_fields(dst, owed=owed or '-', valid=valid)
    for ledger, node in ((r.pre, src), (r.post, dst)):
        queued = node['queue'].replace('-', '')
        assert sorted(queued) == sorted(node['owed'].replace('-', ''))
        assert int(node['A_HAC']) == sum(map(int, queued))
        paid = ''
        for index, person in enumerate('XYZ', 1):
            total = balance(ledger, who(r, 'ORD '+person))
            assert total in (0, index*UNIT) and total == int(node[person+'_HAC'])*UNIT
            if total:
                paid += str(index)
        equal_fields(node, paid=paid or '-', goal=int(len(paid) == 3))
        assert len(set(paid+queued)) == len(paid+queued)
        assert int(node['enrolled']) == sum(1 << (int(x)-1) for x in queued+paid)


def published(r):
    """Only winning legs and closing selections can appear on the receipt."""
    if r.block['outcome'] == 'REJECT':
        assert r.pre == r.post and 'receipts' not in r.block
        return '-'
    actual = []
    got, _ = publication(r.block, r.p, actual)
    path, legs = [], []
    p = r.p

    def leg(a, dest, i, kind=1):
        return a, dest, 1, i*UNIT, kind

    def fallback(i):
        return p, who(r, 'O'), 1, i, 1

    if r.key.startswith('INT'):
        n = int(r.key[4:])
        a, other = r.accounts['A'], r.accounts['B']
        if n in (40, 42, 43, 44):
            path.append((1, (int(n in (40, 43)),), '02'))
        if n == 46:
            assert not got and actual == [[leg(p, a, 1)], [leg(p, a, 2)]]
            return '-'
        if n == 37:
            legs.append(leg(a, other, 3, 14))
        if n == 40:
            script, = [z[2:] for z in r.pre if z.startswith('0b05')]
            legs.append(leg(script, other, 1, 14))
        if n in (27, 31, 32, 33, 42, 43):
            legs.append(leg(p, a, {27: 2, 31: 3, 32: 2}.get(n, 1)))
        if n == 43:
            legs.append(leg(p, '004ea40261df0a915054c8f9ce8c44d80838e00c09', 1))
    elif r.key.startswith('ORD'):
        e = EDGES[r.reference]
        op, a = e['op'], r.accounts['A']
        digits = op[1:]
        if e['F_zhu'] == '1':
            legs.append(fallback(1))
        elif op[0] in 'PC':
            dest = p if op[0] == 'C' else who(r, 'ORD '+'XYZ'[int(digits)-1])
            legs.append(leg(a, dest, int(digits), 14))
        else:
            if len(digits) == 2:
                path.append((1, (1, int(op[0] == 'R')), '03'))
            for digit in digits[::-1] if op[0] == 'R' else digits:
                legs.append(leg(p, a, int(digit)))
        path.append((1, (1,), e['ballot']))
    else:
        e = EDGES[r.reference]
        merchant = r.accounts['B']
        script = slots(r.pre, merchant)['s'][1]
        for z, choice in enumerate(e['selection'].split('/')):
            i = {'revoke': 4, 'renew': 5, 'old': 1, 'fresh': 2, 'batch': 1+z}[e['op']]
            path.append((1, (1 if i >= 4 else 3+z,), choice))
            if choice == '02':
                legs.append(fallback(i))
            elif i < 4:
                legs.append(leg(script, merchant, i, 14))
    assert got == path and actual == [legs], (r.key, r.reference, got, path, actual, legs)
    return '+'.join(v for _, _, v in path) or '-'


def log_capture(r, repeat):
    """The separate log feature run reuses the primary bytes and parent."""
    for field in ('hash', 'wire', 'parent', 'child', 'changes'):
        assert repeat[field] == r.block[field]
    record = frames.Record(bytes.fromhex(repeat['receipts']))
    assert record.number(1) == 3 and record.take(32).hex() == repeat['hash']
    mask = {(record.var(), record.var()) for _ in range(record.var())}
    assert mask == {(4, 1), (4, 2)} and record.var() == 2
    events = [(tx, path, kind, v, bytes(data.b)) for tx in range(3)
              for path, kind, v, data in record.paths(mask)]
    record.finished()
    if r.key == 'INT-042':
        raw = bytes.fromhex(r.accounts['A']+'0800016b0000000201')
        expected = [(1, (0, 1), (4, 1), 1, raw)]
    else:
        raw = bytes.fromhex(r.p+'020100000008031f') + b'\xab'*799
        expected = [(1, (0, 1), (4, 1), 1, raw), (1, (0, 1), (4, 2), 1, b'\x01\x00')]
    assert events == expected


def costs(r, attempts, expected_j, expected_s, receiver=None):
    total = [sum(t['cost'][i] for t in attempts) for i in range(3)]
    assert total[2] == expected_s
    c_floor = r.entry_c
    rates = {'GPUT': 10, 'MPUT': 10, 'GGET': 5, 'MGET': 5, 'MTAKE': 12, 'MPATCH': 12,
             'MONCE': 12, 'LOG1': 20, 'SDEL': 28, 'ACTION1': 48, 'ACTION14': 48}
    for op, count in r.counts.items():
        c_floor += count * (16 if op[0] == 'N' and op[1:].isdigit() else rates.get(op, 0))
    assert total[0] >= c_floor
    if receiver:
        model = [list(map(int, t.split(','))) for t in receiver['local_crsj'].split('/')]
        assert model == [t['cost']+[expected_j if i == 0 else 0] for i, t in enumerate(attempts)]
    if r.block['outcome'] == 'ACCEPT':
        assert r.block['gas'][1:] == [[sum(t['cost']) + (expected_j if i == 0 else 0)]*2
                                      for i, t in enumerate(attempts)], (r.key, r.reference)
    else:
        assert attempts[-1]['error'] == r.block['error']
    return c_floor



def mutate_control(r, attempts):
    """Mutate a copy of the raw observations, bypassing the digest and TSV guards."""
    # Only the semantic event matcher can catch these edits. They preserve the
    # primary block, decision, meter totals, number of frames and outcome codes.
    mutations = {
        'INT-005': ('child-value', 'enter', 1, T, F),
        'INT-012': ('width', 'enter', 1, u(255), u(255, 16)),
        'INT-022': ('patch-result', 'enter', 1, b(sha256(b'aXYZdQf').digest()), b(bytes(32))),
        'INT-027': ('capture-empty', 'enter', 1, T, F),
        'INT-035': ('drain-order', 'enter', 1, b('z'), b('x')),
        'INT-037': ('permit-inheritance', 'enter', 3, T, F),
        'INT-039': ('host-stage', 'handler', 1, '', '01'),
        'INT-042': ('volatile-rollback', 'enter', 2, Z, u(2)),
        'INT-043': ('restored-record', 'enter', 2, u(5), Z),
        'INT-045': ('log-size', 'yield', 1, b(b'\xab'*800), b(b'\xab'*799)),
        'INT-046': ('transaction-reset', 'enter', 0, Z, u(1)),
        'ORD-011': ('retry-mask', 'enter', 3, u(0), u(3)),
        'ORD-021': ('late-vote', 'return', 3, T, Z),
        'GRT-025': ('review-message', 'handler', 1570, '01', '00'),
        'GRT-065': ('stale-marker', 'return', 8, u(4), u(2)),
    }
    if r.key not in mutations:
        return '-'
    title, tag, fid, old, new = mutations[r.key]
    bad = deepcopy(attempts)
    for event in bad[-1]['events']:
        if event[:2] != [tag, fid]:
            continue
        if tag == 'handler' and event[3]['value'] == old:
            event[3]['value'] = new
        elif tag == 'return' and event[3] == old:
            event[3] = new
        elif tag in ('enter', 'yield') and event[-1] and event[-1][-1] == old:
            event[-1][-1] = new
        else:
            continue
        break
    else:
        raise AssertionError((r.key, title, "missing mutation target"))
    try:
        check = Trace(r.key, r.block)
        MODELS[r.key[:3]](check, bad)
    except AssertionError:
        return title
    raise AssertionError((r.key, title, "failed to detect altered frame"))


def prepared(previous, candidate):
    """INT deployment is followed by explicit fixture endowments on a detached head."""
    assert previous['outcome'] == 'ACCEPT' and previous['height']+1 == candidate['height']
    assert candidate['wire'][22:86] == previous['hash']
    original, funded = state(previous, True), state(candidate)
    p = PAYERS['INT']
    script, = [key[2:] for key in funded if key.startswith('0b05')]
    credits = [script, '004ea40261df0a915054c8f9ce8c44d80838e00c09', *(contract(p, i) for i in (1, 2, 3))]
    expected = {'0b'+a: 'fa0101000000' for a in credits}
    assert not set(expected) & original.keys()
    expected['0b'+p] = 'f80165000000'
    assert original | expected == funded


def linked(previous, next_block):
    assert next_block['parent'] == previous.get('child', previous['parent'])
    assert next_block['height'] == previous['height'] + int(previous['outcome'] == 'ACCEPT')
    assert next_block['publication']['before'] == previous['publication']['after']


def named_steps(k, labels, blocks, rx):
    nxt = CASES[k]['next']
    if k.startswith('ORD'):
        branches = [[nxt.split()[0]]]
    elif nxt.startswith('Compare'):
        branches = [['old'], ['fresh']]
    elif nxt.startswith('Renew'):
        branches = [['renew', 'fresh']]
    elif nxt.startswith('Repeat old'):
        branches = [['old', 'revoke']]
    else:
        branches = [['fresh' if 'fresh' in nxt else 'old']]
    seen = []
    for branch in branches:
        last = 0
        for op in branch:
            pos = len(seen)+1
            e = EDGES[labels[pos]]
            assert e['source'] == EDGES[labels[last]]['target'] and e['op'] == op
            linked(blocks[last], blocks[pos])
            seen.append(e['id']+'>'+e['target'])
            last = pos
    assert ','.join(seen) == rx['next_evidence']
    return ','.join(seen)


def controls(r, blocks, traces):
    n = int(r.key[4:])
    expected = control_positions(n)
    actual = [i for i, z in enumerate(traces) if i >= 2 and any(t['frames'] for t in z)]
    assert actual == expected, (r.key, actual)
    notes = []
    for pos in expected:
        block = blocks[pos]
        attempt, = traces[pos]
        j.block(block, Counter(), full=True)
        probe = Trace(r.key, block)
        fault = {(13, 5): 709, (43, 4): 709, (44, 4): 411}.get((n, pos))
        probe.transaction(1, attempt, alternate(probe, n, pos), fault)
        assert block['outcome'] == ('ACCEPT' if fault is None else 'REJECT')
        if fault is not None:
            assert attempt['error'] == block['error']
        if pos == 2 and n in (42, 44):
            log_capture(r, block)
            assert traces[1] == traces[2]
            label = 'log-only'
        elif n == 40 or (pos == 2 and n in (43, 46)):
            linked(r.block, block)
            label = 'next'
        else:
            prepared(blocks[pos-1], block)
            label = 'alternative'
        notes.append(f"{pos}:{label}:{probe.exits[0]}:{len(probe.calls)}")
    if n in (27, 40):
        linked(r.block, blocks[2])
        assert blocks[2]['outcome'] == ('REJECT' if n == 40 else 'ACCEPT')
        assert not traces[2][0]['frames']
        notes.append('2:no-entry:'+blocks[2]['outcome'])
    return ','.join(notes) or '-'


MODELS = {'INT': intent, 'ORD': order, 'GRT': grant}


def trace_case(k, packet, traces, rx, stats, edges):
    is_intent = k.startswith('INT')
    labels = [x for x in packet['notes'] if x.startswith(('ORDER-', 'GRANT-'))]
    primary = 1 if is_intent else labels.index(CASES[k]['observe'].split(',')[0])
    blocks = packet['blocks']
    assert rx['positions'] == str(primary) and rx['scope'] == 'strict'
    assert blocks[primary]['outcome'] == CASES[k]['decision'] == rx['decision']
    if is_intent:
        assert not labels
        prepared(blocks[0], blocks[1])
        selected = [(primary, '-')]
    else:
        assert len(labels) == len(blocks)
        selected = list(enumerate(labels))
    total = Counter()
    for pos, label in selected:
        b0 = blocks[pos]
        r = Trace(k, b0)
        r.reference = label
        txs = traces[pos]
        try:
            ast, storage = MODELS[k[:3]](r, txs)
            if k.startswith('ORD'):
                service(r)
            ballot = published(r)
            floor = costs(r, txs, ast, storage, rx if pos == primary else None)
        except Exception:
            print("At", k, pos, label, flush=True)
            raise
        if label != '-':
            edges[label] += 1
        total.update(blocks=1, frames=len(r.calls), sites=sum(r.counts.values()),
                     callbacks=len(r.callbacks), interrupted=len(r.stops))
        if pos == primary:
            j.block(b0, Counter(), full=True)
            assert ballot == rx['selections']
            focal, c_floor, j_cost, s_cost = r, floor, ast, storage
    stats.update(total)
    negative = mutate_control(focal, traces[primary])
    if negative != '-':
        stats['negative'] += 1
    if is_intent:
        extra = controls(focal, blocks, traces)
        stats['controls'] += len(control_positions(int(k[4:])))
    else:
        extra = named_steps(k, labels[primary:], blocks[primary:], rx)
    row = CASES[k]
    return dict(id=k, rule=row['rule'], basis=row['basis'], reach=row['reach'],
                reference=focal.reference, block=primary, hash=focal.block['hash'],
                predicted=row['decision'], observed=focal.block['outcome'],
                publication=focal.block['publication']['status'], exit='/'.join(focal.exits),
                entry_C=focal.entry_c, C_floor=c_floor, local_crsj=rx['local_crsj'],
                S=s_cost, J=j_cost, ballot=rx['selections'],
                frame_results=','.join(focal.calls),
                callbacks=','.join(focal.callbacks) or '-',
                unresumed=','.join(focal.stops) or '-',
                operations=' '.join(focal.log) or '-',
                inferred=' '.join(focal.inferred) or '-',
                auxiliary=extra, mutation_rejected=negative,
                model_blocks=total['blocks'], model_frames=total['frames'],
                model_sites=total['sites'], model_callbacks=total['callbacks'],
                graph_blocks_in_order=','.join(labels) or '-')



def indexed(path):
    rows = {}
    assert path.is_file()
    with path.open(encoding='utf8') as stream:
        for row in csv.DictReader(stream, delimiter='\t'):
            k = row['id']
            if k in CASES:
                assert k not in rows
                rows[k] = row
    assert rows.keys() == CASES.keys()
    return rows


class Tables:
    """Bind the typed check to the same archived events and all TSV projections."""

    def __init__(self, folder):
        self.folder = folder
        self.pending = {}
        ids = {x.encode() for x in CASES}
        for name, fields in frames.FIELDS.items():
            path = folder/(name+'.tsv.zst')
            assert path.is_file()
            with j.contents(path) as stream:
                assert next(stream).decode().split() == ('id block tx '+fields).split()
                subset = set()
                for line in stream:
                    if line.split(b'\t', 1)[0] in ids:
                        digest = sha256(line).digest()
                        assert digest not in subset
                        subset.add(digest)
            self.pending[name] = subset
        self.emit = {key: self.compare(key) for key in self.pending}

    def compare(self, name):
        def verify(*values):
            line = '\t'.join('-' if v is None else str(v) for v in values)+'\n'
            self.pending[name].remove(sha256(line.encode()).digest())
        return verify

    def finish(self):
        assert not any(self.pending.values())


def recover(k, row, observer, summary, tables):
    counts, traces = Counter(), []
    assert row['level'] == 'BLOCK' and row['status'] == 'MATCH'
    assert observer['level'] == 'OBSERVER' and observer['status'] == 'MATCH' and not observer['blocks']
    for i, (block, text) in enumerate(zip(row['blocks'], observer['notes'], strict=True)):
        assert text.startswith('FRAME ')
        entry = json.loads(text[6:])
        assert entry['hash'] == block['hash'] and entry['result'] == block['outcome']
        txs = entry['attempts']
        assert len(txs) == int(block['wire'][150:158], 16)
        assert not txs[0]['events'] and txs[0]['frames'] == 0 and not any(txs[0]['cost'])
        counts.update(blocks=1, attempts=len(txs))
        for index, attempt in enumerate(txs):
            frames.transaction(attempt, (k, i, index), counts, tables.emit)
        traces.append(txs[1:])
    equal_fields(summary, meter='RECEIVER', **{name: counts[name] for name in frames.STATS})
    return traces


def run(journals, checks, output):
    assert Counter(k[:3] for k in CASES) == {'INT': 46, 'ORD': 94, 'GRT': 90}
    rx = indexed(checks/'receiver-cases.tsv')
    fs = indexed(checks/'frames/cases.tsv')
    tables = Tables(checks/'frames')
    observers = {}
    for line, row, raw in j.journal(j.source(journals, 'semantic_frames'), {'FRAMES.'+k for k in CASES}):
        k = row['id'][7:]
        assert k in CASES and k not in observers
        equal_fields(fs[k], line=line, digest=sha256(raw).hexdigest())
        observers[k] = row
    results, stats, edges = {}, Counter(), Counter()
    for line, row, _ in j.journal(j.source(journals, 'semantic_receivers'), set(CASES)):
        k = row['id']
        assert k not in results and int(fs[k]['source_line']) == line == int(rx[k]['line'])
        assert fs[k]['source'].removesuffix('.zst') == 'semantic_receivers.jsonl'
        try:
            traces = recover(k, row, observers.pop(k), fs[k], tables)
            result = trace_case(k, row, traces, rx[k], stats, edges)
        except Exception:
            print("At", k, "receiver line", line, flush=True)
            raise
        result.update(receiver_line=line, frame_line=fs[k]['line'], frame_digest=fs[k]['digest'])
        results[k] = result
    assert results.keys() == CASES.keys() and not observers
    assert set(edges) == set(EDGES) and len(edges) == 8028
    assert stats['negative'] == 15
    tables.finish()
    j.tsv(output, [results[k] for k in sorted(results)])
    print(f"{len(results)} primary cases, {len(edges)} distinct graph edges, "
          f"{sum(edges.values())} graph attempts", dict(stats))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('journals', type=Path)
    parser.add_argument('checks', type=Path)
    parser.add_argument('output', type=Path)
    run(**vars(parser.parse_args()))

