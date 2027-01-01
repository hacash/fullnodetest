"""Plan and audit supplementary signed controls for byte-identical dispatch."""
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import re
import sys

import accounting
import contracts_scope as cs
import dispatch_trace as dispatch
import frames
from journals import block, contracts, source, tsv

C = cs.C
LOCK = '0520a272e805088afb0a5915516f50949d5a733f7b'
TOPICS = ('CODE-', 'CALL-', 'LNK-', 'EVO-')


def observed(x):
    reports = []
    emit = dict(frames=lambda *args: reports.append(args),
                sites=lambda *args: None, transactions=lambda *args: None)
    return reports, frames.transaction(x, (), Counter(), emit)


def expected_stop(k):
    if k in ('EVO-017', 'EVO-022', 'EVO-044', 'EVO-048'):
        return '.Change return error code 1'
    if k in ('EVO-018', 'EVO-019', 'EVO-023', 'EVO-024', 'EVO-049'):
        return 'CallNotExist(321)'
    if k in ('LNK-028', 'LNK-061'):
        return 'CallInAbst(325)'
    if k == 'LNK-046':
        return 'OutOfCallDepth(407)'
    return ''


def collisions(k, base, i, witness, obs):
    opening = cs.opening(base.seq[i])
    attempts = json.loads(obs.data['notes'][i].removeprefix('FRAME '))
    assert attempts['hash'] == base.seq[i]['hash']
    traces = cs.focal_observations(base, witness, i)
    stats = Counter()
    for tr in traces:
        slot = tr['slot']
        x = attempts['attempts'][slot]
        fb, sites = observed(x)
        dispatch.compare_diagnostic(k, tr, x, fb, sites, stats)
        tr['opening'] = opening
        state = tr['prior']
        tr['edited'] = {a[2:] for a in opening if a.startswith('c9') and opening[a] != state[a]}
        hooks = [cs.edit(raw, tr) for raw in tr['tx']['actions'] if raw.startswith('0029')]
        label = dispatch.approvals(tr, hooks, fb, stats)
        links = cs.route(k, tr, hooks[0] if hooks else '')
        bindings = dispatch.programs(k, tr, fb)
        routes = dispatch.calls(k, tr, x, bindings, fb, sites, links, stats)
        tx = tr['tx']
        target = bytes.fromhex(base.seq[i]['wire'])[tx['start']:][:tx['length']]
        fields = dict(primary=k, slot=slot, txid=tx['id'], target=target.hex(),
                      stop=expected_stop(k), index=i, source_sha256=base.sha)
        matches = [r for r in routes if ' same-body' in r]
        if not label.endswith(' identical') and not matches:
            continue
        assert (fields['stop'] in tr['stop'] if fields['stop'] else tr['stop']=='None')
        if label.endswith(' identical'):
            m = re.fullmatch(r'(\d+)@(\d+)\.(\d+)>(\d+) ([GJ])(?:\(shadow\))? identical', label)
            assert int(m[1])==slot and int(m[3])+1==int(m[4])
            owner, rev = int(m[2]), int(m[3])
            hooks = cs.image(state['c9'+C[owner]])[2]
            assert rev in (0, 1) and (rev==0 or hooks[1]==b'\xef')
            assert not cs.status(state.get('ce'+C[owner])).keys() & {'fa','fb'}
            yield dict(fields, kind='GJ', owner=owner, rev=rev, selector=1 if m[5]=='G' else 2,
                       body=hooks[1].hex(), alternatives=[], label=label, sites=[])
        if not matches:
            continue
        # Group sites in one signed transaction only when every site shares
        # the same selector, address, revision and set of alternative owners.
        group, points = None, []
        for text in matches:
            ordinal = int(text.split()[0].split('.')[1])
            point = sites[ordinal]
            parent = point['frame']
            step = dispatch.resolve(tr, state, bindings[parent], point)
            mode, _, selector, start, selected, context, body, _, _, duplicate = step
            assert duplicate and start == selected == context and mode in (0,4)
            parents = cs.image(state['c9'+selected])[0]
            others = [C.index(p) for p in parents
                      if cs.image(state['c9'+p])[3].get(selector,(0,0,None))[2]==body]
            assert others and C.index(selected) not in others
            access = dict(owner=C.index(selected), rev=cs.editions(state)[selected],
                          selector=selector, body=body.hex(), alternatives=others)
            if group is None:
                group = access
            assert group == access
            event = x['events'][point['pos']+1]
            assert event[0]=='prepare' and event[2]==body.hex()
            child = event[1]
            points.append(dict(ordinal=ordinal, parent=parent, pc=point['pc'],
                               caller=fb[parent][2], child=child, arg=json.loads(fb[child][3]),
                               result=fb[child][6], exit=fb[child][4]))
        yield dict(fields, **group, kind='CALL', label=' | '.join(matches), sites=points)


def plans(folder):
    keys = {k for k in frames.CASES if k.startswith(TOPICS) and k not in cs.LOCAL}
    base = cs.load(source(folder, 'semantic_contracts'), keys | set(cs.table('evolution-nodes')))
    wit = cs.load(source(folder, 'semantic_witnesses'), {'WITNESS.'+k for k in keys})
    obs = cs.load(source(folder, 'semantic_frames'), {'FRAMES.'+k for k in keys})
    result = {}
    for k in sorted(keys):
        record = base[k]
        focus, = contracts.focal(k, record.seq)
        i, = [n for n,b in enumerate(record.seq) if b is focus]
        for p in collisions(k, record, i, wit['WITNESS.'+k], obs['FRAMES.'+k]):
            origin, deploy, trail = cs.rootseq(k, frames.CASES[k], record, i, base, {})
            assert len(deploy)==1 and deploy[0]['height']==899999 and trail[-1] is focus
            assert not cs.editions(cs.opening(deploy[0]))
            funding = []
            for a,b in zip(deploy+trail,trail):
                assert a['outcome']=='ACCEPT' and a['hash']==b['wire'][22:86]
                assert a['height']+1==b['height']
                diff = cs.delta(cs.close(a),cs.opening(b))
                assert diff <= {'0b'+addr for addr in (cs.P,cs.F,LOCK)}
                funding.append({k:cs.opening(b)[k] for k in sorted(diff)})
            ident = f'IDENTITY.{p["kind"]}.{k}.{p["slot"]}'
            assert ident not in result
            p.update(id=ident, history=[b['wire'] for b in deploy+trail], funding=funding,
                     decision=frames.CASES[k]['decision'],
                     deployed={k:v for k,v in cs.close(deploy[0]).items() if k.startswith('c9')},
                     origin=origin.key, opening=cs.opening(deploy[0]),
                     counterparty='0b'+cs.F in cs.opening(trail[0]),
                     lock=LOCK if '0b'+LOCK in cs.opening(trail[0]) else '')
            result[ident] = p
    assert len(set(p['primary'] for p in result.values())) == 67
    assert Counter(p['kind'] for p in result.values()) == {'GJ':35,'CALL':51}
    assert sum(len(p['sites']) for p in result.values()) == 55
    return result


def plan(folder, out):
    jobs = plans(folder)
    out.parent.mkdir(parents=True, exist_ok=True)
    with out.open('w') as f:
        for p in jobs.values():
            print(json.dumps(p,separators=(',',':'),sort_keys=True),file=f)
    print('Planned 35 approval targets and 55 call sites in 51 transactions')


def tag(n, body, approval):
    if approval:
        # Separate keys preserve both edits of CODE-042.
        key=249+n
        return bytes.fromhex(f'20{key:02x}20{n:02x}9620{key:02x}9720{n:02x}a2eb') + body
    # A literal typed assertion labels the otherwise identical parent program.
    return bytes.fromhex(f'20{n:02x}20{n:02x}a2eb') + body


def compare_images(job, opening, original):
    members = [job['owner']] if job['kind']=='GJ' else job['alternatives']
    changed = {C[n] for n in members}
    keyed = {k[2:] for k in opening if k.startswith('c9')}
    assert keyed == {k[2:] for k in original if k.startswith('c9')}
    assert {a for a in keyed if opening['c9'+a]!=original['c9'+a]}==changed
    for n in members:
        k = 'c9'+C[n]
        parents, libraries, h, f = cs.image(original[k])
        # The decoder memoizes shared images across histories.
        old = (parents, libraries, h.copy(), f.copy())
        actual = cs.image(opening[k])
        hooks, methods = old[2:]
        if job['kind']=='GJ':
            for sign in (1,2):
                hooks[sign] = tag(sign,hooks[sign],True)
            assert 251 not in methods
            key=249+job['selector']
            methods[251] = (True, 2, bytes.fromhex(f'20{key:02x}97ee'))
        else:
            s=job['selector']
            ext,ty,body=methods[s]
            methods[s]=(ext,ty,tag(n,body,False))
        assert old==actual, (job['id'],n,old,actual)
        assert cs.editions(opening)[C[n]]==0


def verify_one(job, entry, observer):
    k = job['id']
    assert entry.data['status']==observer.data['status']=='MATCH'
    assert entry.key==k and observer.key=='FRAMES.'+k
    assert observer.data['level']=='OBSERVER'
    seq = entry.seq
    hist = job['history']
    good = job['decision']=='ACCEPT'
    auth = job['kind']=='GJ'
    probes = 2 if (good and auth) else 0
    assert len(seq)==len(hist)+probes
    assert len(seq)==len(observer.data['notes'])
    log=[]
    for b, msg in zip(seq,observer.data['notes'],strict=True):
        block(b,Counter(),full=True)
        assert msg.startswith('FRAME ')
        f=json.loads(msg[6:])
        assert f['hash']==b['hash'] and f['result']==b['outcome']
        log.append(f)
    assert seq[0]['outcome']=='ACCEPT' and cs.opening(seq[0])==job['opening']
    assert seq[0]['height']==899999 and seq[0]['wire']!=hist[0]
    compare_images(job,cs.close(seq[0]),job['deployed'])
    for i in range(1,len(hist)):
        prev,b = seq[i-1],seq[i]
        # The header changes with the labelled deployment. Entire transaction
        # lists, signatures and coinbase remain identical on the business path.
        assert b['wire'][178:]==hist[i][178:]
        assert b['height']==prev['height']+1 and b['wire'][22:86]==prev['hash']
        state=cs.close(prev)
        state.update(job['funding'][i-1])
        assert cs.opening(b)==state
        assert b['outcome']==('ACCEPT' if i<len(hist)-1 else job['decision'])
    n=len(hist)-1
    b=seq[n]
    ix=job['slot']
    assert job['target'] in b['wire']
    tx=log[n]['attempts'][ix]
    fb,sites=observed(tx)
    body=bytes.fromhex(job['body'])
    selection=job['selector']
    assert fb
    label=job['label']
    if auth:
        expected=tag(selection,body,True)
        assert bytes.fromhex(fb[0][2])==expected
        marker=f'U8({selection})'
        loc='ce'+C[job['owner']]
        if good:
            key=f'{249+selection:02x}'
            assert cs.status(cs.close(b)[loc])[key]==marker
            yes,no=seq[n+1:]
            for sibling in (yes,no):
                cs.bind(b,sibling)
            assert yes['outcome']=='ACCEPT'
            assert no['outcome']=='REJECT' and 'ThrowAbort' in no['error']
            for f in log[n+1:]:
                m,_=observed(f['attempts'][1])
                assert m[1][2]==f'20{key}97ee' and m[1][6]==marker
    else:
        for alt in job['alternatives']:
            other=cs.image(cs.opening(b)['c9'+C[alt]])[3][selection][2]
            assert other==tag(alt,body,False) and other!=body
        for point in job['sites']:
            site=sites[point['ordinal']]
            child, parent=point['child'],point['parent']
            assert site['frame']==parent and site['pc']==point['pc']
            assert fb[parent][2]==point['caller']
            assert tx['events'][site['pos']+1][:3]==['prepare',child,body.hex()]
            assert json.loads(fb[child][3])==point['arg']
            assert fb[child][4]==point['exit'] and fb[child][6]==point['result']
    return dict(id=k,primary=job['primary'],source_sha256=job['source_sha256'],
                kind=job['kind'],slot=ix,revision=job['rev'],owner=job['owner'],
                selector=selection,label=label,target=job['txid'],outcome=b['outcome'],
                focal=n,candidate=b['hash'],sites=len(job['sites']),signed_read=probes//2,
                controls=len(seq),line=entry.line,sha256=entry.sha,
                trace_line=observer.line,trace_sha256=observer.sha)



def check(folder, supplement, out):
    jobs=plans(folder)
    name='approval_identity'
    signed=cs.load(source(supplement,name))
    observers=cs.load(source(supplement/'frames'/name,'semantic_frames'))
    assert set(jobs)==set(signed)
    assert {'FRAMES.'+k for k in jobs}==set(observers)
    rows=[]
    for k, job in jobs.items():
        try:
            rows.append(verify_one(job,signed[k],observers['FRAMES.'+k]))
        except Exception as e:
            raise ValueError(k) from e
    tsv(out,rows)
    print('Cases',len(rows),'distinct primaries',len({r['primary'] for r in rows}))
    print('Outcomes',Counter((r['kind'],r['outcome']) for r in rows))
    for col in ('controls','signed_read','sites'):
        print(col,sum(r[col] for r in rows))


if __name__=='__main__':
    op, *args=sys.argv[1:]
    {'plan':plan,'check':check}[op](*(Path(n) for n in args))
