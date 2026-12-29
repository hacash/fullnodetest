#[cfg(test)]
mod gas_report_tests {
    use super::*;

    const SAMPLE: &str = "\
# fitshc test lock
# fitshc params mainnet deadbeef  height 100000  kernels 

[s::a]
gas = compute 10 resource 20 storage 30
result = ok

[s::a#2]
gas = compute 1 resource 2 storage 3
result = ok

[s::b]
hac alice = 1:248
result = ok
";

    #[test]
    fn parses_lock_and_aggregates_segments_per_root() {
        let p = parse_lock(SAMPLE).unwrap();
        assert_eq!(p.segments.len(), 3);
        let (roots, totals) = aggregate(&p).unwrap();
        assert_eq!(roots.len(), 2);
        assert_eq!(roots[0].id, "s::a");
        assert_eq!(roots[0].segments, 2);
        assert_eq!(
            roots[0].gas,
            Gas {
                compute: 11,
                resource: 22,
                storage: 33
            }
        );
        assert_eq!(roots[1].id, "s::b");
        assert!(!p.segments[2].has_gas_line);
        assert_eq!(
            totals,
            Gas {
                compute: 11,
                resource: 22,
                storage: 33
            }
        );
        assert_eq!(totals.total(), 66);
    }

    #[test]
    fn tolerates_extra_headers_and_unknown_fields() {
        let extended = "\
# fitshc test lock
# fitshc params mainnet deadbeef  height 100000  kernels aabb  flavor release  extra chunk

[s::a]
gas = compute 5 resource 6 storage 7 priority 9
revert = require failed: 401
result = ok
";
        let p = parse_lock(extended).unwrap();
        assert_eq!(p.segments.len(), 1);
        assert_eq!(
            p.segments[0].gas,
            Gas {
                compute: 5,
                resource: 6,
                storage: 7
            }
        );
    }

    #[test]
    fn headerless_lock_still_yields_entries() {
        let text = "# fitshc test lock\n[s::a]\ngas = compute 2 resource 3 storage 4\n";
        let p = parse_lock(text).unwrap();
        assert_eq!(p.segments.len(), 1);
        assert_eq!(
            p.segments[0].gas,
            Gas {
                compute: 2,
                resource: 3,
                storage: 4
            }
        );
    }

    #[test]
    fn rejects_non_lock_and_bad_gas_numbers() {
        assert!(parse_lock("hello\n").is_err());
        assert!(parse_lock("# fitshc test lock invalid\n# x\n").is_err());
        let bad = "# fitshc test lock\n# fitshc params mainnet x  height 1  kernels \n[s::a]\ngas = compute NaN resource 1 storage 1\n";
        assert!(parse_lock(bad).is_err());
        let orphan = "# fitshc test lock\n# fitshc params mainnet x  height 1  kernels \ngas = compute 1 resource 1 storage 1\n";
        assert!(parse_lock(orphan).is_err());
    }

    // ------------------------------------------------------------------
    // IA-TESTRT-03: aggregation of LEGAL u64 gas values used to panic
    // ("attempt to add with overflow") — a read-only report tool must
    // never abort on its input. Cross-entry accumulation is a directed
    // error naming the bucket; the per-segment display total saturates.
    // The "tolerant parsing" law is about lock CONTENT (unknown lines and
    // keys are ignored), not about printing silently wrong sums.
    // ------------------------------------------------------------------

    /// Two full-value u64 triplets (the A2 `overflow.lock` probe): the
    /// file-level report must be a directed overflow error, not a panic.
    #[test]
    fn full_value_buckets_error_instead_of_overflowing() {
        let dir =
            std::env::temp_dir().join(format!("fitshc-gas-report-overflow-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let lock = dir.join("overflow.test.fitsh.lock");
        std::fs::write(
            &lock,
            "\
# fitshc test lock
# fitshc params mainnet deadbeef  height 100000  kernels

[s::a]
gas = compute 18446744073709551615 resource 18446744073709551615 storage 18446744073709551615
result = ok

[s::b]
gas = compute 1 resource 1 storage 1
result = ok
",
        )
        .unwrap();
        let err = build_report(&[lock]).expect_err("must be a directed overflow error");
        assert!(err.contains("overflow"), "{err}");
        assert!(err.contains("compute"), "{err}");
        assert!(err.contains("u64"), "{err}");
    }

    /// A single gas line whose buckets are individually legal but sum
    /// above u64 cannot panic the renderer either — the display total
    /// saturates (per-entry accumulation is still checked).
    #[test]
    fn display_total_saturates_instead_of_panicking() {
        let g = Gas {
            compute: u64::MAX,
            resource: 1,
            storage: 0,
        };
        assert_eq!(g.total(), u64::MAX);
        // Sanity: ordinary totals stay exact.
        assert_eq!(
            Gas {
                compute: 10,
                resource: 20,
                storage: 30
            }
            .total(),
            60
        );
    }
}
