use field::Address;
use serde_json::json;
use sys::Account;

use crate::testing::*;

const CONTRACT: &str = "V4PerpMarginHarness";
const FEE: &str = "1:248";
const GAS_STD: u8 = 96;
const GAS_HIGH: u8 = 220;

const SPONSOR_PASSWORD: &str = "123457";
const LONG_PASSWORD: &str = "v4_perp_long";
const SHORT_PASSWORD: &str = "v4_perp_short";
const LIQUIDATOR_PASSWORD: &str = "v4_perp_liquidator";
const ORACLE_PASSWORD: &str = "v4_perp_oracle";
const FUNDING_RECEIVER_PASSWORD: &str = "v4_perp_funding_receiver";

const ZHU_PER_HAC: u64 = 100_000_000;
const ACTOR_FUND_ZHU: u64 = 2_000 * ZHU_PER_HAC;
const PRICE_100: u64 = 100 * ZHU_PER_HAC;
const PRICE_70: u64 = 70 * ZHU_PER_HAC;
const PRICE_110: u64 = 110 * ZHU_PER_HAC;

const LONG_INITIAL_MARGIN: u64 = 30 * ZHU_PER_HAC;
const LONG_MARGIN_TOP_UP: u64 = 10 * ZHU_PER_HAC;
const LONG_SIZE: u64 = 100 * ZHU_PER_HAC;
const SHORT_MARGIN: u64 = 20 * ZHU_PER_HAC;
const SHORT_SIZE: u64 = 20 * ZHU_PER_HAC;
const FUNDING_FEE: u64 = ZHU_PER_HAC;
const LIQUIDATION_CLOSE_SIZE: u64 = 40 * ZHU_PER_HAC;
const LIQUIDATION_PENALTY: u64 = 2 * ZHU_PER_HAC;

#[derive(Clone)]
struct Roles {
    long: String,
    short: String,
    liquidator: String,
    oracle: String,
    funding_receiver: String,
}

pub fn register(registry: &mut TestRegistry) {
    register_perp_margin_liquidation_flow(registry);
}

pub fn v4_perp_margin_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract V4PerpMarginHarness {
    const PRECISION = 10000
    const SIDE_LONG = 1
    const SIDE_SHORT = 2
    const INITIAL_MARGIN_BPS = 3000
    const MAINTENANCE_BPS = 1000
    const MAX_LIQUIDATION_BPS = 5000
    const LIQUIDATION_PENALTY_BPS = 500
    const MAX_PRICE_AGE_BLOCKS = 10

    abstract PayableHAC(from_addr: address, hacash: bytes) {
        var expected = memory_get("v4_margin_expected")
        assert expected is not nil
        var zhu = hac_to_zhu(hacash)
        assert zhu == (expected as u128)
        memory_put("v4_margin_expected", nil)
        return 0
    }

    abstract PermitHAC(to_addr: address, hacash: bytes) {
        var out = memory_get("v4_out_hac")
        assert out is not nil
        assert hacash == (out as bytes)
        memory_put("v4_out_hac", nil)
        return 0
    }

    function external init_oracle(source: address, receiver: address) -> u32 {
        assert storage_load("oracle_source") is nil
        self.save_addr("oracle_source", source)
        self.save_addr("funding_receiver", receiver)
        return 0
    }

    function external set_price(price_zhu: u64) -> u32 {
        assert price_zhu > 0
        assert tx_main_addr() == self.load_addr("oracle_source")
        self.save_u64("price_zhu", price_zhu)
        self.save_u64("price_block", block_height())
        return 0
    }

    function external prepare_open(side: u64, margin_zhu: u64, size_zhu: u64, entry_price_zhu: u64) -> u32 {
        assert side == SIDE_LONG || side == SIDE_SHORT
        assert margin_zhu > 0 && size_zhu > 0 && entry_price_zhu > 0
        self.assert_price_usable()
        assert entry_price_zhu == self.load_u64("price_zhu")

        var addr = tx_main_addr()
        assert self.load_size(addr) == 0
        assert ((margin_zhu as u128) * (PRECISION as u128)) >= ((size_zhu as u128) * (INITIAL_MARGIN_BPS as u128))

        self.save_side(addr, side)
        self.save_entry(addr, entry_price_zhu)
        self.save_size(addr, size_zhu as u128)
        self.save_margin(addr, margin_zhu as u128)
        self.save_total_open(self.load_total_open() + (size_zhu as u128))
        self.save_total_margin(self.load_total_margin() + (margin_zhu as u128))
        memory_put("v4_margin_expected", margin_zhu as u128)
        return 0
    }

    function external prepare_add_margin(amount_zhu: u64) -> u32 {
        assert amount_zhu > 0
        var addr = tx_main_addr()
        assert self.load_size(addr) > 0
        self.save_margin(addr, self.load_margin(addr) + (amount_zhu as u128))
        self.save_total_margin(self.load_total_margin() + (amount_zhu as u128))
        memory_put("v4_margin_expected", amount_zhu as u128)
        return 0
    }

    function external apply_funding(trader: address, receiver: address, funding_bps: u64) -> u64 {
        self.assert_price_usable()
        assert tx_main_addr() == self.load_addr("oracle_source")
        assert receiver == self.load_addr("funding_receiver")
        assert self.load_side(trader) == SIDE_LONG
        assert funding_bps > 0

        var fee = self.load_size(trader) * (funding_bps as u128) / (PRECISION as u128)
        assert fee > 0
        var margin = self.load_margin(trader)
        assert margin >= fee

        self.save_margin(trader, margin - fee)
        self.save_total_margin(self.load_total_margin() - fee)
        self.save_u128(trader ++ "_funding_paid", self.load_u128(trader ++ "_funding_paid") + fee)
        self.save_u128(receiver ++ "_funding_claim", self.load_u128(receiver ++ "_funding_claim") + fee)
        return fee as u64
    }

    function external prepare_claim_funding(amount_zhu: u64) -> u64 {
        assert amount_zhu > 0
        var receiver = tx_main_addr()
        assert receiver == self.load_addr("funding_receiver")
        var claim = self.load_u128(receiver ++ "_funding_claim")
        assert claim >= (amount_zhu as u128)
        self.save_u128(receiver ++ "_funding_claim", claim - (amount_zhu as u128))
        memory_put("v4_out_hac", zhu_to_hac(amount_zhu))
        return amount_zhu
    }

    function external prepare_liquidate(trader: address, close_zhu: u64) -> u64 {
        self.assert_price_usable()
        assert close_zhu > 0
        assert self.load_size(trader) > 0
        assert self.health_bps_of(trader) < PRECISION

        var size = self.load_size(trader)
        var close_size = close_zhu as u128
        assert size >= close_size
        assert close_size <= (size * (MAX_LIQUIDATION_BPS as u128) / (PRECISION as u128))

        var loss = self.unrealized_loss_of(trader) * close_size / size
        var gain = self.unrealized_gain_of(trader) * close_size / size
        var penalty = close_size * (LIQUIDATION_PENALTY_BPS as u128) / (PRECISION as u128)
        var margin = self.load_margin(trader)
        assert margin + gain >= loss + penalty

        self.save_margin(trader, margin + gain - loss - penalty)
        self.save_size(trader, size - close_size)
        self.save_total_margin(self.load_total_margin() + gain - loss - penalty)
        self.save_total_open(self.load_total_open() - close_size)
        self.save_u128(trader ++ "_realized_gain", self.load_u128(trader ++ "_realized_gain") + gain)
        self.save_u128(trader ++ "_realized_loss", self.load_u128(trader ++ "_realized_loss") + loss)
        self.save_u128(trader ++ "_liq_penalty", self.load_u128(trader ++ "_liq_penalty") + penalty)
        self.save_u128("last_liq_close", close_size)
        self.save_u128("last_liq_penalty", penalty)

        memory_put("v4_out_hac", zhu_to_hac(penalty as u64))
        return penalty as u64
    }

    function external prepare_close() -> u64 {
        self.assert_price_usable()
        var addr = tx_main_addr()
        var size = self.load_size(addr)
        assert size > 0

        var margin = self.load_margin(addr)
        var gain = self.unrealized_gain_of(addr)
        var loss = self.unrealized_loss_of(addr)
        assert margin + gain >= loss
        var payout = margin + gain - loss

        self.save_u128(addr ++ "_realized_gain", self.load_u128(addr ++ "_realized_gain") + gain)
        self.save_u128(addr ++ "_realized_loss", self.load_u128(addr ++ "_realized_loss") + loss)
        self.save_total_open(self.load_total_open() - size)
        self.save_total_margin(self.load_total_margin() - margin)
        self.save_margin(addr, 0)
        self.save_size(addr, 0)
        self.save_side(addr, 0)
        self.save_entry(addr, 0)

        memory_put("v4_out_hac", zhu_to_hac(payout as u64))
        return payout as u64
    }

    function external ircode get_price() -> u64 {
        return self.load_u64("price_zhu")
    }

    function external ircode get_price_age() -> u64 {
        var pb = self.load_u64("price_block")
        if pb == 0 { return 0 }
        return block_height() - pb
    }

    function external ircode get_margin(addr: address) -> u128 {
        return self.load_margin(addr)
    }

    function external ircode get_size(addr: address) -> u128 {
        return self.load_size(addr)
    }

    function external ircode get_side(addr: address) -> u64 {
        return self.load_side(addr)
    }

    function external ircode get_entry_price(addr: address) -> u64 {
        return self.load_entry(addr)
    }

    function external ircode get_unrealized_gain(addr: address) -> u128 {
        return self.unrealized_gain_of(addr)
    }

    function external ircode get_unrealized_loss(addr: address) -> u128 {
        return self.unrealized_loss_of(addr)
    }

    function external ircode get_equity(addr: address) -> u128 {
        return self.equity_of(addr)
    }

    function external ircode get_health_bps(addr: address) -> u128 {
        return self.health_bps_of(addr)
    }

    function external ircode get_realized_gain(addr: address) -> u128 {
        return self.load_u128(addr ++ "_realized_gain")
    }

    function external ircode get_realized_loss(addr: address) -> u128 {
        return self.load_u128(addr ++ "_realized_loss")
    }

    function external ircode get_funding_paid(addr: address) -> u128 {
        return self.load_u128(addr ++ "_funding_paid")
    }

    function external ircode get_liq_penalty(addr: address) -> u128 {
        return self.load_u128(addr ++ "_liq_penalty")
    }

    function external ircode get_funding_claim(addr: address) -> u128 {
        return self.load_u128(addr ++ "_funding_claim")
    }

    function external ircode get_total_margin() -> u128 {
        return self.load_total_margin()
    }

    function external ircode get_total_open_notional() -> u128 {
        return self.load_total_open()
    }

    function external ircode get_last_liq_close() -> u128 {
        return self.load_u128("last_liq_close")
    }

    function external ircode get_last_liq_penalty() -> u128 {
        return self.load_u128("last_liq_penalty")
    }

    function assert_price_usable() -> u32 {
        assert self.load_u64("price_zhu") > 0
        assert block_height() >= self.load_u64("price_block")
        assert block_height() - self.load_u64("price_block") <= MAX_PRICE_AGE_BLOCKS
        return 0
    }

    function unrealized_gain_of(addr: address) -> u128 {
        var side = self.load_side(addr)
        var entry = self.load_entry(addr)
        var price = self.load_u64("price_zhu")
        var size = self.load_size(addr)
        if side == SIDE_LONG {
            if price > entry {
                return ((price - entry) as u128) * size / (entry as u128)
            }
            return 0
        }
        if side == SIDE_SHORT {
            if entry > price {
                return ((entry - price) as u128) * size / (entry as u128)
            }
            return 0
        }
        return 0
    }

    function unrealized_loss_of(addr: address) -> u128 {
        var side = self.load_side(addr)
        var entry = self.load_entry(addr)
        var price = self.load_u64("price_zhu")
        var size = self.load_size(addr)
        if side == SIDE_LONG {
            if entry > price {
                return ((entry - price) as u128) * size / (entry as u128)
            }
            return 0
        }
        if side == SIDE_SHORT {
            if price > entry {
                return ((price - entry) as u128) * size / (entry as u128)
            }
            return 0
        }
        return 0
    }

    function equity_of(addr: address) -> u128 {
        var margin = self.load_margin(addr)
        var gain = self.unrealized_gain_of(addr)
        var loss = self.unrealized_loss_of(addr)
        if margin + gain > loss {
            return margin + gain - loss
        }
        return 0
    }

    function maintenance_of(addr: address) -> u128 {
        return self.load_size(addr) * (MAINTENANCE_BPS as u128) / (PRECISION as u128)
    }

    function health_bps_of(addr: address) -> u128 {
        var maint = self.maintenance_of(addr)
        if maint == 0 {
            return 999999999
        }
        return self.equity_of(addr) * (PRECISION as u128) / maint
    }

    function load_margin(addr: address) -> u128 {
        return self.load_u128(addr ++ "_margin")
    }

    function save_margin(addr: address, value: u128) -> u32 {
        return self.save_u128(addr ++ "_margin", value)
    }

    function load_size(addr: address) -> u128 {
        return self.load_u128(addr ++ "_size")
    }

    function save_size(addr: address, value: u128) -> u32 {
        return self.save_u128(addr ++ "_size", value)
    }

    function load_side(addr: address) -> u64 {
        return self.load_u64(addr ++ "_side")
    }

    function save_side(addr: address, value: u64) -> u32 {
        return self.save_u64(addr ++ "_side", value)
    }

    function load_entry(addr: address) -> u64 {
        return self.load_u64(addr ++ "_entry")
    }

    function save_entry(addr: address, value: u64) -> u32 {
        return self.save_u64(addr ++ "_entry", value)
    }

    function load_total_margin() -> u128 {
        return self.load_u128("total_margin")
    }

    function save_total_margin(value: u128) -> u32 {
        return self.save_u128("total_margin", value)
    }

    function load_total_open() -> u128 {
        return self.load_u128("total_open")
    }

    function save_total_open(value: u128) -> u32 {
        return self.save_u128("total_open", value)
    }

    function load_u64(key: bytes) -> u64 {
        var val = storage_load(key)
        if val is nil { return 0 }
        return val as u64
    }

    function load_u128(key: bytes) -> u128 {
        var val = storage_load(key)
        if val is nil { return 0 }
        return val as u128
    }

    function load_addr(key: bytes) -> address {
        var val = storage_load(key)
        assert val is not nil
        return val as address
    }

    function save_u64(key: bytes, value: u64) -> u32 {
        var old = storage_load(key)
        if value == 0 {
            if old is not nil { storage_del(key) }
            return 0
        }
        if old is nil {
            storage_new(key, value, 100)
        } else {
            storage_edit(key, value)
        }
        return 0
    }

    function save_u128(key: bytes, value: u128) -> u32 {
        var old = storage_load(key)
        if value == 0 {
            if old is not nil { storage_del(key) }
            return 0
        }
        var data = value as bytes
        if old is nil {
            storage_new(key, data, 100)
        } else {
            storage_edit(key, data)
        }
        return 0
    }

    function save_addr(key: bytes, value: address) -> u32 {
        var old = storage_load(key)
        if old is nil {
            storage_new(key, value, 100)
        } else {
            storage_edit(key, value)
        }
        return 0
    }
}
"#
    .to_string()
}

fn register_perp_margin_liquidation_flow(registry: &mut TestRegistry) {
    let roles = roles();

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "V4.FLOW.PERP.MARGIN.LIQ",
            "V4 perp margin liquidation fallback flow",
            "Self-contained perp harness: long/short open, long adds margin, oracle applies funding, receiver claims funding, price shock triggers partial liquidation, and both positions close with realized PnL checks.",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: vec![make_contract_source(CONTRACT, &v4_perp_margin_contract())],
        steps: {
            let mut steps = deploy_steps();

            for (addr, zhu, desc) in [
                (&roles.long, ACTOR_FUND_ZHU, "Fund long trader"),
                (&roles.short, ACTOR_FUND_ZHU, "Fund short trader"),
                (&roles.liquidator, ACTOR_FUND_ZHU, "Fund liquidator"),
                (&roles.oracle, ACTOR_FUND_ZHU, "Fund oracle source"),
                (
                    &roles.funding_receiver,
                    ACTOR_FUND_ZHU,
                    "Fund funding receiver",
                ),
            ] {
                steps.push(fund_hac(addr, zhu, desc));
                steps.extend(mint_verify(&format!("Mint {desc}")));
            }

            steps.push(init_oracle_step(&roles.oracle, &roles.funding_receiver));
            steps.extend(mint_verify("Mint oracle initialization"));

            steps.push(set_price_step(
                ORACLE_PASSWORD,
                PRICE_100,
                "Oracle posts entry price 100",
            ));
            steps.extend(mint_verify("Mint initial oracle price"));
            steps.push(sandbox("get_price", ""));
            steps.push(verify_eq(PRICE_100));

            steps.push(open_position_step(
                LONG_PASSWORD,
                1,
                LONG_INITIAL_MARGIN,
                LONG_SIZE,
                PRICE_100,
                "Long trader opens 100 HAC notional with 30 HAC margin",
            ));
            steps.extend(mint_verify("Mint long open"));
            steps.push(sandbox("get_margin", addr_param(&roles.long)));
            steps.push(verify_eq(LONG_INITIAL_MARGIN));
            steps.push(sandbox("get_size", addr_param(&roles.long)));
            steps.push(verify_eq(LONG_SIZE));
            steps.push(sandbox("get_entry_price", addr_param(&roles.long)));
            steps.push(verify_eq(PRICE_100));

            steps.push(add_margin_step(
                LONG_PASSWORD,
                LONG_MARGIN_TOP_UP,
                "Long trader adds 10 HAC margin",
            ));
            steps.extend(mint_verify("Mint long margin top-up"));
            steps.push(sandbox("get_margin", addr_param(&roles.long)));
            steps.push(verify_eq(40 * ZHU_PER_HAC));

            steps.push(open_position_step(
                SHORT_PASSWORD,
                2,
                SHORT_MARGIN,
                SHORT_SIZE,
                PRICE_100,
                "Short trader opens 20 HAC notional with 20 HAC margin",
            ));
            steps.extend(mint_verify("Mint short open"));
            steps.push(sandbox("get_total_open_notional", ""));
            steps.push(verify_eq(LONG_SIZE + SHORT_SIZE));
            steps.push(sandbox("get_total_margin", ""));
            steps.push(verify_eq(60 * ZHU_PER_HAC));

            steps.push(apply_funding_step(
                ORACLE_PASSWORD,
                &roles.long,
                &roles.funding_receiver,
                100,
                "Oracle applies 1 percent funding from long to receiver",
            ));
            steps.extend(mint_verify("Mint funding accrual"));
            steps.push(sandbox("get_margin", addr_param(&roles.long)));
            steps.push(verify_eq(39 * ZHU_PER_HAC));
            steps.push(sandbox("get_funding_paid", addr_param(&roles.long)));
            steps.push(verify_eq(FUNDING_FEE));
            steps.push(sandbox(
                "get_funding_claim",
                addr_param(&roles.funding_receiver),
            ));
            steps.push(verify_eq(FUNDING_FEE));

            steps.push(claim_funding_step(
                FUNDING_RECEIVER_PASSWORD,
                FUNDING_FEE,
                "Funding receiver claims accrued funding",
            ));
            steps.extend(mint_verify("Mint funding receiver claim"));
            steps.push(sandbox(
                "get_funding_claim",
                addr_param(&roles.funding_receiver),
            ));
            steps.push(verify_eq(0));

            steps.push(advance(1, "Advance before price shock"));
            steps.push(set_price_step(
                ORACLE_PASSWORD,
                PRICE_70,
                "Oracle drops mark price to 70",
            ));
            steps.extend(mint_verify("Mint liquidation price"));
            steps.push(advance(1, "Advance after liquidation price"));
            steps.push(sandbox("get_unrealized_loss", addr_param(&roles.long)));
            steps.push(verify_eq(30 * ZHU_PER_HAC));
            steps.push(sandbox("get_equity", addr_param(&roles.long)));
            steps.push(verify_eq(9 * ZHU_PER_HAC));
            steps.push(sandbox("get_health_bps", addr_param(&roles.long)));
            steps.push(verify_eq(9000));

            steps.push(liquidate_step(
                LIQUIDATOR_PASSWORD,
                &roles.long,
                LIQUIDATION_CLOSE_SIZE,
                "Liquidator partially liquidates unhealthy long",
            ));
            steps.extend(mint_verify("Mint partial liquidation"));
            steps.push(sandbox("get_size", addr_param(&roles.long)));
            steps.push(verify_eq(60 * ZHU_PER_HAC));
            steps.push(sandbox("get_margin", addr_param(&roles.long)));
            steps.push(verify_eq(25 * ZHU_PER_HAC));
            steps.push(sandbox("get_realized_loss", addr_param(&roles.long)));
            steps.push(verify_eq(12 * ZHU_PER_HAC));
            steps.push(sandbox("get_liq_penalty", addr_param(&roles.long)));
            steps.push(verify_eq(LIQUIDATION_PENALTY));
            steps.push(sandbox("get_last_liq_close", ""));
            steps.push(verify_eq(LIQUIDATION_CLOSE_SIZE));
            steps.push(sandbox("get_health_bps", addr_param(&roles.long)));
            steps.push(verify_eq(11666));

            steps.push(close_position_step(
                SHORT_PASSWORD,
                "Short trader closes profitable position at 70",
            ));
            steps.extend(mint_verify("Mint short close"));
            steps.push(sandbox("get_size", addr_param(&roles.short)));
            steps.push(verify_eq(0));
            steps.push(sandbox("get_realized_gain", addr_param(&roles.short)));
            steps.push(verify_eq(6 * ZHU_PER_HAC));
            steps.push(sandbox("get_total_open_notional", ""));
            steps.push(verify_eq(60 * ZHU_PER_HAC));
            steps.push(sandbox("get_total_margin", ""));
            steps.push(verify_eq(25 * ZHU_PER_HAC));

            steps.push(set_price_step(
                ORACLE_PASSWORD,
                PRICE_110,
                "Oracle lifts mark price to 110 before long close",
            ));
            steps.extend(mint_verify("Mint recovery price"));
            steps.push(close_position_step(
                LONG_PASSWORD,
                "Long trader closes remaining position after recovery",
            ));
            steps.extend(mint_verify("Mint long close"));
            steps.push(sandbox("get_size", addr_param(&roles.long)));
            steps.push(verify_eq(0));
            steps.push(sandbox("get_realized_gain", addr_param(&roles.long)));
            steps.push(verify_eq(6 * ZHU_PER_HAC));
            steps.push(sandbox("get_realized_loss", addr_param(&roles.long)));
            steps.push(verify_eq(12 * ZHU_PER_HAC));
            steps.push(sandbox("get_margin", addr_param(&roles.long)));
            steps.push(verify_eq(0));
            steps.push(sandbox("get_total_open_notional", ""));
            steps.push(verify_eq(0));
            steps.push(sandbox("get_total_margin", ""));
            steps.push(verify_eq(0));

            steps
        },
    }));
}

fn roles() -> Roles {
    Roles {
        long: addr_for_password(LONG_PASSWORD),
        short: addr_for_password(SHORT_PASSWORD),
        liquidator: addr_for_password(LIQUIDATOR_PASSWORD),
        oracle: addr_for_password(ORACLE_PASSWORD),
        funding_receiver: addr_for_password(FUNDING_RECEIVER_PASSWORD),
    }
}

fn addr_for_password(password: &str) -> String {
    let acc = Account::create_by_password(password).expect("test password should derive account");
    Address::from(*acc.address()).to_readable()
}

fn addr_param(addr: &str) -> String {
    format!("{addr}:address")
}

fn deploy_steps() -> Vec<TestStep> {
    vec![
        TestStep::DeployContract {
            contract_name: CONTRACT.to_string(),
            description: format!("Deploy {CONTRACT}"),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "Mint deploy block".to_string(),
        },
        TestStep::MintBlockDrain {
            description: "Drain after deploy".to_string(),
        },
    ]
}

fn fund_hac(to: &str, zhu: u64, description: &str) -> TestStep {
    TestStep::SubmitTransaction {
        description: description.to_string(),
        password: SPONSOR_PASSWORD.to_string(),
        fee: FEE.to_string(),
        gas_max: GAS_STD,
        actions: vec![ActionData::new(
            1,
            "HacToTrs",
            json!({ "to": to, "zhu": zhu }),
        )],
    }
}

fn call_pool_as(password: &str, description: &str, fit_body: String) -> TestStep {
    TestStep::CallContractFitsh {
        description: description.to_string(),
        password: password.to_string(),
        fee: FEE.to_string(),
        gas_max: GAS_HIGH,
        lib_bindings: vec![("Pool".to_string(), CONTRACT.to_string())],
        fit_body,
    }
}

fn init_oracle_step(oracle: &str, receiver: &str) -> TestStep {
    call_pool_as(
        SPONSOR_PASSWORD,
        "Initialize perp oracle and funding receiver",
        format!("Pool.init_oracle({}, {})\nreturn 0", oracle, receiver),
    )
}

fn set_price_step(password: &str, price: u64, description: &str) -> TestStep {
    call_pool_as(
        password,
        description,
        format!("Pool.set_price({price} as u64)\nreturn 0"),
    )
}

fn open_position_step(
    password: &str,
    side: u64,
    margin: u64,
    size: u64,
    entry: u64,
    description: &str,
) -> TestStep {
    call_pool_as(
        password,
        description,
        format!(
            "var pool = address_ptr(1)\nPool.prepare_open({side} as u64, {margin} as u64, {size} as u64, {entry} as u64)\ntransfer_hac_to(pool, zhu_to_hac({margin} as u64))\nreturn 0"
        ),
    )
}

fn add_margin_step(password: &str, amount: u64, description: &str) -> TestStep {
    call_pool_as(
        password,
        description,
        format!(
            "var pool = address_ptr(1)\nPool.prepare_add_margin({amount} as u64)\ntransfer_hac_to(pool, zhu_to_hac({amount} as u64))\nreturn 0"
        ),
    )
}

fn apply_funding_step(
    password: &str,
    trader: &str,
    receiver: &str,
    funding_bps: u64,
    description: &str,
) -> TestStep {
    call_pool_as(
        password,
        description,
        format!("Pool.apply_funding({trader}, {receiver}, {funding_bps} as u64)\nreturn 0"),
    )
}

fn claim_funding_step(password: &str, amount: u64, description: &str) -> TestStep {
    call_pool_as(
        password,
        description,
        format!(
            "var pool = address_ptr(1)\nvar out = Pool.prepare_claim_funding({amount} as u64)\ntransfer_hac_from(pool, zhu_to_hac(out))\nreturn 0"
        ),
    )
}

fn liquidate_step(password: &str, trader: &str, close_size: u64, description: &str) -> TestStep {
    call_pool_as(
        password,
        description,
        format!(
            "var pool = address_ptr(1)\nvar penalty = Pool.prepare_liquidate({trader}, {close_size} as u64)\ntransfer_hac_from(pool, zhu_to_hac(penalty))\nreturn 0"
        ),
    )
}

fn close_position_step(password: &str, description: &str) -> TestStep {
    call_pool_as(
        password,
        description,
        "var pool = address_ptr(1)\nvar payout = Pool.prepare_close()\ntransfer_hac_from(pool, zhu_to_hac(payout))\nreturn 0"
            .to_string(),
    )
}

fn sandbox(function: &str, params: impl Into<String>) -> TestStep {
    TestStep::SandboxCall {
        description: format!("Query {function}"),
        contract_key: CONTRACT.to_string(),
        function: function.to_string(),
        params: params.into(),
    }
}

fn verify_eq(expected: impl ToString) -> TestStep {
    TestStep::Verify {
        description: format!("Expect {}", expected.to_string()),
        assertion: Assertion::ReturnEquals {
            expected: expected.to_string(),
        },
    }
}

fn mint_verify(description: &str) -> Vec<TestStep> {
    vec![
        TestStep::MintBlock {
            description: description.to_string(),
        },
        TestStep::Verify {
            description: "Last tx should succeed".to_string(),
            assertion: Assertion::TxSuccess,
        },
        TestStep::MintBlockDrain {
            description: format!("Drain after {description}"),
        },
    ]
}

fn advance(blocks: u64, description: &str) -> TestStep {
    TestStep::EnsureHeightAdvance {
        description: description.to_string(),
        blocks,
        password: SPONSOR_PASSWORD.to_string(),
        fee: FEE.to_string(),
        to: addr_for_password(LONG_PASSWORD),
    }
}
