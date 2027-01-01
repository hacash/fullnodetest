"""Check refusal precedence, VM exit types and the last attempted transaction.

Run after primary results, frame, supplement and publication evidence.
The known IR-015 difference must remain visible in both primary and refusal
indexes. The primary assertion and results reader carry the nonzero exit.
"""
from collections import Counter, defaultdict
from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path
import re
import sys

from assurance import rows
from journals import ROOT, by_id, contents, journal, model_blocks, tsv

VM = ROOT.parent / 'hvm/wire/src/rt/error.rs'
assert sha256(VM.read_bytes()).hexdigest() == '17470b0e1affc6855ce477d10ac907816cc20c2ee81e1674a4263c5d82eac99c'
CODES = {n:int(v) for n,v in re.findall(r'^ +([A-Z]\w+) = (\d+),',VM.read_text(),re.M)}
SYS = (ROOT.parent / 'base/sys/src/error/catalog.rs').read_text()
for symbol, label, number in [('StateReadFailed','STATE_READ_FAILED',581),
                               ('StateDecodeFailed','STATE_DECODE_FAILED',582)]:
    assert f'{symbol} = sys::storage_code::{label}' in VM.read_text()
    assert f'{label}: u16 = {number};' in SYS
    CODES[symbol] = number
NAMES = {n:k for k,n in CODES.items()}
assert len(CODES) == len(NAMES) == 130
SYMBOL = re.compile(r'\b('+'|'.join(CODES)+r')\b')
FAULT = re.compile(r'^Error \{ kind: (\w+), code: (\d+), origin: (\d+), msg: "(.*)", extra_class:')
# A named contrast is a negative expectation. These four refer to the
# alternative method, a skipped check, or ordinary arithmetic in prose.
NEGATIVE = {
    'CALL-012': 'CallNotExist',
    'NUM-004': 'Arithmetic',
    'NUM-029': 'Arithmetic',
    'HOOK-034': 'OutOfCallDepth',
}
CONTROL = {'IR-034':'SIGNED_LIMIT','IR-035':'SIGNED_LIMIT','HOOK-037':'HOST_MODEL',
           'GAS-031':'REBATE_MODEL', 'AST-040':'READ_INTERRUPTION'}


def expected(k,row):
    text = ' '.join(row[f] for f in ('path','why','observe'))
    terms = list(dict.fromkeys(SYMBOL.findall(text)))
    if k in NEGATIVE:
        terms.remove(NEGATIVE[k])
    # A few tables use literal instructions' error numbers without an enum
    # name. Restrict extraction to their error grammar. Other numbers may
    # denote balances, heights, ticket IDs or a superseded error.
    extra = None
    if k.startswith('CAP-') and not terms:
        extra = re.search(r'(?<![-.\w])(401|406|408|411)\b',
                          row['path']+' '+row['observe'])
    elif k.startswith('DUE-'):
        extra = re.search(r'\b(559)\b',row['path']+' '+row['observe'])
    elif k.startswith('RXP-'):
        extra = re.search(r'>(553|559|560|561)>',row['observe'])
    elif k in ('AST-040','DIA-032'):
        assert '581' in text or 'STATE_READ_FAILED' in text or 'STATE_READ_FAILED' in row['pre']
        terms.append('StateReadFailed')
    if extra and NAMES[int(extra[1])] not in terms:
        terms.append(NAMES[int(extra[1])])
    return terms


def controlled(folder, checks):
    result = {}
    for item in rows(checks/'supplements.tsv'):
        k = item['case_id']
        if item['evidence'] != CONTROL.get(k) or item['observed'] != 'REJECT':
            continue
        assert k not in result
        (n,t,raw), = journal(folder/item['journal'], {item['observation']})
        assert int(item['line']) == n and sha256(raw).hexdigest() == item['line_sha256']
        seq = t['blocks'] if item['packet']=='block' else model_blocks(t)
        target = seq[int(item['ordinal'])]
        assert target['outcome']=='REJECT' and target['hash']==item['block_hash']
        assert target['publication']['before']==target['publication']['after']
        result[k] = item['observation'],target['error']
    assert result.keys() == CONTROL.keys()
    return result


def packets(folder, index):
    jobs = defaultdict(set)
    for k,r in index.items():
        jobs[r['journal']].add(k)
    seen = {}
    for book, members in jobs.items():
        for line, rec, raw in journal(folder/book,members):
            k = rec['id']
            assert k not in seen and k in members
            source = index[k]
            assert int(source['line']) == line and sha256(raw).hexdigest() == source['line_sha256']
            coordinate = source['focal']
            if coordinate=='-':
                assert k in {'AST-041','GAS-031','HOOK-037','IR-034','IR-035'}
                if k == 'AST-041':
                    text, = [s for s in rec['notes'] if s.startswith('draft Error')]
                    assert 'local test restore | secondary: main call return error code 1' in text
                    seen[k] = text
                else:
                    seen[k] = '-'
                continue
            b = rec['blocks'][int(coordinate)]
            assert b['outcome']=='REJECT' and b.get('error')
            pub = b['publication']
            assert pub['before']==pub['after']==source['before']==source['after']
            assert not b.get('changes') and not b.get('receipts')
            seen[k] = b['error']
    assert seen.keys()==index.keys()
    return seen


def read(path,index):
    with contents(path) as lines:
        keys = next(lines).decode().rstrip('\n').split('\t')
        for raw in lines:
            row = dict(zip(keys,raw.decode().rstrip('\n').split('\t'),strict=True))
            k = row['id']
            if k in index and index[k]['focal']==row['block']:
                yield k,row


def trace(checks,index):
    checkpoints = {}
    events = defaultdict(list)
    for k,m in read(checks/'witnesses/checkpoints.tsv.zst', index):
        assert k not in checkpoints
        assert m['hash']==index[k]['block_hash'] and m['decision']=='REJECT'
        assert int(m['save'])==int(m['commit'])+int(m['undo']) and m['frozen']=='0'
        checkpoints[k] = m
    for k,m in read(checks/'frames/transactions.tsv.zst', index):
        for field in ('exit','failure'):
            m[field] = None if m[field]=='-' else json.loads(m[field])
        assert int(m['tx'])==len(events[k])
        events[k].append(m)
    assert events.keys()==checkpoints.keys() and len(events)==2178
    for k,attempts in events.items():
        cp = checkpoints[k]
        assert len(attempts)==int(cp['attempts'])<=int(cp['tx_count'])
        assert all(not r['exit'] and not r['failure'] for r in attempts[:-1])
    return checkpoints,events


def entry(error, last):
    fault = FAULT.match(error)
    assert fault and fault[1]=='Fault'
    code,origin,msg = int(fault[2]),int(fault[3]),fault[4]
    emitted = SYMBOL.findall(msg)
    for symbol,number in re.findall(r'(\w+)\((\d+)\)',msg):
        if symbol in CODES:
            assert CODES[symbol]==int(number)
    if code:
        assert code in NAMES
        if code in (581,582):
            assert origin==code-561
        else:
            assert origin==5 and emitted and emitted[0]==NAMES[code]
    detail = dict(code=code, origin=origin, boundary='NO_VM_FAILURE',
                  cause=msg, kind='-', returned='-', frames='-', wrap='-')
    if last is None:
        detail['boundary']='CONTROL'
        return detail
    if not last['failure']:
        assert not last['exit']
        return detail
    diagnostic = last['failure']
    assert diagnostic.replace('kind: Revert','kind: Fault',1)==error
    event = last['exit']
    if not event:
        assert diagnostic==error
        detail['boundary']='NO_EXIT'
        return detail
    stack = event['chain']
    kind = event['kind']
    assert kind in ('Fault','Revert') and diagnostic.startswith('Error { kind: '+kind+',')
    assert len(stack) in (1,2) and event['code']==stack[-1]['code']==code
    assert [x['depth'] for x in stack] == list(reversed(range(len(stack))))
    assert all(x['kind']==kind for x in stack)
    assert (event['returned'] is not None)==(code==0)
    wrap='-'
    if len(stack)==2:
        # The host failure belongs to the inner frame. An action may itself
        # have wrapped a protocol failure before the outer entry sees it.
        inner,outer = stack
        assert inner['entry'] in ('Abst','P2sh') and outer['entry']=='Main'
        host = re.search(r'kind: (\d+), code: (\d+), origin: (\d+), .*revert: (true|false)',event['host'])
        assert host and (host[4]=='true')==(kind=='Revert')
        assert code==(1 if kind=='Revert' else 604)
        assert int(host[2])==inner['code'] or (int(host[2]),inner['code'])==(0,604)
        if inner['code'] not in (0,604):
            assert NAMES[inner['code']] in emitted[1:]
        wrap = f'{host[1]}:{host[2]}>{code}'
    if code==0:
        returned = event['returned']
        assert returned in ('Bool(true)','U8(1)','Bytes(01)')
        special = re.search(r'\.(?:Append|Change|Construct|Deferred) return error',msg)
        if special:
            assert stack[-1]['entry']=='Abst'
        assert (kind=='Revert') == (returned=='Bool(true)' and special is None)
    else:
        assert (code==1)==(kind=='Revert')
    detail.update(boundary='REVERT_TO_FAULT' if kind=='Revert' else 'FAULT',
                  kind=kind, returned=event['returned'] or '-', wrap=wrap,
                  frames='>'.join(f"{z['entry']}.{z['depth']}.{z['code']}" for z in stack))
    return detail


def corroborate(k, report, text, controls, cp, ts, pred):
    main = report[k]
    diagnostic = text[k]
    present = k in ts
    bound, extra = controls.get(k,('-', '-'))
    if not present:
        assert main['evidence'] in ('ADMISSION','VM_DRAFT','HOST_MODEL','INJECTED')
        if k in controls:
            diagnostic = extra
        else:
            assert main['evidence']=='ADMISSION' or k=='AST-041'
            assert diagnostic and not pred
            return dict(boundary=main['evidence'],cause=diagnostic,code='-',origin='-',
                        kind='-',returned='-',frames='-',wrap='-',comparison='DOMAIN')
    last = ts[k][-1] if present else None
    obs = entry(diagnostic,last)
    if present:
        assert str(obs['code'])==main['code'] and cp[k]['hash']==main['block_hash']
    if k in NEGATIVE:
        assert NEGATIVE[k] not in obs['cause']
    if k=='CAP-051':
        assert 'OutOfLogSize' not in obs['cause'] and pred==['OutOfGas']
    if k=='AST-040':
        # A damaged opening and an interrupted read are distinct controls.
        assert obs['code']==582 and entry(extra,None)['code']==581
        assert pred==['StateReadFailed'] and main['actual']=='ABORT'
        obs['comparison']='READ_CONTROL'
        return obs
    if k=='DIA-032':
        assert obs['code']==581 and main['actual']=='ABORT'
    if k=='IR-015':
        assert pred==['CodeNotWithEnd'] and obs['code']==206
        assert 'JumpOverflow' in obs['cause'] and main['status']=='MISMATCH'
        obs['comparison']='DIFFERENT'
        return obs
    nested = False
    for name in pred:
        code = CODES[name]
        if code == obs['code']:
            continue
        assert obs['code']==604 and name in obs['cause'], (k,name,obs['cause'])
        if last and last['exit'] and len(last['exit']['chain'])==2:
            assert last['exit']['chain'][0]['code']==code
        nested = True
    stage = 'WRAPPED' if nested else 'DIRECT'
    obs['comparison'] = ('CONTROL_' if not present else '')+stage if pred else 'DOMAIN'
    return obs


def challenge(k, error, end):
    def changed(x):
        try:
            entry(error,x)
        except AssertionError:
            return 1
        raise AssertionError(f'{k} unexpected agreement on modified exit')
    n = 0
    if not end['failure']:
        return n
    trial = deepcopy(end)
    trial['failure'] += 'x'
    n += changed(trial)
    if not end['exit']:
        return n
    trial = deepcopy(end)
    trial['exit']['chain'][-1]['kind'] = ('Fault' if end['exit']['kind']=='Revert' else 'Revert')
    n += changed(trial)
    if len(end['exit']['chain'])==2:
        trial = deepcopy(end)
        trial['exit']['chain'].reverse()
        n += changed(trial)
    if end['exit']['kind']=='Revert' and end['exit']['code']==0:
        trial = deepcopy(end)
        trial['exit']['returned'] = 'U8(1)'
        n += changed(trial)
    return n


def audit(folder,checks,out):
    predictions = by_id('catalog/cases')
    report = {r['id']:r for r in rows(checks/'results.tsv') if r['actual'] in ('REJECT','ABORT')}
    assert len(report)==2208
    controls=controlled(folder,checks)
    text=packets(folder,report)
    cp,ts=trace(checks,report)
    combined = []
    changed = 0
    for k,primary in report.items():
        try:
            terms = expected(k,predictions[k])
            obs = corroborate(k,report,text,controls,cp,ts,terms)
            if k in ts:
                changed += challenge(k,text[k],ts[k][-1])
            end = cp.get(k)
            combined.append(dict(id=k, status=primary['status'], evidence=primary['evidence'],
                decision=primary['actual'],attempted=len(ts.get(k,[])),tx=ts[k][-1]['tx'] if end else '-',
                unattempted=int(end['tx_count'])-len(ts[k]) if end else '-',
                frozen_terms=','.join(f'{n}({CODES[n]})' for n in terms) or '-',
                control=controls.get(k,('-',))[0], **obs, journal=primary['journal'],
                line=primary['line'], focal=primary['focal'], sha256=primary['line_sha256']))
        except Exception as exc:
            raise ValueError(k) from exc
    tsv(out,combined)
    for field in ('comparison','boundary','kind','returned'):
        print(field,dict(Counter(x[field] for x in combined)))
    print('Host wrappers',sum(x['wrap']!='-' for x in combined))
    print('Unattempted',sum(int(x['unattempted']) for x in combined if x['unattempted']!='-'))
    print('Rejected altered observations',changed)
    assert len(combined)==len(report) and changed>0


if __name__=='__main__':
    audit(*map(Path,sys.argv[1:]))

