"""Check literal cost terms against ordered, signed execution histories.

Combine full-block HVM measurements, per-transaction diagnostics and the
published economic postings. Keep a typed unknown wherever the meter or a
receipt is missing. Never impute attempted work from a failed block's bill.
"""
import argparse
from collections import Counter, defaultdict
from dataclasses import dataclass, field
from fractions import Fraction
import json
from pathlib import Path
import re

from assurance import unique
from explorer import items
from journals import asset, by_id, tsv

ZHU = 10**240
COST = ("fee", "gas", "refund", "protocol", "entitlement")
MULTI = set("CLM DBL HND EDT PRV MAP".split())


@dataclass
class Packet:
    block: str
    digest: str
    decision: str
    attempts: int
    charges: list = field(default_factory=list)
    posted: Counter = field(default_factory=Counter)
    crs: list = field(default_factory=list)
    sites: Counter = field(default_factory=Counter)


def history(q, primary, domains):
    frozen = by_id("catalog/cases")
    heights = {}
    frame = q / "frames"
    w = q / "witnesses"
    keys = {}
    for d in items(w, "checkpoints"):
        k, block = d["id"], d["block"]
        if k in primary:
            assert (k, block) not in keys
            heights[k, block] = int(d["height"])
            keys[k, block] = Packet(block, d["hash"], d["decision"], int(d["attempts"]))
    for folder, label in ((frame, "transactions"), (w, "transactions"), (w, "postings")):
        for d in items(folder, label):
            k = d["id"]
            if k not in primary:
                continue
            ref = k, d["block"]
            p = keys[ref]
            assert d.get("hash", p.digest) == p.digest, ref
            if d["tx"] == "0":
                continue
            if label == "postings":
                if d["fate"] == "frozen":
                    assert p.decision == "ACCEPT"
                    p.posted.update({c:int(d[c]) for c in COST})
                continue
            seq = int(d["tx"])
            if folder == frame:
                assert seq == 1+len(p.crs), ref
                p.crs.append([int(d[c]) for c in ("compute", "resource", "storage")])
            else:
                assert seq == 1+len(p.charges), ref
                p.charges.append([None if d[c] == "-" else int(d[c]) for c in ("gross", "net")])
    for r in items(frame, "sites"):
        k = r["id"]
        if k.split("-")[0] not in {"HLD", "NET", "BUD", "SET"}:
            continue
        p = keys[k,r["block"]]
        if r["resume"] == "-":
            continue
        if r["opcode"] == "SPUT":
            p.sites["SPUT"] += 1
        if r["opcode"] == "SGET":
            value = json.loads(r["resumed_stack"])[-1]
            if value != "Nil":
                assert value.startswith(("U8(", "U64("))
                p.sites["read"] += 8 if value.startswith("U8(") else 64
        if r["opcode"] == "ACTION" and r["kind"] == "34":
            p.sites["surcharge"] += json.loads(r["handler"])["gas"]
    for ref, p in keys.items():
        assert len(p.crs) == p.attempts-1, (ref, p.attempts, p.crs)
        assert p.attempts <= 1+len(p.charges)
        if p.decision == "REJECT":
            assert not p.posted
    contracts = unique(q / "contract-traces.tsv")
    receivers = unique(q / "receiver-cases.tsv")
    for k, row in primary.items():
        focus, topic = row["focal"], k.split("-")[0]
        selected, vectors = [], []
        if (k, focus) in keys:
            assert keys[k, focus].digest == row["block_hash"]
            # The raw executor records both local stops as refusals. They
            # remain ABORT in the primary index and have no final postings.
            raw = "REJECT" if row["actual"] == "ABORT" else row["actual"]
            assert keys[k, focus].decision == raw, k
            positions = [focus]
            if k in receivers:
                positions = receivers[k]["positions"].split(",")
                assert positions[-1] == focus
                local = receivers[k]["local_crsj"]
                if local != "-":
                    vectors = [list(map(int, v.split(","))) for v in local.split("/")]
            if topic in MULTI:
                positions = list(map(str, range(int(focus)+1)))
            elif domains[k]["domain"] == "assets":
                r = frozen[k]
                h, offset, _, _ = asset.coordinates(topic, int(k.split("-")[1]), r["pre"], r["sequence"])
                first = 0 if h is None else next(i for i in range(int(focus)+1) if heights[k,str(i)] == h)
                positions = list(map(str, range(first+offset, int(focus)+1)))
                assert positions and positions[-1] == focus
            elif topic == "FUS":
                # The setup block precedes both the payment and update.
                positions = list(map(str, range(1, int(focus)+1)))
            selected = [keys[k,b] for b in positions]
            assert all(p.decision == "ACCEPT" for p in selected[:-1]), (k, positions)
        if k in contracts and contracts[k]["gas_vectors"]:
            terminal = json.loads(contracts[k]["gas_vectors"])
            assert selected and selected[-1].crs == [v[:3] for v in terminal], k
        else:
            terminal = None
        crs = [v for p in selected for v in p.crs]
        if vectors:
            assert crs == [v[:3] for v in vectors], k
        offset = 0
        for i,p in enumerate(selected):
            for j,triple in enumerate(p.crs):
                gross, _ = p.charges[j]
                if vectors:
                    v = vectors[offset]
                elif i == len(selected)-1 and terminal is not None:
                    v = terminal[j]
                else:
                    v = [*triple, gross-sum(triple) if gross is not None else None]
                if gross is not None:
                    assert p.decision == "ACCEPT" and sum(v) == gross, (k,i,j,v,gross)
                offset += 1
                triple.append(v[3])
        yield k, domains[k]["domain"], selected



def numbers(cost):
    return [int(v) for v in re.findall(r"\d+", cost)]


def total(v):
    return None if None in v else sum(v)


def array(vectors):
    return json.dumps(vectors, separators=(",", ":"))


class Bill:
    """One interval of related attempts from an original fixture."""

    def __init__(self, row, packets):
        self.row = row
        self.key, self.cost = row["id"], row["cost"]
        self.topic = self.key.split("-")[0]
        self.pkts = packets
        self.published = [p for p in packets if p.decision == "ACCEPT"]
        self.work = [v for p in packets for v in p.crs]
        self.kept = [v for p in self.published for v in p.crs]
        self.billed = [v for p in self.published for v in p.charges]
        self.money = {c:Fraction(sum(p.posted[c] for p in self.published), ZHU) for c in COST}
        self.money["beyond_gas"] = self.money["protocol"] - self.money["gas"]
        self.sites = Counter()
        for p in packets:
            self.sites.update(p.sites)
        self.evidence = {}

    def expect(self, name, expected, observed, floor=False):
        assert name not in self.evidence
        if isinstance(observed, Fraction):
            observed = int(observed) if observed.denominator == 1 else str(observed)
        if isinstance(expected, Fraction):
            expected = int(expected) if expected.denominator == 1 else str(expected)
        good = observed >= expected if floor else observed == expected
        assert good, (self.key, name, expected, observed, self.cost)
        self.evidence[name] = ["ge" if floor else "eq", expected, observed]

    def posted(self, **predictions):
        for name, amount in predictions.items():
            self.expect(name+"_zhu", amount, self.money[name])

    def component(self, **predictions):
        for name, amount in predictions.items():
            source = self.kept if name.startswith("kept") else self.work
            slot = "CRSJ".index(name[-1])
            self.expect(name, amount, total([v[slot] for v in source]), "floor" in name)

    def published_gas(self, value, net=False):
        self.expect("charged" if net else "gross", value,
                    total([a[int(net)] for a in self.billed]))

    def vector(self, n=0):
        return self.work[n]

    def contracts(self):
        cost, t = self.cost, self.topic
        a = numbers(cost)
        if t == "CAP":
            units = re.findall(r"\((\d+),(\d+),(\d+)\)\+(\d+) U=(\d+)(?: b=(\d+))?(?: N=(\d+))?", cost)
            assert units
            self.expect("attempts", len(units), len(self.work))
            for n, unit in enumerate(units):
                self.expect("crsj"+str(n), list(map(int,unit[:4])), self.vector(n))
                self.expect("work"+str(n), int(unit[4]), total(self.vector(n)))
                if unit[6]:
                    self.expect("net"+str(n), int(unit[6]), self.billed[n][1])
        elif t in {"RDR", "RCL"}:
            self.expect("crsj", [a[:4]], self.work)
            self.expect("work", a[4], total(self.vector()))
            if t == "RDR":
                if "attempted" in cost:
                    self.posted(gas=0, fee=0)
                else:
                    self.posted(gas=a[5], refund=a[6], fee=a[7])
            elif "Burn" in cost:
                self.posted(gas=a[6])
        elif t in {"DBL", "EDT", "HND"}:
            before, after = re.split(r"[.,=]", cost, maxsplit=1)
            self.expect("ordered_work", numbers(before), [total(v) for v in self.work])
            values = numbers(after)
            if t == "DBL":
                self.published_gas(values[0])
                self.posted(gas=values[1], fee=values[2], refund=values[3])
            elif t == "HND":
                self.expect("work", values[0], sum(map(sum,self.work)))
                self.published_gas(values[1])
                self.posted(gas=values[2], refund=values[3], fee=values[4], beyond_gas=values[5])
            else:
                self.expect("discarded", values[0], sum(sum(v) for p in self.pkts
                            if p.decision == "REJECT" for v in p.crs))
                self.published_gas(values[1])
                self.posted(gas=values[2], fee=values[3], beyond_gas=values[4])
        elif t in {"MAP", "CLM"}:
            self.component(floor_C=a[0], J=sum(a[1:-3]), S=a[-3], kept_S=a[-2])
            self.expect("published_blocks",a[-1],len(self.published))
        elif t in {"FUS", "PRV"}:
            self.component(J=40*a[-4], floor_C=a[-3], S=a[-2], kept_S=a[-1])
        elif t in {"RNT", "RQA"}:
            c, r, s, j = numbers(cost.split(". C", 1)[1])[:4]
            self.component(floor_C=c, floor_R=r, S=s, J=j)
        elif t == "UPR":
            if "No VM work" in cost:
                self.component(C=0,R=0,S=0)
            else:
                self.component(floor_C=a[0],floor_R=a[1],S=a[-1])
        elif t == "EVO":
            self.component(floor_C=a[0], S=a[1])
            if "Retain" in cost:
                self.component(kept_S=a[2])
        elif t == "ENT":
            self.component(J=a[0]*a[1], floor_C=a[2])
        elif t == "ALS" or (t == "XIT" and "Entry" in cost):
            self.component(floor_C=a[0], J=a[1], S=int(re.search(r"s=(\d+)", cost)[1]))
        elif t == "IR" and "G totaling" in cost:
            self.component(C=a[0])
        elif t == "CALL" and "storage" in cost and len(a)==1:
            self.component(floor_S=a[0])
        elif t == "NUM" and "attempt" in cost:
            self.component(J=a[0])
        if self.billed:
            # Common contract fixture signed at 10,000 zhu per regular tx.
            self.expect("bound_fee", 10000*len(self.billed), self.money["fee"])


    def assets(self):
        t, cost = self.topic, self.cost
        a = numbers(cost)
        j_known = all(v[3] is not None for v in self.work)
        if t == "RXP":
            attempts = re.findall(r"[ABC]\((\d+),(\d+),(-|\d+)\)", cost)
            self.expect("attempts",len(attempts),len(self.work))
            for i, (paid, credit, due) in enumerate(attempts):
                if self.work[i][3] is not None:
                    self.expect("work"+str(i), int(paid), sum(self.work[i]))
                if i < len(self.billed):
                    assert due != "-"
                    self.expect("charge"+str(i), [int(paid),int(due)], self.billed[i])
                    self.expect("credit"+str(i), int(credit), self.billed[i][0]-self.billed[i][1])
            self.posted(fee=a[-2],gas=a[-1])
        elif t in {"RDM","RBT"}:
            self.expect("crs",a[:3],self.vector()[:3])
            if j_known:
                self.component(J=a[3])
                self.expect("work", a[4], total(self.vector()))
            if t == "RDM":
                self.posted(fee=a[-2],gas=a[-1])
                if self.billed and "no settlement" not in cost:
                    self.published_gas(a[6],net=True)
                    self.posted(refund=a[7])
            else:
                self.posted(gas=a[-1])
                if self.billed and "N=-" not in cost:
                    self.published_gas(a[6],net=True)
        elif t in {"VST","TTL"}:
            self.component(floor_C=a[1], S=a[2], kept_S=a[3])
            if j_known:
                self.component(J=a[0]*40)
        elif t == "ATM":
            self.component(floor_C=a[1], S=a[2], kept_S=a[5])
            if j_known:
                self.component(J=a[0]+a[4])
        elif t == "NET":
            self.expect("write_S",a[3],288*self.sites["SPUT"])
            self.component(floor_C=a[0],S=a[3]+self.sites["read"])
            if j_known:
                self.component(J=a[1]+a[2])
            self.posted(fee=a[4])
        elif t == "BUD":
            self.expect("write_S",a[-1],64*self.sites["SPUT"])
            self.component(floor_C=a[3],S=a[-1]+self.sites["read"])
            if j_known:
                self.component(J=a[4])
            self.expect("edit_u238",a[0],self.money["beyond_gas"]*100)
            self.expect("miner_zhu",a[2],800000000*len(self.published)+self.money["fee"])
        elif t == "HLD":
            self.component(floor_C=a[2],S=a[-1])
            if j_known:
                # A returned ACTION reports extra gas in the host. A
                # top-level engraving posts its extra outside the VM.
                self.component(J=a[3]+a[4]-self.sites["surcharge"])
            elif self.sites["surcharge"]:
                self.expect("host_surcharge",a[4],self.sites["surcharge"])
            self.expect("burn_u238",a[0],self.money["beyond_gas"]*100)
        elif t == "FRC":
            self.expect("published_blocks",a[2],len(self.published))
            self.component(S=a[-1])
            if j_known:
                self.component(J=a[4]*40)
        elif t == "CLR":
            fields = re.fullmatch(r"C([\d/]+) R([\d/]+) S([\d/]+) \+ loads and locals, "
                                  r"AST([\d/]+) X9=([\d/]+)\. Bill (\d+) of (\d+)",cost)
            assert fields
            parts = zip(*(numbers(v) for v in fields.groups()[:5]), strict=True)
            for i,(triple, (c,r,s,j,x)) in enumerate(zip(self.work,parts,strict=True)):
                self.expect("compute"+str(i),c,triple[0],True)
                self.expect("resource"+str(i),r,triple[1],True)
                self.expect("storage"+str(i),s,triple[2])
                if triple[3] is not None:
                    self.expect("action"+str(i),j+x,triple[3])
            self.expect("billed",int(fields[6]),len(self.billed))
        elif t == "DUE":
            self.expect("storage",a[:2],[v[2] for v in self.work])
            self.expect("entry_floor",a[2],self.vector(1)[0],True)
            self.component(kept_S=a[-1])
            if j_known:
                self.component(J=a[3]+a[5])
        elif t == "LSE":
            self.component(S=sum(a[:2]))
        elif t == "GAT":
            if "prior fee" in cost:
                self.posted(fee=a[1],gas=a[2])
            elif cost.startswith("J fee"):
                self.posted(fee=a[0]+a[1],gas=a[2])
            elif "on chain" in cost:
                self.posted(fee=0,gas=0)
            else:
                self.published_gas(a[0])
                self.posted(**{name:int(v)
                          for name,v in re.findall(r"(gas|fee|refund) (\d+)",cost)})
        elif t == "STORE" and "s=" in cost:
            expected = numbers(re.search(r"s=(\d+(?:,\d+)?)", cost)[1])
            self.component(S=sum(expected))
        elif t == "STORE" and "burns" in cost:
            self.expect("storage_u238",a[0],self.money["beyond_gas"]*100)
        elif t == "INS" and self.billed and "B(" in cost:
            charge = self.money["beyond_gas"] - self.money["fee"] + self.money["entitlement"]
            self.expect("inscription_u238",a[0]*10**8,charge*100)
        elif t == "CHN" and self.billed:
            n = 2 if "+" in cost or "×2" in cost else 1
            self.posted(fee=n*1000000,gas=0)
        elif t == "ASSET" and self.billed:
            u,v = (sum(int(x or 1) for x in re.findall(r"(\d*)"+letter,cost)) for letter in "UV")
            self.posted(fee=(u+v)*10**8,entitlement=u*10**8+v*10**7,gas=0)
            self.expect("issuance",a[0]*10**8+v*9*10**7,self.money["protocol"])
        elif t == "MIX" and self.billed and cost.startswith("L"):
            self.published_gas(int(re.search(r"B\((\d+)\)",cost)[1]))
        elif t == "MIX" and self.billed and cost.startswith("B("):
            self.published_gas(a[0]*(2 if "twice" in cost else 1)+(a[1] if "parent B" in cost else 0))
        elif t == "DIA" and self.billed:
            quote = re.search(r"pay ([\d.]+) got ([\d.]+)",cost)
            if quote:
                transfer = int("A pays 1" in cost or "transfer fee 1" in cost)
                self.posted(fee=(Fraction(quote[1])+transfer)*10**8,
                            entitlement=(Fraction(quote[2])+transfer)*10**8)
            elif "80 gas" in cost:
                self.published_gas(80)
            elif "pays 1" in cost:
                self.posted(fee=10**8)


    def receivers(self):
        t, cost = self.topic, self.cost
        a = numbers(cost)
        if t in {"LMR", "DMC", "LIV", "TIL", "PIV", "OBS"}:
            self.expect("crsj",[a[:4]],self.work)
            self.expect("work",a[4],sum(self.vector()))
            if t == "DMC":
                if "Gas burn" in cost:
                    self.posted(gas=a[6])
                else:
                    self.posted(fee=0,gas=0)
            elif len(a)<7:
                self.posted(fee=0,gas=0)
            elif t == "TIL":
                self.posted(gas=a[6],refund=a[5],fee=a[7])
            else:
                self.posted(gas=a[5],refund=a[6])
                if len(a)>7:
                    self.posted(fee=a[7])
        elif t == "RID":
            local, money = cost.split(", published ")
            values = numbers(money)
            for i,(v,s) in enumerate(zip(self.work,local.split(" / "),strict=True)):
                u = numbers(s)
                if len(u)>1:
                    self.expect("crsj"+str(i),u[:4],v)
                self.expect("work"+str(i),u[-1],sum(v))
            self.posted(refund=values[0],gas=values[1],fee=values[2])
        elif t == "HFL":
            step = int(re.match(r"At step (\d+)",self.row["path"])[1])
            self.expect("step",step,len(self.work))
            self.expect("work",a[0],sum(self.vector(step-1)))
            self.posted(gas=a[1],fee=a[2])
        elif t in {"SGX","RSP"}:
            self.expect("ordered_work",a[:-4],[sum(v) for v in self.work])
            self.published_gas(a[-4])
            if t == "SGX":
                self.posted(fee=a[-3],gas=a[-2],refund=a[-1])
            else:
                self.posted(gas=a[-3],refund=a[-2],fee=a[-1])
        elif t in {"PEN","TRI","ORD","GRT","TAG","LCK"}:
            j = a[0] * (40 if t in {"GRT","LCK","TAG"} else 1)
            self.component(floor_C=a[1],S=a[2],J=j,kept_S=a[3] if len(a)>3 else 0)
        elif t == "SIG":
            self.component(floor_C=a[0],S=a[2])
            if all(v[3] is not None for v in self.work):
                self.component(J=a[1])
        elif t == "RLY":
            self.component(S=a[2],J=a[3]*40)
        elif t == "MND":
            self.component(floor_C=a[0],floor_R=a[1],S=a[2],J=a[3],
                           kept_floor_C=a[4],kept_floor_R=a[5],kept_S=a[6],kept_J=a[7])
        elif t in {"DRN","BND"}:
            self.component(C=a[0],floor_R=a[1],S=a[2] if t=="BND" else 0,
                           J=a[3] if t=="BND" else a[2])
        elif t == "HOOK" and cost.startswith("BASE"):
            self.component(floor_C=a[0])
        elif t == "INT":
            for label in "CRS":
                terms = re.findall(r"\b"+label+r"(\d+)",cost)
                if terms:
                    self.component(**{"floor_"+label:sum(map(int,terms))})
        elif t == "CBK" and "resource " in cost and "E(" not in cost:
            c,r = re.search(r"C(\d+) resource (\d+)",cost).groups()
            self.component(C=int(c),floor_R=int(r))
        elif t == "CBK" and "E(" in cost:
            groups = re.findall(r"E\(([0-9,]+)\)",cost)
            for i,(v,detail) in enumerate(zip(self.work,groups,strict=True)):
                m,w,p,d,x,edges = numbers(detail)
                self.expect("entry"+str(i),48*m+64*w+80*(p+d)+49*x,v[0],True)
                self.expect("ast"+str(i),edges*40,v[3])
        elif t == "LIF":
            # Tn is the named attempt profile in the LIF entry table.
            profiles = {6:(3,5,5,3,5),5:(4,6,4,2,6),4:(5,7,4,2,7),
                        3:(5,6,3,2,7),2:(5,5,1,0,7)}
            for i,(p,group) in enumerate(zip(self.pkts,cost.split(" // "),strict=True)):
                for j,(v,item) in enumerate(zip(p.crs,group.split(" / "))):
                    if match := re.search(r"E\(([0-9,]+)\)",item):
                        m,w,h,d,edges = numbers(match[1])
                    elif key := re.search(r"T(\d)",item):
                        m,w,h,d,edges = profiles[int(key[1])]
                    else:
                        continue
                    self.expect(f"entry{i}.{j}",48*m+64*w+80*(h+d)+49*w,v[0],True)
                    self.expect(f"ast{i}.{j}",edges*40,v[3])
        elif t == "SET":
            self.expect("rewards",a[0],len(self.published))
            self.posted(fee=a[1])
            self.expect("write_S",a[4],self.sites["SPUT"]*64)
            self.component(floor_C=a[2],J=a[3],S=a[4]+self.sites["read"])

    def ledger(self):
        t, cost = self.topic, self.cost
        if t == "GAS" and cost.startswith("G"):
            terms = dict(re.findall(r"([UECR])(\d+)",cost))
            if "U" in terms:
                self.published_gas(int(terms["U"]))
            for var, name in [("C","gas"), ("R","refund")]:
                if var in terms:
                    self.expect(name+"_u238",int(terms[var]),self.money[name]*100)
            if "E" in terms:
                self.expect("escrow_u238",int(terms["E"]),(self.money["gas"]+self.money["refund"])*100)
        if t == "AST" and cost.startswith("BASE includes G"):
            self.component(J=numbers(cost)[0]*40)
        if t == "TEX" and cost.startswith("BASE("):
            self.published_gas(numbers(cost)[0])
        if t in {"BLK","ERA"} and ("gas zero" in cost or "no gas" in cost):
            self.posted(gas=0)
        if t == "BLK" and cost.startswith("Fees 0.011, 6 gas"):
            self.published_gas(6,net=True)
            self.posted(fee=1100000,refund=70500)
        if t == "ERA" and cost.startswith("U="):
            self.published_gas(numbers(cost.split(",")[0])[-1])
            self.posted(refund=Fraction(re.search(r"refund ([\d.]+)",cost)[1])*10**8)
        if t == "ERA" and cost.startswith("f="):
            f,g,loss,amount,burn = [Fraction(v)*10**8 for v in re.findall(r"\d+(?:\.\d+)?",cost)]
            assert f-g == loss and loss+amount == burn
            self.posted(fee=f,entitlement=g,protocol=burn)
        if t == "PAY" and self.billed:
            self.posted(fee=(1+cost.count(","))*10**8)
        if t == "TX" and self.billed:
            if "pays F" in cost:
                self.posted(fee=Fraction(numbers(self.row["pre"])[0],100))
            elif "T fee once" in cost:
                self.expect("single_fee",1,len(self.billed))
            else:
                self.posted(fee=20000 if "2f" in cost else 10000)
                if gas := re.search(r"pays f and (0\.\d+)",cost):
                    self.posted(gas=Fraction(gas[1])*10**8)
                if "gas=0" in cost:
                    self.posted(gas=0)



def projection(row, primary, domain, packets):
    bill = Bill(row,packets)
    k = row["id"]
    if packets:
        getattr(bill,domain)()
        if row["decision"] in {"REJECT","ABORT"} or (row["decision"]=="OPEN" and primary["actual"]=="REJECT"):
            last = packets[-1]
            # A failure only discards this candidate. Earlier retained bills
            # are still present in bill.money and in the per-packet records.
            bill.expect("final_posted", [0]*len(COST), [last.posted.get(c,0) for c in COST])
    pairs = bill.evidence
    return dict(id=k, status=primary["status"], domain=domain,
                span=",".join(p.block for p in packets) or "-",
                verdicts=",".join(p.decision for p in packets) or "-",
                work=array(bill.work), published=array(bill.billed),
                fee_zhu=str(bill.money["fee"]) if packets else "-",
                charge_zhu=str(bill.money["gas"]) if packets else "-",
                refund_zhu=str(bill.money["refund"]) if packets else "-",
                exact=sum(t[0]=="eq" for t in pairs.values()),
                floors=sum(t[0]=="ge" for t in pairs.values()),
                cost=row["cost"], comparisons=array(pairs))


def check(q, indices):
    cases = by_id("catalog/cases")
    primary = unique(indices/"results.tsv")
    domains = unique(indices/"assurance.tsv")
    assert list(cases) == list(primary) == list(domains)
    data = []
    mutated = set()
    for k,domain,packets in history(q,primary,domains):
        data.append(projection(cases[k],primary[k],domain,packets))
        # Mutate a private copy only after completing the normal check.
        if k not in {"RDR-001", "BUD-001", "DBL-004", "SET-003", "IR-015",
                     "GAS-011", "TX-012", "HLD-003", "AST-001"}:
            continue
        from copy import deepcopy
        alt = deepcopy(packets)
        if k == "RDR-001":
            alt[0].crs[0][0] += 1
        elif k == "BUD-001":
            alt[0].sites["read"] -= 8
        elif k == "DBL-004":
            alt[0],alt[1] = alt[1],alt[0]
        elif k == "SET-003":
            alt[0].sites["SPUT"] -= 1
        elif k in {"IR-015","TX-012"}:
            alt[-1].posted["fee"] += 1
        elif k == "GAS-011":
            alt[0].posted["refund"] += 10**238
        elif k == "HLD-003":
            alt[0].sites["surcharge"] -= 144
        else:
            alt[0].crs[0][3] += 40
        try:
            projection(cases[k],primary[k],domain,alt)
        except AssertionError as e:
            assert e.args and e.args[0][0] == k
            mutated.add(k)
        else:
            raise AssertionError(("undetected mutation",k))
    assert len(mutated) == 9
    print("Rejected negative controls",sorted(mutated))
    assert [r["id"] for r in data] == list(cases)
    assert all(r["exact"] == r["floors"] == 0 for r in data if r["span"] == "-")
    used = [r for r in data if r["exact"]+r["floors"]]
    assert all(bool(r["exact"]+r["floors"]) == (r["span"] != "-") for r in data)
    print("Ordinary spans",sum(r["span"]!="-" for r in data),
          "compared",len(used),"topics",len({r["id"].split("-")[0] for r in used}))
    print("Equality",sum(r["exact"] for r in data),"floor",sum(r["floors"] for r in data))
    print("Decision only",sum(list(json.loads(r["comparisons"]))==["final_posted"] for r in used))
    print("Fixture fee only",sum(list(json.loads(r["comparisons"]))==["bound_fee"] for r in used))
    print("Additional review only", Counter(r["id"].split("-")[0] for r in data
                                             if not r["exact"]+r["floors"]))
    return data


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("checks",type=Path)
    parser.add_argument("output",type=Path)
    parser.add_argument("--indices",type=Path)
    args = parser.parse_args()
    tsv(args.output,check(args.checks,args.indices or args.checks))

