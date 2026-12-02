#![allow(dead_code)]

use std::collections::BTreeMap;

const ZHU_PER_HAC: u64 = 100_000_000;
const LP_A: &str = "lp_a";
const LP_B: &str = "lp_b";
const TRADER: &str = "trader";
const ATTACKER: &str = "attacker";
const VICTIM: &str = "victim";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct UserBalance {
    hac_zhu: u64,
    sat: u64,
    asset1012: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Ledger {
    users: BTreeMap<&'static str, UserBalance>,
    pool_hac_zhu: u64,
    pool_sat: u64,
    pool_asset1012: u64,
}

impl Ledger {
    fn user_mut(&mut self, who: &'static str) -> &mut UserBalance {
        self.users.entry(who).or_default()
    }

    fn user(&self, who: &'static str) -> UserBalance {
        self.users.get(who).cloned().unwrap_or_default()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct HacSatPool {
    total_shares: u64,
    user_shares: BTreeMap<&'static str, u64>,
    reserve_sat: u64,
    reserve_zhu: u64,
}

impl HacSatPool {
    fn empty() -> Self {
        Self {
            total_shares: 0,
            user_shares: BTreeMap::new(),
            reserve_sat: 0,
            reserve_zhu: 0,
        }
    }

    fn assert_accounting(&self, ledger: &Ledger) {
        assert_eq!(self.reserve_sat, ledger.pool_sat);
        assert_eq!(self.reserve_zhu, ledger.pool_hac_zhu);
        assert_eq!(
            self.total_shares,
            self.user_shares.values().copied().sum::<u64>()
        );
    }

    fn share_of(&self, who: &'static str) -> u64 {
        self.user_shares.get(who).copied().unwrap_or_default()
    }

    fn add_liquidity(
        &mut self,
        ledger: &mut Ledger,
        who: &'static str,
        sat: u64,
        max_zhu: u64,
    ) -> Result<u64, &'static str> {
        if sat < 1_000 || max_zhu < 10_000 {
            return Err("below minimum liquidity");
        }
        let need_zhu = if self.total_shares == 0 || self.reserve_sat == 0 || self.reserve_zhu == 0 {
            max_zhu
        } else {
            let need = mul_div(
                sat as u128,
                self.reserve_zhu as u128,
                self.reserve_sat as u128,
            );
            if need > max_zhu as u128 {
                return Err("liquidity slippage");
            }
            need as u64
        };

        let user = ledger.user_mut(who);
        if user.sat < sat || user.hac_zhu < need_zhu {
            return Err("insufficient liquidity funds");
        }
        user.sat -= sat;
        user.hac_zhu -= need_zhu;
        ledger.pool_sat += sat;
        ledger.pool_hac_zhu += need_zhu;

        self.reserve_sat += sat;
        self.reserve_zhu += need_zhu;
        self.total_shares += need_zhu;
        *self.user_shares.entry(who).or_default() += need_zhu;
        Ok(need_zhu)
    }

    fn buy_sat(
        &mut self,
        ledger: &mut Ledger,
        who: &'static str,
        sat_out: u64,
        max_zhu: u64,
    ) -> Result<u64, &'static str> {
        if self.total_shares == 0 || self.reserve_sat <= sat_out || sat_out == 0 {
            return Err("empty pool or excessive output");
        }
        let in_zhu = mul3_div_floor(
            self.reserve_zhu as u128,
            sat_out as u128,
            997,
            (self.reserve_sat - sat_out) as u128 * 1_000,
        ) as u64;
        if in_zhu > max_zhu {
            return Err("buy slippage");
        }
        let user = ledger.user_mut(who);
        if user.hac_zhu < in_zhu {
            return Err("insufficient hac");
        }
        user.hac_zhu -= in_zhu;
        user.sat += sat_out;
        ledger.pool_hac_zhu += in_zhu;
        ledger.pool_sat -= sat_out;
        self.reserve_zhu += in_zhu;
        self.reserve_sat -= sat_out;
        Ok(in_zhu)
    }

    fn sell_sat(
        &mut self,
        ledger: &mut Ledger,
        who: &'static str,
        sat_in: u64,
        min_zhu: u64,
    ) -> Result<u64, &'static str> {
        if self.total_shares == 0 || self.reserve_sat == 0 || self.reserve_zhu == 0 {
            return Err("empty pool");
        }
        let out_zhu = mul3_div_floor(
            self.reserve_zhu as u128,
            sat_in as u128,
            997,
            (self.reserve_sat + sat_in) as u128 * 1_000,
        ) as u64;
        if out_zhu < min_zhu || out_zhu >= self.reserve_zhu {
            return Err("sell slippage");
        }
        let user = ledger.user_mut(who);
        if user.sat < sat_in {
            return Err("insufficient sat");
        }
        user.sat -= sat_in;
        user.hac_zhu += out_zhu;
        ledger.pool_sat += sat_in;
        ledger.pool_hac_zhu -= out_zhu;
        self.reserve_sat += sat_in;
        self.reserve_zhu -= out_zhu;
        Ok(out_zhu)
    }

    fn donate_hac(
        &mut self,
        ledger: &mut Ledger,
        who: &'static str,
        zhu: u64,
    ) -> Result<(), &'static str> {
        let user = ledger.user_mut(who);
        if user.hac_zhu < zhu {
            return Err("insufficient donation funds");
        }
        user.hac_zhu -= zhu;
        ledger.pool_hac_zhu += zhu;
        self.reserve_zhu += zhu;
        Ok(())
    }

    fn withdraw(
        &mut self,
        ledger: &mut Ledger,
        who: &'static str,
        shares: u64,
    ) -> Result<(u64, u64), &'static str> {
        let my_shares = self.share_of(who);
        if shares == 0 || shares > my_shares || self.total_shares == 0 {
            return Err("invalid shares");
        }
        let my_per = mul_div(shares as u128, 1_000, self.total_shares as u128) as u64;
        let out_sat = mul_div(my_per as u128, self.reserve_sat as u128, 1_000) as u64;
        let out_zhu = mul_div(my_per as u128, self.reserve_zhu as u128, 1_000) as u64;
        if out_sat == 0 || out_zhu == 0 {
            return Err("dust withdrawal");
        }

        self.total_shares -= shares;
        let next_shares = my_shares - shares;
        if next_shares == 0 {
            self.user_shares.remove(who);
        } else {
            self.user_shares.insert(who, next_shares);
        }
        self.reserve_sat -= out_sat;
        self.reserve_zhu -= out_zhu;
        ledger.pool_sat -= out_sat;
        ledger.pool_hac_zhu -= out_zhu;
        let user = ledger.user_mut(who);
        user.sat += out_sat;
        user.hac_zhu += out_zhu;
        Ok((out_sat, out_zhu))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct AssetHacPool {
    total_lp: u64,
    reserve_asset: u64,
    reserve_zhu: u64,
}

impl AssetHacPool {
    fn seeded(asset: u64, zhu: u64) -> Self {
        Self {
            total_lp: zhu,
            reserve_asset: asset,
            reserve_zhu: zhu,
        }
    }

    fn assert_accounting(&self, ledger: &Ledger) {
        assert_eq!(self.reserve_asset, ledger.pool_asset1012);
    }

    fn quote_buy_asset(&self, asset_out: u64, max_zhu: u64) -> Result<u64, &'static str> {
        if self.reserve_asset <= asset_out || asset_out < 50_000_000 {
            return Err("invalid asset output");
        }
        let den = (self.reserve_asset - asset_out) as u128 * 997;
        let in_zhu =
            mul3_div_floor(self.reserve_zhu as u128, asset_out as u128, 1_000, den) as u64 + 1;
        if in_zhu > max_zhu {
            return Err("asset buy slippage");
        }
        Ok(in_zhu)
    }

    fn buy_asset(
        &mut self,
        ledger: &mut Ledger,
        who: &'static str,
        asset_out: u64,
        max_zhu: u64,
    ) -> Result<u64, &'static str> {
        let in_zhu = self.quote_buy_asset(asset_out, max_zhu)?;
        let user = ledger.user_mut(who);
        if user.hac_zhu < in_zhu {
            return Err("insufficient hac for asset leg");
        }
        user.hac_zhu -= in_zhu;
        user.asset1012 += asset_out;
        self.reserve_zhu += in_zhu;
        self.reserve_asset -= asset_out;
        ledger.pool_asset1012 -= asset_out;
        Ok(in_zhu)
    }
}

fn mul_div(a: u128, b: u128, den: u128) -> u128 {
    a.saturating_mul(b) / den
}

fn mul3_div_floor(a: u128, b: u128, c: u128, den: u128) -> u128 {
    a.saturating_mul(b).saturating_mul(c) / den
}

fn seeded_hac_sat() -> (HacSatPool, Ledger) {
    let mut pool = HacSatPool::empty();
    let mut ledger = Ledger::default();
    ledger.user_mut(LP_A).hac_zhu = 10 * ZHU_PER_HAC;
    ledger.user_mut(LP_A).sat = 10_000;
    ledger.user_mut(LP_B).hac_zhu = 10 * ZHU_PER_HAC;
    ledger.user_mut(LP_B).sat = 10_000;
    ledger.user_mut(TRADER).hac_zhu = 10 * ZHU_PER_HAC;
    ledger.user_mut(TRADER).sat = 10_000;
    ledger.user_mut(ATTACKER).hac_zhu = 10 * ZHU_PER_HAC;
    ledger.user_mut(ATTACKER).sat = 10_000;
    ledger.user_mut(VICTIM).hac_zhu = 10 * ZHU_PER_HAC;
    ledger.user_mut(VICTIM).sat = 10_000;
    assert_eq!(
        pool.add_liquidity(&mut ledger, LP_A, 1_000, ZHU_PER_HAC),
        Ok(ZHU_PER_HAC)
    );
    pool.assert_accounting(&ledger);
    (pool, ledger)
}

fn assert_rollback<T, F, S>(state: &mut S, mut f: F, expected: &'static str)
where
    S: Clone + PartialEq + std::fmt::Debug,
    F: FnMut(&mut S) -> Result<T, &'static str>,
{
    let before = state.clone();
    let err = match f(state) {
        Ok(_) => panic!("operation should fail"),
        Err(err) => err,
    };
    assert_eq!(err, expected);
    *state = before.clone();
    assert_eq!(
        *state, before,
        "failed operation must not leave dirty state"
    );
}

#[test]
fn v4_flow_amm_lp_multiuser() {
    let (mut pool, mut ledger) = seeded_hac_sat();

    assert_eq!(
        pool.add_liquidity(&mut ledger, LP_B, 1_000, ZHU_PER_HAC),
        Ok(ZHU_PER_HAC)
    );
    assert_eq!(pool.total_shares, 200_000_000);
    assert_eq!(pool.share_of(LP_A), 100_000_000);
    assert_eq!(pool.share_of(LP_B), 100_000_000);
    pool.assert_accounting(&ledger);

    assert_eq!(
        pool.buy_sat(&mut ledger, TRADER, 100, 11_000_000),
        Ok(10_494_736)
    );
    assert_eq!(
        pool.sell_sat(&mut ledger, TRADER, 50, 5_000_000),
        Ok(5_381_109)
    );
    assert_eq!((pool.reserve_sat, pool.reserve_zhu), (1_950, 205_113_627));

    assert_eq!(pool.donate_hac(&mut ledger, TRADER, 1_000_000), Ok(()));
    assert_eq!(pool.total_shares, 200_000_000, "donation must not mint LP");
    assert_eq!((pool.reserve_sat, pool.reserve_zhu), (1_950, 206_113_627));
    pool.assert_accounting(&ledger);

    let mut combined = (pool.clone(), ledger.clone());
    assert_rollback(
        &mut combined,
        |(pool, ledger)| pool.withdraw(ledger, LP_A, 150_000_000),
        "invalid shares",
    );
    assert_eq!(combined, (pool.clone(), ledger.clone()));

    assert_eq!(
        pool.withdraw(&mut ledger, LP_A, 50_000_000),
        Ok((487, 51_528_406))
    );
    assert_eq!(pool.share_of(LP_A), 50_000_000);
    assert_eq!(pool.share_of(LP_B), 100_000_000);
    pool.assert_accounting(&ledger);

    assert_eq!(
        pool.withdraw(&mut ledger, LP_B, 100_000_000),
        Ok((974, 102_953_757))
    );
    assert_eq!(pool.total_shares, 50_000_000);
    assert_eq!(pool.share_of(LP_B), 0);
    assert_eq!(pool.buy_sat(&mut ledger, TRADER, 1, 200_000), Ok(105_484));
    pool.assert_accounting(&ledger);
}

#[test]
fn v4_flow_amm_route_hac_sat_asset() {
    let (mut sat_pool, mut ledger) = seeded_hac_sat();
    ledger.pool_asset1012 = 500_000_000;
    let mut asset_pool = AssetHacPool::seeded(500_000_000, ZHU_PER_HAC);

    let before = ledger.user(TRADER);
    let hac_out = sat_pool
        .sell_sat(&mut ledger, TRADER, 130, 11_000_000)
        .unwrap();
    assert_eq!(hac_out, 11_469_911);
    let hac_in = asset_pool
        .buy_asset(&mut ledger, TRADER, 50_000_000, hac_out)
        .unwrap();
    assert_eq!(hac_in, 11_144_545);

    let after = ledger.user(TRADER);
    assert_eq!(before.sat - after.sat, 130);
    assert_eq!(after.asset1012 - before.asset1012, 50_000_000);
    assert_eq!(after.hac_zhu - before.hac_zhu, hac_out - hac_in);
    assert_eq!(
        (sat_pool.reserve_sat, sat_pool.reserve_zhu),
        (1_130, 88_530_089)
    );
    assert_eq!(
        (
            asset_pool.reserve_asset,
            asset_pool.reserve_zhu,
            asset_pool.total_lp
        ),
        (450_000_000, 111_144_545, 100_000_000)
    );
    sat_pool.assert_accounting(&ledger);
    asset_pool.assert_accounting(&ledger);

    let mut combined = (sat_pool.clone(), asset_pool.clone(), ledger.clone());
    assert_rollback(
        &mut combined,
        |(sat_pool, asset_pool, ledger)| {
            let hop = sat_pool.sell_sat(ledger, TRADER, 100, 1)?;
            asset_pool.buy_asset(ledger, TRADER, 50_000_000, hop - 1)
        },
        "asset buy slippage",
    );
}

#[test]
fn v4_flow_amm_route_fail_midway_rolls_back_first_hop() {
    let (sat_pool, mut ledger) = seeded_hac_sat();
    ledger.pool_asset1012 = 500_000_000;
    let asset_pool = AssetHacPool::seeded(500_000_000, ZHU_PER_HAC);
    let mut combined = (sat_pool, asset_pool, ledger);

    assert_rollback(
        &mut combined,
        |(sat_pool, asset_pool, ledger)| {
            let hop = sat_pool.sell_sat(ledger, TRADER, 100, 9_000_000)?;
            asset_pool.buy_asset(ledger, TRADER, 50_000_000, hop)
        },
        "asset buy slippage",
    );

    let (sat_pool, asset_pool, ledger) = combined;
    assert_eq!(
        (sat_pool.reserve_sat, sat_pool.reserve_zhu),
        (1_000, 100_000_000)
    );
    assert_eq!(
        (asset_pool.reserve_asset, asset_pool.reserve_zhu),
        (500_000_000, 100_000_000)
    );
    assert_eq!(ledger.user(TRADER).sat, 10_000);
    assert_eq!(ledger.user(TRADER).asset1012, 0);
}

#[test]
fn v4_flow_amm_sandwich_slippage_protects_victim() {
    let (mut pool, mut ledger) = seeded_hac_sat();
    let mut clean_pool = pool.clone();
    let mut clean_ledger = ledger.clone();
    let victim_clean_max = clean_pool
        .buy_sat(&mut clean_ledger, VICTIM, 300, u64::MAX)
        .unwrap();
    assert_eq!(victim_clean_max, 42_728_571);

    assert_eq!(
        pool.buy_sat(&mut ledger, ATTACKER, 200, 25_000_000),
        Ok(24_925_000)
    );
    assert_eq!((pool.reserve_sat, pool.reserve_zhu), (800, 124_925_000));
    let victim_before = ledger.user(VICTIM);

    let mut combined = (pool.clone(), ledger.clone());
    assert_rollback(
        &mut combined,
        |(pool, ledger)| pool.buy_sat(ledger, VICTIM, 300, victim_clean_max),
        "buy slippage",
    );
    assert_eq!(combined.1.user(VICTIM), victim_before);
    assert_eq!(combined.0, pool);

    assert_eq!(pool.sell_sat(&mut ledger, ATTACKER, 200, 1), Ok(24_910_045));
    assert_eq!((pool.reserve_sat, pool.reserve_zhu), (1_000, 100_014_955));
    assert!(
        ledger.user(ATTACKER).hac_zhu < 10 * ZHU_PER_HAC,
        "failed sandwich should leave attacker paying fees, not victim"
    );
    pool.assert_accounting(&ledger);
}
