use super::*;

/// The leaf owns its receipt namespace and can ship a codec independently.
pub const NOTE_EVENT: base::receipt::EventKind = base::receipt::EventKind::new(0x8001, 1, 1);

/// The second-chain's NEW kind 0x0A01: records a marker byte under a
/// private key and emits a log — a deterministic, engine-visible state
/// effect that needs no store tables. STRICT-ONLY: rejects under the
/// TrustedSkip switches (the section 7.3 no-downgrade probe).
#[action_derive::action(
    kind = 0x0A01,
    tx_min = 1,
    scope = CALL,
    validate = |_: &Note| -> Rerr {
        NOTE_DECODES.set(NOTE_DECODES.get() + 1);
        Ok(())
    }
)]
pub struct Note {
    pub marker: Uint1,
}

thread_local! {
    static NOTE_DECODES: Cell<usize> = const { Cell::new(0) };
}

pub fn take_note_decodes() -> usize {
    NOTE_DECODES.replace(0)
}

/// State key namespace of [`Note`] writes: `0xF0 ‖ marker`.
pub fn note_key(marker: u8) -> [u8; 2] {
    [0xF0, marker]
}

#[cfg(feature = "execute")]
impl base::action::ActionExec for Note {
    fn execute(&self, ctx: &mut dyn Ledger) -> Ret<ActOut> {
        if ctx.env().mode == base::tx_view::ExecMode::Sync {
            return Err(sys::errf!(
                "strict-only action {} executed under the TrustedSkip switches",
                Note::KIND
            ));
        }
        ctx.layer().set(&note_key(self.marker.uint()), vec![1u8]);
        ctx.emit_log("note", &[self.marker.uint()]);
        // Small producers can rely on the ledger's exact selector check.
        // Expensive producers can additionally check receipt_features first.
        ctx.record_event(base::receipt::Record {
            kind: NOTE_EVENT,
            data: vec![0xff, self.marker.uint()],
        });
        Ok(ActOut {
            gas: 0,
            ret: vec![self.marker.uint()],
            op: None,
        })
    }
}

/// New kind 0x0A02: the TrustedSkip probe — succeeds ONLY under the Sync
/// switches (proves a trusted cap really flips the switches, and that a
/// strict cap never does).
#[action_derive::action(kind = 0x0A02, tx_min = 1, scope = CALL)]
pub struct SkipProbe {
    pub reserved: Uint1,
}

#[cfg(feature = "execute")]
impl base::action::ActionExec for SkipProbe {
    fn execute(&self, ctx: &mut dyn Ledger) -> Ret<ActOut> {
        if ctx.env().mode != base::tx_view::ExecMode::Sync {
            return Err(sys::errf!(
                "skip-probe action {} executed under full preparation",
                SkipProbe::KIND
            ));
        }
        ctx.emit_log("skip-probe", &[self.reserved.uint()]);
        Ok(ActOut {
            gas: 0,
            ret: Vec::new(),
            op: None,
        })
    }
}

pub const STATE_PROBE_KEY: &[u8] = b"\xf1fast-sync-probe";

thread_local! {
    static STATE_PROBE_SIGNAL: Cell<Option<(usize, std::sync::mpsc::Sender<()>)>> =
        const { Cell::new(None) };
}

pub fn signal_state_probe_after(visits: usize, signal: std::sync::mpsc::Sender<()>) {
    assert!(visits > 0);
    STATE_PROBE_SIGNAL.set(Some((visits, signal)));
}

#[action_derive::action(kind = 0x0A03, tx_min = 2, scope = CALL)]
pub struct StateProbe {
    pub expected: Uint1,
    pub next: Uint1,
}

impl base::action::ActionExec for StateProbe {
    fn execute(&self, ctx: &mut dyn Ledger) -> Ret<ActOut> {
        let expected = self.expected.uint();
        let expected = (expected != 0).then(|| vec![expected]);
        let actual = ctx.layer().get(STATE_PROBE_KEY)?;
        if actual != expected {
            return Err(sys::errf!(
                "state probe expected {expected:?}, got {actual:?}"
            ));
        }
        let next = self.next.uint();
        if next == 0 {
            ctx.layer().del(STATE_PROBE_KEY);
        } else {
            ctx.layer().set(STATE_PROBE_KEY, vec![next]);
        }
        STATE_PROBE_SIGNAL.with(|signal| {
            if let Some((remaining, sender)) = signal.take() {
                if remaining == 1 {
                    let _ = sender.send(());
                } else {
                    signal.set(Some((remaining - 1, sender)));
                }
            }
        });
        Ok(ActOut::none())
    }
}
