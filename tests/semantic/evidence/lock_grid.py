"""Check the extra lock-grid coordinates and siblings between capture versions."""

from hashlib import sha256
import json

from journals import by_id

LOCK_GRID = "receivers_grid/semantic_receivers.jsonl.zst"
LOCK_CHECK = "recheck/receivers_grid/semantic_envelopes.jsonl.zst"
KINDS = ('LOCK_LABELS', 'LOCK_SIBLING', 'LOCK_RECHECK')


def related(first, label, source, scan):
    """Locate first-capture counterparts for the new LMR sweep.

    The development grid omitted coordinate labels and selected siblings.
    The separate primary stream already contains both full signed blocks.
    A second envelope record must occur there with the exact same bytes.
    """
    keys = {k.encode() for k in by_id('topics/LMR')}
    assert len(keys) == 81
    if label == LOCK_CHECK:
        keys = {kind+b'.'+k+b'.1' for k in keys for kind in (b'Q',b'E')}
        keys -= source.keys()
        if not keys:
            return {}
        assert len(keys)==162
        path = first / 'recheck/receivers/semantic_envelopes.jsonl.zst'
    else:
        path = first / 'semantic_receivers.jsonl.zst'
    cases = {}
    for key, digest, _, origin, n in scan([path]):
        if key in keys:
            assert key not in cases
            cases[key] = (digest,origin,n)
    assert cases.keys()==keys
    return cases


def grid_change(key, raw, digest, old, anchors, table):
    if key.startswith(b'LOCKG-'):
        # The added line must encode the exact frozen tuple at that position.
        # Preserve every earlier note and candidate in the same order.
        pos = raw.rindex(b',"notes":[')+len(b',"notes":')
        end = raw.rindex(b',"status":')
        notes = json.loads(raw[pos:end])
        r = table[key.decode()]
        ns = range(int(r['lo']),int(r['hi'])+1)
        label = f"{r['id']} {r['profile']} m={r['m']} n="
        if len(notes)!=3*len(ns) or notes[::3] != [label+str(n) for n in ns]:
            return None
        keep = [note for i,note in enumerate(notes) if i%3]
        h = sha256(raw[:pos])
        h.update(json.dumps(keep, separators=(',',':'), ensure_ascii=False).encode())
        h.update(raw[end:])
        if h.digest()==old:
            return 'LOCK_LABELS'
    elif key in anchors and anchors[key][0]==digest:
        # Require the updated row to match the first schedule's entire
        # primary, including the second candidate and both outcomes.
        row = json.loads(raw)
        if len(row['blocks'])!=2:
            return None
        row['blocks'] = row['blocks'][:1]
        row['notes'] = row['notes'][1:3]
        body = json.dumps(row, separators=(',',':'), ensure_ascii=False).encode()+b'\n'
        if sha256(body).digest()==old:
            return 'LOCK_SIBLING'

