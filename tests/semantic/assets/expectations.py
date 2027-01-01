"""Bind retained balances, ordered titles and physical values to the frozen inputs.

Run from fullnodetest with JOURNAL_DIR OUT.tsv. The ledger oracle uses the
published bytes only. Diagnostic notes are not used to derive expectations.
"""
import csv
import hashlib
import json
import re
import sys
from collections import Counter
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "evidence"))
import accounting
from journals import by_id, journal, source, tsv
from blind import TOPICS, observe, quantities
from focal import DIA_GAPS, model_blocks

HAC = 10**8
ZHU = 10**240
NIL = {"-", "∅"}
PROJECTIONS = ("catalog/gates catalog/leases hvm/atomic-edges hvm/budget hvm/clearing "
               "hvm/custody hvm/due hvm/fractions hvm/rebates hvm/redemption "
               "hvm/rent-sequence hvm/rounding hvm/titles hvm/vintage").split()
MODELS = {k: v for name in PROJECTIONS for k, v in by_id(name).items()}
NODES = by_id("hvm/atomic-nodes")
# Independently derive the version-zero addresses of the public fixture
# labels from SHA-256(label), the compressed secp256k1 public key and HASH160.
# Pin those public addresses here so the checker needs no signing library.
ROLES = {
    "ASSET": {
        # K is contract 1 of issuer A.
        "A": "00dba011a7ea94eec71d38e61af25d1ccfb623d58c",
        "B": "008e3fb0a786af62ca66219443ec1ba1cdf38eb5da",
        "C": "00809d5412716a93ff946520b15e938aa0a332f7db",
        "D": "00d38c2b741c47a3e7ee94c62b4bd7118b5e54115b",
        "M": "00c7646a63ffe3386d6bd8b9b4f08facd83d748f43",
        "K": "012b4678297b7d63ee15163385cad9cfa67f421364",
    },
    "ATM": {
        # A is contract 1 of orders P.
        # B is contract 2 of orders P.
        "P": "00a95358af71fb2bd904355671335511d69ded7c62",
        "F": "00603e77e29fafce992477d76930d21a13a270a1a8",
        "M": "00783e2be79a6a9e546b873db7b8473f0b4fb2c546",
        "A": "012c3014635b7692618263c7cde9a66b9dfbe2bc4b",
        "B": "0199f50494018eba214042906aa38f55e209250f95",
    },
    "BUD": {
        # A is contract 1 of BUD W.
        # B is contract 2 of BUD W.
        "P": "00eada8be1365a6b0a94c81d5e7a6c6576abe631ac",
        "W": "009651c412f3976ee174f7d0f006b8152cec6f030e",
        "F": "00e60cd45cfd8dabcb6f9d2d320d732102cf77ba7f",
        "M": "0088d94ba4d0996dea0deadb6d71e71bab0a50d0d9",
        "A": "0192c238c01eb22a77596122eaf681e8c801598e26",
        "B": "01e088e97d813a2fe554451c925274f87cc1985c68",
    },
    "CHN": {
        "A": "000fe4838a4357f41f5e3a93f3dc70f43124aa11c3",
        "B": "005234ec86f970d45c9fd9a523b9575cc12aa3dbdf",
        "P": "0034995d11564ab53c33cec59042c5290551dc2498",
        "M": "003ca2081fb800b9c313fe6b04d934c01083d76f63",
    },
    "CLR": {
        # A is contract 1 of credit P.
        # B is contract 2 of credit P.
        "P": "00733c9fc68acf5e9668eb3ee6d825790d14e3b662",
        "F": "0043f000c080cb70a7e67338abf90f321785ad6511",
        "M": "00444360836cc7283e6cd0fee6e22e3cfa740a0470",
        "A": "01775c541856fbf4ed392b05860fd33118c2892be5",
        "B": "01902491c7dec6a979735fda9d71635c1b1a014e04",
    },
    "DIA": {
        "A": "008b5d9bbe2965ce18b3cf99a544af24b7d82bf481",
        "B": "00dcf8ddbd48e7b512cc50c01108e7e795439f296e",
        "C": "00181d188deca07de6458915135d423023ed11dea3",
        "P": "00bf8b171a90037eba22961091bc0dc641316f1a56",
        "R": "00f6e4aa7534af17339618a70608170e4240906a04",
    },
    "DUE": {
        # B is contract 1 of DUE I.
        "P": "00bd80f38b919525d120a406842f85a99a82bd2856",
        "C": "00201687f880f33e593695dca68de89dc81082fd20",
        "D": "00d1d0b47f43d93286b9558e655e9697a26d6edd83",
        "F": "0039c60f8b3b9dde483c42852ec7121010e9037193",
        "I": "002c828e6bc73ca4a7d560a72f069540accf8a9742",
        "M": "00c4a712cbd7a277b3322c7862ff599458c7d6b4b6",
        "B": "01d5ed5a4b3883c9de1acf4d7069b07aea45b01c0c",
    },
    "FRC": {
        # B is contract 1 of fraction P.
        "A": "000154767dd3321598a3d691ee57b1a684d4e6050b",
        "P": "00f2fefaabaf684b68cc9d02b5461221a3d3880129",
        "R": "00c336f6f2a1438e5ba37ed50946ab334abede964a",
        "F": "00b20d134fa6adbecd31bea6b0bf28e47a60cefaa7",
        "M": "008f40db0ac79c690e1b61e753869c008da8af9cfc",
        "B": "0140fe9f7d6d16cfc8a65a99d0571eb5f818d15978",
    },
    "GAT": {
        "A": "0066a1a40204fb59f7451d2c649b9bf9e968b24f31",
        "B": "00ed7563baae76935f5a54beb1369e35445cde88b5",
        "C": "008d9090e1c5a9903897daf2689af2714a8e676d60",
        "D": "006993ee3340f1d64e439d54d3def9de675b112704",
        "M": "00954d322ddc05fef5ec1c4de7843cb6d89cfe82f5",
    },
    "HLD": {
        # C is contract 1 of holding P.
        "A": "00411a6408bdb0a50f584853a3fcaa32cf6a656ed6",
        "B": "0083b3e5ab2767e766d3ec529572b4be4d1529be33",
        "P": "00c15103ae4cf339ba49e520ad2c1b9f0569bd7572",
        "F": "00a2a78225c50806ab2a05e13fe93a6be1454c54cd",
        "M": "00ae68611afc2ba618ef68e536e023a592cb0cd3a9",
        "C": "01c71daa1d963ae0a93374f5dc22aeabdfb1a1da1d",
    },
    "INS": {
        "A": "002ead444456403cb7615465ea50bf31f65ad27d05",
        "B": "00011a798ee298b8665c5d8b2e96cfd01678d18af2",
        "F": "009910bd305bc06892d1d6f14a4df12bfd141b4f32",
        "M": "005bf1b99ee133cd52485e2766784ff8d75e56f1ed",
    },
    "LSE": {
        # A is contract 1 of LSE I.
        "M": "00da1007fc52bd1382e17a1ff66c827a26857941fd",
        "I": "0008db70737b2eae86d2709e5893d97524f7583024",
        "F": "0013d320dd37cd4b7701d25768e73df5c3123f16db",
        "A": "01dfb0e1144bc602b8c7e35a366d6e6f7258042072",
        "miner": "00784bbae87ae37e03fdf75bfa54d2cf207306d30f",
    },
    "MIX": {
        "A": "00a5fba047df75b15653172994c1650092a09dd39d",
        "B": "009a6ad33bf27528b3748fa38f3ff7b0cf850cec01",
        "C": "004aea537868c8d2f4f37cd5c91f53bc17ffae4f80",
        "M": "00295da2192d4dfae91e4ef0099c5baf85eccd283b",
        "miner": "00b682fedc410ebca7099d4171e4e879a897809132",
    },
    "NET": {
        # B is contract 5 of round P.
        "P": "007575187254d1f27d5dcdd7c31a2bd900a63b9318",
        "C": "00a9012c98e689675f79bfaddc61ce7fa111b0da95",
        "F": "00d3a1ea4064c09f0dccf7cce103d5b7511be7311c",
        "M": "0036d2cf4866a2ab0392d679d8919b82c024f72a23",
        "B": "01eab29220e131476c59238663bf00d55308d5af49",
    },
    "RBT": {
        "A": "00cc52dee84a16a0cee768044b0c564dcdf6f51120",
        "B": "00c8252956be775aa62ba2c45fcef4db14271c14e9",
        "D": "00ab0818b17e5353b8c6618f22696aa6439127e28c",
        "E": "0073e87765e4c81bf71ca978383e0072df54843813",
        "M": "009b42e126e9c2da0db015228b1231d6c5c4496590",
    },
    "RDM": {
        # V is contract 1 of RDM I.
        "P": "0095e3ce7c8f0f18cc8bbba151438f18c631139af3",
        "I": "00cd4c9f234800817c8d238f9a1fcba980bdb2c7b3",
        "M": "007e07f1e9c81098a687db5a927a24eff5b187e8b8",
        "V": "01ee0016ea590e6a9f90f9b30aa0862a3617878e5d",
    },
    "RXP": {
        # V is contract 1 of RXP I.
        "P": "00f6942851595e35d089067359641004c23718f0fe",
        "I": "0004f4ce7a05e6df3f9a3f8d6b2d02d993093ccd17",
        "M": "0025526dda723eb8bba01b65c04da695755394b226",
        "V": "019b73962f0c02bb3b370b291a8fac57a607cc5e6a",
    },
    "STORE": {
        # A is contract 1 of STORE W.
        # B is contract 2 of STORE W.
        # L is contract 3 of STORE W.
        # P is contract 4 of STORE W.
        "M": "00b1ca24b43c3a31f3d6290e43dd29f72c25b08a2a",
        "W": "002c6a3d6a1f8f7d233a2dbc6540eba430dc48078c",
        "A": "01fc4b3143578a00264295f29370b1f0f3b00ed919",
        "B": "014ebe36c038c27a4a85f4b4d56bb1293a2f10b108",
        "L": "01e1368532b17fb48bc1997dd1ad32375729a9df1d",
        "P": "011126e78851612a609959b7a740728c7b7bcfebe7",
        "miner": "0078e66cefc0c16527826f1b16bd02393cfd55e788",
    },
    "TTL": {
        # A is contract 7 of title P.
        "P": "008eba00ef6da13d4d32fa6e2e648cac01fe1d4caf",
        "D": "0069205016f07170b51e4fab4b1cf226794ddb736b",
        "C": "00d3c3e6541b4b960d50366d52f6c34de5f5493bb6",
        "V": "00d3cf5693db7dd6153d8dc07cbcb13c75d78007ac",
        "F": "000b1a47d711f2a8eeff7edd1a9b5fbe7fb6a447ce",
        "M": "00fd932d600427725f5f7e031ba353e25b42aae9e4",
        "A": "0125a684c0fd2e5ee2ac02fbda2544248f6751b69e",
    },
    "VST": {
        # L is contract 1 of VST P.
        # A is contract 2 of VST P.
        # C is contract 3 of VST P.
        # D is contract 4 of VST P.
        "P": "00eb566856ca5356d1ef41a5b43d127c5e3bd927a9",
        "M": "00277eabf39d6a1cc34431024f9907927c9f9c4634",
        "F": "00d5c6dc2ad7dda89f81fd0488daf67446374e59f8",
        "L": "01170f5fd6447f214f8853496100a77343eb51dc15",
        "A": "0187d7b8a399634d0a04daf4f36981baef1953bc28",
        "C": "01883c80f582cd97367620fca5f21a271ca186bbed",
        "D": "01f8aaf461daaef4f179d9cf2a49ab9b306dae0851",
    },
}


def encode(x):
    return json.dumps(x, ensure_ascii=False, sort_keys=True, separators=(",", ":"))


def dec(raw):
    return bytes.fromhex(raw)


def value(r):
    typ = r.number(1)
    if typ == 8:
        return r.take(r.number(2))
    if 2 <= typ <= 6:
        return typ, r.number(1 << (typ - 2))
    raise AssertionError(("unexpected status value", typ))


def statuses(raw):
    if raw is None:
        return {}
    r = accounting.Reader(dec(raw))
    out = {}
    for _ in range(r.number(2)):
        k = r.take(r.number(1))
        assert k not in out
        out[k] = value(r)
    r.finished()
    return out


def expected_status(items, tag=2):
    return {k.encode(): (tag, int(v)) for k, v in items.items() if v is not None and v not in NIL}


def name(num):
    return bytes(b"WTYUIAHXVMEKBSZN"[(num >> (4*i)) & 15] for i in range(6))


def names(ids):
    return b"".join(name(i) for i in ids)


def storage_key(a, key):
    material = dec(a) + key
    return "cd" + ("00" + material.hex() if len(material) <= 32 else
                   "01" + hashlib.sha3_256(material).hexdigest())


def storage(raw):
    if raw is None:
        return None
    r = accounting.Reader(dec(raw))
    slot = r.number(5), r.number(4), r.number(4), value(r)
    r.finished()
    return slot


def slot_text(s):
    if s is None:
        return None
    h, live, recovery, val = s
    return h, live, recovery, val.hex() if isinstance(val, bytes) else val


def readable(x):
    if isinstance(x, bytes):
        return x.hex()
    if isinstance(x, dict):
        return {readable(k): readable(v) for k, v in x.items()}
    if isinstance(x, (list, tuple)):
        return list(map(readable, x))
    return x


def balances(state):
    result = {}
    for k, raw in state.items():
        if k.startswith("0b"):
            r = accounting.Reader(dec(raw))
            result[k[2:]] = r.balance()
            r.finished()
    return result


def title(state, address):
    raw = dec(state.get("10" + address, "00000000"))
    length = int.from_bytes(raw[:4], "big")
    assert length == len(raw)-4 and length % 6 == 0
    assert (length > 0) == ("10" + address in state)
    return raw[4:]


class Audit:
    def __init__(self, row, packet):
        self.r, self.id = row, row["id"]
        self.t, i = self.id.split("-")
        self.i = int(i)
        self.roles = ROLES[self.t].copy()
        if self.t == "MIX":
            if self.i == 11:
                self.roles["B"] = self.roles["A"]
            if self.i in (12, 13, 14):
                self.roles["M"] = self.roles["A" if self.i == 14 else "B"]
        self.fields = {}
        self.ref = row["observe"].split(",")[0].split()[0]
        self.x = MODELS.get(self.ref, {})
        if not self.x:
            self.ref = "-"
        self.got = observe(packet, row["pre"], row["sequence"])
        g = self.got
        self.gaps = g["scope"] == "PARTIAL"
        self.fees = quantities(row, g, MODELS)
        self.ordinary = packet["blocks"]
        self.history = model_blocks(packet) or self.ordinary
        origin = g["origin"]
        count = g["path"].count(",") + 1
        self.seq = self.history[origin:origin+count]
        self.follow = self.history[origin+count:]
        self.step = self.seq[-1]
        self.initial = dict(self.seq[0]["publication"]["opening"])
        self.end = dict(self.initial)
        self.head = self.seq[0]["height"] - 1
        self.typed = []
        self.replayed = 0
        self.stop = "-"
        if self.gaps:
            return
        for b in self.seq:
            assert self.end == dict(b["publication"]["opening"]), self.id
            if b["outcome"] == "ACCEPT":
                self.head = b["height"]
                self.end = apply(self.end, b)
                self.replayed += 1
            else:
                assert b == self.step
                self.stop = b["error"]
        self.hold = balances(self.end)
        self.old = balances(self.initial)
        self.verify_links()
        if row["decision"] in ("REJECT", "ACCEPT"):
            self.eq("decision", g["observed"], row["decision"])
        if self.t == "TTL":
            self.roles["S"], = [a for a in self.old if a.startswith("05")]
        self.economic_checks()

    def verify_links(self):
        # Reverse ownership and count, including unmoved owners in the same
        # opening. A synthetic name may have no historical number mapping.
        current = {}
        for a, b in self.hold.items():
            stored = title(self.end, a)
            assert len(stored) == 6 * b["HACD"], (self.id, a)
            for pos in range(0, len(stored), 6):
                n = stored[pos:pos+6].hex()
                assert n not in current, (self.id, n)
                current[n] = a
                assert self.end["0d" + n][2:44] == a, (self.id, n, a)
        for k, v in self.end.items():
            if k.startswith("10"):
                assert k[2:] in self.hold
            if k.startswith("0d") and v[2:44] != "00"*21:
                assert current[k[2:]] == v[2:44], (self.id, k)
            if k.startswith("0e") and "0f" + v in self.end:
                assert self.end["0f" + v].startswith(v + k[2:]), (self.id, k)
        self.titles = len(current)

    def eq(self, key, actual, expected):
        assert actual == expected, (self.id, key, actual, expected)
        assert key not in self.fields, key
        self.fields[key] = readable(expected)

    def bal(self, label, unit, quantity, *, scale=1):
        a = self.roles[label]
        q = self.hold.get(a, {}).get(unit, 0)
        count, remainder = divmod(q, scale)
        assert remainder == 0, (self.id, label, unit, q)
        attr = f"{label}.{unit}" + (f"@{len(str(scale))-1}" if unit == "HAC" else "")
        self.eq(attr, count, int(quantity))

    def cash(self, a, expected, scale=ZHU):
        self.bal(a, "HAC", expected, scale=scale)

    def atoms(self, a, expected, serial=1025):
        self.bal(a, serial, expected)

    def held(self, a, expected):
        record = self.hold.get(self.roles[a], {})
        self.eq(a + ".list", [(k, n) for k, n in record.items() if type(k) is int], expected)

    def amount(self, label, unit="HAC", before=False):
        return (self.old if before else self.hold).get(self.roles[label], {}).get(unit, 0)

    def state(self, label, expected):
        self.eq(label + ".status", statuses(self.end.get("ce" + self.roles[label])), expected)

    def book(self, a, **items):
        self.state(a, expected_status(items))

    def slot(self, label, key, expected):
        k = storage_key(self.roles[label], key)
        self.eq(label + ".slot." + key.hex(), slot_text(storage(self.end.get(k))), slot_text(expected))

    def rights(self, label, ids):
        self.eq(label + ".diamonds", title(self.end, self.roles[label]), names(ids))

    def edition(self, label, number):
        self.eq(label + ".edition", int(self.end["ca"+self.roles[label]][:4], 16), int(number))

    def economic_checks(self):
        g, t, i = self.got, self.t, self.i
        n = g["txs"]
        miner = "miner" if "miner" in self.roles else "R" if t == "DIA" else "M"
        self.eq("miner.u238", divmod(self.amount(miner)-self.amount(miner, before=True), 10**238),
                (g["reward_238"] + g["income_238"], 0))
        if self.x and "blocks" in self.x:
            self.eq("blocks", self.replayed, int(self.x["blocks"]))
        # Each of these sponsors has no independent business receipts.
        # The signed gift in fractions is paid at a precision below zhu.
        if t in ("ATM", "BUD", "CLR", "NET", "HLD", "FRC", "TTL", "VST", "LSE", "RXP"):
            sponsor = "M" if t == "LSE" else "P"
            out = (g["fee_238"] + g["gas_burn_238"] + g["other_burn_238"])*100
            extra = self.amount("F") - self.amount("F", before=True) if "F" in self.roles else 0
            if t == "FRC":
                extra += int(self.x["sponsor_gift_tick"]) * 10**239
            if t in ("NET", "BUD"):
                beneficiary = "C" if t == "NET" else "B"
                extra += self.amount(beneficiary)-self.amount(beneficiary, before=True)
            self.eq("sponsor.debit.u238", divmod(self.amount(sponsor, before=True)-self.amount(sponsor), 10**238),
                    divmod(out*10**236 + extra, 10**238))
        if not self.replayed:
            assert self.end == self.initial
            self.eq("head_preserved", self.head, self.seq[0]["height"]-1)

    def projection(self):
        t, x, i = self.t, self.x, self.i
        if t == "ATM":
            dest = NODES[x["target"]]
            for a in "AB":
                self.cash(a, dest[a+"_HAC"], HAC*ZHU)
                for s in (1025, 1026):
                    self.atoms(a, dest[f"{a}_{s}"], s)
            self.cash("F", int(x["F_zhu"]) + self.amount("F", before=True)//ZHU)
            self.book("A", p=dest["A_p"], d=dest["A_d"])
            self.book("B", **{"1": dest["B_1"], "2": dest["B_2"]})
        elif t == "BUD":
            self.edition("A", x["revision"])
            self.book("A", g=x["A_g"])
            self.book("B", q=x["B_q"], d=x["B_d"])
            self.cash("B", x["B_HAC"], HAC*ZHU)
            self.cash("F", x["F_zhu"])
            self.eq("remaining_bytes", int(self.end["12"][2:26], 16), int(x["budget_final"]))
        elif t == "CLR":
            for a in "AB":
                self.cash(a, x[a+"_HAC"], HAC*ZHU)
                self.atoms(a, x[a+"_atoms"])
                self.book(a, h=x["h_key"], x=x["x_key"], w=x[a+"_w"])
            self.cash("F", x["F_zhu"])
        elif t == "DUE":
            for a in "BCDP":
                self.atoms(a, x[a+"_atoms"])
            self.cash("F", x["F_zhu"])
            self.book("B", r=x["B_r"])
            self.eq("height", self.head, int(x["head"]))
            s = x["physical"]
            data = None if s in NIL else (*map(int, re.findall(r"\d+", s)), bytes.fromhex("01030564"))
            self.slot("B", b"k", data)
        elif t == "FRC":
            for a in "AB":
                self.cash(a, x[a+"_tick"], 10**239)
            self.cash("R", 0)
            self.cash("F", x["F_zhu"])
            self.state("B", expected_status({"k": x["B_k_U64"]}, 5))
            self.eq("closed", self.end["0c"+"01"*16][:2], "02" if x["channel"] == "closed" else "00")
        elif t == "GAT":
            self.gate()
        elif t == "HLD":
            for a in "ABC":
                self.rights(a, ["axbyd".index(q)+1 for q in x[a+"_names"]])
            self.cash("F", x["F_zhu"])
            self.book("C", i=x["i"], o=x["o"], z=x["z"])
            raw = self.end["0d"+name(2).hex()]
            self.eq("x.owner", raw[2:44], self.roles[x["owner"]])
            self.eq("x.height", int(raw[44:54], 16), int(x["last_height"]))
            self.eq("x.payload", raw[-4:], x["content"].encode().hex())
        elif t == "LSE":
            self.cash("F", x["paid_F_zhu"])
            s = x["final_slot"]
            data = None
            if s not in NIL:
                age, live, recovery = map(int, re.findall(r"\d+", s))
                data = 900001+age, live, recovery, {"Y": b"Z"*12, "Z": b"b"*6, "W": b"c"*6}[s[0]]
            self.slot("A", b"\1", data)
        elif t == "NET":
            self.cash("C", x["C_zhu"])
            self.cash("F", x["F_zhu"])
            self.atoms("B", x["B_atoms"])
            self.atoms("P", x["P_atoms"])
            self.state("B", expected_status({"k": x["B_q"]}, 5))
        elif t == "RBT":
            for a in "ADEM":
                self.cash(a, x[a+"_zhu"])
            self.atoms("B", x["B_atoms"])
            self.atoms("A", 100-int(x["B_atoms"]))
            self.slot("A", b"\1", None if x["physical_01"] == "∅" else (900000-int(x["age"]), 2100, 0, (2, 2)))
            self.slot("A", b"\2", None)
        elif t == "RDM":
            m = re.fullmatch(r"head (\d+), (?:no )?ID, M=(\d+), P=(\d+), V=(\d+) zhu. P/V atoms (\d+)/(\d+), 01 (\w+), 02 (\w+|-)", self.r["commit"])
            assert m, self.id
            self.eq("height", self.head, int(m[1]))
            for idx, a in enumerate("MPV", 2):
                self.cash(a, m[idx])
            for idx, a in enumerate("PV", 5):
                self.atoms(a, m[idx])
            age = 100 if x["profile"] in ("REUSE", "LAPSE") else 99
            for j in (1, 2):
                slot = m[j+6]
                self.eq(f"slot{j}.class", slot, x[f"slot0{j}"])
                self.slot("V", bytes([j]), {"NEW": (900000, 2100, 0, (2, 2)),
                                              "OLD": (900000-age, 2100, 0, (2, 3)), "-": None}[slot])
        elif t == "RXP":
            m = re.match(r"head (\d+), (.*), (\S+)~.+, (?:M[IE]\w+), P (\d+), M (\d+) zhu", self.r["commit"])
            assert m, self.r["commit"]
            self.eq("height", self.head, int(m[1]))
            self.cash("P", m[4])
            self.cash("M", m[5])
            for j, item in enumerate(m[3].split("/"), 1):
                data = None
                if item not in NIL:
                    h, l, r, v = map(int, item.split("."))
                    data = h, l, r, (2, v)
                self.slot("V", bytes([j]), data)
        elif t == "TTL":
            for a in "DCV":
                self.rights(a, ["ab".index(q)+1 for q in x[a+"_list"].strip("∅")])
                self.cash(a, x[a+"_zhu"])
            self.cash("F", x["F_zhu"])
            for a in "AS":
                self.cash(a, x[a+"_HAC"], HAC*ZHU)
            self.book("A", k=x["A_k"], d=x["A_d"], r=x["A_r"])
        elif t == "VST":
            self.edition("A", x["A_rev"])
            for a in "ACDF":
                self.cash(a, x[a+"_zhu"])
            self.atoms("A", 2)
            amounts = {a: int(x[a+"_zhu"]) or None for a in "CD"}
            for a, q in amounts.items():
                self.book(a, s=q, b=q)
            self.book("A", c=3, d=5, x=amounts["C"], y=amounts["D"])
            self.eq("C.due", max(0, 3 - (amounts["C"] or 0)), int(x["due_C"]))
            self.eq("D.due", max(0, 5 - (amounts["D"] or 0)), int(x["due_D"]))
        else:
            self.direct()

    def gate(self):
        i, x = self.i, self.x
        params = re.findall(r"\d+", self.r["pre"])
        b, sent, gas = params[:3]
        q = re.search(r"\d+", self.r["sequence"])[0]
        ref, = [v for k, v in MODELS.items() if k.startswith("GATE-")
                and (v["b"], v["x"], v["q"], v["m"]) == (b, sent, q, gas)]
        assert not x or ref == x
        self.ref, self.x = ref["id"], ref
        x = ref
        cash = int(params[3]) if 37 <= i <= 45 else 10*HAC
        self.eq("A.initial", divmod(self.amount("A", before=True), ZHU), (cash, 0))
        self.eq("initial.1025", [self.amount(a, 1025, before=True) for a in "ABC"],
                [100-int(b), int(b), 0])
        self.eq("D.initial", divmod(self.amount("D", before=True), ZHU), (9 if i >= 56 else 0, 0))
        kept = self.got["txs"]
        if kept and i != 57:
            for a in "ABC":
                self.atoms(a, x[a+"_atoms"])
            self.cash("C", x["C_zhu"])
            self.cash("D", int(x["D_zhu"]) + 2*(i == 55))
            self.eq("gas", self.got["gas"], int(x["paid_prefix"]))
        if i == 57:
            for a, q in zip("ABC", [66, 33, 1]):
                self.atoms(a, q)
            self.cash("D", 9)
            self.eq("gas", self.got["gas"], int(x["paid_prefix"]))
        if kept:
            self.cash("A", self.amount("A", before=True)//ZHU - 10000*kept - self.got["charged"]*500
                      - self.amount("C")//ZHU - (self.amount("D")-self.amount("D", before=True))//ZHU)

    def direct(self):
        if self.replayed:
            {"ASSET": self.issuance, "CHN": self.channels, "DIA": self.diamonds,
             "INS": self.inscriptions, "MIX": self.mixed, "STORE": self.stored}[self.t]()
        else:
            assert self.got["observed"] in ("REJECT", "ABORT")
            self.eq("all_business_keys_unchanged", self.end == self.initial, True)

    def totals(self, field):
        a, b = self.initial, self.end
        key = accounting.MINT.hex()
        return accounting.difference({accounting.MINT: (dec(a[key]) if key in a else None,
                                                       dec(b[key]) if key in b else None)},
                                     accounting.MINT, accounting.MINT_WIDTH)[field]

    def money_change(self, a, delta, scale=ZHU):
        d = self.amount(a) - self.amount(a, before=True)
        self.eq(a + f".delta@{len(str(scale))-1}", divmod(d, scale), (delta, 0))

    def issuance(self):
        i = self.i
        serials = {2: [1025], 5: [135593, 1101], 9: [1102], 32: [8192, 8191]}.get(i, [1101])
        issuer = {9: "A", 17: "K", 19: "A", 28: "A"}.get(i, "B")
        full = (1 << 61)-1 if i == 19 else 100
        known = {}
        for k, raw in self.end.items():
            if not k.startswith("11") or k in self.initial:
                continue
            r = accounting.Reader(dec(raw))
            serial, supply, places = r.folded(), r.folded(), r.number(1)
            party = r.take(21).hex()
            ticket = r.take(r.number(1))
            token = r.take(r.number(1))
            r.finished()
            known[serial] = supply, places, party, ticket, token
        self.eq("new_registry", known, {n: (full, 16 if i == 19 else 2, self.roles[issuer],
                b" "*10 if i == 19 else b"TK", b"~"*32 if i == 19 else b"Token") for n in serials})
        closing = {9: {"A": 70, "B": 30}, 19: {"A": 1, "B": full-1},
                   23: {"B": 60, "C": 40}, 25: {"D": 100}, 28: {}}.get(i, {issuer: full})
        for s in serials:
            for a in "ABCDK":
                self.atoms(a, closing.get(a, 0), s)
        if i in (30, 32):
            start = 1026 if i == 30 else 1025
            self.held("B", [(n, 1) for n in range(start, 1045 if i == 30 else 1043)] +
                      [(n, 100) for n in serials])
            if i == 30:
                self.atoms("C", 1, 1025)
        price = 5 if i == 9 else 8*len(serials)
        self.eq("issue_count", self.totals(6), len(serials))
        self.eq("issue_burn.u238", self.totals(7), price*10**10)
        for a in "ABCD":
            delta = 0
            if a == ("B" if i == 30 else "A"):
                delta -= price + (3 if i == 32 else len(serials))
            if a == "C" and i == 25:
                delta -= 2
            if i == 12:
                delta += {"D": -8, "A": 8}.get(a, 0)
            self.money_change(a, delta, HAC*ZHU)

    def channels(self):
        # All values here are integers in 10^-14 HAC. Preserve sub-zhu and
        # sub-statistic fractions when evaluating the two smallest bills.
        i = self.i
        unit, cent = 10**14, 10**12
        left, right = {
            1: (-2*unit, 0), 6: (-4294967295*10**6, 0), 12: (2*unit, 3*unit),
            15: (-4*unit, 0), 19: (0, 0), 21: (2*unit, 3*unit),
            22: (2002*10**11, 3003*10**11), 23: (2004002*10**8, 3006003*10**8),
            24: (1003003*10**8, 1003003001*10**5), 25: (100601501*10**6, 0),
            26: (6006000, 6006000), 27: (6006, 6006), 28: (0, 0),
            30: (cent, 499*cent), 31: (2002*10**11, 3003*10**11),
            32: (603903901*10**6, 7*unit)
        }[i]
        a_fees = int(i in (12, 28, 30))
        self.money_change("A", left-a_fees*cent, 10**234)
        self.money_change("B", right, 10**234)
        self.money_change("P", -cent*(self.got["txs"]-a_fees), 10**234)
        self.bal("A", "SAT", 7 if i == 31 else 0)
        self.bal("B", "SAT", 11 if i == 31 else 0)
        raw = self.end["0c" + "01"*16]
        self.eq("K.status", int(raw[:2], 16), 0 if i in (1, 6, 15, 19) else 2)
        self.eq("K.version", int(raw[2:10], 16), 2 if i in (15, 19) else 1)
        interest = {19: 50000000, 22: 50000000, 23: 100050000, 24: 60060010, 25: 60150100,
                    26: 1, 31: 50000000, 32: 390390100}.get(i, 0)
        self.eq("interest.u238", self.totals(5), interest)
        self.eq("closed", self.totals(17), int(i not in (1, 6)))
        self.eq("opened", self.totals(16), 2 if i == 15 else int(i in (1, 6, 19, 28)))
        self.eq("SAT.locked", self.totals(4), -18 if i == 31 else 0)

    def diamonds(self):
        i = self.i
        if i in (5, 7):
            number, name_bytes, bid, total = ((40001, b"HISXVZ", 9, 900081000000000)
                                             if i == 5 else (107000, b"XNAVNN", 7, 6929973000000000))
            raw = dec(self.end["02"])
            self.eq("latest", raw[:9], name_bytes + number.to_bytes(3, "big"))
            self.eq("birth_height", int.from_bytes(raw[9:14], "big"), self.head)
            self.eq("birth_block", raw[14:46].hex(), self.step["hash"])
            self.eq("birth", self.end["0f"+name_bytes.hex()], raw.hex())
            self.eq("owner", self.end["0d"+name_bytes.hex()][2:44], raw[78:99].hex())
            self.eq("latest_bid.HAC", accounting.Reader(raw[99:]).amount() // (ZHU*HAC), bid)
            self.eq("D.u238", int(self.end[b"_mint.hacd_bid_burn".hex()], 16), total)
            self.money_change("P", -bid, HAC*ZHU)
            if i == 7:
                self.rights("B", [])
                self.rights("C", [1])
                self.money_change("B", -1, HAC*ZHU)
            return
        lists = {24: {"A": [5, 4, 3], "B": [6, 2, 1]},
                 25: {"A": [4, 5, 3], "B": [6, 2, 1]},
                 26: {"A": [], "B": [2], "P": [1, 3]},
                 28: {"A": [], "B": list(range(1, 203))},
                 30: {"A": [], "B": [2], "C": [1]}}[i]
        for a, order in lists.items():
            self.rights(a, order)
        for k, v in self.initial.items():
            if k.startswith("0d"):
                assert v[44:] == self.end[k][44:], (self.id, "inscription history", k)
        if i == 30:
            # Type 3 pays the larger fee-derived gas price. For these two
            # AST snapshots the fee is one HAC and the signed TX has 203 bytes.
            signed = dec(self.step["wire"])[131:]
            assert signed[0] == 3 and len(signed) == 203
            price = (80*10_000_000_000 + len(signed)-1) // len(signed)
            self.eq("bill.usage", self.got["bills"], "80/80")
            self.eq("bill.gas.u238", self.got["gas_burn_238"], price)
            self.money_change("A", -10_000_000_000-price, 10**238)
        else:
            self.money_change("P" if i == 26 else "A", -1, HAC*ZHU)

    def inscriptions(self):
        i = self.i
        v = (1, b"ok")
        expected = {}
        for k, data in self.initial.items():
            if not k.startswith("0d"):
                continue
            owner, age, entries = inscription(data)
            expected[dec(k)[1:]] = [owner, age, entries]
        before = sum(bool(v[2]) for v in expected.values())
        a = expected[name(1)]
        counters = [0]*5
        if i in (1, 4, 6, 7):
            for target in expected.values():
                target[1] = 1000000
                target[2].append(v)
            counters[0] = len(expected)
            if i == 7:
                counters = [2, 1, 0, 0, 1]
        elif i == 8:
            for target in expected.values():
                target[1] = 0
                target[2].clear()
            counters = [0, 1, 0, 0, 42]
        elif i in (11, 12):
            a[1] = 1000000
            a[2].pop(int(i == 12))
            counters[4] = 1
        elif i in (22, 24, 26):
            b = expected[name(2)]
            a[1] = b[1] = 1000000
            b[2].append(a[2].pop(int(i == 24)))
            counters[3] = 1
        else:
            assert i in (14, 16, 19, 28, 30)
            a[1] = 1000000
            a[2][199 if i == 14 else 0] = (101, bytes(64)) if i == 16 else v
            if i == 19:
                a[0] = self.roles["B"]
            counters[2] = 1
        for k, state in expected.items():
            self.eq(k.decode()+".entries", list(inscription(self.end["0d"+k.hex()])), state)
        self.eq("push.clean.edit.move.drop", [self.totals(j) for j in range(10, 15)], counters)
        self.eq("live", self.totals(15), sum(bool(s[2]) for s in expected.values())-before)
        self.eq("engraved", self.totals(8), 2 if i == 7 else int(i in (1, 4, 6)))
        burn = int(re.search(r"B\((\d+)\)", self.r["cost"])[1])*10**8
        self.eq("inscription_burn.u238", self.totals(9), burn)
        pay = re.match(r"H ([23])([AF])", self.r["sequence"])
        fee = 10000 if pay[1] == "3" else HAC
        self.eq("ordinary_fee", self.got["fee_238"], fee*100)
        self.eq("discount_burn", self.got["legacy_238"], 0 if pay[1] == "3" else 90*fee)
        self.money_change(pay[2], -fee*100-burn-self.got["gas_burn_238"], 10**238)

    def mixed(self):
        i = self.i
        x, y = 1025, 1026
        j = [(n, 1) for n in range(1027, 1046)]
        if i in (1, 2):
            self.held("A", [(y, 3)])
            self.held("B", [(x, 4)])
            self.rights("A", [])
            self.rights("B", [4, i])
            self.rights("C", [3-i])
            for a, q in zip("ABC", (0, 5, 2)):
                self.cash(a, q)
                self.bal(a, "SAT", 0)
        elif i in (9, 11, 13, 14, 37, 40):
            if i == 11:
                self.held("A", [(y, 2), (x, 3)])
                self.cash("A", 5)
            else:
                factor = 2 if i == 37 else 1
                self.held("A", [(y, 2*factor)])
                self.held("B", [(x, 3*factor)])
                self.cash("A", 1856500 if i == 14 else 0)
                self.cash("B", 1856505 if i == 13 else 5*factor)
            if i in (9, 11, 40):
                self.cash("M", 0 if i == 40 else 1852000)
        elif i in (15, 16, 18, 20, 22, 24, 26, 28):
            self.held("A", (j if i == 18 else []) + [(y, 1)])
            size = (1 << 61)-2 if i == 16 else 6 if i >= 22 else 1
            self.held("B", (j if i == 24 else []) + ([] if i in (20, 26, 28) else [(x, size)]))
            if i >= 22:
                self.rights("A", [3])
                self.rights("B", [])
                self.eq("issued", self.totals(6), 1)
                self.eq("issue_burn.u238", self.totals(7), 8*10**10)
        elif i == 38:
            self.held("A", [(x, 3), (y, 2)])
            self.held("B", [(y, 2), (x, 3)])
            self.cash("A", 5)
            self.cash("B", 5)
        elif i in (29, 30):
            self.held("A", [(y, 1), (x, 4)])
            self.held("B", [(y, 2)])
            self.rights("A", [1, 2])
            self.rights("B", [])
        elif 42 <= i <= 45:
            a, b = {42: ([5, 4, 3], [6, 2, 1]), 43: ([4, 5, 3], [6, 2, 1]),
                    44: ([5, 2, 3, 4], [6, 1]), 45: ([1, 5, 3, 4], [6, 2])}[i]
            self.rights("A", a)
            self.rights("B", b)
            self.held("A", [(x, 1)])
            self.held("B", [])
        elif i in (46, 48, 51, 52):
            self.held("A", [(x, 1)])
            self.held("B", [])
            self.rights("A", [1] if i >= 51 else [])
            self.rights("B", [] if i >= 51 else [1])
            self.rights("C", [3])
            a, c = (inscription(self.end["0d"+name(q).hex()]) for q in (1, 3))
            self.eq("a.clock_items", a[1:], (1000200, [(1, b"n")]) if i == 52 else (1000000, []))
            self.eq("c.clock_items", c[1:], (1000000, [(1, bytes([48+k])) for k in range(10)] + [(1, b"z")]))
            self.eq("moves", self.totals(13), 1)
            self.eq("inscription_burn.u238", self.totals(9), 2*10**9)
        else:
            assert i in (53, 56, 58, 59, 60)
            closed = i not in (53, 60)
            self.held("A", [] if closed else [(x, 1)])
            self.held("B", [(x, 1)] if closed else [])
            self.cash("A", 300300000 if closed else 0)
            self.cash("B", 300300 if i == 59 else 0)
            raw = self.end["0c"+"01"*16]
            self.eq("channel", raw[:10], ("02" if closed else "00") + "00000002")
            self.eq("interest.u238", self.totals(5), 30_000_000 + 30_030_000*int(i == 59))
        if i not in (13, 14):
            cost = int(re.search(r"fee (\d+)Z", self.r["cost"])[1]) if i == 40 else 10_000
            copies = 2 if i in (37, 56, 58, 59) else 1
            business = {22: 8*HAC, 24: 8*HAC, 26: 8*HAC, 28: 8*HAC,
                        46: HAC//5, 48: HAC//5, 51: HAC//5, 52: HAC//5}.get(i, 0)
            self.money_change("M", -cost*copies-business-self.got["charged"]*500-10_000*(i == 37))

    def stored(self):
        i, r = self.i, self.r
        x, y = b"ABCD", b"Z"*12
        if i < 34:
            token = re.search(r"V\(H(?:\+(\d+))?,(\d+),(\d+),(.+?)\)(?:,|$)", r["commit"])
            if token:
                height = 900000 + int(token[1] or 0)
                whom = "A"
                if i == 12:
                    self.roles["S"], = [a for a in self.old if a.startswith("05")]
                    whom = "S"
                    self.cash("S", 1, ZHU*HAC)
                data = {"X": x, "Y": y, "U8(7)": (2, 7), "AxyC!D": b"AxyC!D"}[token[4]]
                slot = (height, int(token[2]), int(token[3]), data)
                if i == 6:
                    for length, code in [(10, "A"), (11, "B"), (12, "A")]:
                        self.slot(code, b"Z"*length, slot)
                else:
                    self.slot(whom, b"Z"*128 if i == 4 else b"\1", slot)
            if i == 1:
                self.state("A", {b"\0\1": (2, 9), b"\1": (2, 8)})
            elif i == 2:
                self.state("A", {b"\2": b"Z"*127})
            elif i == 4:
                self.state("A", {b"Z"*128: b""})
            elif i == 8:
                self.state("A", {b"\1": (2, 7)})
                self.state("L", {b"\1": (2, 9)})
            elif i == 29:
                self.state("A", {b"\1": (2, 1)})
            elif i == 31:
                self.state("A", {b"\1": y})
                self.cash("A", 1, HAC*ZHU)
        else:
            capacity = 2_000_000 if i == 41 else 1_000_000
            remaining = 1_997_499 if i == 41 else int(re.search(r"closing B=(\d+)", r["commit"])[1])
            self.eq("budget", dec(self.end["12"]), b"\1"+remaining.to_bytes(12, "big")+capacity.to_bytes(12, "big"))
            if i == 39:
                self.edition("A", 1)
                self.slot("A", b"\1", (900100, 2400, 2400, x))
                self.state("A", {b"\1": (2, 1)})
            if i == 42:
                self.edition("A", 1)
            created = sum(k.startswith("ca") and k not in self.initial for k in self.end)
            self.eq("created", created, int(re.search(r"Δ\((\d+)", r["commit"])[1]))

    def future(self):
        t, ref, x, nxt = self.t, self.ref, self.x, self.r["next"]
        if self.gaps:
            return "proof controls only"
        if t == "ATM":
            op = nxt.split()[0]
            edge, = [v for k, v in MODELS.items() if k.startswith("ATOMIC-")
                     and v["source"] == x["target"] and v["op"] == op]
            dest = NODES[edge["target"]]
            assert dest["id"] in nxt and f'valid={dest["valid"]}' in nxt
            assert f'due X={dest["due_X"]} H={dest["due_H"]}' in nxt
            probe = self.successor(0, edge["decision"])
            for a in "AB":
                view = balances(probe).get(self.roles[a], {})
                self.eq("next."+a, [view.get(k, 0) for k in (1025, 1026)],
                        [int(dest[a+"_"+str(s)]) for s in (1025, 1026)])
                self.eq("next."+a+".HAC", divmod(view.get("HAC", 0), ZHU*HAC), (int(dest[a+"_HAC"]), 0))
            self.eq("next.A.status", statuses(probe.get("ce"+self.roles["A"])),
                    expected_status({"p": dest["A_p"], "d": dest["A_d"]}))
            self.eq("next.B.status", statuses(probe.get("ce"+self.roles["B"])),
                    expected_status({"1": dest["B_1"], "2": dest["B_2"]}))
            return "signed edge " + edge["id"]
        if t == "BUD":
            self.successor(0, "REJECT")
            minimum = int(x["probe_min_u238"])
            assert str(minimum) in nxt
            assert "minimum" in self.follow[0]["error"].lower()
            veto = x["mode"] == "change" and x["revision"] == "1"
            result = self.successor(1, "REJECT" if veto else "ACCEPT")
            if veto:
                assert ".Change" in self.follow[1]["error"]
            else:
                b = self.follow[1]
                self.eq("next.price", observe_single(b)["other_burn"], minimum)
                self.eq("next.revision", int(result["ca"+self.roles["A"]][:4], 16), int(x["revision"])+1)
            self.successor(2, "ACCEPT")
            return "signed price bracket and revision read"
        if t == "CLR":
            if x["probe"] == "read":
                assert not self.follow
                return "terminal state read"
            state = self.successor(0, "ACCEPT")
            count = int(x["probe_lots"])
            for party, z, q in [("A", 9-3*count, 2*count), ("B", 3*count, 6-2*count)]:
                who = self.roles[party]
                bal = balances(state).get(who, {})
                self.eq("next."+party+".HAC", divmod(bal.get("HAC", 0), ZHU*HAC), (z, 0))
                self.eq("next."+party+".atoms", bal.get(1025, 0), q)
                self.eq("next."+party+".keys", statuses(state.get("ce"+who)),
                        expected_status(dict(h=count, x=count, w=x["probe_"+party+"_w"])))
            return "signed " + x["probe"]
        if t == "DUE":
            h = int(x["next_height"])
            stats = self.project("B", b"k", h)
            self.eq("next.budget", stats[:2], (int(x["next_live"]), int(x["next_recovery"])))
            self.eq("next.stat", display(stats), x["next_stat"])
            outcome = x["next_go"].split(">")[-1]
            state = self.successor(0, "REJECT" if outcome == "559" else "ACCEPT")
            if outcome == "559":
                assert "StorageNotActive" in self.follow[0]["error"]
            elif outcome == "closed":
                self.eq("next.extra", balances(state)[self.roles["F"]]["HAC"]-self.amount("F"), ZHU)
            else:
                self.eq("next.5atoms", balances(state)[self.roles[outcome]][1025], 5)
                assert storage_key(self.roles["B"], b"k") not in state
            return "expiry calculation and signed " + x["next_go"]
        if t == "FRC":
            self.eq("next.tail", self.amount("A")//(10**239) % 10, int(re.search(r"tail (\d+)", nxt)[1]))
            return "confirmed physical channel, status and tail read"
        if t == "HLD":
            h = int(x["first_probe_height"])
            self.eq("next.eligibility", max(int(x["last_height"])+200, self.head+1), h)
            assert x["owner"] in nxt and str(h) in nxt
            state = self.successor(0, "ACCEPT")
            assert self.follow[0]["height"] == h
            owner, height, _ = inscription(state["0d"+name(2).hex()])
            self.eq("next.title", (owner, height), (self.roles[x["owner"]], h))
            return "signed owner edit at first eligible height"
        if t == "LSE":
            stats = self.project("A", b"\1", 900001+int(x["probe_age"]))
            self.eq("next.stat", display(stats), x["probe_stat"].strip("()"))
            self.successor(0, "ACCEPT")
            return "physical projection and signed read"
        if t == "RBT":
            stat = self.project("A", b"\1", 900001)
            self.eq("next.live", stat[0], int(x["next_live"]))
            self.eq("next.live.text", stat[0], int(re.search(r"live=(\d+)", nxt)[1]))
            assert len(self.follow) == 1 and self.follow[0]["outcome"] == "ACCEPT"
            return "mathematical projection and funded sibling read"
        if t == "RDM":
            h = self.head + 1
            views = [self.project("V", bytes([i]), h) for i in (1, 2)]
            view = "/".join("Nil" if not s[0] else str(s[0]//s[2]) for s in views)
            assert str(h) in nxt
            target = ("1/Nil" if "1 live block" in nxt else "Nil/Nil") if h == 900000 else nxt.split("01/02 ")[1].split(",")[0]
            self.eq("next.live", view, target)
            return "physical projections"
        if t == "RXP":
            h = self.head + 1
            views = []
            for i in (1, 2, 3):
                l, r, unit, v = self.project("V", bytes([i]), h)
                views.append("Nil" if not l+r else f"{l//unit}+{r//unit}={v[1] if l else 559}")
            direction = "sibling" if self.stop != "-" else "next"
            self.eq("next.views", f"{direction} {h}, 01/02/03 " + "/".join(views), nxt)
            return "three physical projections"
        if t == "NET":
            if "remaining P atoms" in nxt:
                self.eq("next.P", self.amount("P", 1025), int(nxt.split()[-1]))
            if self.stop != "-":
                repaired = self.successor(0, "ACCEPT")
                self.eq("next.quote", statuses(repaired.get("ce"+self.roles["B"])), {b"k": (5, 3)})
                return "physical B.k, P read and signed recombination"
            return "physical B.k and P read"
        if t == "TTL":
            outstanding = x["A_k"] not in NIL and x["A_r"] in NIL
            self.eq("claim.probe", len(self.follow), int(outstanding))
            if self.follow:
                tip = self.successor(0, "ACCEPT")
                c_wins = (("a" in x["C_list"]) if x["policy"] == "LIVE" else
                          (x["A_d"] == "1") if x["policy"] == "CLOSE" else True)
                amounts = balances(tip)
                for key, money in [("A", 0), ("S", HAC*(7 if c_wins else 9)), ("C", 6+2*HAC*c_wins)]:
                    self.eq("claim."+key, divmod(amounts.get(self.roles[key], {}).get("HAC", 0), ZHU), (money, 0))
                self.eq("claim.release", statuses(tip.get("ce"+self.roles["A"])).get(b"r"), (2, 1 if c_wins else 2))
            return "title and status read" + (" with fresh claim" if self.follow else "")
        if t == "VST":
            state = self.end
            for b in self.follow:
                assert b["outcome"] == "ACCEPT" and dict(b["publication"]["opening"]) == state
                state = apply(state, b)
            for a, q in [("C", 3), ("D", 5)]:
                expected = int(x[a+"_zhu"]) if int(x["excess"]) else q
                self.eq("next."+a+".zhu", divmod(balances(state).get(self.roles[a], {}).get("HAC", 0), ZHU),
                        (expected, 0))
            return "settlement or persistent overpayment"
        return self.siblings()

    def siblings(self):
        """Link control blocks by opening keyspace before checking the stated outcomes."""
        t, i, x = self.t, self.i, self.x
        linked = [b for b in self.follow if dict(b["publication"]["opening"]) == self.end]
        variants = [b for b in self.follow if b not in linked]

        def pattern(order, blocks=None):
            seq = linked if blocks is None else blocks
            self.eq("control.decisions", "".join(b["outcome"][0] for b in seq), order)

        if t == "GAT":
            q = self.amount("B", 1025)
            can_transfer = q > 0 and self.amount("A") >= (10_000+2)*ZHU
            floor = linked[-(1+int(can_transfer)):]
            pattern("RA" if can_transfer else "R", floor)
            assert "floor" in floor[0]["error"]
            if can_transfer:
                resulting = balances(apply(self.end, floor[1]))
                self.eq("sibling.D.zhu", (resulting[self.roles["D"]]["HAC"]-self.amount("D"))//ZHU, 2)
            if i <= 36 and self.stop != "-":
                assert self.follow[0] in linked and self.follow[0]["outcome"] == "ACCEPT"
            if 37 <= i <= 45:
                b = self.follow[0]
                assert b["outcome"] != self.got["observed"]
                old = dict(b["publication"]["opening"])
                balance = balances(old)[self.roles["A"]]["HAC"]
                self.eq("control.cash.delta", balance-self.amount("A", before=True),
                        ZHU if self.stop != "-" else -ZHU)
            return "signed asset floor, payment and sibling controls"
        if t == "CHN":
            if i == 8:
                pattern("A", variants)
                opening = balances(dict(variants[0]["publication"]["opening"]))
                self.eq("B.extra", opening[self.roles["B"]]["HAC"]-self.amount("B"), HAC*ZHU)
                return "funded reopening"
            if self.stop != "-":
                pattern("AA" if i == 9 else "A")
                corrected = apply(self.end, linked[-1])
                raw = corrected["0c"+"01"*16]
                self.eq("corrected.status", int(raw[:2], 16), 2 if i in (4, 10, 11, 13, 14, 17, 20, 29) else 0)
                self.eq("corrected.reuse", int(raw[2:10], 16), 2 if i == 18 else 1)
                return "signed correction"
            if i in (1, 12):
                pattern("RA")
            elif i == 30:
                pattern("R")
            elif i in (6, 15, 19, 21, 22, 28, 31, 32):
                pattern("A")
            else:
                assert variants and variants[-1]["outcome"] == "ACCEPT"
                return "liquid amount check and funded reader"
            return "signed closing, reopening or limit probe"
        if t == "ASSET":
            if i in (2, 5, 9, 12, 23, 25):
                pattern("RARA" if i == 5 else "RA")
                payer, recipient, qty = {9: ("B", "C", 30), 23: ("C", "D", 40),
                                         25: ("D", "B", 100)}.get(i, ("B", "C", 100))
                serials = {2: [1025], 5: [135593, 1101], 9: [1102]}.get(i, [1101])
                for j, serial in enumerate(serials):
                    lo, exact = linked[2*j:2*j+2]
                    assert "insufficient" in lo["error"]
                    updated = balances(apply(self.end, exact))
                    self.eq(f"sibling.{serial}.emptied", updated[self.roles[payer]].get(serial), None)
                    self.eq(f"sibling.{serial}.received", updated[self.roles[recipient]][serial],
                            self.amount(recipient, serial)+qty)
                return "signed transfer limit and exact quantity"
            if i in (11, 17, 19, 29, 32):
                pattern("A", variants)
                return "funded sibling or contract reader"
            pattern("R" if i in (3, 28, 30) else "RA" if i == 7 else "A")
            return "signed registration, authority or capacity control"
        if t == "DIA":
            if i == 5:
                pattern("R")
                assert "prev hash" in linked[0]["error"]
                assert variants[0]["outcome"] == "ACCEPT"
                tip = apply(dict(variants[0]["publication"]["opening"]), variants[0])
                self.eq("conditional.v", int(tip["02"][-68:-64], 16), 9)
                return "predecessor refusal and conditional next average"
            if i == 18:
                assert "already exists" in self.stop
                return "existing transaction marker read"
            if i == 17:
                pattern("A")
                return "standalone mint only, matching reward-signer split unavailable"
            pattern("R" if i in (12, 32) else "A")
            if i == 32:
                assert linked[0]["wire"] == self.step["wire"]
                assert "not found" in linked[0]["error"]
                return "restored local read, same wire refuses missing name"
            if i in (24, 25):
                state = apply(self.end, linked[0])
                self.eq("next.A.order", title(state, self.roles["A"]), names([3, 4] if i == 24 else [4, 3]))
            return "signed auction or title continuation"
        if t == "INS":
            if self.stop == "-":
                times = {1: [200], 4: [200, 200], 6: [199, 199], 7: [1], 8: [1], 11: [199],
                         12: [200], 14: [200], 16: [200], 19: [200], 22: [1, 1], 24: [200],
                         26: [1], 28: [1], 30: [1]}
                pattern({1: "R", 4: "RA", 6: "RR", 7: "R", 11: "R", 14: "R",
                         22: "RR", 26: "R", 30: "R"}.get(i, "A"))
                self.eq("control.delay", [b["height"]-1000000 for b in linked], times[i])
                return "signed clock or fee boundary"
            pattern("ARA" if i == 32 else "ARA" if i == 13 else "A")
            if i == 32:
                assert "amount size" in linked[1]["error"]
                assert linked[2]["height"] == 1000001
                return "signed width boundary, policy remains open"
            return "untouched list and signed sibling"
        if t == "STORE":
            if i == 13:
                script, = [a for a in self.hold if a.startswith("05")]
                self.eq("script.HAC", self.hold[script]["HAC"]//(ZHU*HAC), 2)
                return "retained script balance"
            if i in (34, 39):
                if i == 39:
                    self.eq("next.stat", display(self.project("A", b"\1", 900200)), "0,100")
                else:
                    available = int(self.end["12"][2:26], 16)
                    self.eq("next.periods", 10*((1000000-available)//1000+1), 160)
                return "budget or lease projection"
            if i == 41:
                tip = self.successor(0, "ACCEPT")
                self.eq("model.next", int(tip["12"][2:26], 16), 1_999_499)
                return "signed configured allowance refill"
            if i == 42:
                assert self.ordinary[1]["wire"] == self.step["wire"]
                assert dict(self.ordinary[1]["publication"]["opening"]) == self.initial
                self.eq("ordinary.pricing", "".join(b["outcome"][0] for b in self.ordinary[1:]), "RRA")
                remaining = int(self.end["12"][2:26], 16)
                self.eq("next.periods", 10*((1_000_000-remaining)//1000+1), 10)
                return "same wire under ordinary parameters, configured rate projection"
            pattern({6: "AA", 18: "AA", 22: "AAA", 25: "R", 27: "AA"}.get(i, "A"))
            if i in (9, 14, 17, 18, 19, 20, 22, 23, 27, 29, 31, 32):
                projections = {9: ["89,100"], 14: ["0,100"], 17: ["0,300"], 18: ["0,1", "Nil"],
                               19: ["Nil"], 20: ["1,0"], 22: ["1,75", "0,75", "Nil"],
                               23: ["2999999,300000"], 27: ["91,93"]*2,
                               29: ["98,100"], 31: ["Nil"], 32: ["99,0"]}
                self.eq("next.stats", [display(self.project("A", b"\1", b["height"])) for b in linked],
                        projections[i])
            return "signed storage continuation"
        assert t == "MIX"
        if i in (46, 48, 51, 52):
            pattern("RRA" if i in (46, 48) else "RA")
            state = apply(self.end, linked[-1])
            _, h, entries = inscription(state["0d"+name(1).hex()])
            self.eq("next.height", h, 1000400 if i == 52 else 1000200)
            self.eq("next.length", len(entries), 2 if i == 52 else 1)
            return "signed cooldown boundary"
        if i in (26, 38, 60):
            pattern("R" if i == 26 else "A")
            if i == 38:
                state = balances(apply(self.end, linked[-1]))
                self.eq("next.B.X", state[self.roles["B"]][1025], 6)
            if i == 60:
                state = balances(apply(self.end, linked[-1]))
                self.eq("next.B.HAC", state[self.roles["B"]]["HAC"]//ZHU, 300300)
            return "signed sibling on committed prefix"
        expected_rejections = {2: "AR", 4: "RAA", 11: "AA", 13: "AR", 14: "R", 15: "AAR",
                               18: "RA", 21: "AA", 22: "AA", 24: "RA", 28: "R", 29: "AR",
                               37: "R", 40: "R", 44: "AR", 45: "AR", 56: "R", 58: "R", 59: "AR"}
        pattern(expected_rejections.get(i, "A"), self.follow)
        return "signed settlement or ownership variants"

    def successor(self, j, outcome):
        b = self.follow[j]
        assert dict(b["publication"]["opening"]) == self.end, (self.id, j)
        assert b["outcome"] == outcome, (self.id, j)
        return self.end if outcome == "REJECT" else apply(self.end, b)

    def project(self, a, key, height):
        physical = storage(self.end.get(storage_key(self.roles[a], key)))
        if physical is None:
            return 0, 0, 1, None
        h, live, recovery, v = physical
        width = 20 + (len(v) if isinstance(v, bytes) else 1 << (v[0]-2))
        elapsed = (height-h)*width
        assert elapsed >= 0
        return max(live-elapsed, 0), max(0, recovery-max(0, elapsed-live)), width, v


def display(stats):
    a, b, unit, _ = stats
    return "Nil" if a+b == 0 else f"{(a+unit-1)//unit},{(b+unit-1)//unit}"


def observe_single(block):
    from blind import receipt_data
    return receipt_data(block["receipts"], block["hash"])[1]


def inscription(raw):
    r = accounting.Reader(dec(raw))
    assert r.number(1) == 1
    owner = r.take(21).hex()
    height = r.number(5)
    entries = [(r.number(1), r.take(r.number(1))) for _ in range(r.number(1))]
    r.finished()
    return owner, height, entries


def apply(state, b):
    out = state.copy()
    for k, before, after in b["changes"]:
        assert out.get(k) == before
        if after is None:
            out.pop(k, None)
        else:
            out[k] = after
    return out



# Translate diagnostic text into the failure classes in the topic files.
# A text match alone does not demonstrate the earlier provisional work.
# Primary Rust assertions and the economic rollback checks remain necessary.
CAUSES = {
    "ASSET": {
        "1": "issuance has not yet begun", "3": "serial cannot be less", "4": "serial overflow",
        "6 29": "serial .*already exists", "8 10": "protocol fee", "11 13": "insufficient",
        "14": "must be unique", "15": "scope", "16": "signature verification", "18": "system address",
        "20": "decimal", "21": "supply", "22": "name.*readable", "24": "floor",
        "26": "does not exist", "27": "asset is insufficient", "31": "asset item quantity"
    },
    "CHN": {
        "2 10": "signature verification", "3": "channel id format", "4": "channel not found",
        "5": "positive", "7": "amount bytes too long", "8 13 20 29": "insufficient",
        "9": "amount computing size overflow", "11": "signer count", "14": "scope",
        "16 18": "cannot be reused", "17": "channel is not open"
    },
    "DIA": {
        "8": "first tx", "9": "bidding fee", "11": "divisible by 5", "12": "number expected",
        "13": "prev hash expected", "14": "name expected", "15": "diamond already exists",
        "16": "tx type 2", "17": "only top action", "18": "already exist",
        "20": "address must be privakey", "21 23": "system address", "27": "signature verification",
        "29": "diamonds quantity", "31": "diamond status .*not found", "32": "code: 581,"
    },
    "GAT": {
        "13": "gas not initialized", "14 15 16 17 18 19 20 21 22 23 24 26 27 28 30 32 34 35 36": "gas has run out",
        "37 39 41 43": "insufficient", "47 48 50 52 53 54": "floor", "56": "signer count"
    },
    "INS": {
        "2": "inscription cost", "3": "maximum inscriptions", "5 10 21 29": "cooldown",
        "9": "cannot find any inscriptions", "13": "inscription index", "15": "readable",
        "17": "cannot exceed 64", "18": "does not belong", "20 23": "signature verification",
        "25": "inscriptions full", "27": "scope", "31": "ActDisabled", "32": "amount size"
    },
    "MIX": {
        "3": "satoshi.*insufficient", "4 35": "coin settlement", "5 21": "asset <1025> settlement",
        "6": "TEX.*contiguous", "7 8": "does not belong", "10 41 54": "balance.*insufficient",
        "12": "endpoint", "17": "Fold64.*exceeds", "19 23": "asset item quantity",
        "25 26 36 38": "already exists", "27": "asset <1025> does not exist",
        "31 32 33": "gas has run out", "34": "projected dia", "39": "signer count",
        "47 57": "signature verification", "49": "move cost", "50 51": "cooldown",
        "55 60": "floor"
    },
    "STORE": {
        "3": "StorageValSizeErr", "5": "StorageKeyInvalid", "7": "StorageError",
        "10 11": "InstDisabled", "13": "CallOtherInP2sh", "15": "StorageNotActive",
        "16": "StorageKeyExists", "21": "StorageKeyNotFind", "24": "StoragePeriodErr",
        "26": "storage gas limit", "28": "StoragePatchExpected", "30": "main call return error",
        "33": "Deferred", "35": "discount quota", "37": "storage fee minimum", "40": "Change return"
    }
}
FAULTS = {"553": "StorageKeyNotFind", "559": "StorageNotActive", "560": "StorageKeyExists",
          "561": "StorageNilNotAllowed"}


def cause(a):
    t, i, x = a.t, a.i, a.x
    if a.stop == "-":
        return "-"
    stage = next((x[k] for k in ("stop", "first_stop", "result", "fault_leg") if k in x), "-")
    if t in CAUSES:
        pattern, = [pat for ids, pat in CAUSES[t].items() if str(i) in ids.split()]
        stage = a.r["path"]
    elif t in ("ATM", "BUD", "CLR", "HLD", "TTL", "VST"):
        pattern = {"lateA": "Deferred", "lateB": "Deferred", "U price": "storage fee minimum",
                   "U approval": "Change", "T deferred": "Deferred", "contract owner": "owner",
                   "cooldown": "cooldown", "missing B": "signature verification", "late refusal": "Deferred",
                   "TEX residual": "coin settlement", "T Deferred": "Deferred", "J Permit": "PermitHAC",
                   "1 Deferred": "Deferred", "1 receiver": "PayableHAC", "2 Deferred": "Deferred",
                   "R Change": "Change"}.get(stage)
        if t == "CLR":
            pattern = "Deferred" if stage.endswith(".D") else "PayableAsset" if "A68" in stage else "PayableHAC"
    elif t == "DUE":
        pattern = "Deferred" if "Deferred" in stage else "StorageNotActive"
    elif t == "LSE":
        pattern = "floor" if stage == "guard" else FAULTS[x["out1" if stage == "first" else "out2"][1:]]
    elif t == "FRC":
        pattern = {"late refusal": "Deferred", "host fault": "precision below unit",
                   "native fault": "NativeFuncError.*precision below unit"}[stage]
    elif t == "NET":
        pattern = "mul_div_exact"
    elif t in ("RDM", "RBT"):
        pattern = ("balance.*insufficient" if stage.endswith("fee") else
                   "StorageKeyExists" if stage.endswith("560") else "gas has run out|gas limit exceeded")
    elif t == "RXP":
        pattern = FAULTS[stage[-3:]]
    else:
        raise AssertionError(a.id)
    assert pattern and re.search(pattern, a.stop.split(" | secondary:")[0], re.I), (a.id, stage, a.stop)
    return f"{stage} [{pattern}]"


PROOF_CONTROLS = {1: "RARA", 2: "ARA", 3: "ARARA", 4: "ARA", 6: "ARA",
                  10: "AAA", 19: "RRAA", 22: "RARA"}


def controls(item):
    """Classify extra openings by byte equality only, independently of outcome."""
    result = []

    def include(history, prefix, start, kind):
        prior = None
        for j, b in enumerate(history[start:], start):
            p = b["publication"]
            basis = kind
            if not kind:
                opening = dict(p["opening"])
                if opening == item.end:
                    basis = "tip"
                elif opening == item.initial:
                    basis = "opening"
                elif prior == p["before"]:
                    basis = "carried"
                else:
                    basis = "variant"
            result.append(f'{prefix}{j}@{b["height"]}/{basis}/{b["outcome"]}')
            prior = p["after"]

    if item.gaps:
        include(item.ordinary, "", 0, "partial")
    else:
        model = item.history is not item.ordinary
        if model:
            include(item.ordinary, "", 0, "ordinary")
        include(item.history, "model" if model else "", item.got["origin"]+len(item.seq), None)
    return ",".join(result) or "-"


def audit(item):
    g, r = item.got, item.r
    if item.gaps:
        assert item.t == "DIA"
        item.eq("partial.controls", "".join(b["outcome"][0] for b in item.ordinary), PROOF_CONTROLS[item.i])
        scope, actual, how = "INCOMPLETE_PROOF", "UNBOUND", "proof controls only"
        field, reason, focal, charged, path, owners, gas = ("-",)*7
    else:
        item.projection()
        how = item.future()
        reason = cause(item)
        scope, actual = g["scope"], g["observed"]
        if r["decision"] == "OPEN":
            assert (item.id, actual, scope) == ("INS-032", "REJECT", "OPEN")
        else:
            assert actual == r["decision"]
            if r["reach"] == "LOCAL":
                assert (item.id, actual) == ("DIA-032", "ABORT")
                scope = "LOCAL_ABORT"
        assert item.fields and how and reason
        field = ",".join(item.fees) or "-"
        pos = g["origin"] + len(item.seq)-1
        focal = ("model" if item.history is not item.ordinary else "") + str(pos)
        charged = encode({k: v for k, v in g.items() if k.endswith("_238")})
        path = g["path"]
        owners = item.titles
        gas = g["bills"] or "-"
    return dict(scope=scope, expected=r["decision"], actual=actual, reference=item.ref,
                focal=focal, history=path, cause=reason, continuation=how, controls=controls(item),
                retained_gas=gas, retained_money=charged, quantity_checks=field, titles=owners,
                state_checks=encode(item.fields))


def main(folder, output):
    primary = {k: r for k, r in by_id("catalog/cases").items() if k.split("-")[0] in TOPICS}
    records = {}
    src = source(Path(folder), "semantic_assets")
    assert set(PROOF_CONTROLS) == DIA_GAPS
    for line, packet, raw in journal(src, primary):
        k = packet["id"]
        assert k not in records
        row = primary[k]
        try:
            report = audit(Audit(row, packet))
        except Exception:
            print("failed", k, src.name, line, file=sys.stderr)
            raise
        records[k] = dict(id=k, rule=row["rule"], reach=row["reach"], basis=row["basis"],
                          row_sha256=hashlib.sha256("\t".join(row.values()).encode()).hexdigest(),
                          source=src.name, line=line, record_sha256=hashlib.sha256(raw).hexdigest(), **report)
    assert len(records) == len(primary) == 1260
    tsv(output, [records[k] for k in primary])
    print(len(records), "rows", Counter((r["scope"], r["actual"]) for r in records.values()))


if __name__ == "__main__":
    main(*sys.argv[1:])
