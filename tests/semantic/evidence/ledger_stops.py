"""Independent failure boundaries for the ledger portion of the frozen cases.

The rule groups below specify the earliest obstacle and the identifier phase.
A different adapter translates the implementation's diagnostics. Check the
physical boundary, stop and semantic group even if publication is unchanged.
"""
from collections import Counter
from hashlib import sha256
from pathlib import Path
import re
import json
import sys

from assurance import rows
from journals import by_id, journal, source, tsv
from ledger_cases import holding, raw_amount, ROLES

FAMILIES = {"TX", "BLK", "AST", "ERA", "TEX", "GAS", "PAY"}

# Rule keys with a shared prediction occur on different signed inputs.
# The text column identifies that condition in the immutable catalog path.
# The third field is the earliest test that can decide this candidate.
RULES = """
BLK1 wire tail trailing bytes
BLK2 layout mint_first First item is ordinary
BLK3 TX8 layout mint_repeated Second coinbase
BLK5 layout block_count count 1001
BLK7 layout payload_size payload L[+]1
BLK8 layout wire_size length L[+]101
BLK9 layout item_size exceeds 16384
BLK10 head parent_hash parent differs
BLK11 head jump Height gap
BLK12 head stale_time no later
BLK13 head future_time exceeds validation
BLK15 TX7 layout item_time (beyond V|above V)
BLK17 reward system_author unknown-private-key
BLK18 reward reward_amount exceeds tier
TX5 head tree_root Merkle mismatch
TX23 wire address_version Unsupported version
TX33 wire empty_declaration nonempty
TX42,46 layout item_size 16(447|385)
TEX39 wire named_repeat forbids repeating
TX2,67 ERA4 signature invalid_signature (did not sign|lacks signature on new|cannot verify)
BLK24 TX13 ERA9,14 policy fee_width (fee width|width 7|seven fee)
ERA2 TX10 GAS2 policy retired (T1 preparation|beyond cutoff|Retired version)
TX11 GAS3 topology minimum_t2 (type ≥2|minimum T2)
TX15 GAS7 trailer gas_version (outside T3|requires m=0)
TX16 trailer reserved reserved byte
TX18 signer index_range out of bounds
TX19 PAY4 action index_range (out of bounds|out-of-range)
TX21 signer main_class private-key class
TX22 signer main_prohibited unknown private key
TX25,36,39,43 AST23 ERA16 signature cardinality (count|length|missing|lacks)
PAY2 signature missing_signature lacks
TX26 signature undeclared undeclared
TX27 signature repeated_key repeated public key
TX29,40 signer overlap (in E and R|overlaps)
TX30 action repeated_declaration both entries to C
TX31 signer declaration_class nonsignable
TX32 signer prohibited_decl system address
TX35 ERA38 authority close_signature (authorization|signature)
TX44 signer cardinality_limit 201
TX47 topology unique same kind
TX48,59 AST27 PAY18 topology only_guards (only guards|are guards|no business|all GUARD)
TX49 AST44 topology minimum_t3 type 3
TX50 AST25 ERA33,34 topology ast_forbidden (AST origin|Ast origin|static walk rejects|child scope)
TX51 AST26 topology call_only (CALL_ONLY|Call only)
TX52 topology exclusive count 1
TX53 AST43 topology edit_alone (guards alongside|invalid U combination)
TX54 TEX2 topology split_tex (restarting|new segment)
TX56 topology top_count 201
TX58 AST31 topology ast_depth (7 exceeds 6|7>6)
TX62 TEX12 action chain_id (guard misses|chain ID)
TX64 AST20 action range_order (interval|Inverted)
TX65,66,70,71,72 BLK28,29 ERA6,13,51 duplicate seen (duplicate|sees 63449|old height|identity fails|same ID|exception ID|encounters I1|found in preparation)
TX74 BLK30,32 ERA5,35,42,48 GAS22 TEX5 PAY7,9,10 fee hac (fee|debit|only 999999)
BLK22 PAY6,20 GAS20 TEX7 action hac (balance|short|insufficient)
BLK25 ERA27 TEX37 topology paused (paused|repeat window|disabled window)
AST3,14,16,35 action numeric_return (faults|entry Fault)
AST6 action select_bounds 2>1
AST9 action select_length 201
AST15 action select_shortfall root shortfall
AST19 action empty_chain Empty set
PAY15 action empty_floor empty F
AST22 PAY13,14,45 action hac_floor (F3 reads|HAC shortfall|floor failure)
AST38 ERA12 GAS26 snapshot insufficient_gas (remaining 39|27 remain|outer second snapshot)
AST40 read interrupted fatal read
AST41 restore restoration restoration Fault
AST42 deferred callback finalization
GAS9 cost no_meter uninitialized
GAS10,12,24 cost insufficient_gas (234|243)
GAS18 prepay hac Cannot prepay
GAS29 TEX44 bundle insufficient_gas (bundle requires|precharge fails)
GAS31 gross insufficient_gas 47 below 48
PAY16 action negative_floor Negative H
PAY17 action asset_duplicate Duplicate id
PAY22,25 action zero_hac Zero
PAY24 action contract_self Contract self-transfer
PAY27 action sat only 4 SAT
PAY29 action sat_self Same-address
PAY30 action zero_sat Zero violates SAT
PAY31 action sat_bound above K
PAY33 action sat_bound payee K
PAY35,36,38,41 action mantissa (mantissa|too wide)
PAY37 action alignment exceeds 128 bits
PAY46 action reserved_destination Reserved destination
PAY49 action hac short q
TEX3,9 settlement coin_residual (residual|Lz=3)
TEX4,25 action diamond_owner (owns|no longer)
TEX10,40 action hac_equal (equality false|second rejects)
TEX14 action missing_asset unissued asset
TEX15,31 settlement asset_residual X residual
TEX17 action asset_slots 21 holdings
TEX19,20 action endpoint_form (pointer 0|Nonzero pointer)
TEX21 action endpoint_identity equals authorizer
TEX26 action diamond_equal equality rejects
TEX28,29 settlement diamond_owner (lost b|lacks a)
TEX30 action duplicate_booking repeats the name
TEX32 action booking_size 201 exceeds 200
TEX34 settlement diamond_residual D residual
TEX35 bundle expanded_diamonds 10200
TEX36 action total_diamonds 10001
TEX42 topology expanded_cells 1026
TEX43 topology expanded_actions 201 expanded
ERA17,28 action bufset BUFSET
ERA18 action itemset ITEMSET
ERA19 action itemcat ITEMCAT
ERA30 action height first height predicate
ERA31 authority repeat_signature B authorization
ERA37 action issue_price issue price
ERA40 action issue_serial upper bound
ERA43 action closed_channel already closed
ERA44,50 action inscription_time (clock blocks|age 199)
ERA47,52 action inscription_cost (aggregate minimum|now costs)
"""


def predictions(cases):
    def ids(token):
        m = re.fullmatch(r"([A-Z]+)([0-9,]+)",token)
        if not m:
            return
        for n in m[2].split(","):
            yield f"{m[1]}-{int(n):03d}"

    out = {}
    for line in RULES.strip().splitlines():
        tokens = line.split()
        keys = []
        while members := list(ids(tokens[0])):
            keys += members
            tokens.pop(0)
        phase, name, *parts = tokens
        for k in keys:
            assert k not in out, k
            match = re.search(" ".join(parts),cases[k]["path"],re.I)
            assert match, (k,parts,cases[k]["path"])
            out[k] = phase, name, match[0]
    expected = {k for k,row in cases.items() if k.split("-")[0] in FAMILIES
                and row["decision"] in {"REJECT","ABORT"}}
    assert len(expected) == 194 and set(out) == expected, (expected-out.keys(),out.keys()-expected)
    return out


# Source-specific diagnostics translate the above predicates. Generic codes
# such as a disabled instruction, a failed signature or coin settlement are
# shared by several paths. Require the transaction and state probes below.
MESSAGES = r"""
tail trailing bytes after block
mint_first first transaction must be a prelude
mint_repeated prelude transaction cannot appear at index 2
block_count tx count 1001 exceeds max 1000
payload_size transaction payload 1048577 exceeds max 1048576
wire_size wire size 1048677 exceeds max payload 1048576
item_size size (?:16385|16447) exceeds max 16384
parent_hash prev hash .* does not match parent
jump height \d+ does not extend parent height
stale_time block timestamp .* later than parent timestamp
future_time block timestamp .* in the future
item_time tx\(\d+\) timestamp .* in the future
system_author coinbase address .* system address
reward_amount coinbase reward expected 5:248 but got 501:246
tree_root merkle root does not match
address_version address version .* invalid
empty_declaration RequiredSigners cannot be empty
named_repeat named diamond cell cannot repeat
invalid_signature|close_signature|repeat_signature|missing_signature signature verification failed
fee_width tx fee size cannot exceed 6 bytes
retired Type 1 transactions .* deprecated
minimum_t2 requires tx type >= 2
gas_version type 2 gas_max must be zero
reserved type 3 ano_mark must be zero
index_range addr ptr index .* out of range
main_class tx fee address version must be PRIVAKEY
main_prohibited tx main address .* system address
cardinality Type3 SignW2 length .* != deterministic signer count
undeclared undeclared Type3 signer
repeated_key contains duplicate public key
overlap RequiredSigners address .* overlaps intrinsic
repeated_declaration RequiredSigners address .* duplicated
declaration_class RequiredSigners address .*must be PRIVAKEY
prohibited_decl RequiredSigners address .*system address
cardinality_limit Type3 signer count 201 exceeds maximum 200
unique action 1044 must be unique
only_guards actions cannot be all GUARD
minimum_t3 requires tx type >= 3
ast_forbidden allow_ast: false.*not allowed from Ast
call_only kind: Call,.*not allowed from (?:Top|Ast)
exclusive action 4 must be the only top action
edit_alone action 41 can only combine with guard actions
split_tex TEX cell actions must form one contiguous segment
top_count tx actions exceed limit 201 > 200
ast_depth ast tree depth 7 exceeded max 6
chain_id must belong to chains 1 but on chain 0|cell condition chain id check failed
range_order left height .* cannot exceed right height
seen tx .* already exists in height
hac balance .*is insufficient, at least
paused TexCellRepeat not enabled at height
numeric_return ((main call)|(\.PayableHAC)) return error code 1
select_bounds ast select max cannot be less than min
select_length ast select num cannot exceed 200
select_shortfall ast select must succeed at least 2 but only 1
empty_chain ChainAllow requires at least one chain id
empty_floor balance floor is empty
hac_floor hacash .* lower than floor
insufficient_gas gas has run out
interrupted state decode failed
restoration local test restore \| secondary: main call return error code 1
callback \.Deferred return error code 1
no_meter gas not initialized
negative_floor balance floor hacash .* cannot be negative
asset_duplicate balance floor asset serial 7 is duplicated
zero_hac amount 0:0 value is not positive
contract_self non-privkey address cannot transfer HAC to self
sat satoshi 4 is insufficient, at least 5
sat_self ^cannot transfer to self
zero_sat satoshi sub amount cannot be empty
sat_bound satoshi value \d+ exceeds max
mantissa amount \d+:\d+ size exceeds max 12
alignment amount computing size overflow
reserved_destination cannot transfer to system address
coin_residual|diamond_residual coin settlement check failed
diamond_owner diamond .* does not belong to address
hac_equal cell condition zhu check failed
missing_asset asset <1025> does not exist
asset_residual asset <1025> settlement check failed
asset_slots asset item quantity cannot exceed 20
endpoint_form direct .* must be the transaction main \(ptr 0\)
endpoint_identity directed cell endpoint cannot be the authorizer itself
diamond_equal cell condition projected dia check failed
duplicate_booking diamond .* already recorded for settlement
booking_size Tex state diamond trs num cannot exceed 200
expanded_diamonds DiaGet total 10200 exceeds per-tx cap 10000
total_diamonds Tex state diamond get total cannot exceed 10000
expanded_cells tx repeat cells exceed limit 1026 > 1024
expanded_actions tx expanded actions exceed limit 201 > 200
bufset|itemset|itemcat InstDisabled\(222\)
height cell condition check failed
issue_price Protocol fee must be 5:248 but got 8:248
issue_serial asset serial overflow
closed_channel channel is not open
inscription_time inscription cooldown not met, need 200 blocks
inscription_cost diamond inscription cost expected Amount
"""


def translations():
    adapter = {}
    for line in MESSAGES.strip().splitlines():
        names, expression = line.split(" ", 1)
        for name in names.split("|"):
            assert name not in adapter
            adapter[name] = re.compile(expression, re.I)
    return adapter


# In each entry the failing tx is numbered from the prelude at index zero.
AFTER_ONE = {"AST-022","BLK-025","BLK-028","BLK-029","BLK-030","ERA-002",
             "ERA-006","PAY-009","TX-065","TX-070"}
ONE_UNREACHED = {"BLK-032","PAY-007","TEX-003","ERA-042"}
STATIC = {"head","reward","layout","wire"}
NEVER_READ = {"signer","signature","topology","policy"}
SEEN = {"TX-065":900000,"TX-066":899999,"TX-070":63449,"TX-071":63447,
        "TX-072":63448,"ERA-006":33033,"ERA-013":199999,"ERA-051":1600000,
        "BLK-028":900000,"BLK-029":63448}
# State and demand at the deciding read. Unit here is 10^-10 HAC per tick.
# Fees are compared to the actual declared bytes as well. An escrow check
# must never pass as a transfer or a final fee failure.
H = 10**10
Z = 100
HAC_READ = {
    "TX-074":("A",9999*Z,10000*Z),
    "BLK-030":("M",0,H//100),
    "BLK-032":("M",0,H//100),
    "ERA-005":("A",H//100,2*H//100),
    "ERA-035":("A",H,1001*H//1000),
    "ERA-042":("A",0,1001*H//1000),
    "ERA-048":("A",425*H//100,43*H//10),
    "GAS-022":("A",999999,1000000),
    "TEX-005":("A",9*Z,10*Z),
    "PAY-007":("A",0,H),
    "PAY-009":("C",0,H),
    "PAY-010":("C",0,H),
    "BLK-022":("A",H,2*H),
    "PAY-006":("A",0,4*H),
    "PAY-020":("B",2*H,3*H),
    "GAS-020":("A",99,100),
    "TEX-007":("B",0,3*Z),
    "GAS-018":("A",5595549999,5595550000),
    "PAY-049":("A",H,2*H),
}
# Opcode, offset (instruction start), compute, resource. The same
# disabled-instruction code is reported by three different programs.
ERA_OP = {
    "ERA-017":(0x52,3,52,0),
    "ERA-028":(0x52,3,52,0),
    "ERA-018":(0x6c,5,64,1),
    "ERA-019":(0x6d,3,59,1),
}


def decimal_amount(diagnostic):
    return [int(m)*10**int(exp) for m,exp in re.findall(r"(\d+):(\d+)",diagnostic)]


def cheque(k,tx,tape,phase,cause):
    role,at,need = HAC_READ[k]
    account = ROLES[role]
    unit = 10**238
    last = tape[-2]
    assert last[:2] == ["read","0b"+account]
    assert holding({last[1]:last[2]},account) == at*unit < need*unit
    amounts = decimal_amount(cause)
    assert amounts[-1] == need*unit
    if len(amounts) == 2:
        assert amounts[0] == at*unit
    else:
        assert len(amounts) == 1 and k in {"PAY-020","BLK-022"}
    if phase == "fee":
        assert tx["main"] == account and raw_amount(tx["fee"]) == need*unit
    if phase == "prepay":
        assert tx["main"] == account and not any(ev[:2]==["write",last[1]] for ev in tape)
    if k in {"GAS-020","GAS-022"}:
        writes = [ev[2] for ev in tape if ev[:2]==["write",last[1]]]
        amounts = [holding({last[1]:b},account) for b in writes]
        assert amounts[-1]==at*unit
        if k=="GAS-022":
            assert amounts[-1]-amounts[-2]==150000*unit
        else:
            assert len(writes)==1
    return f"{role} at {at}, need {need}"


def signatures(k,name,tx,diagnostic):
    supplied = tx["supplied"]
    required = tx["required"]
    req = set(required)
    got = set(supplied)
    assert len(req)==len(required)
    if name=="cardinality":
        expected = 200 if k=="TX-043" else 2
        received = 3 if k in {"TX-025","TX-036"} else 1
        assert tx["kind"]==3 and len(req)==expected and len(supplied)==received
        assert f"length {received} != deterministic signer count {expected}" in diagnostic
    elif name=="cardinality_limit":
        assert len(req)==201 and tx["kind"]==3
    elif name=="repeated_key":
        assert len(supplied)==len(req)==2 and len(got)==1
    elif name=="undeclared":
        assert len(supplied)==len(got)==len(req)==2 and len(got-req)==1
    elif name=="missing_signature":
        assert tx["kind"]==2 and req-got=={ROLES["B"]} and len(got)==1
    elif name=="invalid_signature":
        assert got==req and len(got)==len(supplied)==2
    else:
        # Closures, repeat-cell approvals and type 2 signatures can
        # require additional authority after outer preparation.
        assert name in {"close_signature","repeat_signature"} and req<=got
        assert int(tx["actions"][-1][:4],16)==(23 if name=="repeat_signature" else 3)
    return f"{len(supplied)} signatures, {len(got)} unique, {len(req)} outer required"


def frame_check(k, name, attempt):
    events = attempt["events"]
    if k in ERA_OP:
        op,pc,c,r=ERA_OP[k]
        assert attempt["cost"] == [c,r,0]
        assert events[0][:2]==["prepare",0]
        assert bytes.fromhex(events[0][2])[pc]==op
        assert events[-1][:3]==["error",0,pc+1]
        assert "InstDisabled" in events[-1][3] and attempt["exit"]["code"]==222
        return f"opcode {op:02x} pc {pc}, work {c}+{r}"
    if name=="numeric_return":
        assert events[-1][0]=="return" and events[-1][-1]=="U8(1)"
        assert attempt["exit"]["kind"]=="Fault"
        assert attempt["exit"]["chain"][-1]["entry"]==("Abst" if k=="AST-035" else "Main")
        return "U8(1) return"
    if name=="callback":
        assert events[-1][0]=="return" and events[-1][-1]=="Bool(true)"
        assert attempt["exit"]["chain"][-1]["entry"]=="Abst" and attempt["exit"]["kind"]=="Fault"
        return "Deferred Bool(true)"
    return "-"


def compare_balance(k,name,ops,diagnostic):
    read=next(ev for ev in reversed(ops) if ev[0]=="read")
    if name=="hac_floor":
        role,have,bound={"AST-022":("B",2,3), "PAY-013":("B",0,6),
                         "PAY-014":("B",6,7), "PAY-045":("0",0,1)}[k]
        unit=10**248
        assert decimal_amount(diagnostic)==[have*unit,bound*unit]
        assert have<bound
    else:
        # Use tenths of a zhu, so equality at 7 after a 7.5 balance
        # cannot pass via premature integral rounding.
        role,have,bound={"TEX-010":("B",75,70),"TEX-040":("B",10,20)}[k]
        unit=10**239
        assert have!=bound
    address=ROLES[role]
    assert read[1]=="0b"+address
    assert holding({read[1]:read[2]},address)==have*unit
    return f"{role} read {have}, test {bound}, unit {len(str(unit))-1}"


def last_attempt(k,phase,name,ref,tape,frame,txs):
    pos = 2 if k in AFTER_ONE else 1
    later = int(k in ONE_UNREACHED)
    assert int(ref["tx"])==pos and int(ref["unattempted"])==later
    assert len(txs)==pos+later+1 and len(frame["attempts"])==pos+1
    tx=txs[pos]
    assert tx["tx"]==pos
    marks=[(i,e[0]) for i,e in enumerate(tape)
           if e[0] in {"save","commit","undo"} and e[1]==0]
    assert [x[1] for x in marks]==["save","commit"]*pos+["save","undo"]
    assert tape[-1]==["undo",0,True]
    ops=tape[marks[-2][0]:]
    xlog=[e for e in ops if e[0] in ("read","write","delete")
          and len(e[1])==66 and e[1][:2]=="0a"]
    for e in xlog:
        assert e[1]=="0a"+tx["id"]
    note=frame_check(k,name,frame["attempts"][-1])
    if phase in NEVER_READ:
        # These checks cannot reach a state read or charge work.
        assert len(ops)==2 and not xlog
        assert not frame["attempts"][-1]["events"]
    elif phase in ("duplicate","trailer"):
        assert len(ops)==3 and len(xlog)==1 and xlog[0][0]=="read"
        if phase=="duplicate":
            prior=SEEN[k]
            assert int(xlog[0][2],16)==prior
            assert f"tx {tx['id']} already exists in height {prior}" in ref["cause"]
            note=f"prior height {prior}"
        else:
            assert xlog[0][2] is None
    else:
        assert [e[0] for e in xlog]==["read","write"] and xlog[0][2] is None
    if name=="hac":
        note=cheque(k,tx,ops,phase,ref["cause"])
    if name in {"hac_floor","hac_equal"}:
        note=compare_balance(k,name,ops,ref["cause"])
    if phase in ("signature","authority") or name=="cardinality_limit":
        note=signatures(k,name,tx,ref["cause"])
    if name=="fee_width":
        assert len(bytes.fromhex(tx["fee"]))==7 and bytes.fromhex(tx["fee"])[1]==5
        note="7 serialized fee bytes"
    if name=="retired":
        assert tx["kind"]==1
    if name=="top_count":
        assert len(tx["actions"])==201
    if name=="only_guards":
        assert len(tx["actions"])>=1
    if name=="inscription_time":
        title="HISXVZ" if k=="ERA-044" else "VMYIZI"
        last=next(ev for ev in reversed(ops) if ev[0]=="read")
        assert last[1]=="0f"+title.encode().hex()
        assert f"HACD {title} " in ref["cause"]
        note=title
    if name=="ast_forbidden":
        assert "from AST" in ref["cause"]
    if name=="call_only":
        assert ("from TOP" if k=="TX-051" else "from AST") in ref["cause"]
    if name=="inscription_cost":
        values=[int(v)*10**int(e) for e,v in
                re.findall(r"unit: (\d+), dist: 1, byte: \[(\d+)\]",ref["cause"])]
        want,paid=(75,70) if k=="ERA-047" else (105,75)
        assert values==[want*10**246,paid*10**246]
        note=f"cost {want}, supplied {paid} in hundredths"
    return "".join(e[0][0] for e in xlog) or "-",len(ops)-2,note



def observed(folder,refs,name,prefix,marker):
    result={}
    for _,item,_ in journal(source(folder,"semantic_"+name),{prefix+k for k in refs}):
        k = item["id"][len(prefix):]
        if refs[k]["tx"]=="-":
            continue
        key=refs[k]["block_hash"]
        # Siblings that differ only in signatures can have identical IDs.
        # Select by submission position, then require the expected hash.
        note=item["notes"][int(refs[k]["focal"])]
        assert note.startswith(marker), k
        obs=json.loads(note[len(marker):])
        assert key==obs.get("input",obs)["hash"], k
        assert k not in result
        result[k]=obs
    assert result.keys()=={k for k,r in refs.items() if r["tx"]!="-"}
    return result


def classify(k,phase,name,ref,record,witness,frame):
    if phase in {"gross","restore"}:
        assert ref["focal"]=="-" and ref["tx"]=="-"
        if phase=="gross":
            assert "LOCAL-VERDICT REJECT" in record["notes"]
            assert any("last 48, gross 100 credits 120 remaining 47 settled false" in n
                       and "gas has run out" in n for n in record["notes"])
        else:
            assert any(ref["cause"]==n for n in record["notes"])
        return "isolated","-",0,"meter probe" if phase=="gross" else "draft"
    packet=record["blocks"][int(ref["focal"])]
    pub=packet["publication"]
    assert pub["before"]==pub["after"]==ref["before"]==ref["after"]
    assert packet["outcome"]=="REJECT" and ref["cause"] in packet["error"]
    assert not packet.get("changes") and not packet.get("receipts")
    if phase in STATIC:
        stage=("decode" if phase=="wire" else
               "intrinsic" if name in {"block_count","wire_size"} else "layout")
        assert stage==packet["stage"]==ref["stage"] and ref["tx"]=="-"
        assert witness is None and frame is None
        if name=="item_size":
            idx,width={"TX-042":(1,16447),"TX-046":(1,16385),"BLK-009":(2,16385)}[k]
            assert f"tx({idx}) size {width}" in ref["cause"]
        return stage,"-",0,"admission"
    assert ref["stage"]=="execute" and ref["block_hash"]==packet["hash"]
    assert witness["outcome"]=="REJECT" and frame["result"]=="REJECT"
    if k=="AST-040":
        assert ref["code"]=="582" and ref["comparison"]=="READ_CONTROL"
        assert ref["control"]=="RECOVERY.AST-040"
    return ("attempt", *last_attempt(k,phase,name,ref,witness["events"],
                                    frame,witness["input"]["txs"]))


def audit(folder,checks,out):
    cases = by_id("catalog/cases")
    rules = predictions(cases)
    adapter = translations()
    assert adapter.keys()=={v[1] for v in rules.values()}
    refs = {r["id"]:r for r in rows(checks/"refusals.tsv")
            if r["id"].split("-")[0] in FAMILIES}
    assert refs.keys()==rules.keys()
    for r in rows(checks/"results.tsv"):
        k=r["id"]
        if k in refs:
            ref=refs[k]
            assert r["line_sha256"]==ref["sha256"] and r["focal"]==ref["focal"]
            assert r["actual"]==cases[k]["decision"]==ref["decision"]
            assert r["status"]==ref["status"]=="MATCH"
            for field in ("stage","block_hash","before","after"):
                ref[field]=r[field]
    witness=observed(folder,refs,"witnesses","WITNESS.","OBSERVED ")
    frames=observed(folder,refs,"frames","FRAMES.","FRAME ")
    verified={}
    challenges=Counter()
    for group in ("ledger","sweeps"):
        for _,rec,line in journal(source(folder,"semantic_"+group),set(rules)):
            k=rec["id"]
            assert k not in verified
            try:
                p,n,anchor=rules[k]
                ref=refs[k]
                assert sha256(line).hexdigest()==ref["sha256"]
                assert adapter[n].search(ref["cause"]), n
                values=classify(k,p,n,ref,rec,witness.get(k),frames.get(k))
                boundary,markers,count,note=values
                # Check every branch with a false counterpart. For signed
                # attempts corrupt a second independent observation too.
                for field in (("cause","tx") if boundary=="attempt" else
                              ("cause","stage") if boundary!="isolated" else ("cause","focal")):
                    trial=dict(ref)
                    trial[field]={"cause":"unexpected condition","tx":"0",
                                  "stage":"execute","focal":"0"}[field]
                    try:
                        assert adapter[n].search(trial["cause"])
                        classify(k,p,n,trial,rec,witness.get(k),frames.get(k))
                    except AssertionError:
                        challenges[field]+=1
                    else:
                        raise ValueError("undetected alteration of "+field)
                if boundary=="attempt":
                    events=witness[k]["events"]
                    bad=events.copy()
                    off=max(i for i,e in enumerate(bad) if e==["save",0])+1
                    if markers=="-":
                        bad.insert(off,["read","0a"+"00"*32,None])
                    else:
                        # Keep the access and its order. Change only the ID.
                        assert bad[off][0]=="read" and bad[off][1].startswith("0a")
                        bad[off]=["read","0a"+"00"*32,bad[off][2]]
                    for field,changed in (("id",bad),
                                          ("published",[*events[:-1],["commit",0,True]])):
                        trial=dict(witness[k],events=changed)
                        try:
                            classify(k,p,n,ref,rec,trial,frames[k])
                        except AssertionError:
                            challenges[field]+=1
                        else:
                            raise ValueError(f"undetected {field} change")
                verified[k]=dict(id=k,prediction=cases[k]["decision"],phase=p,
                   condition=n,anchor=anchor,boundary=boundary,stop=ref["tx"],
                   suffix=ref["unattempted"],id_trace=markers,operations=count,
                   detail=note,observed=ref["decision"],judgment=ref["status"],
                   scope=ref["evidence"],control=ref["control"],sha256=ref["sha256"])
            except Exception as exc:
                raise ValueError(k) from exc
    assert verified.keys()==rules.keys()
    tsv(out,[verified[k] for k in sorted(verified)])
    print("Ledger stops",len(verified),"classes",len(adapter))
    for field in ("phase","boundary","id_trace"):
        print(field,dict(Counter(r[field] for r in verified.values())))
    print("Rejected alterations",sum(challenges.values()),dict(challenges))


if __name__=="__main__":
    audit(*map(Path,sys.argv[1:]))

