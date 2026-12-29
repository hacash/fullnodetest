//! T09 §8 steps 1–3: the single-signature (hac-v1) desktop pipeline end to
//! end, driven through the merged modules' public APIs only.
//!
//! Two variants per plan §8/§9 V12 and the T09 row:
//! 1. JSON shell files (`.hacunsigned` → `.hacsigned` via the §5.1 codec,
//!    bound draft ids, A-side import matching through the C2 core);
//! 2. raw TxBody hex (§5.3 `from_raw_hex` entry, unbound matching with the
//!    explicit-selection follow-up, raw export back to A).
//!
//! The machine split mirrors §8 exactly, in one process:
//! - A (online watch machine): devkit test chain via the embedded
//!   `desktop_tests::local_node` controller (funded genesis, real pool admission,
//!   fixture block production), watch store, journal + draft/export core
//!   (`commands_support`), the C2 import core (`commands::match_returned_tx`)
//!   and the `SubmitEngine` over a `TxGateway` adapter wrapping the
//!   pinned `NodeSource` adapter (the one-file adapter shape the command
//!   layer will install; type conversion only, no policy);
//! - B (offline signing machine): a synthetic vault with S's key, receipt
//!   store, and `signer` sessions through both §5.3 entries.
//!
//! What is NOT proven here (and said so): the native confirm WINDOW and the
//! native file pickers are OS surfaces — the §6.2.3 confirm decision enters
//! this pipeline as the already-made `ConfirmStep` value (the harness in
//! `ui/tests/wallet-p2-linux.py` clicks the real window), and file delivery
//! is modeled by plain directory writes ("removable media"). The negative
//! §8 step 2 file-swap case, foreign-chain rejection at both machines and
//! the missing-signature submit block run as dedicated tests below.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use field::{Address, Amount, Hash};
use zeroize::Zeroizing;

use super::commands_support as support;
use super::handoff::{self, Stage, TxShell};
use super::journal::{Evidence, TxStatus};
use super::node::{self as node_adapter, LocalNodeSource, NodeSource, SourceId};
use super::profile::ChainProfile;
use super::signer::{
    self, AuthContext, ConfirmStep, ExportPayload, ReceiptStore, SessionBook, SigningSession,
    TxSource, WINDOW_OFFLINE,
};
use super::submit::{
    self, BalanceState, LookupOutcome, PreflightOutcome, SubmitEngine, SubmitError, SubmitOptions,
    SubmitOutcomeKind, TxGateway, TxNodeError,
};
use crate::wallet::Error;
use crate::wallet::account::parse_import;
use crate::wallet::commands;
use crate::wallet::vault::{Record, Unlocked, Vault, WatchStore};
use desktop_tests::local_node::{DevkitFunding, LocalNode, Network};

// --- fixtures ----------------------------------------------------------------

const PASSWORD: &[u8] = b"t09-e2e-vault-passphrase";
/// Synthetic key seeds (fixed; §0 rule 5: synthetic accounts only). S is the
/// payer B controls; R and R2 are two different recipients for the file-swap
/// case.
const SEED_S: u8 = 0x53;
const SEED_R: u8 = 0x52;
const SEED_R2: u8 = 0x44;
const AMOUNT_ZHU: &str = "125000000"; // 1.25 HAC (§3.2 worked example)
const FEE_ZHU: &str = "100000"; // 0.001 HAC
const TIMEOUT: Duration = Duration::from_secs(5);
const GATEWAY_SOURCE_ID: &str = "devkit-e2e";

fn account(seed: u8) -> sys::Account {
    sys::Account::create_by_secret_key_value([seed; 32]).expect("seed account")
}

fn address_of(seed: u8) -> Address {
    Address::from(*account(seed).address())
}

fn readable(seed: u8) -> String {
    address_of(seed).to_readable()
}

/// Frozen synthetic address vectors (§0 rule 5: synthetic accounts only;
/// T01-style public vectors). The UI harness (ui/tests/wallet-p2-linux.py)
/// embeds the SAME constants, so a seed change fails loudly here first.
#[test]
fn synthetic_address_vectors_are_frozen() {
    assert_eq!(
        hex::encode(address_of(SEED_S).as_ref()),
        "00ff18d871c57e62ab4022c55b993075fecd7b32b7",
        "SEED_S address bytes"
    );
    assert_eq!(
        hex::encode(address_of(SEED_R).as_ref()),
        "009ca094c59d4dd4cf734b252e5ffad30060861fb7",
        "SEED_R address bytes"
    );
    assert_eq!(
        hex::encode(address_of(SEED_R2).as_ref()),
        "00cc1b07838e387deacd0e5232e1e8b49f4c29e484",
        "SEED_R2 address bytes"
    );
    // The readable spellings the harness and the watch store use (base58 of
    // the 21-byte 0x00-prefixed address, exactly the S vector above).
    assert_eq!(readable(SEED_S), "1QFq5DG7b21Nhfa12cpsGdrexVrnAL4wAr");
}

fn amount(text: &str) -> Amount {
    Amount::from(text).expect("exact decimal amount")
}

/// Host clock reading taken once per phase and injected everywhere (the
/// pipeline modules stay clock-free; the wall clock lives at the edges).
fn now_unix() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("clock after epoch")
        .as_secs()
}

/// The embedded devkit test chain (chain id 56832) over a fresh directory,
/// with the §3.2 worked-example genesis: S funded with 10 HAC.
struct DevkitChain {
    _dir: tempfile::TempDir,
    node: Arc<Mutex<LocalNode>>,
}

fn devkit_chain() -> DevkitChain {
    devkit_chain_with_funding(vec![DevkitFunding {
        address: address_of(SEED_S),
        amount_mei: 10,
    }])
}

fn devkit_chain_with_funding(funding: Vec<DevkitFunding>) -> DevkitChain {
    let dir = tempfile::tempdir().expect("tempdir");
    let mut node = LocalNode::with_network(dir.path().to_path_buf(), Network::DevKitTest);
    node.fund_devkit_accounts(funding);
    node.start();
    let node = Arc::new(Mutex::new(node));
    let deadline = std::time::Instant::now() + Duration::from_secs(30);
    loop {
        let status = node.lock().expect("node lock").snapshot();
        if status.node.lifecycle == desktop_tests::contract::NodeLifecycle::Running {
            break;
        }
        assert!(
            status.error.is_none(),
            "devkit node failed to start: {:?}",
            status.error
        );
        assert!(
            std::time::Instant::now() < deadline,
            "devkit node did not reach Running"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    DevkitChain { _dir: dir, node }
}

impl DevkitChain {
    fn balance(&self, seed: u8) -> Amount {
        self.node
            .lock()
            .expect("node lock")
            .balance(&address_of(seed))
            .expect("balance read")
            .amount
    }

    /// Mint one canonical fixture block (T02 tooling; never in the app).
    fn produce_block(&self) -> (u64, Hash) {
        self.node
            .lock()
            .expect("node lock")
            .produce_devkit_block()
            .expect("fixture block")
    }

    fn shutdown(self) {
        self.node
            .lock()
            .expect("node lock")
            .shutdown()
            .expect("clean shutdown");
    }
}

/// The one-file gateway adapter over the pinned `NodeSource` contract
/// (submit.rs layering note): pure type conversion between the node
/// adapter's stamped reports and the engine's local mirror, plus a submit
/// call counter for the zero-side-effect assertions. The engine never sees
/// node pool internals; "broadcast" is never invented here.
struct DevkitGateway {
    source: LocalNodeSource,
    read_time: u64,
    submits: AtomicUsize,
}

fn map_node_error(error: node_adapter::TxNodeError) -> TxNodeError {
    match error {
        node_adapter::TxNodeError::NotRunning => {
            TxNodeError::Unavailable("embedded node not running".to_owned())
        }
        node_adapter::TxNodeError::ChainMismatch { .. } => {
            TxNodeError::InvalidResponse("chain identity mismatch".to_owned())
        }
        node_adapter::TxNodeError::Unavailable { class } => {
            TxNodeError::Unavailable(class.unwrap_or("unavailable").to_owned())
        }
        node_adapter::TxNodeError::InvalidInput(what) => {
            TxNodeError::InvalidResponse(what.to_owned())
        }
    }
}

impl TxGateway for DevkitGateway {
    fn source_id(&self) -> &str {
        GATEWAY_SOURCE_ID
    }

    fn snapshot(&self) -> std::result::Result<submit::SourceSnapshot, TxNodeError> {
        let snap = NodeSource::snapshot(&self.source, TIMEOUT).map_err(map_node_error)?;
        Ok(submit::SourceSnapshot {
            source_id: self.source_id().to_owned(),
            generation: snap.stamp.generation,
            chain_id: snap.stamp.chain_id,
            genesis_hash: snap.stamp.genesis_hash.into_array(),
            tip_height: snap.tip_height,
            tip_hash: hex::encode(snap.tip_hash.as_ref()),
            tip_time: snap.tip_time,
            synced: snap.synced,
        })
    }

    fn balance(&self, address: &str) -> std::result::Result<submit::BalanceReport, TxNodeError> {
        let addr = Address::from_readable(address, sdk::mainnet_address_policy().context())
            .map_err(|_| TxNodeError::InvalidResponse("balance address".to_owned()))?;
        let report = NodeSource::balance(&self.source, &addr, self.read_time, TIMEOUT)
            .map_err(map_node_error)?;
        let amount_zhu = report
            .amount
            .to_zhu_u128_exact()
            .map_err(|_| TxNodeError::InvalidResponse("amount beyond zhu range".to_owned()))?;
        Ok(submit::BalanceReport {
            address: address.to_owned(),
            amount_zhu,
            // The embedded read covers the address at a canonical head, so an
            // exact zero is a proven zero (§4.2: only then may zero display).
            state: if report.amount.is_positive() {
                BalanceState::Value
            } else {
                BalanceState::Zero
            },
            height: Some(report.covering_height),
        })
    }

    fn fee_quote(&self, signed_size: usize) -> std::result::Result<submit::FeeQuote, TxNodeError> {
        let quote =
            NodeSource::fee_quote(&self.source, signed_size, TIMEOUT).map_err(map_node_error)?;
        // The floor is a purity rate (shuo per billing byte); the engine's
        // contract wants the total floor for THIS signed size, floored into
        // zhu (1 zhu = 1e8 shuo). Floored, never rounded up: an estimate may
        // understate, it may not invent a higher floor (§4.2).
        let floor_shuo = u128::from(quote.floor_fee_purity).saturating_mul(signed_size as u128);
        Ok(submit::FeeQuote {
            floor_zhu: Some(floor_shuo / 100_000_000),
            suggested_zhu: None,
            unit: "zhu".to_owned(),
            applicable_height: Some(quote.applicable_height),
        })
    }

    fn preflight(
        &self,
        signed: &[u8],
    ) -> std::result::Result<submit::PreflightReport, TxNodeError> {
        let report =
            NodeSource::preflight(&self.source, signed, TIMEOUT).map_err(map_node_error)?;
        Ok(submit::PreflightReport {
            // The embedded node runs in this process: the bytes never leave
            // (§7.1 远程预演 consent applies to remote endpoints only).
            local_only: true,
            outcome: if report.applied {
                PreflightOutcome::Accepted
            } else {
                match report.rejection {
                    Some(class) => PreflightOutcome::Rejected {
                        classification: class.to_owned(),
                    },
                    None => PreflightOutcome::Unsupported,
                }
            },
            base_height: Some(report.base_head_height),
        })
    }

    fn submit(&self, signed: &[u8]) -> std::result::Result<submit::SubmitOutcome, TxNodeError> {
        self.submits.fetch_add(1, Ordering::SeqCst);
        match NodeSource::submit(&self.source, signed, TIMEOUT).map_err(map_node_error)? {
            node_adapter::SubmitOutcome::Accepted { relay } => {
                Ok(submit::SubmitOutcome::Accepted {
                    relay: relay.then(|| "in_process_pool".to_owned()),
                })
            }
            node_adapter::SubmitOutcome::KnownDuplicate => {
                Ok(submit::SubmitOutcome::KnownDuplicate)
            }
            node_adapter::SubmitOutcome::Rejected { reason } => {
                Ok(submit::SubmitOutcome::Rejected {
                    // The rejection family name travels as the reason string.
                    reason: format!("{reason:?}"),
                })
            }
            // Ambiguous node answers stay unknown (§4.2 结果未知).
            node_adapter::SubmitOutcome::Unknown => Ok(submit::SubmitOutcome::Unknown),
        }
    }

    fn lookup(&self, tx_id: &str) -> std::result::Result<submit::LookupReport, TxNodeError> {
        let raw = hex::decode(tx_id)
            .ok()
            .and_then(|bytes| <[u8; 32]>::try_from(bytes).ok())
            .ok_or_else(|| TxNodeError::InvalidResponse("lookup hash".to_owned()))?;
        let report =
            NodeSource::lookup(&self.source, &Hash::from(raw), TIMEOUT).map_err(map_node_error)?;
        Ok(match report {
            node_adapter::LookupReport::InPool { .. } => submit::LookupReport::InPool,
            node_adapter::LookupReport::Confirmed {
                stable,
                height,
                block_hash,
                head_height,
                ..
            } => submit::LookupReport::Confirmed {
                stable,
                height,
                block_hash: block_hash.to_string(),
                head_height,
            },
            node_adapter::LookupReport::NotSeen { checked_height, .. } => {
                submit::LookupReport::NotSeen {
                    checked_height: Some(checked_height),
                }
            }
            node_adapter::LookupReport::Unavailable { reason, .. } => {
                submit::LookupReport::Unavailable {
                    reason: format!("{reason:?}"),
                }
            }
        })
    }
}

fn gateway(chain: &DevkitChain) -> DevkitGateway {
    DevkitGateway {
        source: LocalNodeSource::new(SourceId(7), Arc::clone(&chain.node)),
        read_time: now_unix(),
        submits: AtomicUsize::new(0),
    }
}

/// B machine: a synthetic vault holding S's key plus its receipt store
/// (§5.2.4 receipts power the duplicate-signing hint on re-import).
struct BMachine {
    unlocked: Unlocked,
    receipts: ReceiptStore,
    s_address: String,
    _dir: tempfile::TempDir,
}

fn b_machine() -> BMachine {
    let dir = tempfile::tempdir().expect("tempdir");
    let vault = Vault::new(dir.path().join("wallet"));
    let mut unlocked = vault.create(PASSWORD).expect("vault creates");
    let imported = parse_import(&Zeroizing::new(hex::encode([SEED_S; 32]))).expect("key");
    vault
        .add(
            &mut unlocked,
            Record::from_import(&imported, "S".to_owned()).expect("valid record"),
        )
        .expect("signing account added");
    let receipts = ReceiptStore::new(&dir.path().join("receipts-root"));
    BMachine {
        unlocked,
        receipts,
        s_address: readable(SEED_S),
        _dir: dir,
    }
}

/// A machine state: watch store + wallet data dir (journal + confirm index
/// live under it, exactly like the app's app_data_dir) and the transfer
/// directory modeling removable media.
struct AMachine {
    data_dir: PathBuf,
    transfer: PathBuf,
    watch: WatchStore,
    _root: tempfile::TempDir,
}

fn a_machine() -> AMachine {
    let root = tempfile::tempdir().expect("tempdir");
    let data_dir = root.path().join("a-wallet");
    std::fs::create_dir_all(&data_dir).expect("data dir");
    let transfer = root.path().join("transfer");
    std::fs::create_dir_all(&transfer).expect("transfer dir");
    let watch = WatchStore::new(root.path().join("watch-wallet"));
    watch
        .add(&readable(SEED_S), "S (public only)".to_owned())
        .expect("watch added");
    AMachine {
        data_dir,
        transfer,
        watch,
        _root: root,
    }
}

impl AMachine {
    fn draft(
        &self,
        recipient: &Address,
        amount_zhu: &str,
        fee_zhu: &str,
        now: u64,
    ) -> support::DraftCreated {
        let accounts = self.watch.accounts().expect("watch accounts");
        let params = support::DraftParams {
            profile: None,
            fee_payer: None,
            account_id: None,
            address: readable(SEED_S),
            recipient: recipient.to_readable(),
            amount_zhu: amount_zhu.to_owned(),
            fee_zhu: fee_zhu.to_owned(),
            timestamp_sec: None,
        };
        support::draft_create(&accounts, &params, &self.data_dir, now).expect("draft creates")
    }

    fn export(&self, draft_id: &str, file_name: &str, now: u64) -> PathBuf {
        let path = self.transfer.join(file_name);
        support::tx_export(&self.data_dir, draft_id, &path, now).expect("export publishes");
        path
    }
}

fn known_profiles(name: &str) -> bool {
    name == "hac-v1" || name == "hac-sponsored-v1"
}

fn profile() -> ChainProfile {
    ChainProfile::devkit_test()
}

/// Read one exported shell document back (media → B / media → A).
fn read_shell(path: &Path) -> TxShell {
    let bytes = std::fs::read(path).expect("handoff file readable");
    handoff::parse_shell_bytes(&bytes, &known_profiles).expect("shell parses")
}

/// Import a shell document through the C2 core (A side).
fn import_shell(
    engine: &SubmitEngine,
    shell: TxShell,
    chosen: Option<[u8; 16]>,
    now: u64,
) -> std::result::Result<commands::ImportDecision, Error> {
    let tx_bytes = shell.tx_bytes.clone();
    commands::match_returned_tx(
        engine.journal(),
        &profile(),
        &commands::ReturnedTx {
            tx_bytes,
            shell: Some(shell),
        },
        chosen,
        now,
    )
}

/// B opens one signing session from a shell document file (§6.2.1 single
/// import read; the session id is caller randomness as in the command layer).
fn b_open_file(b: &BMachine, document: &[u8], id: [u8; 16], now: u64) -> SigningSession {
    signer::open_session(
        TxSource::File(document.to_vec()),
        profile(),
        now,
        0,
        id,
        &b.receipts,
    )
    .expect("session opens")
}

/// B authorizes + confirms + appends with S (phases 1–3 of §6.2; the native
/// window's decision enters as `step` — the real window is harness-proven).
fn b_append(
    b: &BMachine,
    session: &mut SigningSession,
    step: ConfirmStep,
    now: u64,
) -> std::result::Result<signer::AppendOutcome, Error> {
    let mut pending = None;
    signer::authorize_append(
        &mut pending,
        session,
        &b.unlocked,
        &b.s_address,
        AuthContext {
            now_unix: now,
            generation: 0,
            window: WINDOW_OFFLINE,
        },
        [0x71; 32],
    )
    .expect("authorize succeeds");
    let auth = pending.expect("token stored");
    signer::append_signature(session, auth, &b.unlocked, now, 0, step, &b.receipts)
}

/// B publishes the live session result into the transfer dir (media handoff).
/// The suffix follows the live stage (§6.2.5); the payload follows the entry
/// kind (bound shells re-serialize as §5.1 documents, raw sessions stay raw).
fn b_export(session: &mut SigningSession, base: &Path) -> PathBuf {
    let (payload, suffix) = session.export_payload().expect("export payload");
    let path = base.with_extension(suffix.trim_start_matches('.'));
    let bytes = match payload {
        ExportPayload::Shell(bytes) => bytes,
        ExportPayload::RawHex(text) => text.into_bytes(),
    };
    signer::publish_export(&path, &bytes).expect("export published");
    path
}

// --- variant 1: bound JSON shell files ----------------------------------------

/// §8 steps 1–3, JSON variant: A drafts 1.25 HAC S→R (fee 0.001) from the
/// watch record only, exports a bound `.hacunsigned`; B independently
/// reviews, confirms and signs into a `.hacsigned`; A re-parses and matches
/// the original draft, submits once through the real node pool admission,
/// produces canonical blocks and rechecks to Confirmed(3); the §3.2 balances
/// hold exactly; a restart re-verifies without resending.
#[test]
fn json_file_pipeline_confirms_with_canonical_balances_and_restart_recovery() {
    let now = now_unix();
    let chain = devkit_chain();
    let gw = gateway(&chain);
    let a = a_machine();
    let b = b_machine();

    // --- A: drafts from observed records only (§8 step 2, T04 core) ---------
    // Order 1 is the §3.2 worked example (S → R); order 2 is a second,
    // smaller payment (S → R2) used for the restart-recovery leg below.
    let created = a.draft(&address_of(SEED_R), AMOUNT_ZHU, FEE_ZHU, now);
    assert_eq!(created.chain_id, "56832");
    assert!(created.balance_unverified, "no balance cache plumbed yet");
    let draft_id = created.draft_id.clone();
    let d2 = a.draft(&address_of(SEED_R2), "50000000", FEE_ZHU, now);

    // Save → restart (nothing survives but the journal on disk) → re-select
    // the original → export. The re-export is byte-stable and does not move
    // time or the transaction (§5.2.1).
    let unsigned_path = a.export(&draft_id, "order1.hacunsigned", now);
    let unsigned_path2 = a.export(&draft_id, "order1-reexport.hacunsigned", now);
    let first = std::fs::read(&unsigned_path).expect("first export");
    let second = std::fs::read(&unsigned_path2).expect("re-export");
    assert_eq!(first, second, "re-export is byte-stable");
    let shell = read_shell(&unsigned_path);
    assert_eq!(shell.stage, Stage::Unsigned);
    assert_eq!(
        shell.draft_id.as_ref().map(hex::encode),
        Some(draft_id.clone()),
        "the exported shell stays bound to the original draft"
    );
    assert_eq!(hex::encode(&shell.tx_bytes), created.unsigned_hex);
    // The journal advanced exactly once (Draft → AwaitingSignature).
    {
        let probe = SubmitEngine::open(&a.data_dir).expect("engine opens");
        let record = probe.journal().get(&draft_id).expect("record");
        assert_eq!(record.status, TxStatus::AwaitingSignature);
        assert_eq!(record.history.len(), 1);
        assert_eq!(record.history[0].evidence, Evidence::FileExported);
    }
    let d2_unsigned_path = a.export(&d2.draft_id, "order2.hacunsigned", now);

    // --- B: independent offline review (§6.1 fields, T05/T06 core) ----------
    let mut session = b_open_file(&b, &first, [0xB1; 16], now);
    {
        let outcome = session.inspect_outcome();
        let report = &outcome.report;
        assert_eq!(report.payer, readable(SEED_S));
        assert_eq!(report.recipient, readable(SEED_R));
        assert_eq!(
            report.fee_payer,
            readable(SEED_S),
            "hac-v1 pays its own fee"
        );
        assert_eq!(report.amount_zhu, AMOUNT_ZHU);
        assert_eq!(report.fee_zhu, FEE_ZHU);
        assert_eq!(report.stage, "unsigned");
        assert!(report.covers_fee, "the single main signature binds the fee");
        assert_eq!(report.signatures_done.len(), 0);
        assert_eq!(report.signatures_missing, vec![readable(SEED_S)]);
        assert!(
            report.warnings.is_empty(),
            "bound file: {:?}",
            report.warnings
        );
        assert_eq!(outcome.unsigned_hex, created.unsigned_hex);
        assert_eq!(outcome.review_id, created.review_id);
    }

    // --- B: confirm + append (§6.2 native decision modeled as Confirmed) ----
    let outcome = b_append(&b, &mut session, ConfirmStep::Confirmed, now).expect("append");
    assert_eq!(outcome.signatures_done, 1);
    assert_eq!(outcome.signatures_missing, 0);
    assert_eq!(outcome.stage, Stage::Signed);
    assert_eq!(session.stage(), Stage::Signed);

    // --- B: export the signed result to the media dir ------------------------
    let signed_path = b_export(&mut session, &a.transfer.join("order1"));
    assert!(signed_path.to_string_lossy().ends_with(".hacsigned"));
    let signed_shell = read_shell(&signed_path);
    assert_eq!(signed_shell.stage, Stage::Signed);
    assert_eq!(
        signed_shell.draft_id.as_ref().map(hex::encode),
        Some(draft_id.clone())
    );
    let signed_tx_len = signed_shell.tx_bytes.len();
    assert_eq!(b.receipts.line_count().expect("receipts"), 1);

    // --- A: re-parse, verify, match the original draft (§5.2.2, C2 core) ----
    let engine = SubmitEngine::open(&a.data_dir).expect("engine opens");
    let decision = import_shell(&engine, signed_shell.clone(), None, now).expect("import matches");
    let record = match decision {
        commands::ImportDecision::Applied { record, unbound } => {
            assert!(!unbound);
            record
        }
        other => panic!("expected Applied, got {other:?}"),
    };
    assert_eq!(record.draft_id, draft_id);
    assert_eq!(record.status, TxStatus::ReadyToBroadcast);
    // Repeat import is idempotent (重复导入只定位已有记录).
    let again = import_shell(&engine, signed_shell, None, now).expect("repeat import");
    assert!(matches!(again, commands::ImportDecision::Idempotent { .. }));

    // --- A: submit once through the real pool (§7.1; user click modeled) -----
    let snapshot = gw.snapshot().expect("source snapshot");
    assert!(snapshot.synced);
    let prepared = engine
        .prepare(
            &draft_id,
            &snapshot,
            &gw,
            now,
            &SubmitOptions {
                preflight_ack: true,
            },
        )
        .expect("prepare arms the send");
    assert_eq!(prepared.tx_id, record.tx_id);
    assert_eq!(
        prepared.signed_len, signed_tx_len,
        "the armed send carries the actual signed bytes"
    );
    let sent = engine.send(&draft_id, &gw, now).expect("send accepted");
    assert_eq!(sent.kind, SubmitOutcomeKind::Accepted);
    assert_eq!(
        engine.journal().get(&draft_id).expect("record").status,
        TxStatus::Submitted
    );
    assert_eq!(gw.submits.load(Ordering::SeqCst), 1, "exactly one POST");

    // Pending in the pool before any block (§7.1 已提交 → 查池 → 待确认).
    match engine
        .recheck(&draft_id, &gw, now)
        .expect("pool recheck")
        .outcome
    {
        LookupOutcome::Pool => {}
        other => panic!("expected pool sighting, got {other:?}"),
    }

    // --- canonical block + confirmations 1 → 3 (§8 step 3) -------------------
    let (height, block_hash) = chain.produce_block();
    let confirmed = engine
        .recheck(&draft_id, &gw, now)
        .expect("confirm recheck");
    match confirmed.outcome {
        LookupOutcome::Confirmed {
            height: h,
            block_hash: ref inclusion,
            confirmations,
            ..
        } => {
            assert_eq!(h, height);
            assert_eq!(inclusion, &block_hash.to_string());
            assert_eq!(confirmations, 1);
        }
        other => panic!("expected canonical confirmation, got {other:?}"),
    }
    assert_eq!(
        engine.journal().get(&draft_id).expect("record").status,
        TxStatus::Confirmed
    );
    chain.produce_block();
    chain.produce_block();
    let stable = engine.recheck(&draft_id, &gw, now).expect("stable recheck");
    match stable.outcome {
        LookupOutcome::Confirmed {
            confirmations,
            height: h,
            ..
        } => assert_eq!((h, confirmations), (height, 3), "tip - inclusion + 1"),
        other => panic!("expected confirmed(3), got {other:?}"),
    }

    // --- §3.2 worked-example balances ----------------------------------------
    assert_eq!(
        chain.balance(SEED_S),
        amount("8.749"),
        "S paid 1.25 + 0.001"
    );
    assert_eq!(
        chain.balance(SEED_R),
        amount("1.25"),
        "R received exactly the transferred amount"
    );

    // --- restart: recover rechecks, never resends (§7.1 重启先回查) ----------
    // Order 2 is signed and imported so a SECOND record exists; then prepare
    // arms its send and the process "crashes" before the send: a Submitting
    // record with the attempt bytes already on disk, no gateway call made.
    let d2_document = std::fs::read(&d2_unsigned_path).expect("order 2 file");
    let mut d2_session = b_open_file(&b, &d2_document, [0xB2; 16], now);
    b_append(&b, &mut d2_session, ConfirmStep::Confirmed, now).expect("order 2 append");
    let d2_signed = read_shell(&b_export(&mut d2_session, &a.transfer.join("order2")));
    import_shell(&engine, d2_signed, None, now).expect("order 2 import");
    let d2_snapshot = gw.snapshot().expect("snapshot");
    engine
        .prepare(
            &d2.draft_id,
            &d2_snapshot,
            &gw,
            now,
            &SubmitOptions::default(),
        )
        .expect("order 2 prepared");
    let attempts_before = engine
        .journal()
        .get(&d2.draft_id)
        .expect("record")
        .attempts
        .len();
    assert_eq!(attempts_before, 1, "the prepare attempt row is on disk");
    drop(engine); // crash: nothing after prepare

    let restarted = SubmitEngine::open(&a.data_dir).expect("engine reopens");
    let recoveries = restarted.recover(&gw, now).expect("recover");
    assert_eq!(recoveries.len(), 1, "only order 2 needed recovery");
    let recovery = &recoveries[0];
    assert_eq!(recovery.draft_id, d2.draft_id);
    assert_eq!(recovery.before, TxStatus::Submitting);
    assert_eq!(recovery.after, TxStatus::Unknown, "not seen → 结果未知");
    let d2_record = restarted.journal().get(&d2.draft_id).expect("record");
    assert_eq!(d2_record.attempts.len(), attempts_before, "no new attempt");
    assert_eq!(
        d2_record.history.last().expect("history").evidence,
        Evidence::RestartRecovery
    );
    assert_eq!(
        gw.submits.load(Ordering::SeqCst),
        1,
        "restart recovery never resends"
    );
    // The confirmed draft survives the restart and re-verifies its original
    // block (§8 step 3: A 重启复查).
    let rechecked = restarted
        .recheck(&draft_id, &gw, now)
        .expect("restart recheck");
    match rechecked.outcome {
        LookupOutcome::Confirmed {
            height: h,
            block_hash: ref inclusion,
            ..
        } => {
            assert_eq!(h, height);
            assert_eq!(inclusion, &block_hash.to_string());
        }
        other => panic!("expected the original confirmation, got {other:?}"),
    }
    assert_eq!(chain.balance(SEED_S), amount("8.749"));
    assert_eq!(
        restarted.journal().get(&draft_id).expect("record").status,
        TxStatus::Confirmed
    );

    chain.shutdown();
}

// --- variant 2: raw TxBody hex (§5.3) ------------------------------------------

/// Same §8 pipeline over the raw entry: B receives the bare transaction hex
/// (no shell, no draft id, `raw_hex_unbound` warning), signs, and returns raw
/// hex; A imports through the unbound path. With two identical local drafts
/// the bare match cannot auto-apply: it demands the user's explicit selection
/// and re-verifies the chosen record end to end.
#[test]
fn raw_hex_pipeline_with_unbound_matching_and_explicit_selection() {
    let now = now_unix();
    let chain = devkit_chain();
    let gw = gateway(&chain);
    let a = a_machine();
    let b = b_machine();

    // Two drafts with IDENTICAL payment bytes: the unbound return cannot be
    // auto-matched and must offer the explicit §5.3 selection.
    let d1 = a.draft(&address_of(SEED_R), AMOUNT_ZHU, FEE_ZHU, now);
    let d2 = a.draft(&address_of(SEED_R), AMOUNT_ZHU, FEE_ZHU, now);
    assert_ne!(d1.draft_id, d2.draft_id);
    assert_eq!(d1.unsigned_hex, d2.unsigned_hex, "same intent, same bytes");
    a.export(&d1.draft_id, "raw1.hacunsigned", now);
    a.export(&d2.draft_id, "raw2.hacunsigned", now);

    // A hands over the raw TxBody hex INSTEAD of the file (media note only).
    let unsigned_bytes = hex::decode(&d1.unsigned_hex).expect("unsigned hex");
    let raw_hex = hex::encode(&unsigned_bytes);

    // --- B: raw entry (§5.3: unbound, in-body chain id + local config only) --
    let mut session = signer::open_session(
        TxSource::RawHex(raw_hex.clone()),
        profile(),
        now,
        0,
        [0xB3; 16],
        &b.receipts,
    )
    .expect("raw session opens");
    {
        let report = &session.inspect_outcome().report;
        assert!(
            report.warnings.contains(&"raw_hex_unbound".to_owned()),
            "raw input must warn unbound: {:?}",
            report.warnings
        );
        assert_eq!(report.recipient, readable(SEED_R));
        assert_eq!(report.signatures_missing, vec![readable(SEED_S)]);
    }
    b_append(&b, &mut session, ConfirmStep::Confirmed, now).expect("raw append");
    assert_eq!(session.stage(), Stage::Signed);

    // Raw in → raw out (§5.3 纯裸输入默认输出裸交易体), `.hachex` suffix.
    let (payload, suffix) = session.export_payload().expect("raw export");
    assert_eq!(suffix, ".hachex");
    let signed_hex = match payload {
        ExportPayload::RawHex(text) => text,
        ExportPayload::Shell(_) => panic!("raw sessions export raw hex"),
    };
    let signed_bytes = hex::decode(&signed_hex).expect("signed hex");

    // --- A: unbound import → explicit selection required ---------------------
    let engine = SubmitEngine::open(&a.data_dir).expect("engine opens");
    let unbound = commands::ReturnedTx {
        tx_bytes: signed_bytes.clone(),
        shell: None,
    };
    let decision = commands::match_returned_tx(engine.journal(), &profile(), &unbound, None, now)
        .expect("bare match answers");
    match decision {
        commands::ImportDecision::SelectionRequired { candidates } => {
            let ids: Vec<String> = candidates.iter().map(|r| r.draft_id.clone()).collect();
            assert_eq!(ids.len(), 2);
            assert!(ids.contains(&d1.draft_id) && ids.contains(&d2.draft_id));
        }
        other => panic!("expected explicit selection, got {other:?}"),
    }

    // The user picks d1; every field is re-verified on the bound path.
    let mut chosen_id = [0u8; 16];
    chosen_id.copy_from_slice(&hex::decode(&d1.draft_id).expect("draft id hex"));
    let decision =
        commands::match_returned_tx(engine.journal(), &profile(), &unbound, Some(chosen_id), now)
            .expect("chosen import");
    match decision {
        commands::ImportDecision::Applied { record, unbound } => {
            assert!(unbound, "raw import reports the unbound spelling");
            assert_eq!(record.draft_id, d1.draft_id);
            assert_eq!(record.status, TxStatus::ReadyToBroadcast);
        }
        other => panic!("expected Applied, got {other:?}"),
    }
    // The un-chosen draft stays untouched at AwaitingSignature.
    assert_eq!(
        engine.journal().get(&d2.draft_id).expect("record").status,
        TxStatus::AwaitingSignature
    );

    // --- A: submit + canonical confirmation (same expectations) -------------
    let snapshot = gw.snapshot().expect("snapshot");
    engine
        .prepare(&d1.draft_id, &snapshot, &gw, now, &SubmitOptions::default())
        .expect("prepare");
    let sent = engine.send(&d1.draft_id, &gw, now).expect("send");
    assert_eq!(sent.kind, SubmitOutcomeKind::Accepted);
    let (height, block_hash) = chain.produce_block();
    let confirmed = engine.recheck(&d1.draft_id, &gw, now).expect("recheck");
    match confirmed.outcome {
        LookupOutcome::Confirmed {
            height: h,
            block_hash: ref inclusion,
            ..
        } => {
            assert_eq!(h, height);
            assert_eq!(inclusion, &block_hash.to_string());
        }
        other => panic!("expected confirmation, got {other:?}"),
    }
    chain.produce_block();
    chain.produce_block();
    let stable = engine
        .recheck(&d1.draft_id, &gw, now)
        .expect("stable recheck");
    match stable.outcome {
        LookupOutcome::Confirmed { confirmations, .. } => assert_eq!(confirmations, 3),
        other => panic!("expected confirmed(3), got {other:?}"),
    }
    assert_eq!(chain.balance(SEED_S), amount("8.749"));
    assert_eq!(chain.balance(SEED_R), amount("1.25"));
    // Re-importing the same raw signed hex after confirmation stays idempotent.
    let again =
        commands::match_returned_tx(engine.journal(), &profile(), &unbound, Some(chosen_id), now)
            .expect("repeat raw import");
    assert!(matches!(again, commands::ImportDecision::Idempotent { .. }));
    assert_eq!(gw.submits.load(Ordering::SeqCst), 1);

    chain.shutdown();
}

// --- negative §8 step 2 cases ---------------------------------------------------

/// 拿错订单: B holds two different orders, opens the WRONG one, authorizes,
/// then cancels in the confirm step. No signature file may exist, no receipt
/// may be recorded, the session stays unsigned, and only then is the correct
/// order signed, exported and matched back by A.
#[test]
fn wrong_recipient_order_swap_cancels_without_signature() {
    let now = now_unix();
    let a = a_machine();
    let b = b_machine();

    // Two orders, two different recipients, both exported to the media dir.
    let r1 = a.draft(&address_of(SEED_R), AMOUNT_ZHU, FEE_ZHU, now);
    let r2 = a.draft(&address_of(SEED_R2), "30000000", FEE_ZHU, now);
    let p1 = a.export(&r1.draft_id, "order-r1.hacunsigned", now);
    let p2 = a.export(&r2.draft_id, "order-r2.hacunsigned", now);
    let doc1 = std::fs::read(&p1).expect("order 1 file");
    let doc2 = std::fs::read(&p2).expect("order 2 file");
    assert_ne!(doc1, doc2);

    // B picks up order 1 (the WRONG one for the intended payment to R2).
    let mut wrong = b_open_file(&b, &doc1, [0xB4; 16], now);
    assert_eq!(wrong.inspect_outcome().report.recipient, readable(SEED_R));
    // B authorizes, then CANCELS in the native confirm window (§6.2.4: the
    // token is consumed and nothing is produced).
    let error = b_append(&b, &mut wrong, ConfirmStep::Cancelled, now)
        .expect_err("cancelled append must fail");
    assert_eq!(error, Error::Cancelled);
    assert_eq!(wrong.stage(), Stage::Unsigned, "no signature was produced");
    assert_eq!(
        wrong.inspect_outcome().report.signatures_done.len(),
        0,
        "the review snapshot is unchanged"
    );
    assert_eq!(
        b.receipts.line_count().expect("receipts"),
        0,
        "no signing receipt"
    );

    // The token cannot be reused: a fresh authorize followed by another
    // cancel still produces nothing.
    let mut pending = None;
    signer::authorize_append(
        &mut pending,
        &wrong,
        &b.unlocked,
        &b.s_address,
        AuthContext {
            now_unix: now,
            generation: 0,
            window: WINDOW_OFFLINE,
        },
        [0x72; 32],
    )
    .expect("fresh authorize for the cancel probe");
    let error = signer::append_signature(
        &mut wrong,
        pending.expect("token"),
        &b.unlocked,
        now,
        0,
        ConfirmStep::Cancelled,
        &b.receipts,
    )
    .expect_err("cancel again");
    assert_eq!(error, Error::Cancelled);
    assert_eq!(b.receipts.line_count().expect("receipts"), 0);

    // No signed file for order 1 exists anywhere in the media dir.
    let signed_files: Vec<String> = std::fs::read_dir(&a.transfer)
        .expect("media dir")
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".hacsigned") || name.ends_with(".hachex"))
        .collect();
    assert!(
        signed_files.is_empty(),
        "no signature file: {signed_files:?}"
    );

    // B now signs the CORRECT order (R2) and exports it.
    let mut right = b_open_file(&b, &doc2, [0xB5; 16], now);
    assert_eq!(right.inspect_outcome().report.recipient, readable(SEED_R2));
    b_append(&b, &mut right, ConfirmStep::Confirmed, now).expect("correct append");
    let signed_path = b_export(&mut right, &a.transfer.join("order-r2"));
    assert!(signed_path.to_string_lossy().ends_with(".hacsigned"));
    let shell = read_shell(&signed_path);
    assert_eq!(shell.stage, Stage::Signed);

    // A matches the correct file back to its own draft (the wrong-order file
    // was never produced, so no wrong signature can ever arrive).
    let engine = SubmitEngine::open(&a.data_dir).expect("engine opens");
    let decision = import_shell(&engine, shell, None, now).expect("correct import");
    match decision {
        commands::ImportDecision::Applied { record, .. } => {
            assert_eq!(record.draft_id, r2.draft_id);
            assert_eq!(record.status, TxStatus::ReadyToBroadcast);
        }
        other => panic!("expected Applied, got {other:?}"),
    }
    // Order 1 remains AwaitingSignature — its signer never signed.
    assert_eq!(
        engine.journal().get(&r1.draft_id).expect("record").status,
        TxStatus::AwaitingSignature
    );
}

/// A foreign-chain file is rejected at BOTH machines: a shell whose network
/// declaration disagrees with the local frozen profile fails the session
/// open on B and the shell identity check on A; a transaction whose in-body
/// chain guard targets another chain fails the independent review; an
/// unknown profile name fails the strict parse outright. No rejection ever
/// creates a journal record.
#[test]
fn foreign_chain_file_rejected_at_both_machines() {
    let now = now_unix();
    let a = a_machine();
    let b = b_machine();

    // A local draft provides the honest baseline bytes.
    let created = a.draft(&address_of(SEED_R), AMOUNT_ZHU, FEE_ZHU, now);
    let unsigned = hex::decode(&created.unsigned_hex).expect("unsigned bytes");

    // (1) Same bytes, WRONG genesis declaration in the shell: B must reject
    // the network mismatch before any review (§3.1 consistency check).
    let wrong_genesis = TxShell {
        profile: "hac-v1".to_owned(),
        stage: Stage::Unsigned,
        chain_id: 56_832,
        genesis_hash: [0x5A; 32],
        draft_id: None,
        tx_bytes: unsigned.clone(),
    }
    .to_shell_bytes()
    .expect("shell serializes");
    let error = signer::open_session(
        TxSource::File(wrong_genesis.clone()),
        profile(),
        now,
        0,
        [0xB6; 16],
        &b.receipts,
    )
    .expect_err("foreign genesis must reject");
    assert_eq!(error, Error::ChainMismatch);
    // A's import path rejects the same declaration (§5.2.2 shell identity).
    let engine = SubmitEngine::open(&a.data_dir).expect("engine opens");
    let shell = handoff::parse_shell_bytes(&wrong_genesis, &known_profiles).expect("parses");
    let error = import_shell(&engine, shell, None, now).expect_err("A must reject");
    assert_eq!(error, Error::ChainMismatch);

    // (2) A transaction whose ChainAllow targets ANOTHER chain, wrapped in a
    // self-consistent shell for that chain: the independent review on both
    // machines rejects the in-body guard (§3.1.4: the body signs chain 1).
    let mut foreign_profile = profile();
    foreign_profile.chain_id = 1;
    let foreign_bytes = super::profile::build_hac_v1_unsigned(
        &foreign_profile,
        &super::profile::UnsignedParams {
            payer: address_of(SEED_S),
            recipient: address_of(SEED_R),
            amount: amount("1.25"),
            fee: amount("0.001"),
            timestamp: now,
        },
        now,
    )
    .expect("foreign chain builds under its own profile");
    let foreign_shell = TxShell {
        profile: "hac-v1".to_owned(),
        stage: Stage::Unsigned,
        chain_id: 1,
        genesis_hash: [0x5A; 32],
        draft_id: None,
        tx_bytes: foreign_bytes,
    }
    .to_shell_bytes()
    .expect("foreign shell serializes");
    let error = signer::open_session(
        TxSource::File(foreign_shell.clone()),
        profile(),
        now,
        0,
        [0xB7; 16],
        &b.receipts,
    )
    .expect_err("foreign chain body must reject");
    assert_eq!(error, Error::ChainMismatch);
    let shell = handoff::parse_shell_bytes(&foreign_shell, &known_profiles).expect("parses");
    let error = import_shell(&engine, shell, None, now).expect_err("A must reject");
    assert_eq!(error, Error::ChainMismatch);

    // (3) Unknown profile name: strict parse rejection before any unlock or
    // network touch.
    let bogus = TxShell {
        profile: "acme-v9".to_owned(),
        stage: Stage::Unsigned,
        chain_id: 56_832,
        genesis_hash: profile().genesis_hash,
        draft_id: None,
        tx_bytes: unsigned,
    }
    .to_shell_bytes()
    .expect("bogus shell serializes");
    let error = signer::open_session(
        TxSource::File(bogus),
        profile(),
        now,
        0,
        [0xB8; 16],
        &b.receipts,
    )
    .expect_err("unknown profile must reject");
    assert_eq!(error, Error::TxFormat);

    // Zero side effects: the only journal record is the honest baseline
    // draft created BEFORE the rejections; no rejection created a record and
    // the baseline stayed untouched at Draft.
    let records = engine
        .journal()
        .list(&super::journal::ListFilter::default())
        .expect("list");
    assert_eq!(
        records.len(),
        1,
        "rejections must not create records (自动建单禁止)"
    );
    assert_eq!(records[0].draft_id, created.draft_id);
    assert_eq!(records[0].status, TxStatus::Draft);
}

/// Submitting without the signature is blocked before any network touch:
/// A imports the still-unsigned bound shell (locate-only), the record stays
/// AwaitingSignature, `prepare` refuses the non-Ready status and the gateway
/// submit was never called (缺签零提交).
#[test]
fn missing_signature_submit_is_blocked_without_sending() {
    let now = now_unix();
    let chain = devkit_chain();
    let gw = gateway(&chain);
    let a = a_machine();

    let created = a.draft(&address_of(SEED_R), AMOUNT_ZHU, FEE_ZHU, now);
    let unsigned_path = a.export(&created.draft_id, "missing.hacunsigned", now);
    let shell = read_shell(&unsigned_path);
    assert_eq!(shell.stage, Stage::Unsigned);

    // A re-imports the unsigned file (media came back unsigned): locate-only.
    let engine = SubmitEngine::open(&a.data_dir).expect("engine opens");
    let decision = import_shell(&engine, shell, None, now).expect("unsigned import locates");
    match decision {
        commands::ImportDecision::Idempotent { record, unbound } => {
            assert!(!unbound);
            assert_eq!(record.draft_id, created.draft_id);
            assert_eq!(record.status, TxStatus::AwaitingSignature);
        }
        other => panic!("expected locate-only, got {other:?}"),
    }
    // The unsigned shell can never fill the signed slot.
    let record = engine.journal().get(&created.draft_id).expect("record");
    assert!(record.signed_bytes.is_none(), "no signed bytes stored");

    // The submit gate refuses before ANY gateway call.
    let snapshot = gw.snapshot().expect("snapshot");
    let error = engine
        .prepare(
            &created.draft_id,
            &snapshot,
            &gw,
            now,
            &SubmitOptions::default(),
        )
        .expect_err("missing signature must block");
    assert_eq!(
        error,
        SubmitError::Wallet(Error::DraftConflict),
        "AwaitingSignature is not ReadyToBroadcast"
    );
    assert_eq!(gw.submits.load(Ordering::SeqCst), 0, "缺签零提交");
    assert_eq!(
        engine
            .journal()
            .get(&created.draft_id)
            .expect("record")
            .attempts
            .len(),
        0,
        "no attempt row was persisted"
    );
    chain.shutdown();
}

/// The §6.2 session semantics the command layer relies on stay intact across
/// a full pipeline round: an exported session cannot sign again, and the
/// signed result still re-exports identically (signing is never re-run).
#[test]
fn exported_session_cannot_resign_and_reexports_identically() {
    let now = now_unix();
    let a = a_machine();
    let b = b_machine();

    let created = a.draft(&address_of(SEED_R), AMOUNT_ZHU, FEE_ZHU, now);
    let unsigned_path = a.export(&created.draft_id, "book.hacunsigned", now);
    let document = std::fs::read(&unsigned_path).expect("file");

    let mut book = SessionBook::new();
    let session = b_open_file(&b, &document, [0xB9; 16], now);
    book.insert(session.clone());
    // A re-import revokes every live session (§6.2.1: one live session).
    let mut second = b_open_file(&b, &document, [0xBA; 16], now);
    book.revoke_all();
    book.insert(second.clone());
    assert!(book.get(&session.id_hex()).is_err(), "old session revoked");

    // Sign through the surviving session, export, then the export lock holds:
    // re-signing after an export requires a FRESH import (§5.2.4), so the
    // authorization itself must refuse.
    b_append(&b, &mut second, ConfirmStep::Confirmed, now).expect("append");
    let signed_path = b_export(&mut second, &a.transfer.join("book"));
    let signed_once = std::fs::read(&signed_path).expect("signed export");
    second.mark_exported();
    let mut pending = None;
    let error = signer::authorize_append(
        &mut pending,
        &second,
        &b.unlocked,
        &b.s_address,
        AuthContext {
            now_unix: now,
            generation: 0,
            window: WINDOW_OFFLINE,
        },
        [0x73; 32],
    )
    .expect_err("re-authorize after export must fail");
    assert_eq!(error, Error::ExpiredPreview);
    assert!(
        pending.is_none(),
        "no token may exist for an exported session"
    );
    // The exported result still re-exports identically (§5.2.4: re-export of
    // the SAME signed result is allowed; signing is not).
    let (payload, suffix) = second.export_payload().expect("re-export");
    assert_eq!(suffix, ".hacsigned");
    match payload {
        ExportPayload::Shell(bytes) => {
            assert_eq!(bytes, signed_once, "re-export is the same signed result");
            let shell = handoff::parse_shell_bytes(&bytes, &known_profiles).expect("parses");
            assert_eq!(shell.stage, Stage::Signed);
        }
        other => panic!("expected shell payload, got {other:?}"),
    }
}

// --- harness fixture provisioning (T09 §8, UI harness input) -------------------

/// One harness fixture shell: unbound (`draft_id: null`, §5.1), so a harness
/// A machine can match it by review fingerprint (single candidate → auto
/// apply), exactly like the raw variant of the pipeline above. Amounts are
/// human HAC decimals (the builder's unit). `t0` is the transaction
/// timestamp — the harness regenerates the fixtures at run time and reads
/// `t0` from the meta file, so the 24 h signing window
/// (`TX_SIGNING_WINDOW_SECS`) always holds; a committed byte fixture would
/// go stale (`TimeStale`) one day after generation.
fn fixture_shell(recipient: Address, amount_hac: &str, t0: u64) -> TxShell {
    TxShell {
        profile: "hac-v1".to_owned(),
        stage: Stage::Unsigned,
        chain_id: 56_832,
        genesis_hash: profile().genesis_hash,
        draft_id: None,
        tx_bytes: super::profile::build_hac_v1_unsigned(
            &profile(),
            &super::profile::UnsignedParams {
                payer: address_of(SEED_S),
                recipient,
                amount: amount(amount_hac),
                fee: amount("0.001"),
                timestamp: t0,
            },
            t0,
        )
        .expect("fixture unsigned builds under the frozen profile"),
    }
}

/// Regenerates the UI harness's fixture files into `$T09_FIXTURE_DIR`
/// (no-op in the normal test runs). Provenance: the SAME real modules as the
/// JSON pipeline above — A-side `build_hac_v1_unsigned` + §5.1 shell, B-side
/// signer session sign + §5.2.4 export. Files:
/// `t09-unsigned.hacunsigned` (S→R 1.25), `t09-unsigned-r2.hacunsigned`
/// (S→R2 0.3, the wrong-order sample), `t09-signed.hacsigned` (S's
/// signature over order 1), `t09-meta.json` (frozen constants for the
/// harness: export timestamp, unsigned tx hex, signed tx hex).
///
/// Signing MUST be deterministic over the same bytes and key (one exact
/// signed vector; asserted here by signing twice), otherwise the committed
/// fixture story would leak nondeterminism into the harness comparisons.
#[test]
fn harness_fixtures_regenerate_when_env_set() {
    let Ok(dir) = std::env::var("T09_FIXTURE_DIR") else {
        return;
    };
    let dir = PathBuf::from(dir);
    std::fs::create_dir_all(&dir).expect("fixture dir");
    let t0 = now_unix();

    let order1 = fixture_shell(address_of(SEED_R), "1.25", t0);
    let unsigned = order1.to_shell_bytes().expect("order 1 serializes");
    let order_r2 = fixture_shell(address_of(SEED_R2), "0.3", t0);
    let unsigned_r2 = order_r2.to_shell_bytes().expect("order r2 serializes");

    let b = b_machine();
    let mut session = b_open_file(&b, &unsigned, [0xBB; 16], t0);
    b_append(&b, &mut session, ConfirmStep::Confirmed, t0).expect("fixture append");
    let (payload, suffix) = session.export_payload().expect("fixture export");
    assert_eq!(suffix, ".hacsigned");
    let signed = match payload {
        ExportPayload::Shell(bytes) => bytes,
        ExportPayload::RawHex(_) => panic!("shell sessions export shells"),
    };
    // Determinism probe: a fresh session over the same document signs the
    // exact same bytes (same key, same RFC-style deterministic nonce).
    let mut again = b_open_file(&b, &unsigned, [0xBC; 16], t0);
    b_append(&b, &mut again, ConfirmStep::Confirmed, t0).expect("second append");
    let (payload2, _) = again.export_payload().expect("second export");
    match payload2 {
        ExportPayload::Shell(bytes2) => assert_eq!(bytes2, signed, "signing is deterministic"),
        ExportPayload::RawHex(_) => panic!("shell sessions export shells"),
    }

    let signed_shell = handoff::parse_shell_bytes(&signed, &known_profiles).expect("signed parses");
    let signed_hex = hex::encode(&signed_shell.tx_bytes);
    let unsigned_hex = hex::encode(&order1.tx_bytes);
    std::fs::write(dir.join("t09-unsigned.hacunsigned"), &unsigned).expect("write order 1");
    std::fs::write(dir.join("t09-unsigned-r2.hacunsigned"), &unsigned_r2).expect("write order r2");
    std::fs::write(dir.join("t09-signed.hacsigned"), &signed).expect("write signed");
    let meta = format!(
        "{{\"t0\":{t0},\"unsigned_tx_hex\":\"{unsigned_hex}\",\
         \"signed_tx_hex\":\"{signed_hex}\",\"chain_id\":\"56832\"}}\n"
    );
    std::fs::write(dir.join("t09-meta.json"), meta).expect("write meta");
}

#[test]
fn sponsored_a_imports_two_independent_partials_and_submits_through_real_gateway() {
    const SEED_F: u8 = 0x46;
    let now = now_unix();
    let a = a_machine();
    a.watch.add(&readable(SEED_F), "F".into()).unwrap();
    let accounts = a.watch.accounts().unwrap();
    let params = support::DraftParams {
        profile: Some(super::profile::PROFILE_SPONSORED_V1.into()),
        fee_payer: Some(readable(SEED_F)),
        account_id: None,
        address: readable(SEED_S),
        recipient: readable(SEED_R),
        amount_zhu: AMOUNT_ZHU.into(),
        fee_zhu: FEE_ZHU.into(),
        timestamp_sec: Some(now),
    };
    let created = support::draft_create(&accounts, &params, &a.data_dir, now).unwrap();
    let original_path = a.export(&created.draft_id, "sponsor.hacunsigned", now);
    let original = read_shell(&original_path);
    let tx = sdk::decode_transaction(&original.tx_bytes, sdk::mainnet_address_policy().context())
        .unwrap();
    let s_partial = sdk::txbuild::encode_transaction(
        &sdk::sign_transaction(
            &tx,
            &[&account(SEED_S)],
            sdk::mainnet_address_policy().context(),
        )
        .unwrap(),
    );
    let f_partial = sdk::txbuild::encode_transaction(
        &sdk::sign_transaction(
            &tx,
            &[&account(SEED_F)],
            sdk::mainnet_address_policy().context(),
        )
        .unwrap(),
    );
    let with_bytes = |bytes: Vec<u8>| TxShell {
        stage: Stage::Partial,
        tx_bytes: bytes,
        ..original.clone()
    };
    let engine = SubmitEngine::open(&a.data_dir).unwrap();
    let first = import_shell(&engine, with_bytes(s_partial.clone()), None, now).unwrap();
    assert!(
        matches!(first, commands::ImportDecision::Applied { record, .. } if record.status == TxStatus::PartiallySigned)
    );
    drop(engine);
    let partial_path = a.transfer.join("sponsor.hacpartial");
    support::tx_export(&a.data_dir, &created.draft_id, &partial_path, now).unwrap();
    assert_eq!(read_shell(&partial_path).tx_bytes, s_partial);
    let engine = SubmitEngine::open(&a.data_dir).unwrap();
    let second = import_shell(&engine, with_bytes(f_partial), None, now).unwrap();
    let record = match second {
        commands::ImportDecision::Applied { record, .. } => record,
        other => panic!("expected combined import: {other:?}"),
    };
    assert_eq!(record.status, TxStatus::ReadyToBroadcast);
    let signed = engine
        .journal()
        .load_signed(record.signed_bytes.as_ref().unwrap())
        .unwrap();
    let reviewed =
        super::review::review_for_history(&ChainProfile::devkit_test_sponsored(), &signed).unwrap();
    assert!(reviewed.complete());
    assert_eq!(reviewed.signatures()[0].address, address_of(SEED_S));
    assert_eq!(reviewed.signatures()[1].address, address_of(SEED_F));

    let chain = devkit_chain_with_funding(vec![
        DevkitFunding {
            address: address_of(SEED_S),
            amount_mei: 10,
        },
        DevkitFunding {
            address: address_of(SEED_F),
            amount_mei: 1,
        },
    ]);
    let gateway = support::GatewayFromSource::new(Arc::new(LocalNodeSource::new(
        SourceId(42),
        Arc::clone(&chain.node),
    )));
    let snapshot = gateway.snapshot().unwrap();
    engine
        .prepare(
            &created.draft_id,
            &snapshot,
            &gateway,
            now,
            &SubmitOptions {
                preflight_ack: true,
            },
        )
        .unwrap();
    assert_eq!(
        engine.send(&created.draft_id, &gateway, now).unwrap().kind,
        SubmitOutcomeKind::Accepted
    );
    assert!(matches!(
        engine
            .recheck(&created.draft_id, &gateway, now)
            .unwrap()
            .outcome,
        LookupOutcome::Pool
    ));
    let (height, hash) = chain.produce_block();
    assert!(
        matches!(engine.recheck(&created.draft_id, &gateway, now).unwrap().outcome,
        LookupOutcome::Confirmed { height: got, block_hash, .. } if got == height && block_hash == hex::encode(hash.as_array()))
    );
    assert_eq!(chain.balance(SEED_S), amount("8.75"));
    assert_eq!(chain.balance(SEED_F), amount("0.999"));
    assert_eq!(chain.balance(SEED_R), amount("1.25"));
    drop(engine);
    let report = support::tx_list(&a.data_dir, support::TxListFilter::default()).unwrap();
    assert_eq!(report.records[0].status, support::TxStatusDto::Confirmed);
    assert_eq!(report.records[0].fee_payer, readable(SEED_F));
    assert_eq!(report.records[0].confirmations, Some(1));
}
