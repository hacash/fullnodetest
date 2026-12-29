#!/usr/bin/env python3
"""Real desktop handoff: A generates, independent B vaults sign, A submits.

Requires the isolated desktop-gui debug harness to mine the live
embedded DevKit pool. No prebuilt transaction, fixture signature, or second
submission is used. Run in a loopback-only network namespace.
"""
import argparse
import contextlib
import importlib.util
import json
from pathlib import Path
import re
import socket
import subprocess
import sys

sys.dont_write_bytecode = True
spec = importlib.util.spec_from_file_location('wallet_p2', Path(__file__).with_name('wallet-p2-linux.py'))
P2 = importlib.util.module_from_spec(spec)
spec.loader.exec_module(P2)
helpers = Path(__file__).resolve().parents[3] / 'desktop/ui/tests/wallet-handoff.py'
ui = P2._import(helpers, 'wallet_handoff')
P1, LINUX = ui.P1, ui.LINUX
role, sign_confirm, route = ui.role, ui.sign_confirm, ui.route
open_file, append, export_b = ui.open_file, ui.append, ui.export_b
import_a, check_balances = ui.import_a, ui.check_balances

S_ADDRESS = P2.T09_S_ADDRESS
S_WIRE = P2.T09_S_ADDRESS_HEX
F_ADDRESS = '1BgGZ9tcN4rm9KBzDn7KprQz87SZ26SAMH'
F_WIRE = '00751e76e8199196d454941c45d1b3a323f1433bd6'
R_ADDRESS = P2.T09_R_ADDRESS
assert R_ADDRESS == ui.R_ADDRESS


def create_a(app, view, filename, sponsor=False):
    return ui.create_a(app, view, filename, sender=S_ADDRESS,
                       profile='hac-sponsored-v1' if sponsor else 'hac-v1',
                       fee_payer=F_ADDRESS if sponsor else None, check_generation=True)


def set_raw(app, view, selector, value):
    # Use the real textarea and submit event. This test only uses disposable,
    # synthetic transactions; transaction hex is never printed or saved as a log.
    assert app.evaluate(view, f'''const input=document.querySelector({LINUX.literal(selector)});
        if(!input)return false;input.value={LINUX.literal(value)};
        input.dispatchEvent(new Event('input',{{bubbles:true}}));return true;''')


def prepare_b(app, label, credential, address, output):
    process, view = app.launch('offline')
    app.language(view, 'en-US')
    app.status(view, 'No wallet yet')
    app.click(view, 'Create encrypted wallet')
    app.secret('Create encrypted wallet', P1.VAULT_PASSWORD, P1.VAULT_PASSWORD)
    app.status(view, 'Unlocked')
    app.click(view, 'Import account')
    app.field(view, 'Label (optional)', label)
    app.click(view, 'Continue in native window')
    app.secret('Enter account material', credential)
    app.text(view, address)
    app.click(view, 'Confirm and save')
    app.confirm('Confirm account address')
    assert app.wait_accounts(view, 1) == [address]
    app.click(view, 'Public address handoff')
    assert app.evaluate(view, "const input=document.querySelector('.wallet-export-list input');input.click();return input.checked;")
    app.click(view, 'Export public addresses')
    app.choose_file('Save public watch accounts', output)
    app.text(view, 'Public addresses exported.')
    assert json.loads(output.read_text())['accounts'] == [{'address': address, 'label': label}]
    app.click(view, 'Transaction signing')
    return process, view


def open_raw(app, view, value):
    assert app.evaluate(view, "document.querySelector('#offline-sign-title').closest('section').querySelector('details').open=true;return true;")
    set_raw(app, view, '#offline-sign-title ~ details textarea, section[aria-labelledby="offline-sign-title"] details textarea', value)
    app.click(view, 'Inspect')


def capture(app, view, name, window, selector):
    app.key('mousemove', '1330', '920')
    assert app.evaluate(view, f'''const part=document.querySelector({LINUX.literal(selector)});
      if(!part)return false;part.scrollIntoView({{block:'center'}});
      await new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(resolve)));return true;''')
    app.screenshot(name, window)


def mine(app, view, control, count):
    heights = []
    control.mkdir(exist_ok=True)
    for _ in range(count):
        result_path = control / 'mine.result.json'
        if result_path.exists(): result_path.unlink()
        temporary = control / 'mine.next'
        temporary.write_text('1')
        temporary.replace(control / 'mine.request')
        # The private debug-only control is consumed by the existing source
        # refresh, which mines from the real live pool. No tx bytes are supplied.
        app.evaluate(view, 'await window.__TAURI_INTERNALS__.invoke("wallet_source_status");return true;')
        LINUX.wait(lambda: result_path.is_file(), 'live devkit mine result')
        heights.append(json.loads(result_path.read_text())['height'])
    return heights


def assert_peer(app, view, control, draft_id, signed_hex):
    rows = app.evaluate(view, 'return await window.__TAURI_INTERNALS__.invoke("watch_tx_list",{filter:{}});')
    tx_id = next(record['txId'] for record in rows['records'] if record['draftId'] == draft_id)
    control.mkdir(exist_ok=True)
    result_path = control / 'peer.result.json'

    def observed():
        if result_path.exists(): result_path.unlink()
        temporary = control / 'peer.next'
        temporary.write_text(tx_id)
        temporary.replace(control / 'peer.request')
        app.evaluate(view, 'await window.__TAURI_INTERNALS__.invoke("wallet_source_status");return true;')
        if not result_path.exists(): return False
        state = json.loads(result_path.read_text())
        result_path.unlink()
        if state.get('state') != 'pool': return False
        if state.get('rawHex') != signed_hex:
            raise AssertionError('The peer transaction bytes differ from the B-signed return')
        return True

    assert LINUX.wait(observed, 'independent peer observed the GUI-submitted bytes before mining', timeout=45)


def submit_and_confirm(app, view, control, draft_id, signed_hex, peer=False):
    assert app.evaluate(view, "return document.querySelector('.tx-center-grid section:nth-child(2)').innerText.includes('Ready to broadcast');")
    app.click(view, 'Explicit retry')
    sign_confirm(app, 'Confirm transaction broadcast')
    app.text(view, 'Submitted')
    capture(app, view, f'live-{draft_id[:8]}-submitted', P1.ONLINE, '.tx-center-grid .wallet-details')
    if peer:
        assert_peer(app, view, control, draft_id, signed_hex)
    heights = mine(app, view, control, 3)
    app.click(view, 'Re-check')
    app.text(view, 'Confirmed')
    app.text(view, f'#{heights[0]}')
    rows = app.evaluate(view, 'return await window.__TAURI_INTERNALS__.invoke("watch_tx_list",{filter:{}});')
    item = next(record for record in rows['records'] if record['draftId'] == draft_id)
    assert item['status'] == 'confirmed' and item['includedHeight'] == heights[0] and item['confirmations'] == 3
    assert item.get('includedBlockHash')
    return {'included_height': heights[0], 'confirmations': 3, 'live_mined_heights': heights, 'peer_pool_verified': peer}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--binary', type=Path, required=True)
    parser.add_argument('--test-node', type=Path, required=True)
    parser.add_argument('--support', type=Path)
    parser.add_argument('--node', default='node')
    parser.add_argument('--peer', action='store_true', help='Require distinct TCP peer receipt before production')
    parser.add_argument('--extended', action='store_true', help='Also exercise reverse order and parallel merge')
    parser.add_argument('--output', type=Path, required=True)
    args = parser.parse_args()
    args.binary, args.test_node, args.output = (path.resolve() for path in [args.binary, args.test_node, args.output])
    assert socket.if_nameindex() == [(1, 'lo')], 'Run with loopback-only network isolation'
    assert args.output.is_relative_to(Path('/tmp')) and (not args.output.exists() or not any(args.output.iterdir()))
    args.output.mkdir(parents=True, exist_ok=True)
    media = args.output / 'handoff'
    media.mkdir(mode=0o700)
    with contextlib.ExitStack() as cleanup:
        a, b1, b2 = (role(args, cleanup, name) for name in ['a', 'b1', 'b2'])
        node_root = a.root / 'app-data' / 'org.hacash.desktop'
        node_root.mkdir(parents=True)
        subprocess.run([str(args.test_node), '--dir', str(node_root / 'wallet-node'), '--fund', S_WIRE + '=10',
                        '--fund', F_WIRE + '=1', '--produce', '2', '--once'], check=True, stdout=subprocess.DEVNULL)
        a.env['HACASH_WALLET_TEST_ROOT'] = str(node_root)
        if args.peer:
            a.env['HACASH_WALLET_TEST_PEER_FUNDING'] = json.dumps([
                {'address': S_ADDRESS, 'amount_mei': 10}, {'address': F_ADDRESS, 'amount_mei': 1},
            ])
        bp1, bv1 = prepare_b(b1, 'Sender fixture', P2.T09_S_PRIVATE_KEY, S_ADDRESS, media / 'sender.hacwatch')
        bp2, bv2 = prepare_b(b2, 'Fee fixture', '1'.zfill(64), F_ADDRESS, media / 'fee.hacwatch')
        ap, av = a.launch('online')
        a.language(av, 'en-US')
        route(a, av, 'wallet')
        for path in [media / 'sender.hacwatch', media / 'fee.hacwatch']:
            a.click(av, 'Import public addresses')
            a.choose_file('Open public watch accounts', path)
            a.confirm('Confirm watch account import')
        assert set(a.wait_accounts(av, 2)) == {S_ADDRESS, F_ADDRESS}
        route(a, av, '#/wallet/txcenter')
        a.click(av, 'Enable embedded test node')
        a.text(av, 'Synced')

        # Real file handoff, exactly one private signer for the first payment.
        req = media / 'single.hacunsigned'
        done = media / 'single.hacsigned'
        draft = create_a(a, av, req)
        open_file(b1, bv1, req)
        append(b1, bv1, 'Sender fixture', ('Signed 0/1', 'Signed 1/1'))
        export_b(b1, bv1, done, 'signed')
        import_a(a, av, done, 'Ready to broadcast')
        single = submit_and_confirm(a, av, node_root / 'wallet-test-control', draft, json.loads(done.read_text())['tx_hex'], args.peer)
        b1.click(bv1, 'Cancel')

        # Real sponsored transaction, B1 signs raw bytes, B2 signs the result
        # from B1 (never a generated fixture), then A explicitly binds it.
        req = media / 'sponsored.hacunsigned'
        draft = create_a(a, av, req, sponsor=True)
        body = json.loads(req.read_text())['tx_hex']
        open_raw(b1, bv1, body)
        append(b1, bv1, 'Sender fixture', ('Signed 0/2', 'Signed 1/2'))
        capture(b1, bv1, 'joint-partial', P1.OFFLINE, '.tx-signer-list')
        b1.click(bv1, 'Copy full transaction hex')
        raw = b1.evaluate(bv1, "return document.querySelector('textarea[readonly]')?.value;")
        assert raw and raw != body
        open_raw(b2, bv2, raw)
        append(b2, bv2, 'Fee fixture', ('Signed 1/2', 'Signed 2/2'))
        capture(b2, bv2, 'joint-complete', P1.OFFLINE, '.tx-signer-list')
        b2.click(bv2, 'Copy full transaction hex')
        final_hex = b2.evaluate(bv2, "return document.querySelector('textarea[readonly]')?.value;")
        assert final_hex and final_hex != raw
        route(a, av, '#/wallet/txcenter')
        assert a.evaluate(av, "const d=[...document.querySelectorAll('details')].find(e=>e.textContent.includes('raw hex return'));d.open=true;return true;")
        set_raw(a, av, 'details[open] textarea', final_hex)
        a.click(av, 'Inspect and import hex')
        a.text(av, 'This return is unbound')
        assert a.evaluate(av, f'''const select=[...document.querySelectorAll('select')].find(s=>[...s.options].some(o=>o.value==={LINUX.literal(draft)}));
          if(!select)return false;select.value={LINUX.literal(draft)};select.dispatchEvent(new Event('change',{{bubbles:true}}));return true;''')
        a.click(av, 'Verify and match selected draft')
        a.text(av, 'Ready to broadcast')
        joint = submit_and_confirm(a, av, node_root / 'wallet-test-control', draft, final_hex, args.peer)
        capture(a, av, 'joint-confirmed', P1.ONLINE, '.tx-center-grid .wallet-details')

        extended = {}
        expected = [('sender', S_ADDRESS, '749900000'), ('fee', F_ADDRESS, '99900000'), ('recipient', R_ADDRESS, '250000000')]
        core_balances = check_balances(a, av, expected)
        (args.output / 'core-report.json').write_text(json.dumps({'single': single, 'joint': joint, 'balance_zhu': core_balances,
            'real_ui_signatures': True, 'fixture_signed_bytes': False, 'live_pool_mined': True, 'network': ['lo']}, indent=2) + '\n')
        if args.extended:
            # Two independent file returns, fee payer first and sender second.
            b1.click(bv1, 'Cancel')
            b2.click(bv2, 'Cancel')
            req = media / 'reverse.hacunsigned'
            draft = create_a(a, av, req, sponsor=True)
            open_file(b2, bv2, req)
            append(b2, bv2, 'Fee fixture', ('Signed 0/2', 'Signed 1/2'))
            part = media / 'reverse.hacpartial'
            export_b(b2, bv2, part, 'partial')
            open_file(b1, bv1, part)
            append(b1, bv1, 'Sender fixture', ('Signed 1/2', 'Signed 2/2'))
            done = media / 'reverse.hacsigned'
            export_b(b1, bv1, done, 'signed')
            import_a(a, av, done, 'Ready to broadcast')
            extended['reverse'] = submit_and_confirm(a, av, node_root / 'wallet-test-control', draft, json.loads(done.read_text())['tx_hex'], args.peer)

            # Independent B branches merge through native inspection without
            # either machine having the other's key material.
            b1.click(bv1, 'Cancel')
            b2.click(bv2, 'Cancel')
            req = media / 'parallel.hacunsigned'
            draft = create_a(a, av, req, sponsor=True)
            open_file(b1, bv1, req)
            append(b1, bv1, 'Sender fixture', ('Signed 0/2', 'Signed 1/2'))
            open_file(b2, bv2, req)
            append(b2, bv2, 'Fee fixture', ('Signed 0/2', 'Signed 1/2'))
            part = media / 'parallel.hacpartial'
            export_b(b2, bv2, part, 'partial')
            assert b1.evaluate(bv1, "const d=[...document.querySelectorAll('details')].find(e=>e.querySelector('summary')?.textContent.trim()==='Merge signatures');d.open=true;return true;")
            b1.click(bv1, 'Inspect another transaction to merge')
            b1.choose_file('Open transaction file', part)
            b1.click(bv1, 'Check original and merge')
            b1.text(bv1, 'Signed 2/2')
            capture(b1, bv1, 'joint-parallel-merged', P1.OFFLINE, '.tx-signer-list')
            done = media / 'parallel.hacsigned'
            export_b(b1, bv1, done, 'signed')
            import_a(a, av, done, 'Ready to broadcast')
            extended['parallel'] = submit_and_confirm(a, av, node_root / 'wallet-test-control', draft, json.loads(done.read_text())['tx_hex'], args.peer)
            # T12: independently enter the payment on B. A has no prior draft
            # and must use the separate explicitly reviewed intake operation.
            b1.click(bv1, 'Cancel')
            b1.click(bv1, 'Build a transaction offline')
            assert b1.evaluate(bv1, f'''const panel=document.querySelector('section[aria-labelledby="offline-sign-title"]');
              const form=[...panel.querySelectorAll('form')].find(f=>f.querySelector('button[type=submit]')?.textContent.includes('Build and review'));
              if(!form)return false;const fields=[...form.querySelectorAll('input')];
              for(const [i,value] of Object.entries([{LINUX.literal(S_ADDRESS)},{LINUX.literal(R_ADDRESS)},'','0.25','0.001'])){{
                fields[Number(i)].value=value;fields[Number(i)].dispatchEvent(new Event('input',{{bubbles:true}}));
              }} return true;''')
            b1.click(bv1, 'Build and review unsigned transaction')
            b1.text(bv1, 'Built offline on this device')
            append(b1, bv1, 'Sender fixture', ('Signed 0/1', 'Signed 1/1'))
            manual = media / 'manual.hacsigned'
            export_b(b1, bv1, manual, 'signed')
            assert json.loads(manual.read_text())['draft_id'] is None
            route(a, av, '#/wallet/txcenter')
            assert a.evaluate(av, "const d=[...document.querySelectorAll('details')].find(e=>e.querySelector('summary')?.textContent.trim()==='Intake an externally signed transaction');d.open=true;return true;")
            a.click(av, 'Choose external signed file')
            a.choose_file('Open signed transaction file', manual)
            title = 'Review independently signed transaction'
            window = a.focus(title)
            geometry = subprocess.check_output(['xwininfo', '-id', window], env=a.env, text=True)
            width = int(re.search(r'Width:\s*(\d+)', geometry)[1])
            height = int(re.search(r'Height:\s*(\d+)', geometry)[1])
            # Explicitly click GTK's trailing OK button, never auto-approve
            # an external transaction through a journal or IPC shortcut.
            a.key('mousemove', '--window', window, str(width - 50), str(height - 22), 'click', '1')
            a.expect_closed(title)
            a.text(av, 'Ready to broadcast')
            rows = a.evaluate(av, 'return await window.__TAURI_INTERNALS__.invoke("watch_tx_list",{filter:{}});')
            draft = next(record['draftId'] for record in rows['records'] if record['status'] == 'ready' and record['amountZhu'] == '25000000')
            extended['manual_intake'] = submit_and_confirm(a, av, node_root / 'wallet-test-control', draft, json.loads(manual.read_text())['tx_hex'], args.peer)
            expected = [('sender', S_ADDRESS, '474800000'), ('fee', F_ADDRESS, '99700000'), ('recipient', R_ADDRESS, '525000000')]

        balances = check_balances(a, av, expected)
        a.process_close(ap, P1.ONLINE)
        b1.process_close(bp1, P1.OFFLINE)
        b2.process_close(bp2, P1.OFFLINE)
        (args.output / 'report.json').write_text(json.dumps({'single': single, 'joint': joint, **extended, 'balance_zhu': balances,
            'real_ui_signatures': True, 'fixture_signed_bytes': False, 'live_pool_mined': True, 'network': ['lo']}, indent=2) + '\n')
        print('Real wallet UI handoff passed (single and sponsored).')


if __name__ == '__main__':
    main()
