#[cfg(test)]
mod tests {
    use super::*;

    /// Boundaries: `from` inclusive, `until` exclusive.
    #[test]
    fn flags_at_boundaries() {
        let sched = UpgradeSchedule {
            windows: vec![UpgradeWindow {
                flag_bit: 0,
                from_height: 10,
                until_height: Some(20),
            }],
        };
        assert!(sched.flags_at(9).has(0), "before the window: on");
        assert!(!sched.flags_at(10).has(0), "from is inclusive: off");
        assert!(!sched.flags_at(19).has(0), "inside the window: off");
        assert!(sched.flags_at(20).has(0), "until is exclusive: on again");
    }

    /// `until = None` disables forever from `from` on.
    #[test]
    fn flags_at_open_ended() {
        let sched = UpgradeSchedule {
            windows: vec![UpgradeWindow {
                flag_bit: 3,
                from_height: 5,
                until_height: None,
            }],
        };
        assert!(sched.flags_at(4).has(3));
        assert!(!sched.flags_at(5).has(3));
        assert!(!sched.flags_at(u64::MAX).has(3));
    }

    /// Multiple windows compose; unrelated bits are untouched; out-of-range
    /// bits are safe no-ops.
    #[test]
    fn flags_compose_and_bit_helpers() {
        let sched = UpgradeSchedule {
            windows: vec![
                UpgradeWindow {
                    flag_bit: 0,
                    from_height: 10,
                    until_height: Some(20),
                },
                UpgradeWindow {
                    flag_bit: 1,
                    from_height: 15,
                    until_height: Some(25),
                },
            ],
        };
        let f = sched.flags_at(16);
        assert!(!f.has(0) && !f.has(1));
        let f = sched.flags_at(22);
        assert!(f.has(0) && !f.has(1));
        let f = sched.flags_at(30);
        assert!(f.has(0) && f.has(1));

        let base = UpgradeFlags(0);
        let f = base.with(0).with(5);
        assert!(f.has(0) && f.has(5) && !f.has(1));
        let f = f.without(0);
        assert!(!f.has(0) && f.has(5));
        assert!(!base.has(200));
        assert_eq!(base.with(200), base, "bits >= 64 are ignored");
    }

    fn decode_exact<T: Decode<()>>(bytes: &[u8]) -> Ret<T> {
        let (v, used) = T::decode(bytes, ())?;
        if used != bytes.len() {
            return Err(errc(codes::INVALID_FORMAT, "trailing bytes after value"));
        }
        Ok(v)
    }

    /// Hand-written wire format roundtrips and produces the stable byte
    /// layout: `flag_bit u8 | from_height u64 BE | tag [u64 BE]`.
    #[test]
    fn wire_roundtrip() {
        let w = UpgradeWindow {
            flag_bit: 2,
            from_height: 100,
            until_height: Some(200),
        };
        let bytes = w.encode();
        assert_eq!(bytes.len(), 1 + 8 + 1 + 8);
        assert_eq!(decode_exact::<UpgradeWindow>(&bytes).unwrap(), w);
        assert_eq!(w.size(), bytes.len());
        let w = UpgradeWindow {
            flag_bit: 2,
            from_height: 100,
            until_height: None,
        };
        let bytes = w.encode();
        assert_eq!(bytes.len(), 1 + 8 + 1);
        assert_eq!(decode_exact::<UpgradeWindow>(&bytes).unwrap(), w);
        assert_eq!(w.size(), bytes.len());

        let s = UpgradeSchedule {
            windows: vec![
                UpgradeWindow {
                    flag_bit: 0,
                    from_height: 1,
                    until_height: Some(2),
                },
                UpgradeWindow {
                    flag_bit: 3,
                    from_height: 4,
                    until_height: None,
                },
            ],
        };
        let bytes = s.encode();
        assert_eq!(bytes.len(), 4 + (1 + 8 + 1 + 8) + (1 + 8 + 1));
        assert_eq!(s.size(), bytes.len());
        assert_eq!(decode_exact::<UpgradeSchedule>(&bytes).unwrap(), s);
        assert!(
            decode_exact::<UpgradeSchedule>(&[0u8; 3]).is_err(),
            "truncated input fails"
        );
    }
}
