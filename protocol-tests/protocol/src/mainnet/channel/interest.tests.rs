#[cfg(test)]
mod tests {
    use super::*;

    /// Simple LCG, avoiding a rand dependency for tests.
    struct Lcg(u64);
    impl Lcg {
        fn next(&mut self) -> u64 {
            self.0 = self
                .0
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            self.0 >> 33
        }
        fn pick(&mut self, n: usize) -> usize {
            (self.next() % n as u64) as usize
        }
    }

    /// The mantissa loop re-implemented over u128 where the value fits;
    /// cross-checks the byte-array core on values within u128 reach.
    fn reference_interest_small(
        user: &Amount,
        base: &Amount,
        calc_loop: u64,
        wfzn: u64,
    ) -> sys::Ret<Amount> {
        let newunit = base.unit() as i32 - 8;
        if newunit < 0 {
            return Ok(user.clone());
        }
        let mut coinnum: u128 = 0;
        for (idx, b) in base.byte().iter().enumerate() {
            coinnum = coinnum
                .checked_mul(256)
                .and_then(|v| v.checked_add(*b as u128))
                .ok_or_else(|| sys::Error::fault("reference overflow"))?;
            let _ = idx;
        }
        coinnum = coinnum
            .checked_mul(1_0000_0000u64 as u128)
            .ok_or_else(|| sys::Error::fault("reference overflow"))?;
        for _ in 0..calc_loop {
            coinnum = coinnum
                .checked_mul(10_000 + wfzn as u128)
                .ok_or_else(|| sys::Error::fault("reference overflow"))?;
            coinnum /= 10_000;
        }
        let mut unit = newunit as u8;
        loop {
            let remainder = coinnum % 10;
            if unit == 255 || remainder != 0 {
                break;
            }
            coinnum /= 10;
            unit += 1;
        }
        let realbest =
            Amount::from_unit_byte(unit, coinnum.to_be_bytes().to_vec())?.sub_mode_u64(base)?;
        realbest.add_mode_u64(user)
    }

    /// Differential test: the production loop must agree with an
    /// independent u128 implementation. Values stay inside the u128 reach
    /// of the reference (small mantissa, unit <= 244, <= 500 loops).
    #[test]
    fn interest_matches_reference_within_u128() {
        let mut lcg = Lcg(0x1e57);
        for _ in 0..300 {
            let user = Amount::coin(lcg.pick(1_000) as u64, 246 + lcg.pick(3) as u8);
            let base = Amount::coin(1 + lcg.pick(1_000) as u64, 240 + lcg.pick(5) as u8);
            let calc_loop = lcg.pick(500) as u64;
            let wfzn = lcg.pick(100) as u64;
            match (
                calculate_interest(&user, &base, calc_loop, wfzn),
                reference_interest_small(&user, &base, calc_loop, wfzn),
            ) {
                (Ok(g), Ok(e)) => assert_eq!(g, e, "user={user} base={base} loop={calc_loop} wfzn={wfzn}"),
                (Err(_), Err(_)) => {}
                (g, e) => panic!(
                    "interest diverged: got {g:?} expected {e:?} user={user} base={base} loop={calc_loop} wfzn={wfzn}"
                ),
            }
        }
    }

    /// Units below the 8th read straight back (no compounding possible on
    /// a mantissa that small).
    #[test]
    fn low_unit_returns_user_amount_unchanged() {
        let user = Amount::mei(5);
        let base = Amount::coin(7, 6);
        let got = calculate_interest(&user, &base, 10, 10).unwrap();
        assert_eq!(got, user);
    }

    /// A zero-length compounding loop returns the distribution amounts
    /// unchanged (that branch lives in `calculate_interest_of_height`).
    #[test]
    fn same_height_channel_has_no_interest() {
        let amtl = Amount::mei(500);
        let amtr = Amount::mei(30);
        let (l, r) = calculate_interest_of_height(
            1_000,
            1_000,
            field::CHANNEL_INTEREST_ATTRIBUTION_TYPE_DEFAULT,
            &amtl,
            &amtr,
        )
        .unwrap();
        assert_eq!((l, r), (amtl, amtr));
    }

    /// One full 10_000-block loop compounds each side by (10_010/10_000)
    /// on its own balance under the default attribution.
    #[test]
    fn one_loop_compounds_both_sides() {
        let amtl = Amount::coin(1, 248); // 1 HAC
        let amtr = Amount::coin(5, 247); // 0.5 HAC
        let (l, r) = calculate_interest_of_height(
            10_000,
            0,
            field::CHANNEL_INTEREST_ATTRIBUTION_TYPE_DEFAULT,
            &amtl,
            &amtr,
        )
        .unwrap();
        // 1 HAC * 10010/10000 = 1.001 HAC; 0.5 HAC -> 0.5005 HAC (compare
        // the u238 images; the normalized unit may differ).
        assert_eq!(
            l.to_238_u64().unwrap(),
            Amount::coin(1001, 245).to_238_u64().unwrap()
        );
        assert_eq!(
            r.to_238_u64().unwrap(),
            Amount::coin(5005, 244).to_238_u64().unwrap()
        );
    }

    /// One-sided attribution concentrates the whole compounding base.
    #[test]
    fn attribution_shifts_the_interest() {
        let amtl = Amount::mei(100);
        let amtr = Amount::mei(100);
        let (ll, _) = calculate_interest_of_height(
            20_000,
            0,
            field::CHANNEL_INTEREST_ATTRIBUTION_TYPE_ALL_TO_LEFT,
            &amtl,
            &amtr,
        )
        .unwrap();
        let (_, rr) = calculate_interest_of_height(
            20_000,
            0,
            field::CHANNEL_INTEREST_ATTRIBUTION_TYPE_ALL_TO_RIGHT,
            &amtl,
            &amtr,
        )
        .unwrap();
        assert!(ll > amtl, "left-only attribution grows left");
        assert!(rr > amtr, "right-only attribution grows right");
    }

    /// The close height below the open height is an error.
    #[test]
    fn height_below_open_height_is_error() {
        let amt = Amount::mei(1);
        assert!(calculate_interest_of_height(
            5,
            6,
            field::CHANNEL_INTEREST_ATTRIBUTION_TYPE_DEFAULT,
            &amt,
            &amt
        )
        .is_err());
    }
}

#[cfg(test)]
mod settlement_tests {
    use super::*;
    use field::{
        CHANNEL_INTEREST_ATTRIBUTION_TYPE_ALL_TO_LEFT as LEFT,
        CHANNEL_INTEREST_ATTRIBUTION_TYPE_ALL_TO_RIGHT as RIGHT,
        CHANNEL_INTEREST_ATTRIBUTION_TYPE_DEFAULT as BOTH,
    };

    #[test]
    fn gain_limit_is_inclusive_and_truncates_only_excess_digits() {
        let max = u64::MAX as u128;
        for (n, expected) in [
            (max - 1, Amount::coin(u64::MAX - 1, 232)),
            (max, Amount::coin(u64::MAX, 232)),
            (max + 1, Amount::coin_u128((max + 1) / 10, 233)),
            (max * 100 + 99, Amount::coin(u64::MAX, 234)),
        ] {
            let bytes = Amount::from_unit_byte(232, n.to_be_bytes().to_vec()).unwrap();
            assert_eq!(limit_interest(232, bytes.byte().clone()).unwrap(), expected);
        }
        assert!(limit_interest(255, vec![1; 9]).is_err());
    }

    #[test]
    fn full_precision_payouts_even_when_their_sum_exceeds_u64() {
        let l = Amount::mei(2500);
        let r = Amount::zhu(123456789);
        let x = settle_channel(30000, 0, BOTH, &l, &r).unwrap();
        assert_eq!(x.left_paid, Amount::coin(2507507502, 242));
        assert_eq!(x.right_paid, Amount::coin(12382752986082378, 232));
        assert!(x.left_paid.add_mode_u64(&x.right_paid).is_err());
        assert_eq!(x.interest_238, 75112094086);
        assert_eq!(
            calculate_interest_of_height(30000, 0, BOTH, &l, &r).unwrap(),
            (x.left_paid, x.right_paid)
        );
    }

    #[test]
    fn wide_gain_discards_only_the_final_gain_digits() {
        let l = Amount::mei(2500);
        let r = Amount::zhu(123456789);
        let base = (2500u128 * 100_000_000 + 123456789) * 100_000_000;
        let mut gross = base;
        for _ in 0..601 {
            gross = gross * 1001 / 1000;
        }
        let gain = gross - base;
        assert!(gain > u64::MAX as u128 && gain % 10 != 0);
        let expected = Amount::coin_u128(gain / 10, 233);
        for mode in [LEFT, RIGHT] {
            let x = settle_channel(6010000, 0, mode, &l, &r).unwrap();
            assert_eq!(x.interest_238, expected.to_238_u64().unwrap());
            for (side, before, after) in [(LEFT, &l, x.left_paid), (RIGHT, &r, x.right_paid)] {
                assert_eq!(
                    after.sub_mode_u128(before).unwrap(),
                    if side == mode {
                        expected.clone()
                    } else {
                        Amount::zero()
                    }
                );
            }
        }
    }

    #[test]
    fn zero_period_and_counter_limits() {
        let p = Amount::mei(900_000_000);
        assert_eq!(earned(&p, 0, 10).unwrap(), Amount::zero());
        assert!(earned(&p, 1000, 10).unwrap().to_238_u64().unwrap() > u64::MAX / 2);
        assert!(settle_channel(10_000_000, 0, BOTH, &p, &p).is_err());
        let huge = earned(&Amount::coin(1, 8), 75000, 10).unwrap();
        assert!(huge.is_positive() && huge.byte().len() <= 8);
    }
}
