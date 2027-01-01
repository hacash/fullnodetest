"""In-memory sensitivity checks on the receiver evidence reader."""

from copy import deepcopy
from pathlib import Path
import sys

from receiver_cases import Case, catalog, journal, result, source


def check(folder):
    changes = {
        'LIV-005': ('cost', '903,85', '904,85'),
        'MND-001': ('commit', '(2,1,2,14,1,∅)', '(3,1,2,14,1,∅)'),
        'ORD-001': ('next', 'ON-020', 'ON-021'),
        'OBS-001': ('commit', 'p→B', 'p→P'),
        'HFL-020': ('path', 'need 1 for forwarding', 'need 2 for forwarding'),
        'TIL-002': ('cost', 'refund 2600500', 'refund 2600501'),
    }
    extra = {'SIG-001', 'TIL-001', 'HOOK-025', 'HOOK-033', 'INT-042', 'TAG-001'}
    ids = set(changes) | extra
    seen = set()
    for line, original, _ in journal(source(folder, 'semantic_receivers'), only=ids):
        key = original['id']
        row = dict(catalog()[key])
        assert key not in seen
        control = Case(original, row)
        result(control, line)
        candidate = deepcopy(original)
        if key in changes:
            field, old, new = changes[key]
            assert old in row[field], (key, row[field])
            row[field] = row[field].replace(old, new, 1)
        elif key == 'SIG-001':
            candidate['blocks'][control.offsets[-1]]['error'] = 'wrong admission condition'
        elif key == 'TIL-001':
            candidate['blocks'][control.offsets[-1]+1]['publication']['before'] = '00'*32
        elif key == 'HOOK-033':
            entry = next(i for i,x in enumerate(candidate['notes']) if 'typed frames' in x)
            note = candidate['notes'][entry]
            assert '248, 1, 3' in note
            candidate['notes'][entry] = note.replace('248, 1, 3', '248, 1, 4', 1)
        elif key == 'TAG-001':
            entry = next(i for i,x in enumerate(candidate['notes']) if x.startswith('head='))
            note = candidate['notes'][entry]
            assert 'M=800020000' in note
            candidate['notes'][entry] = note.replace('M=800020000', 'M=800020001')
        edited = None
        if key in ('HOOK-025', 'INT-042'):
            edited = Case(candidate, row)
            if key == 'HOOK-025':
                assert len(edited.transfers[0]) == 2
                edited.transfers[0].reverse()
            else:
                assert edited.ballots == ['02']
                edited.ballots[:] = ['01']
        try:
            result(edited or Case(candidate, row), line)
        except AssertionError:
            seen.add(key)
        else:
            raise AssertionError(f'{key} accepted inconsistent data')
    assert seen == ids
    print('Sensitivity checks passed', len(ids))


if __name__ == '__main__':
    if len(sys.argv) != 2:
        raise SystemExit('usage: receiver_sensitivity.py JOURNALS')
    check(Path(sys.argv[1]))
