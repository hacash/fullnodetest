#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guest_budget_preserves_emitter_slack_and_fits_every_alignment() {
        let arena_offset = 16_384;
        let usable = 65_536;
        assert_eq!(
            conservative_guest_budget(usable, arena_offset, 1024, 1280),
            42_722
        );
        assert_eq!(
            conservative_guest_budget(usable, arena_offset, u64::MAX, 1),
            0
        );
        for input in 1..=16 {
            for output in 1..=16 {
                let n = conservative_guest_budget(usable, arena_offset, input, output);
                let end = CODE_BASE + arena_offset + n;
                let layout = compute_layout(end, input, output, usable);
                assert!(layout.fits());
                assert!(layout.stack_top - end - CALC_MIN_FREE_RW_GAP <= 30);
                if input == 1 && output == 1 {
                    assert!(!compute_layout(end + 1, input, output, usable).fits());
                }
            }
        }
    }
}
