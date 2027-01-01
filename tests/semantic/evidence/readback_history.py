"""Check signed continuation programs, response bodies and exact source bindings."""
from collections import Counter
from copy import deepcopy
from hashlib import sha256, new
import json
from pathlib import Path
import sys
from urllib.parse import urlsplit, parse_qsl

from asset_crosscheck import ASSET, STORE, KEY, balance, closing, linked, opening, slot
from contracts_scope import load, image
from contract_traces import status
from identity import observed
from journals import source, tsv, block

# Each mapping is (first-capture ordinal, new ordinal). Compare candidate bytes
# and lifecycle fields, ignoring the private identity of the restored overlay.
CASES = {
    'STORE-008': ('AAAAARR', [(0,0),(1,1)]),
    'STORE-011': ('ARARARAR', [(0,0),(1,1)]),
    'STORE-014': ('A', [(2,0)]),
    'STORE-021': ('RAAR', [(2,0),(1,1)]),
    'ASSET-016': ('RA', [(0,0)]),
    'ASSET-019': ('A', [(0,0)]),
    'ASSET-029': ('AR', [(0,0),(1,1)]),
    'ASSET-032': ('A', [(1,0)]),
}


def address(wire):
    raw = bytes.fromhex(wire)
    data = raw + sha256(sha256(raw).digest()).digest()[:4]
    number = int.from_bytes(data, 'big')
    result = ''
    alphabet = "123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz"
    while number:
        number, digit = divmod(number, 58)
        result = alphabet[digit] + result
    return '1'*(len(data)-len(data.lstrip(b'\0'))) + result


def digest(state):
    h = sha256()
    for k,v in sorted(state.items()):
        for x in (k,v):
            b = bytes.fromhex(x)
            h.update(len(b).to_bytes(8,'big'))
            h.update(b)
    return h.hexdigest()


def response(note, path, h, **params):
    assert note.startswith('HTTP ')
    event = json.loads(note[5:])
    assert event['status'] == 200
    parsed = urlsplit(event['path'])
    assert parsed.path == path and sorted(parse_qsl(parsed.query)) == sorted(params.items())
    body = event['response']
    assert body['ret'] == 0 and body['height'] == h
    return body


def labelled(original, alt, owner, program):
    assert opening(original) == opening(alt) and original['height'] == alt['height']
    left, right = closing(original), closing(alt)
    previous = {k for k in left if k.startswith('c9')}
    assert previous == {k for k in right if k.startswith('c9')}
    assert len(previous) == (3 if owner == 'L' else 1)
    for key in previous:
        if key != 'c9'+STORE[owner]:
            assert left[key] == right[key]
            continue
        old, changed = image(left[key]), image(right[key])
        expected = dict(old[3])
        assert 250 not in expected
        expected[250] = (True,2,bytes.fromhex(program))
        assert changed[:3] == old[:3] and changed[3] == expected


def view(block, tape, claims, selector, replies, child, op, values):
    fb, sites = observed(tape['attempts'][1])
    want = ''.join(f'2515{pos+1:02x}000000{selector:02x}20{n:02x}a2eb'
                   for pos,n in enumerate(claims)) + 'ef'
    assert fb[0][2] == want and want in block['wire']
    assert [f[2] for f in fb[1:]] == [child]*len(replies)
    assert [f[6] for f in fb[1:]] == [f'U8({r})' for r in replies]
    assert [p['op'] for p in sites] == [0x15,op]*len(replies)
    assert [p['after'] for p in sites[1::2]] == [['U8(1)',v] for v in values]
    matches = tuple(replies) == tuple(claims)
    assert (fb[0][4] == 'return') == matches == (block['outcome']=='ACCEPT')
    if not matches:
        assert 'ThrowAbort' in block['error'] and 'ThrowAbort' in fb[0][6]
    assert not any(k.startswith(('ce','cd')) for k,_,_ in block.get('changes',[]))


def storage(k, seq, log, notes):
    if k == 'STORE-008':
        assert len(notes) == 2
        labelled(seq[0], seq[2], 'L', '2597ee')
        for i in (0,2):
            linked(seq[i], seq[i+1])
            assert seq[i+1]['wire'][178:] == seq[1]['wire'][178:]
            done = closing(seq[i+1])
            assert {key[2:]:status(v) for key,v in done.items() if key.startswith('ce')} == {
                STORE['A']:{'01':'U8(7)'}, STORE['L']:{'01':'U8(9)'}}
        for note,c,n in zip(notes, 'AL', (7,9), strict=True):
            addr = address(STORE[c])
            a = response(note,'/contract/storage',900001,address=addr,kind='status',key='1:u8')
            assert a == {'address':addr, 'ret':0, 'height':900001, 'execution_height':900001,
                         'head_height':900000, 'kind':'status','exists':True,'value':{'type':'u8','value':n}}
        for i,claims in enumerate([(7,9),(8,9),(7,8)],4):
            linked(seq[3],seq[i])
            hits = (7,) if i == 5 else (7,9)
            view(seq[i], log[i], claims, 250, hits, '2597ee', 151, [f'U8({n})' for n in hits])
        return 'Original status API plus signed getters on a second deployment'
    if k == 'STORE-011':
        assert not notes
        labelled(seq[0], seq[4], 'A', '259838eb25ee')
        for i in (0,4):
            assert 'InstDisabled(222)' in seq[i+1]['error']
            assert seq[i+1]['wire'][178:] == seq[1]['wire'][178:]
            for j in (i+1,i+2,i+3):
                linked(seq[i],seq[j])
            answer = int(i == 4)
            for j, claim in [(i+2,answer),(i+3,1-answer)]:
                view(seq[j],log[j],[claim],250 if i else 13,[answer],
                     '259838eb25ee' if i else '25984224ee',152,['Nil'])
        return 'Same parent View observes Nil and a labelled deployment asserts Nil'


    assert len(notes) == 3 and notes[0].startswith('TIP ') and notes[1] == notes[2]
    keep = k == 'STORE-014'
    if keep:
        state = closing(seq[0])
        assert state[KEY] == slot(99,24,2400)
    else:
        state = opening(seq[0])
        assert state == closing(seq[0]) and state[KEY] == slot(0,2400,2400)
        assert seq[2]['height'] == 900199 and seq[3]['height'] == 900200
        assert int(seq[2]['wire'][150:158],16) == 1
        assert opening(seq[2]) == closing(seq[1])
        linked(seq[2],seq[3])
        assert closing(seq[2])[KEY] == state[KEY]
        assert seq[0]['wire'][178:] == seq[3]['wire'][178:]
        assert all('553' in seq[i]['error'] for i in (0,3))
    h = 900100 if keep else 900200
    rests = dict(active=False, recoverable=keep, live_rest=0, recover_rest=100 if keep else 0)
    assert json.loads(notes[0][4:]) == dict(rests, height=h, digest=digest(state),
                                          value='Bytes([65, 66, 67, 68])' if keep else 'Nil')
    addr = address(STORE['A'])
    body = response(notes[1],'/contract/storage',h,address=addr,key='1:u8')
    typed = dict(type='bytes',value='41424344') if keep else dict(type='nil',value=None)
    assert body == dict(rests, ret=0, head_height=h-1, height=h, execution_height=h,
                        address=addr,kind='storage',exists=keep,value=typed)
    return 'Signed tip and repeat API query' if keep else 'Original projection plus alternate reward-only tip'


def signer_only(a,b):
    linked(a,b)
    assert 'sign' in a['error'].lower() and a['hash'] == b['hash']
    original, repaired = (bytes.fromhex(x['wire']) for x in (a,b))
    assert original[:-101] == repaired[:-198]
    assert original[-101:-99] == b'\0\1' and repaired[-198:-196] == b'\0\2'
    assert original[-99:-2] == repaired[-196:-99]
    assert original[-2:] == repaired[-2:] == b'\0\0'
    for role, sig in [('A', original[-99:-2]), ('B', repaired[-99:-2])]:
        assert len(sig) == 97
        assert '00'+new('ripemd160',sha256(sig[:33]).digest()).hexdigest() == ASSET[role]


def assets(k,seq,notes):
    def registry(i,serial=1101):
        out = response(notes[i],'/asset',h,serial=str(serial))
        expected = dict(serial=str(serial), metadata=True, name='Token', ticket='TK',
                        decimal=2, supply='100', issuer=address(ASSET['B']))
        if k == 'ASSET-019':
            expected.update(name='~'*32, ticket=' '*10, decimal=16, supply=str(2**61-1),
                            issuer=address(ASSET['A']))
        assert out['asset'] == expected
        return expected

    def holdings(i, role, serial=1101, meta=None):
        addr = address(ASSET[role])
        args = dict(address=addr)
        if serial:
            args['asset'] = str(serial)
        else:
            args['include'] = 'assets'
        if meta:
            args['include'] = 'asset_meta'
        entry, = response(notes[i],'/balance',h,**args)['list']
        assert entry['address'] == addr
        fields = balance(state['0b'+ASSET[role]])
        actual = {int(v['serial']):v for v in entry['assets']}
        assert len(actual) == len(entry['assets'])
        expected = {s:dict(meta or {}, amount=str(n),serial=str(s)) for s,n in fields.items()
                    if isinstance(s,int) and (serial is None or s==serial)}
        assert actual == expected
        return {s:int(v['amount']) for s,v in actual.items()}

    tip = seq[int(k == 'ASSET-016')]
    state,h = closing(tip),tip['height']
    assert h == (899999 if k == 'ASSET-029' else 900000)
    if k == 'ASSET-016':
        signer_only(*seq)
        assert len(notes) == 2
        assert holdings(0,'B') == {1101:80}
        assert holdings(1,'C') == {1101:20}
        return 'Same body and first signature with B added'
    if k == 'ASSET-019':
        assert len(notes) == 2
        assert holdings(1,'B',meta=registry(0)) == {1101:2**61-2}
        assert balance(state['0b'+ASSET['A']])[1101] == 1
        return 'Exact decimal strings and unchanged registry text'
    if k == 'ASSET-029':
        assert len(notes) == 2
        linked(*seq)
        assert closing(seq[1]) == state
        assert 'already exists' in seq[1]['error']
        registry(0)
        assert holdings(1,'B') == {}
        return 'Original registry after burn and refused issuance'
    assert k == 'ASSET-032' and len(notes) == 5
    for serial,i in ((8191,0),(8192,2)):
        registry(i,serial)
        assert holdings(i+1,'B',serial) == {serial:100}
    assert holdings(4,'B',None) == {**dict.fromkeys(range(1025,1043),1),8191:100,8192:100}
    return '20 holdings, two filters and both metadata responses'


def check(k, base, record, frames):
    assert record.key =='READBACK.'+k and frames.key == 'FRAMES.'+record.key
    assert record.data['status'] == frames.data['status'] == 'MATCH'
    seq, notes = record.seq,record.data['notes']
    decisions,pairs = CASES[k]
    assert ''.join(b['outcome'][0] for b in seq) == decisions
    logs = []
    for b, text in zip(seq,frames.data['notes'],strict=True):
        block(b,Counter(),full=True)
        assert text.startswith('FRAME ')
        obs = json.loads(text[6:])
        assert obs['hash'] == b['hash'] and obs['result'] == b['outcome']
        logs.append(obs)
    for i,j in pairs:
        a,b = base.seq[i],seq[j]
        assert all(a.get(key) == b.get(key) for key in
                   ['wire','height','outcome','hash','error','changes','receipts'])
        assert opening(a)==opening(b) and closing(a)==closing(b)
    if k.startswith('STORE'):
        result = storage(k,seq,logs,notes)
    else:
        result = assets(k,seq,notes)
    hashes = [sha256(bytes.fromhex(b['wire'])).hexdigest() for b in seq]
    return dict(id=record.key,primary=k,source_line=base.line,source_sha256=base.sha,
                paired=','.join(f'{i}={j}' for i,j in pairs),decisions=decisions,
                blocks=len(seq),queries=sum(n.startswith('HTTP ') for n in notes),
                result=result,wire_sha256=','.join(hashes),line=record.line,sha256=record.sha,
                frame_line=frames.line,frame_sha256=frames.sha)


def main(first,extra,out):
    original = load(source(first,'semantic_assets'),CASES)
    signed = load(source(extra,'readback_history'))
    frames = load(source(extra/'frames'/'readback_history','semantic_frames'))
    assert set(signed) == {'READBACK.'+k for k in CASES}
    assert set(frames) == {'FRAMES.'+k for k in signed}
    rows = [check(k,original[k],signed['READBACK.'+k],frames['FRAMES.READBACK.'+k]) for k in CASES]
    # Alter one observation at a time without changing a source.
    for k in CASES:
        trial = deepcopy(signed['READBACK.'+k])
        obs = deepcopy(frames['FRAMES.READBACK.'+k])
        if k == 'STORE-011':
            notes = obs.data['notes']
            assert '"Nil"' in notes[2]
            notes[2] = notes[2].replace('"Nil"','"U8(0)"')
        elif k == 'ASSET-016':
            a,b = trial.seq
            b['wire'] = b['wire'][:-198]+a['wire'][-198:]
            try:
                signer_only(a,b)
            except AssertionError:
                continue
            raise AssertionError('duplicate signer accepted by byte comparator')
        else:
            notes = trial.data['notes']
            index = 1 if k in ('ASSET-019','ASSET-032') else 0
            prefix, raw = notes[index].split(' ',1)
            item = json.loads(raw)
            if k in ('STORE-014','STORE-021'):
                item['recoverable'] = not item['recoverable']
            elif k == 'STORE-008':
                item['response']['value']['value'] = 9
            elif k == 'ASSET-019':
                item['response']['list'][0]['assets'][0]['amount'] = 2**61-2
            elif k == 'ASSET-029':
                item['response']['asset']['metadata'] = False
            else:
                item['response']['list'][0]['assets'].append(dict(serial='8192',amount='100'))
            notes[index] = prefix+' '+json.dumps(item)
        try:
            check(k, original[k], trial, obs)
        except AssertionError:
            continue
        raise AssertionError('missed changed observation '+k)
    tsv(out,rows)
    print(len(CASES),'negative controls rejected')
    print(len(rows),'histories',sum(r['blocks'] for r in rows),'candidates',
          sum(r['queries'] for r in rows),'route responses')


if __name__ == '__main__':
    main(*map(Path,sys.argv[1:]))

