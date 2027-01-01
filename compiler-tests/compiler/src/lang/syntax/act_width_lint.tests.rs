#[cfg(test)]
mod tests {
    use super::*;
    use crate::ir::draft::push_num;

    /// The lint is observationally pure: feeding it args and a warnings sink
    /// must not mutate the args (it cannot — it takes a shared slice), and
    /// every warning carries the position prefix.
    #[test]
    fn sat_literal_width_mismatch_warns_with_position_and_widths() {
        // 50 packs 1 byte against the 8-byte Satoshi field (the audit's case)
        let mut w = Vec::new();
        warn_action_literal_width(
            "transfer_sat_to",
            &[push_num(7), push_num(50)],
            "probe.fitsh:3:5: ".to_string(),
            &mut w,
            &crate::test_address_policy(),
        );
        assert_eq!(w.len(), 1, "{w:?}");
        assert!(w[0].starts_with("probe.fitsh:3:5: "), "{:?}", w[0]);
        assert!(
            w[0].contains("action 'transfer_sat_to' argument 2 ('satoshi')"),
            "{:?}",
            w[0]
        );
        assert!(w[0].contains("fixed 8-byte field"), "{:?}", w[0]);
        assert!(w[0].contains("packs to 1 byte(s)"), "{:?}", w[0]);

        // 300 packs 2 bytes — the same mismatch family (F9.4 acceptance case)
        let mut w = Vec::new();
        warn_action_literal_width(
            "transfer_sat_to",
            &[push_num(7), push_num(300)],
            String::new(),
            &mut w,
            &crate::test_address_policy(),
        );
        assert_eq!(w.len(), 1, "{w:?}");
        assert!(w[0].contains("packs to 2 byte(s)"), "{:?}", w[0]);

        // any bare literal off the wire width warns; the wire width itself
        // and non-literal nodes stay silent
        let mut w = Vec::new();
        warn_action_literal_width(
            "transfer_sat_from_to",
            &[push_num(1), push_num(2), push_num(1 << 40)],
            String::new(),
            &mut w,
            &crate::test_address_policy(),
        );
        assert!(w.is_empty(), "{w:?}");
        let mut w = Vec::new();
        warn_action_literal_width(
            "transfer_sat_from",
            &[push_num(1), push_num(300)],
            String::new(),
            &mut w,
            &crate::test_address_policy(),
        );
        assert_eq!(w.len(), 1, "{w:?}");
    }

    #[test]
    fn exact_width_and_non_listed_actions_stay_silent() {
        // an 8-byte literal (`as`-cast-free value above u32 range) matches the
        // Satoshi wire width: no warning
        let mut w = Vec::new();
        warn_action_literal_width(
            "transfer_sat_to",
            &[push_num(7), push_num(1 << 40)],
            String::new(),
            &mut w,
            &crate::test_address_policy(),
        );
        assert!(w.is_empty(), "{w:?}");

        // hacd_insc_edit Uint1 fields: 300 (2 bytes) warns, 7 (1 byte) not
        let mut w = Vec::new();
        warn_action_literal_width(
            "hacd_insc_edit",
            &[
                push_bytes_stub(),
                push_num(300),
                push_bytes_stub(),
                push_num(7),
                push_bytes_stub(),
            ],
            String::new(),
            &mut w,
            &crate::test_address_policy(),
        );
        assert_eq!(w.len(), 1, "{w:?}");
        assert!(w[0].contains("argument 2 ('index')"), "{:?}", w[0]);

        // actions without fixed-width integer fields are not linted
        let mut w = Vec::new();
        warn_action_literal_width(
            "transfer_hac_to",
            &[push_num(7), push_num(50)],
            String::new(),
            &mut w,
            &crate::test_address_policy(),
        );
        assert!(w.is_empty(), "{w:?}");
        // unknown names (unit functions, typos) are not linted either
        let mut w = Vec::new();
        warn_action_literal_width(
            "not_an_action",
            &[push_num(50)],
            String::new(),
            &mut w,
            &crate::test_address_policy(),
        );
        assert!(w.is_empty(), "{w:?}");
    }

    /// A non-literal placeholder arg (empty bytes literal): skipped by the
    /// uint gate, proving the lint only reacts to bare integer literals.
    fn push_bytes_stub() -> Box<FitIR> {
        crate::ir::draft::push_bytes(&Vec::new()).unwrap()
    }
}
