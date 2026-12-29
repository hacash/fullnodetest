use super::*;

/// The TEX segment kinds are the wire kinds 22 and 23.
#[test]
fn tex_segment_kinds() {
    assert_eq!(TEX_SEGMENT_KINDS, [22, 23]);
}

/// The entry-point shapes on a minimal adapter implementation (the full
/// enum-level rules — guard counting, top rules, TEX segment, depth —
/// run through the baseline_types! enum in the exec tests).
#[test]
fn entry_point_shapes() {
    struct Leaf {
        kind: u16,
        scope: ActScope,
        min_tx_type: u8,
        required_flags: u64,
    }
    impl base::ActionWire for Leaf {
        const NAME: &'static str = "leaf";
    }
    impl field::Encode for Leaf {
        fn size(&self) -> usize {
            0
        }
        fn encode_to(&self, _out: &mut Vec<u8>) {}
    }
    impl<C: Copy> field::Decode<C> for Leaf {
        fn validate(&self, _ctx: C) -> sys::Ret<()> {
            Ok(())
        }
        fn decode(_buf: &[u8], _ctx: C) -> sys::Ret<(Self, usize)> {
            unreachable!()
        }
    }
    impl ActionConf for Leaf {
        const KIND: u16 = 0;
        const SCOPE: ActScope = ActScope::TOP;
        const MIN_TX_TYPE: u8 = 1;
        fn required_flags(&self) -> u64 {
            self.required_flags
        }
        // Per-instance overrides (spec 4.2): the leaf carries its own
        // facts instead of the fail-closed consts.
        fn kind(&self) -> u16 {
            self.kind
        }
        fn scope(&self) -> ActScope {
            self.scope
        }
        fn min_tx_type(&self) -> u8 {
            self.min_tx_type
        }
    }

    let top = Leaf {
        kind: 1,
        scope: ActScope::TOP,
        min_tx_type: 2,
        required_flags: 0,
    };
    let facts = topology_facts(2, &[top], None, 6, 200);
    assert!(facts.findings.is_empty(), "{:?}", facts.findings);

    // CALL_ONLY at top is a finding (old test).
    let call_only = Leaf {
        kind: 0x0701,
        scope: ActScope::CALL_ONLY,
        min_tx_type: 3,
        required_flags: 0,
    };
    let facts = topology_facts(3, &[call_only], None, 6, 200);
    assert!(
        facts
            .findings
            .iter()
            .any(|f| f.contains("not allowed from")),
        "{:?}",
        facts.findings
    );

    // Empty and oversized action lists are findings.
    let facts = topology_facts::<Leaf>(2, &[], None, 6, 200);
    assert_eq!(facts.findings, vec!["action length 0 is invalid"]);
    let facts = topology_facts::<Leaf>(2, &[], None, 6, 0);
    assert_eq!(facts.findings, vec!["action length 0 is invalid"]);
}
