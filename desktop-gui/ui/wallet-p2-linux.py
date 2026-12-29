#!/usr/bin/env python3
"""Hacash wallet P2 dual-machine harness: A/B role isolation on Linux under Xvfb.

README - contract for the P2 harness (plan sections 8 and 9), T09 state:

- Modes: ``--mode p1`` delegates to wallet-linux.py unchanged (P1 regression entry);
  ``single-a`` drives the online watching machine A; ``single-b`` drives the offline
  signing machine B. Every section records pass/pending/fail and the run ends with a
  JSON summary (summary.json) plus a non-zero exit only when a section failed or the
  infrastructure (Xvfb, inspector, namespace) broke.

- Invocation: ``p1`` and ``single-b`` must run inside a loopback-only namespace:
    unshare --user --map-root-user --net sh -c 'ip link set lo up && \
      python3 desktop-gui/ui/wallet-p2-linux.py "$@"' sh --binary <hacash-desktop> \
      --output <fresh dir> --support <support dir>
  ``single-a`` runs outside that namespace on purpose (the plan forbids cutting A off
  together with B); its devkit node is the app's embedded loopback-only instance.

- Roles: launch windows with ``record = app.launch_role(role, offline=True/False)`` and
  scope the inherited click/text/status/secret/confirm/choose_file/field helpers with
  ``with app.role(role):`` (it retargets the WebKit inspector port). Each role gets its
  own XDG directories under ``<output>/role-<name>/`` (data, config, cache, per-launch
  runtime dirs, per-launch log files). The section runner closes leftover roles after
  every section; close them yourself with ``app.close_role(role)`` when a section owns
  the lifecycle.

- Handoff: files move between roles only through ``<output>/transfer/`` (a plain
  directory simulating removable media) via ``app.export_to_inbox(path, name)`` and
  ``app.import_from_inbox(name, destination)`` (sha256 checked). Only public handoff
  files belong there: .hacwatch packs, unsigned request JSON / bare TxBody hex, signed
  result files. Never vault backups, keys, passwords or full broadcastable transactions.

- T09 fixtures: the single-a/single-b sections REGENERATE their .hacunsigned /
  .hacsigned fixtures at run time by invoking the Rust generator test
  (``wallet::tx::e2e_tests::harness_fixtures_regenerate_when_env_set``) with
  ``T09_FIXTURE_DIR``. Committed byte fixtures are impossible: the signing window is
  24 h, so a fixture signed at generation time goes stale (`tx_expired`) one day
  later. The generator runs through the real Rust pipeline (draft builder + signer
  session), so provenance is the pipeline itself; `t09-meta.json` carries the frozen
  constants (export timestamp t0, unsigned/signed tx hex) the harness asserts against.

- Chain fixture: the app's embedded devkit source owns ``<role-a
  data>/org.hacash.desktop/wallet-node`` exclusively (directory lock). The harness
  seeds that directory BEFORE launching role A with one-shot
  ``p2-test-node --fund <S>=10 --produce 2 --once`` runs (genesis funding is state
  rows only; the chain identity stays the frozen devkit genesis) and — while role A
  is CLOSED — includes the submitted transaction with a
  ``--submit <hexfile> --produce 3 --once`` run. The app itself never produces
  blocks; canonical confirmation is proven by restarting A on the advanced chain and
  re-checking through the real UI.

- Sections: functions registered in ``SECTIONS`` as ``(name, description, callable)``.
  A section raises ``SectionPending`` while a surface it needs has not landed; the
  runner records status "pending" and continues. Any other exception records status
  "fail". Probe the UI first (``app.probe``) so a not-yet-landed screen stays
  "pending" instead of failing on missing fixtures.

- Node fixture: ``app.devkit_once(*flags)`` runs the one-shot fixture bin
  (``--test-node`` path, default target/debug/p2-test-node) and returns its parsed
  JSON event lines plus the final snapshot.

- Evidence: ``app.record(**data)`` merges into report.json. Screenshots only of public
  state (app.screenshot with a window title); never screenshot native secret-entry or
  confirmation windows, never record secret material, clipboard contents or full
  broadcastable files; secrets are typed only into native windows through xdotool stdin
  exactly as in the P1 flow. The redaction block in summary.json is the reporting rule.
"""
import argparse
import contextlib
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import re
import shutil
import socket
import subprocess
import sys
import time

sys.dont_write_bytecode = True

def _import(path, name):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module

GUI = Path(__file__).resolve().parents[1]
ROOT = GUI.parents[1]
HELPERS = ROOT / 'desktop/ui/tests'
LINUX = _import(HELPERS / 'explorer-linux.py', 'desktop_linux')
P1 = _import(HELPERS / 'wallet-linux.py', 'wallet_p1_linux')

ONLINE = P1.ONLINE
OFFLINE = P1.OFFLINE
ROLE_XDG = {'XDG_DATA_HOME': 'data', 'XDG_CONFIG_HOME': 'config', 'XDG_CACHE_HOME': 'cache'}
NAMESPACED_MODES = ('p1', 'single-b')
REDACTION = {
    'secret_inputs': 'typed only into native windows via xdotool stdin; never logged, screenshotted or recorded',
    'screenshots': 'public state only; native password, key and confirmation windows excluded',
    'handoff_files': 'public .hacwatch packs, unsigned requests and signed results only; never backups or keys',
    'artifacts': 'output directories are never committed; summaries list relative paths only',
}

# --- frozen T09 vectors (mirror desktop-gui/tx/e2e_tests.rs) --------------
# Synthetic seeds only (plan §0 rule 5): S's key is the hex of [0x53; 32] and
# its address is the frozen vector the Rust E2E asserts. R/R2 are recipients.
T09_S_ADDRESS_HEX = '00ff18d871c57e62ab4022c55b993075fecd7b32b7'
T09_S_ADDRESS = '1QFq5DG7b21Nhfa12cpsGdrexVrnAL4wAr'
T09_R_ADDRESS = '1FHAnJL6SpUF4AtdLcrmWe9JQRxthbgDqh'
T09_R2_ADDRESS = '1KcDEAcEYgV661HME6Sb6h4kQotaCanyHb'
T09_S_PRIVATE_KEY = '53' * 32
T09_B_VAULT_PASSWORD = 'OfflineSigning-v09!'
T09_AMOUNT_HAC = '1.25'
T09_FEE_HAC = '0.001'
T09_CONFIRM_TX_TITLE = 'Hacash Offline Wallet · Confirm transaction signature'
# The A-side unsigned export picker (unsigned_save_picker) is built with
# Locale::default() — Chinese — regardless of the chosen UI language.
T09_EXPORT_DIALOG_TITLE = '导出未签交易'
T09_SHARED_TARGET = Path(os.environ.get('CARGO_TARGET_DIR', GUI / 'target')).resolve()
T09_SUPPORT = ROOT.parent / 'p2-env'


class SectionPending(RuntimeError):
    """Raised by a section whose P2 UI, IPC command or fixture has not landed yet."""


class P2Harness(P1.WalletHarness):
    def __init__(self, args, cleanup):
        super().__init__(args, cleanup)
        self.roles = {}
        self.handoff = {}
        self.nodes = {}
        self.fixtures = {}
        self.meta = {}

    def windows(self):
        # xwininfo can hit a window destroyed between listing and walking ('Can't query
        # window tree', first-allocated Xvfb ids); keep that race local with a short retry.
        def stable_tree():
            try:
                tree = subprocess.check_output(['xwininfo', '-root', '-tree'], env=self.env, text=True)
            except subprocess.CalledProcessError:
                return None
            return {title: xid for xid, title in re.findall(r'(0x[0-9a-f]+) "([^"\n]+)"', tree)}
        return LINUX.wait(stable_tree, 'X11 window tree unavailable', timeout=8)

    def launch_role(self, role, offline):
        base = self.root / f'role-{role}'
        env = self.env | {key: str(base / name) for key, name in ROLE_XDG.items()}
        self.launch_count += 1
        runtime = base / f'run-{self.launch_count}'
        runtime.mkdir(mode=0o700, parents=True, exist_ok=True)
        with socket.socket() as listener:
            listener.bind(('127.0.0.1', 0))
            self.inspector = f'127.0.0.1:{listener.getsockname()[1]}'
        env = env | {'WEBKIT_INSPECTOR_HTTP_SERVER': self.inspector, 'XDG_RUNTIME_DIR': str(runtime),
                     'DBUS_SESSION_BUS_ADDRESS': f'unix:path={runtime}/no-bus'}
        log = self.cleanup.enter_context((base / f'launch-{self.launch_count}.log').open('w'))
        process = subprocess.Popen([str(self.args.binary), *(['--offline'] if offline else [])],
                                   env=env, stdout=log, stderr=subprocess.STDOUT)
        self.cleanup.callback(lambda: process.terminate() if process.poll() is None else None)
        view = LINUX.wait(lambda: next((path for url, path in self.targets().items()
                                        if url.startswith('tauri://localhost') and ('mode=offline' in url) == offline), None),
                          f'No {role} wallet WebKit window', timeout=45)
        self.roles[role] = {'process': process, 'inspector': self.inspector, 'view': view,
                            'title': OFFLINE if offline else ONLINE, 'offline': offline}
        return self.roles[role]

    @contextlib.contextmanager
    def role(self, role):
        record = self.roles[role]
        saved = self.inspector
        self.inspector = record['inspector']
        try:
            yield record
        finally:
            self.inspector = saved

    def close_role(self, role):
        record = self.roles.pop(role, None)
        if not record:
            return None
        if record['process'].poll() is None:
            try:
                self.process_close(record['process'], record['title'])
            except (AttributeError, TypeError, subprocess.SubprocessError):
                record['process'].terminate()
                record['process'].wait(timeout=15)
        return record

    def probe(self, view, expression):
        try:
            return bool(self.evaluate(view, expression))
        except (RuntimeError, subprocess.SubprocessError):
            return False

    def digest(self, path):
        return hashlib.sha256(Path(path).read_bytes()).hexdigest()

    def export_to_inbox(self, source, name):
        inbox = self.root / 'transfer'
        inbox.mkdir(exist_ok=True)
        target = inbox / name
        if target.exists():
            raise RuntimeError(f'inbox entry already exists: {name}')
        shutil.copy2(source, target)
        self.handoff[name] = self.digest(target)
        return target

    def import_from_inbox(self, name, destination):
        source = self.root / 'transfer' / name
        if not source.is_file():
            raise RuntimeError(f'inbox has no file named {name}')
        if destination.exists():
            raise RuntimeError(f'will not overwrite existing file {destination}')
        destination.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(source, destination)
        if self.digest(destination) != self.handoff.get(name):
            raise RuntimeError(f'checksum mismatch for handoff file {name}')
        return destination

    # --- T09 fixture + chain helpers ----------------------------------------

    def t09_provision(self):
        """Regenerate the T09 fixture files through the real Rust pipeline.

        The generator test no-ops without T09_FIXTURE_DIR, so the normal
        `cargo test` gates never write files. Cargo output lands in the
        output dir (`fixtures/cargo-provision.log`) as evidence.
        """
        if self.fixtures:
            return self.fixtures, self.meta
        fixtures = self.root / 'fixtures'
        fixtures.mkdir(parents=True, exist_ok=True)
        repo = GUI
        env = os.environ | {'T09_FIXTURE_DIR': str(fixtures)}
        if T09_SHARED_TARGET.is_dir():
            env.setdefault('CARGO_TARGET_DIR', str(T09_SHARED_TARGET))
        if T09_SUPPORT.is_dir():
            sysroot = T09_SUPPORT / 'sysroot'
            env.setdefault('PKG_CONFIG_SYSROOT_DIR', str(sysroot))
            env.setdefault('PKG_CONFIG_LIBDIR', ':'.join([
                str(sysroot / 'usr/lib/x86_64-linux-gnu/pkgconfig'),
                str(sysroot / 'usr/share/pkgconfig'),
                str(sysroot / 'usr/lib/pkgconfig'),
            ]))
        command = [sys.executable, str(GUI / 'run.py'), 'test', '--offline',
                   'harness_fixtures', '--', '--nocapture']
        log = self.cleanup.enter_context((fixtures / 'cargo-provision.log').open('w'))
        result = subprocess.run(command, cwd=repo, env=env, stdout=log,
                                stderr=subprocess.STDOUT, timeout=1800)
        if result.returncode != 0:
            raise RuntimeError(f'fixture generator failed with exit {result.returncode}; see {log.name}')
        meta_path = fixtures / 't09-meta.json'
        if not meta_path.is_file():
            raise RuntimeError('fixture generator produced no t09-meta.json')
        self.fixtures = fixtures
        self.meta = json.loads(meta_path.read_text())
        return self.fixtures, self.meta

    def devkit_once(self, *flags):
        """One-shot p2-test-node run; returns (events, chain snapshot)."""
        binary = self.args.test_node
        if not binary.is_file():
            raise SectionPending(f'p2-test-node binary missing at {binary}; build it with `cargo build -p desktop-tests --bin p2-test-node`')
        command = [str(binary), *flags]
        result = subprocess.run(command, capture_output=True, text=True, timeout=180)
        if result.returncode != 0:
            raise RuntimeError(f'p2-test-node failed ({result.returncode}): {result.stderr.strip()}')
        events = [json.loads(line) for line in result.stdout.splitlines() if line.startswith('{')]
        snapshots = [event for event in events if event.get('event') == 'snapshot']
        if not snapshots:
            raise RuntimeError(f'p2-test-node produced no snapshot: {result.stdout[-400:]}')
        return events, snapshots[-1]

    def confirm_tx(self, view, accept):
        """Drive the native egui confirm window: Escape cancels, Tab×2+Return
        confirms (default focus is Cancel; buttons are [Cancel] [View
        original…] [Confirm and sign]; content has no focusable widgets)."""
        self.focus(T09_CONFIRM_TX_TITLE)
        if accept:
            self.key('key', '--clearmodifiers', '--delay', '150', 'Tab', 'Tab', 'Return')
        else:
            self.key('key', '--clearmodifiers', '--delay', '150', 'Escape')
        self.expect_closed(T09_CONFIRM_TX_TITLE)

    def choose_signing_account(self, view, label):
        picked = self.evaluate(view, '''const select=document.querySelector('.tx-account-field select');
            if(!select)return false;
            const option=[...select.options].find(o=>o.textContent.includes(''' + LINUX.literal(label) + '''));
            if(!option)return false;
            select.value=option.value;select.dispatchEvent(new Event('change',{bubbles:true}));return true;''')
        assert picked, f'signing account unavailable: {label}'

    def open_tx_file(self, view, path):
        """File entry of the offline sign tab: native picker then review."""
        self.click(view, 'Inspect transaction')
        self.choose_file('Open transaction file', path)

    def inbox_copy(self, name, destination):
        return self.import_from_inbox(name, destination)


def a_node_fixture(app):
    # Section 8 step 1 (fixture): regenerate the T09 handoff fixtures through
    # the real Rust pipeline and seed the app's embedded devkit directory
    # (funded genesis + two fixture blocks) BEFORE role A ever launches.
    fixtures, meta = app.t09_provision()
    node_dir = app.root / 'role-a' / 'data' / 'org.hacash.desktop' / 'wallet-node'
    events, snapshot = app.devkit_once('--dir', str(node_dir),
                                       '--fund', f'{T09_S_ADDRESS_HEX}=10',
                                       '--produce', '2', '--once')
    assert snapshot['chain_id'] == 56832 and snapshot['height'] == 2, snapshot
    assert snapshot['genesis'] == '92effd822756c05c871bb68819f98a729b078862ee50fbe9ce98b03ff4dfa2eb'
    app.record(fixture_chain={'dir': str(node_dir), 'height': snapshot['height'],
                              'genesis': snapshot['genesis'], 'events': [e['event'] for e in events]})
    return {'fixtures': str(fixtures), 't0': meta['t0'], 'chain_height': snapshot['height']}


def a_watch_import(app):
    # Section 8 step 1: A imports B's public .hacwatch pack through the real
    # native review window, then confirms the embedded source line and the
    # funded balance with provenance (T03 surfaces).
    record = app.launch_role('a', offline=False)
    with app.role('a'):
        view = record['view']
        app.language(view, 'en-US')
        pack = app.root / 'scratch' / 'b1-public.hacwatch'
        pack.parent.mkdir(parents=True, exist_ok=True)
        # The .hacwatch document shape of the P1 public export (vault.rs
        # PublicFile): kind + version + accounts.
        pack.write_text(json.dumps({'kind': 'hacash-public-accounts', 'version': 1,
                                    'accounts': [{'address': T09_S_ADDRESS, 'label': 'S (offline signer)'}]}) + '\n')
        app.export_to_inbox(pack, 'b1-public.hacwatch')
        incoming = app.root / 'role-a' / 'incoming'
        app.import_from_inbox('b1-public.hacwatch', incoming / 'b1-public.hacwatch')
        app.evaluate(view, "location.hash='wallet';return true;")
        app.click(view, 'Import public addresses')
        app.choose_file('Open public watch accounts', incoming / 'b1-public.hacwatch')
        app.confirm('Confirm watch account import')
        addresses = app.wait_accounts(view, 1)
        assert addresses == [T09_S_ADDRESS], addresses
        # Source: the ONE user-confirmed enable action starts the embedded
        # devkit node (the seeded store) and shows the frozen identity.
        app.evaluate(view, "location.hash='#/wallet/txcenter';return true;")
        app.click(view, 'Enable embedded test node')
        app.text(view, 'Synced')
        app.text(view, 'Chain ID 56832')
        app.text(view, '92effd822756c05c871bb68819f98a729b078862ee50fbe9ce98b03ff4dfa2eb'[:12])
        app.record(source_panel={'chain_id': 56832, 'synced': True})
        app.screenshot('single-a-source-panel', ONLINE)
        # Balance of the funded payer, read live from the seeded chain.
        app.evaluate(view, "location.hash='#/wallet/transfer';return true;")
        app.text(view, T09_S_ADDRESS)
        app.evaluate(view, '''const line=document.querySelector('[data-wallet-balance]');
            const button=line?.querySelector('button');if(!button)return false;button.click();return true;''')
        app.text(view, '10 HAC')
        app.text(view, 'covering height #2')
    return {'watch': [T09_S_ADDRESS], 'balance': '10 HAC'}


def a_draft_create(app):
    # Section 8 step 2 (A side): draft from the observed record only through
    # the transfer UI with the fixture timestamp, export through the native
    # save picker, prove the export is byte-identical to the pipeline
    # fixture, then restart A and prove the re-export is byte-stable.
    fixtures, meta = app.t09_provision()
    record = app.launch_role('a', offline=False)
    with app.role('a'):
        view = record['view']
        app.language(view, 'en-US')
        app.evaluate(view, "location.hash='#/wallet/transfer';return true;")
        app.text(view, T09_S_ADDRESS)
        app.field(view, 'Recipient address', T09_R_ADDRESS)
        app.field(view, 'Amount (HAC)', T09_AMOUNT_HAC)
        app.field(view, 'Fee (HAC)', T09_FEE_HAC)
        opened = app.evaluate(view, '''const summary=[...document.querySelectorAll('details.advanced-options summary')]
            .find(el=>el.textContent.includes('Advanced settings'));
            if(!summary)return false;summary.click();return true;''')
        assert opened, 'advanced settings unavailable'
        app.field(view, 'Custom Unix seconds (UTC)', str(meta['t0']))
        app.click(view, 'Continue to review')
        app.text(view, T09_R_ADDRESS)
        app.click(view, 'Confirm the details above')
        app.click(view, 'Save draft and export')
        export_target = app.root / 'role-a' / 'scratch' / 'a1-unsigned.hacunsigned'
        export_target.parent.mkdir(parents=True, exist_ok=True)
        app.click(view, 'Save draft and export file')
        app.choose_file(T09_EXPORT_DIALOG_TITLE, export_target)
        app.text(view, 'Unsigned transaction exported.')
        exported_bytes = export_target.read_bytes()
        exported = json.loads(exported_bytes)
        fixture = json.loads((fixtures / 't09-unsigned.hacunsigned').read_bytes())
        # The app exports a BOUND shell (its real draft id); the fixture is
        # the §5.1 unbound spelling. The TRANSACTION bytes must be identical.
        for key in ('format', 'version', 'profile', 'stage', 'chain_id', 'genesis_hash', 'tx_hex', 'review_id'):
            assert exported[key] == fixture[key], f'{key}: {exported[key]!r} != {fixture[key]!r}'
        assert exported['draft_id'] and fixture['draft_id'] is None
        app.record(draft={'tx_bytes_match_fixture': True, 'bound_draft_id': exported['draft_id'],
                          'size': len(exported_bytes)})
        inbox_file = app.export_to_inbox(export_target, 'a1-unsigned.hacunsigned')
        app.screenshot('single-a-draft-exported', ONLINE)
    app.close_role('a')

    # Restart A: the draft survives via the journal; re-export from the
    # transaction center is byte-stable (§5.2.1).
    record = app.launch_role('a', offline=False)
    with app.role('a'):
        view = record['view']
        app.language(view, 'en-US')
        app.evaluate(view, "location.hash='#/wallet/txcenter';return true;")
        app.text(view, 'Awaiting signature')
        app.evaluate(view, "const b=document.querySelector('.tx-record-list .tx-record');if(!b)return false;b.click();return true;")
        reexport_target = app.root / 'role-a' / 'scratch' / 'a1-reexport.hacunsigned'
        app.click(view, 'Re-export original')
        app.choose_file(T09_EXPORT_DIALOG_TITLE, reexport_target)
        app.text(view, 'Unsigned original re-exported.')
        assert reexport_target.read_bytes() == exported_bytes, 're-export moved bytes'
        # Missing-signature gate (缺签零提交): no broadcast action may exist
        # for an Awaiting-signature record.
        retry_visible = app.evaluate(view, '''const detail=[...document.querySelectorAll('button')]
            .find(b=>b.textContent.trim()==='Explicit retry');
            return !!detail && detail.getClientRects().length > 0;''')
        assert not retry_visible, 'a broadcast action exists before any signature'
    return {'draft_id_file': str(inbox_file), 'reexport_byte_stable': True}


def a_return_and_broadcast(app):
    # Section 8 steps 2-3 (A side): import the still-unsigned file (locate
    # only), import the signed fixture, submit on the explicit click, mint
    # canonical blocks while A is closed, then restart and re-check the
    # confirmation through the real UI (height, inclusion hash semantics,
    # confirmations, §3.2 balances).
    fixtures, meta = app.t09_provision()
    record = app.launch_role('a', offline=False)
    with app.role('a'):
        view = record['view']
        app.language(view, 'en-US')
        app.evaluate(view, "location.hash='#/wallet/txcenter';return true;")
        app.click(view, 'Enable embedded test node')
        app.text(view, 'Synced')
        # (1) The UNSIGNED file must never arm a broadcast: locate-only.
        unsigned_local = app.root / 'role-a' / 'incoming' / 'a1-unsigned.hacunsigned'
        app.import_from_inbox('a1-unsigned.hacunsigned', unsigned_local)
        app.click(view, 'Import signed return')
        app.choose_file('Open signed transaction file', unsigned_local)
        app.evaluate(view, '''const row=document.querySelector('.tx-filter-row');
            const button=[...row.querySelectorAll('button')].find(b=>b.textContent.trim()==='Refresh');
            if(!button)return false;button.click();return true;''')
        app.text(view, 'Awaiting signature')
        # (2) The signed result: matched by review fingerprint (unbound,
        # single candidate) → Ready to broadcast. The signed file enters the
        # inbox as B's media handoff (the pipeline fixture: B's UI signing
        # is byte-identical, proven in single-b).
        app.export_to_inbox(fixtures / 't09-signed.hacsigned', 'b1-signed.hacsigned')
        signed_local = app.root / 'role-a' / 'incoming' / 'b1-signed.hacsigned'
        app.import_from_inbox('b1-signed.hacsigned', signed_local)
        app.click(view, 'Import signed return')
        app.choose_file('Open signed transaction file', signed_local)
        app.evaluate(view, '''const row=document.querySelector('.tx-filter-row');
            const button=[...row.querySelectorAll('button')].find(b=>b.textContent.trim()==='Refresh');
            if(!button)return false;button.click();return true;''')
        app.text(view, 'Ready to broadcast')
        # (3) The explicit broadcast click → real pool admission.
        app.evaluate(view, "const b=document.querySelector('.tx-record-list .tx-record');if(!b)return false;b.click();return true;")
        app.click(view, 'Explicit retry')
        # The native submitDraft answers no feedback text (that string is
        # browser-preview only); the chip transition is the evidence.
        app.text(view, 'Submitted')
        app.screenshot('single-a-submitted', ONLINE)
    app.close_role('a')

    # (4) Canonical blocks: the app produced none (fixture production is
    # test-only tooling), so the harness advances the SAME seeded chain while
    # A is closed, including the exact signed bytes.
    node_dir = app.root / 'role-a' / 'data' / 'org.hacash.desktop' / 'wallet-node'
    submit_hex = app.root / 'scratch' / 'signed-tx.hex'
    submit_hex.parent.mkdir(parents=True, exist_ok=True)
    submit_hex.write_text(meta['signed_tx_hex'] + '\n')
    events, snapshot = app.devkit_once('--dir', str(node_dir), '--submit', str(submit_hex),
                                       '--produce', '3', '--once')
    submit_event = next(event for event in events if event['event'] == 'submit')
    assert submit_event['outcome'] == 'accepted', submit_event
    blocks = [event for event in events if event['event'] == 'block']
    included = next(block['height'] for block in blocks if block['height'] > 2)
    app.record(canonical={'submit': submit_event, 'blocks': blocks,
                          'included_height': included, 'final_height': snapshot['height']})

    # (5) Restart A on the advanced chain: recovery + re-check proves the
    # canonical confirmation without any resend.
    record = app.launch_role('a', offline=False)
    with app.role('a'):
        view = record['view']
        app.language(view, 'en-US')
        app.evaluate(view, "location.hash='#/wallet/txcenter';return true;")
        app.click(view, 'Enable embedded test node')
        app.text(view, 'Synced')
        app.evaluate(view, "const b=document.querySelector('.tx-record-list .tx-record');if(!b)return false;b.click();return true;")
        app.click(view, 'Re-check')
        app.text(view, 'Re-checked. The record is updated.')
        app.text(view, 'Confirmed')
        app.text(view, f'#{included}')
        detail_text = app.evaluate(view, '''const panels=[...document.querySelectorAll('.tx-center-grid section')];
            return panels.map(p=>p.textContent).join('\\n');''')
        assert 'Confirmed' in detail_text and f'#{included}' in detail_text, detail_text[:400]
        confirmations = app.evaluate(view, '''const rows=[...document.querySelectorAll('.tx-center-grid dl div')];
            const row=rows.find(d=>d.querySelector('dt')?.textContent.trim()==='Confirmations');
            return row ? row.querySelector('dd')?.textContent.trim() : null;''')
        assert confirmations == '3', f'expected confirmation count 3, got {confirmations!r}'
        app.screenshot('single-a-confirmed', ONLINE)
        # §3.2 worked-example balances on the live chain.
        app.evaluate(view, "location.hash='#/wallet/transfer';return true;")
        app.evaluate(view, '''const line=document.querySelector('[data-wallet-balance]');
            const button=line?.querySelector('button');if(!button)return false;button.click();return true;''')
        app.text(view, '8.749 HAC')
    return {'included_height': included, 'confirmations': 3, 'sender_balance': '8.749 HAC'}


def b_namespace_gate(app):
    # T00 gate: B runs with loopback-only networking and the --offline entry (section 8 prep).
    interfaces = [name for _, name in socket.if_nameindex()]
    assert interfaces == ['lo'], f'B must run in a loopback-only namespace, got {interfaces}'
    record = app.launch_role('b', offline=True)
    with app.role('b'):
        app.language(record['view'], 'en-US')
        app.status(record['view'], 'No wallet yet')
    app.close_role('b')
    return {'interfaces': interfaces, 'offline_launch': True}


def b_inspect_file(app):
    # Section 8 step 2 (B side): vault + S key through the real native
    # windows, then the independent review of the wrong order (R2, cancelled
    # at the native confirm window with NO signature produced), the raw
    # TxBody hex entry, and the foreign-chain rejection — all before any
    # signing section runs.
    fixtures, meta = app.t09_provision()
    app.export_to_inbox(fixtures / 't09-unsigned-r2.hacunsigned', 'a1-unsigned-r2.hacunsigned')
    record = app.launch_role('b', offline=True)
    with app.role('b'):
        view = record['view']
        app.language(view, 'en-US')
        # Synthetic vault + S's key via the same native windows P1 proves.
        app.click(view, 'Create encrypted wallet')
        app.secret('Create encrypted wallet', T09_B_VAULT_PASSWORD, T09_B_VAULT_PASSWORD)
        app.status(view, 'Unlocked')
        app.click(view, 'Import account')
        app.field(view, 'Label (optional)', 'S fixture')
        app.click(view, 'Continue in native window')
        app.secret('Enter account material', T09_S_PRIVATE_KEY)
        app.text(view, 'Recognized as a private key')
        app.click(view, 'Confirm and save')
        app.confirm('Confirm account address')
        app.wait_accounts(view, 1)
        # §8 step 1 B side: export the public address pack through the real
        # handoff tab (single-a fabricates its own copy of this PUBLIC file
        # because the two runs cannot share the transfer dir).
        app.click(view, 'Public address handoff')
        app.evaluate(view, '''const input=document.querySelector('.wallet-export-list input');
            if(!input)return false;input.click();return input.checked;''')
        pack_target = app.root / 'role-b' / 'scratch' / 'b1-public.hacwatch'
        pack_target.parent.mkdir(parents=True, exist_ok=True)
        app.click(view, 'Export public addresses')
        app.choose_file('Save public watch accounts', pack_target)
        app.text(view, 'Public addresses exported.')
        pack = json.loads(pack_target.read_text())
        assert pack['accounts'] == [{'address': T09_S_ADDRESS, 'label': 'S fixture'}], pack
        app.export_to_inbox(pack_target, 'b1-public.hacwatch')
        app.click(view, 'Transaction signing')

        # Wrong order first (拿错订单): open the R2 order, review it, then
        # CANCEL inside the native confirm window. No signature file, no
        # state change.
        r2_local = app.inbox_copy('a1-unsigned-r2.hacunsigned', app.root / 'role-b' / 'incoming' / 'a1-unsigned-r2.hacunsigned')
        app.open_tx_file(view, r2_local)
        app.text(view, T09_R2_ADDRESS)
        app.text(view, '0.3 HAC')
        app.text(view, 'Signed 0/1')
        app.choose_signing_account(view, 'S fixture')
        app.click(view, 'Append signature with S fixture')
        app.confirm_tx(view, accept=False)
        assert not any((app.root / 'transfer').glob('*.hacsigned')), 'a signed file exists after cancel'
        app.text(view, 'Unsigned')

        # Raw TxBody hex entry (§5.3): paste, review, then close.
        app.click(view, 'Cancel')
        opened = app.evaluate(view, '''const summary=[...document.querySelectorAll('details.advanced-options summary')]
            .find(el=>el.textContent.includes('paste transaction hex'));
            if(!summary)return false;summary.click();return true;''')
        assert opened, 'raw-hex advanced entry unavailable'
        app.evaluate(view, '''const textarea=document.querySelector('.advanced-options textarea');
            if(!textarea)return false;
            textarea.value=''' + LINUX.literal(meta['unsigned_tx_hex']) + ''';
            textarea.dispatchEvent(new Event('input',{bubbles:true}));return true;''')
        app.click(view, 'Inspect')
        app.text(view, 'Raw transaction:')
        app.text(view, T09_R_ADDRESS)
        app.text(view, 'Signed 0/1')
        app.click(view, 'Cancel')
        app.text(view, 'Pick an entry above to show the transaction here.')

        # Foreign chain: a SELF-CONSISTENT shell for another chain id (the
        # review fingerprint recomputed over the mutated identity) must still
        # fail the §3.1 network consistency check on open.
        scratch = app.root / 'scratch'
        scratch.mkdir(parents=True, exist_ok=True)
        foreign = scratch / 'foreign-chain.hacunsigned'
        shell = json.loads((fixtures / 't09-unsigned.hacunsigned').read_text())
        shell['chain_id'] = '1'
        digest = hashlib.sha256()
        digest.update(b'hacash-desktop/tx-review/v1')
        digest.update(b'\x00')
        digest.update(shell['profile'].encode())
        digest.update(b'\x00')
        digest.update(int(shell['chain_id']).to_bytes(4, 'big'))
        digest.update(bytes.fromhex(shell['genesis_hash']))
        tx = bytes.fromhex(shell['tx_hex'])
        digest.update(len(tx).to_bytes(4, 'big'))
        digest.update(tx)
        shell['review_id'] = digest.hexdigest()
        foreign.write_text(json.dumps(shell))
        app.open_tx_file(view, foreign)
        app.text(view, 'The chain ID inside the transaction does not match this machine. Rejected.')
        app.text(view, 'Pick an entry above to show the transaction here.')
        app.record(inspect={'wrong_order_cancelled': True, 'raw_hex_reviewed': True,
                            'foreign_chain_rejected': True})
    app.close_role('b')
    return {'review_surfaces': ['file', 'raw-hex', 'foreign-chain-rejected']}


def b_append_signature(app):
    # Section 6: B unlocks its vault, reviews the correct order, and appends
    # S's signature through the native full-semantics confirm window, then
    # exports the signed result through the native save picker.
    fixtures, meta = app.t09_provision()
    if not (app.root / 'transfer' / 'a1-unsigned.hacunsigned').exists():
        app.export_to_inbox(fixtures / 't09-unsigned.hacunsigned', 'a1-unsigned.hacunsigned')
    record = app.launch_role('b', offline=True)
    with app.role('b'):
        view = record['view']
        app.language(view, 'en-US')
        app.status(view, 'Locked')
        app.click(view, 'Unlock wallet')
        app.secret('Unlock wallet', T09_B_VAULT_PASSWORD)
        app.status(view, 'Unlocked')
        app.click(view, 'Transaction signing')
        unsigned_local = app.inbox_copy('a1-unsigned.hacunsigned', app.root / 'role-b' / 'incoming' / 'a1-unsigned.hacunsigned')
        app.open_tx_file(view, unsigned_local)
        app.text(view, T09_R_ADDRESS)
        app.text(view, '1.25 HAC')
        app.text(view, '0.001 HAC')
        app.text(view, 'Unsigned')
        app.text(view, 'This signature binds the fee.')
        app.choose_signing_account(view, 'S fixture')
        app.screenshot('single-b-review', OFFLINE)
        app.click(view, 'Append signature with S fixture')
        app.confirm_tx(view, accept=True)
        app.text(view, 'Signature appended and verified: exactly one new item.')
        app.text(view, 'Fully signed')
        app.text(view, 'Signed 1/1')
        # Export through the native save picker (§6.2.5 stage suffix).
        export_target = app.root / 'role-b' / 'scratch' / 'b1-signed.hacsigned'
        export_target.parent.mkdir(parents=True, exist_ok=True)
        app.click(view, 'Export signed transaction')
        app.choose_file('Save transaction file', export_target)
        app.text(view, 'The transaction file for this stage was exported.')
        assert export_target.is_file() and export_target.stat().st_size > 100
        inbox_file = app.export_to_inbox(export_target, 'b1-signed.hacsigned')
        app.record(signed={'sha256': app.digest(inbox_file), 'bytes': len(export_target.read_bytes())})
        app.screenshot('single-b-signed', OFFLINE)
    app.close_role('b')
    return {'signed_file': 'b1-signed.hacsigned'}


def b_export_signed(app):
    # Section 8 step 2 (detach media): B is closed — the transfer dir counts
    # as detached media. Verify the signed result against the pipeline
    # fixture (byte equality proves signing determinism end to end), parse
    # its public fields, and stop touching the inbox afterwards.
    fixtures, meta = app.t09_provision()
    inbox_file = app.root / 'transfer' / 'b1-signed.hacsigned'
    if not inbox_file.is_file():
        raise SectionPending('no b1-signed.hacsigned in the inbox; run --only b-append-signature first')
    exported = inbox_file.read_bytes()
    pipeline_signed = (fixtures / 't09-signed.hacsigned').read_bytes()
    bytes_equal = exported == pipeline_signed
    shell = json.loads(exported.decode())
    assert shell['stage'] == 'signed' and shell['draft_id'] is None, shell
    assert shell['tx_hex'] == meta['signed_tx_hex'], 'signed transaction bytes diverged'
    assert shell['profile'] == 'hac-v1' and shell['chain_id'] == '56832'
    assert inbox_file.is_file()
    after = sorted(path.name for path in (app.root / 'transfer').iterdir())
    app.record(detached_media={'sha256': app.digest(inbox_file), 'bytes_equal_pipeline_fixture': bytes_equal,
                               'files': after})
    return {'bytes_equal_pipeline_fixture': bytes_equal, 'files': after}


SECTIONS = {
    'single-a': [
        ('a-node-fixture', 'Fixture media + funded devkit chain seed (T02/T09)', a_node_fixture),
        ('a-watch-import', 'Import B public pack, enable embedded source, read balance (T03)', a_watch_import),
        ('a-draft-create', 'Create, save, restart, re-export single-signature draft (T04)', a_draft_create),
        ('a-return-and-broadcast', 'Verify signed result, broadcast on click, canonical confirm (T07/T08)', a_return_and_broadcast),
    ],
    'single-b': [
        ('b-namespace-gate', 'Loopback-only namespace gate and --offline launch (T00)', b_namespace_gate),
        ('b-inspect-file', 'Vault + S key, wrong-order cancel, raw hex, foreign-chain reject (T05)', b_inspect_file),
        ('b-append-signature', 'Unlock vault, confirm review, append signature (T06)', b_append_signature),
        ('b-export-signed', 'Verify detached media against the pipeline fixture (T06)', b_export_signed),
    ],
}


def run_sections(app, sections):
    summary = {}
    for name, description, function in sections:
        opened = set(app.roles)
        started = time.monotonic()
        try:
            evidence = function(app) or {}
            status = 'pass'
        except SectionPending as pending:
            evidence, status = {'reason': str(pending)}, 'pending'
        except Exception as error:
            evidence, status = {'error': f'{type(error).__name__}: {error}'}, 'fail'
        summary[name] = {'description': description, 'status': status,
                         'seconds': round(time.monotonic() - started, 1), **evidence}
        for role in list(app.roles):
            if role not in opened:
                app.close_role(role)
        app.record(sections=summary, mode=app.args.mode)
    return summary


def run_p1_section(args):
    description = 'P1 wallet acceptance delegated to wallet-linux.py unchanged'
    p1_root = args.output / 'p1'
    argv = ['wallet-linux.py', '--binary', str(args.binary), '--output', str(p1_root), '--node', args.node]
    if args.support:
        argv += ['--support', str(args.support)]
    saved = sys.argv
    sys.argv = argv
    try:
        P1.main()
    except Exception as error:
        return {'description': description, 'status': 'fail', 'seconds': None,
                'error': f'{type(error).__name__}: {error}', 'output': str(p1_root)}
    finally:
        sys.argv = saved
    report_path = p1_root / 'report.json'
    report = json.loads(report_path.read_text()) if report_path.is_file() else {}
    return {'description': description, 'status': 'pass', 'seconds': None,
            'output': str(p1_root), 'report': report}


def list_artifacts(root):
    return sorted(str(path.relative_to(root)) for path in root.rglob('*') if path.is_file())


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--mode', required=True, choices=['p1', *sorted(SECTIONS)])
    parser.add_argument('--binary', type=Path, required=True)
    parser.add_argument('--support', type=Path, help='Optional sysroot directory for Xvfb and xdotool if absent on PATH')
    parser.add_argument('--node', default='node', help='Node.js executable used only by the inspector')
    parser.add_argument('--test-node', type=Path, default=Path(os.environ.get('CARGO_TARGET_DIR', GUI.parent / 'target')) / 'debug/p2-test-node',
                        help='Devkit test node binary for the single-a fixture (T02)')
    parser.add_argument('--output', type=Path, required=True, help='New isolated output/workspace directory')
    parser.add_argument('--only', help='Comma-separated subset of sections (single-a/single-b only)')
    args = parser.parse_args()
    args.binary = args.binary.resolve()
    args.test_node = args.test_node.resolve()
    if args.support:
        args.support = args.support.resolve()
    if args.mode in NAMESPACED_MODES:
        assert [name for _, name in socket.if_nameindex()] == ['lo'], (
            'This mode needs a loopback-only namespace: '
            "unshare --user --map-root-user --net sh -c 'ip link set lo up && "
            'python3 desktop-gui/ui/wallet-p2-linux.py "$@"\' sh ...')
    assert not args.output.exists() or not any(args.output.iterdir()), 'Use an empty output directory'
    if args.only and args.mode == 'p1':
        parser.error('--only applies to single-a/single-b modes')
    started = time.monotonic()
    with contextlib.ExitStack() as cleanup:
        if args.mode == 'p1':
            root = args.output.resolve()
            root.mkdir(parents=True, exist_ok=True)
            summary = {'p1-regression': run_p1_section(args)}
        else:
            app = P2Harness(args, cleanup)
            sections = SECTIONS[args.mode]
            if args.only:
                wanted = {name.strip() for name in args.only.split(',')}
                sections = [entry for entry in sections if entry[0] in wanted]
            summary = run_sections(app, sections)
            app.record(mode=args.mode, test_node={'path': str(args.test_node), 'present': args.test_node.is_file()},
                       redaction=REDACTION, seconds=round(time.monotonic() - started, 1))
            root = app.root
        report = {'mode': args.mode, 'host': {'python': sys.version.split()[0],
                                              'network_interfaces': [name for _, name in socket.if_nameindex()]},
                  'sections': summary, 'artifacts': list_artifacts(root), 'redaction': REDACTION}
        (root / 'summary.json').write_text(json.dumps(report, ensure_ascii=False, indent=2) + '\n')
        print(json.dumps(report, ensure_ascii=False, indent=2))
    failed = [name for name, entry in summary.items() if entry['status'] == 'fail']
    if failed:
        print('Failing sections: ' + ', '.join(failed), file=sys.stderr)
        raise SystemExit(1)


if __name__ == '__main__':
    main()
