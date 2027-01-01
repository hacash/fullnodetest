"""Compare the same signed transactions in one block and in two steps.

The comparison includes all opening and closing records. A refusal anywhere
must preserve the common opening. On success only issuance to the producer
and inclusion heights of the second group of transactions can change.
"""
import argparse
from collections import Counter
from hashlib import sha256
from pathlib import Path

from accounting import Reader, MEI
from contract_traces import close
from journals import contracts, journal, observe, source
from stability import MOVES, OUT, OWNERS
from witnesses import table


def reduce_reward(value):
    data = Reader(bytes.fromhex(value))
    hac = data.amount() - 8*MEI
    assert hac > 0
    unit = 0
    while unit < 255 and hac % 10 == 0:
        hac //= 10
        unit += 1
    size = (hac.bit_length()+7)//8
    return (bytes([unit,size])+hac.to_bytes(size,"big")+data.b[data.p:]).hex()


def predict(a,b):
    wa, wb = bytes.fromhex(a["wire"]), bytes.fromhex(b["wire"])
    assert wa[89:131] == wb[89:131]
    assert wa[89] == 0 and wa[111:131] == bytes.fromhex("f80108")+bytes(17)
    count = int.from_bytes(wa[75:79],"big") + int.from_bytes(wb[75:79],"big") - 1
    user_hash = sha256(wa[89:] + wb[131:]).digest()
    before = a["publication"]["before"]
    assert a["publication"]["after"] == b["publication"]["before"]
    for i, block in enumerate((a,b),1):
        if block["outcome"]=="REJECT":
            return i, count, user_hash, before, before, block["error"], None
    h = a["height"]
    assert b["height"] == h + 1
    final = close(b)
    address = "0b" + wa[90:111].hex()
    final[address] = reduce_reward(final[address])
    count_b = 0
    for k, old, current in b["changes"]:
        if k.startswith("0a") and len(k)==66:
            assert old is None and current == (h+1).to_bytes(5,"big").hex()
            final[k] = h.to_bytes(5,"big").hex()
            count_b += 1
    assert count_b == int.from_bytes(wb[75:79],"big")-1
    return 0, count, user_hash, before, contracts.state_digest(final), None, a["gas"]+b["gas"][1:]


def compare(folder, joined, dest, sample):
    pending = {}
    for owner in OWNERS:
        for line, row, _ in journal(source(folder, "semantic_"+owner)):
            label = row["id"]
            if not label.startswith("ADJ."):
                continue
            edge = label[4:]
            assert row["status"] == "MATCH" and edge not in pending
            a, *others = row["blocks"]
            follow = OUT[MOVES[edge]["target"]]
            assert len(follow)==len(others)
            pending[edge] = {i:(owner,line,f,predict(a,b)) for i,(f,b) in
                             enumerate(zip(follow,others,strict=True),1)}
    if not sample:
        assert len(pending)==13340 and sum(map(len,pending.values()))==253012
    counters, totals = Counter(),Counter()
    with table(dest, "batches", "first second origin line ordinal joined_line signed_transactions stop decision before after".split()) as emit:
        for n,row,_ in journal(source(joined,"semantic_joined")):
            tag, edge, index = row["id"].split(".")
            assert tag=="JOIN" and row["status"]=="MATCH" and not row["notes"]
            observe(row,counters,full=True)
            b, = row["blocks"]
            owner,line,f,expected = pending[edge].pop(int(index))
            stop,count,wire_hash,before,after,error,gas = expected
            raw = bytes.fromhex(b["wire"])
            assert count==int.from_bytes(raw[75:79],"big")
            assert wire_hash==sha256(raw[89:]).digest()
            assert before==b["publication"]["before"] and after==b["publication"]["after"]
            assert b.get("error")==error and b.get("gas")==gas
            assert b["outcome"]==("REJECT" if stop else "ACCEPT")
            totals[stop]+=1
            emit(edge,f,owner,line,index,n,count-1,stop,b["outcome"],before,after)
    assert not any(pending.values())
    print(dict(counters))
    print("Committed",totals[0],"first refusal",totals[1],"second refusal",totals[2])


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("source",type=Path)
    p.add_argument("joined",type=Path)
    p.add_argument("out",type=Path)
    p.add_argument("--sample",action="store_true")
    args=p.parse_args()
    args.out.mkdir(parents=True,exist_ok=True)
    compare(args.source,args.joined,args.out,args.sample)
