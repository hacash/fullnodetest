use field::Address;
use serde_json::json;
use sys::Account;

use crate::testing::diamonds;
use crate::testing::*;

const GAS_STD: u8 = 96;
const GAS_HIGH: u8 = 220;
const FEE: &str = "1:248";

const LP_PASSWORD: &str = "123457";
const BORROWER_PASSWORD: &str = "123456";
const LIQUIDATOR_PASSWORD: &str = "123458";
const ORACLE_PASSWORD: &str = "123459";
const ATTACKER_PASSWORD: &str = "123460";

const LP_ADDR: &str = "18dekVcACnj6Tbd69SsexVMQ5KLBZZfn5K";
const BORROWER_ADDR: &str = "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9";

const ZHU_PER_HAC: u64 = 100_000_000;
const ACTOR_FUND_ZHU: u64 = 2_000 * ZHU_PER_HAC;
const PRICE_10_HAC: u64 = 10 * ZHU_PER_HAC;
const PRICE_5_HAC: u64 = 5 * ZHU_PER_HAC;
const PRICE_BAD_DEBT: u64 = 1;

const LP_DEPOSIT_ZHU: u64 = 100 * ZHU_PER_HAC;
const BORROW_ZHU: u64 = 60 * ZHU_PER_HAC;
const PARTIAL_LIQ_ZHU: u64 = 18 * ZHU_PER_HAC;
const SECOND_PARTIAL_LIQ_ZHU: u64 = 12 * ZHU_PER_HAC;
const POST_LIQ_DEBT_ZHU: u64 = 42 * ZHU_PER_HAC;
const MAX_BORROW_ZHU: u64 = 6_666_666_666;
const MAX_BORROW_MINUS_ONE_ZHU: u64 = MAX_BORROW_ZHU - 1;

#[derive(Clone)]
struct Roles {
    liquidator: String,
    oracle: String,
    attacker: String,
}

fn roles() -> Roles {
    Roles {
        liquidator: addr_for_password(LIQUIDATOR_PASSWORD),
        oracle: addr_for_password(ORACLE_PASSWORD),
        attacker: addr_for_password(ATTACKER_PASSWORD),
    }
}

fn addr_for_password(password: &str) -> String {
    let acc = Account::create_by_password(password).expect("test password should derive account");
    Address::from(*acc.address()).to_readable()
}

fn v4_lending_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract V4LendingLiquidation {
    const PRECISION = 10000
    const MIN_COLLATERAL_RATIO = 15000
    const LIQUIDATION_THRESHOLD = 15000
    const LIQUIDATION_BONUS_BPS = 500
    const MAX_LIQUIDATION_BPS = 3000
    const MAX_PRICE_AGE_BLOCKS = 5

    abstract PayableHAC(from_addr: address, hacash: bytes) {
        var zhu = hac_to_zhu(hacash)
        assert zhu > 0

        var repay = memory_get("v4_repay_zhu")
        if repay is not nil {
            assert zhu >= (repay as u128)
            self.apply_repay(from_addr, repay as u128)
            memory_put("v4_repay_zhu", nil)
            return 0
        }

        var liq = memory_get("v4_liq_zhu")
        if liq is not nil {
            assert zhu >= (liq as u128)
            memory_put("v4_liq_zhu", nil)
            return 0
        }

        self.deposit_liquidity(from_addr, zhu)
        return 0
    }

    abstract PayableHACD(from_addr: address, dianum: u32, diamonds: bytes) {
        assert dianum > 0
        var coll = self.load_collateral(from_addr)
        self.save_collateral(from_addr, coll + (dianum as u64))
        self.save_total_collateral(self.load_total_collateral() + (dianum as u64))
        self.save_collateral_names(from_addr, self.load_collateral_names(from_addr) ++ diamonds)
        return 0
    }

    abstract PermitHAC(to_addr: address, hacash: bytes) {
        var out = memory_get("v4_out_hac")
        assert out is not nil
        assert hacash == (out as bytes)
        memory_put("v4_out_hac", nil)
        return 0
    }

    abstract PermitHACD(to_addr: address, dianum: u32, diamonds: bytes) {
        var out = memory_get("v4_out_dianum")
        assert out is not nil
        assert dianum == (out as u32)
        memory_put("v4_out_dianum", nil)
        return 0
    }

    function external init_oracle(source: address) -> u32 {
        var old = storage_load("oracle_source")
        assert old is nil
        self.save_addr("oracle_source", source)
        return 0
    }

    function external set_price(price_zhu_per_hacd: u64) -> u32 {
        assert price_zhu_per_hacd > 0
        var src = storage_load("oracle_source")
        assert src is not nil
        assert tx_main_addr() == (src as address)
        self.save_u64("price_zhu", price_zhu_per_hacd)
        self.save_u64("price_block", block_height())
        return 0
    }

    function external prepare_borrow(zhu: u64) -> u32 {
        assert zhu > 0
        self.assert_price_usable()
        var addr = tx_main_addr()
        var coll = self.load_collateral(addr)
        assert coll > 0

        var debt = self.load_borrowed(addr)
        var new_debt = debt + (zhu as u128)
        var value = self.collateral_value_zhu(coll)
        assert value * (PRECISION as u128) >= new_debt * (MIN_COLLATERAL_RATIO as u128)

        var available = self.get_available_liquidity()
        assert available >= (zhu as u128)

        self.save_borrowed(addr, new_debt)
        self.save_total_borrowed(self.load_total_borrowed() + (zhu as u128))
        memory_put("v4_out_hac", zhu_to_hac(zhu))
        return 0
    }

    function external prepare_repay(zhu: u64) -> u32 {
        assert zhu > 0
        var debt = self.load_borrowed(tx_main_addr())
        assert debt >= (zhu as u128)
        memory_put("v4_repay_zhu", zhu as u128)
        return 0
    }

    function external prepare_withdraw(zhu: u64) -> u32 {
        assert zhu > 0
        var addr = tx_main_addr()
        var dep = self.load_deposit(addr)
        assert dep >= (zhu as u128)
        var available = self.get_available_liquidity()
        assert available >= (zhu as u128)
        self.save_deposit(addr, dep - (zhu as u128))
        self.save_total_deposited(self.load_total_deposited() - (zhu as u128))
        memory_put("v4_out_hac", zhu_to_hac(zhu))
        return 0
    }

    function external prepare_withdraw_collateral(dianum: u32) -> u32 {
        assert dianum > 0
        self.assert_price_usable()
        var addr = tx_main_addr()
        var coll = self.load_collateral(addr)
        assert coll >= (dianum as u64)
        var debt = self.load_borrowed(addr)
        var remain = coll - (dianum as u64)
        if debt > 0 {
            var value = self.collateral_value_zhu(remain)
            assert value * (PRECISION as u128) >= debt * (MIN_COLLATERAL_RATIO as u128)
        }
        self.save_collateral(addr, remain)
        self.save_total_collateral(self.load_total_collateral() - (dianum as u64))
        memory_put("v4_out_dianum", dianum)
        return dianum
    }

    function external prepare_liquidate(borrower: address, repay_zhu: u64) -> u32 {
        assert repay_zhu > 0
        assert tx_main_addr() != borrower
        self.assert_price_usable()

        var coll = self.load_collateral(borrower)
        var debt = self.load_borrowed(borrower)
        assert coll > 0
        assert debt > 0
        assert self.health_bps_of(borrower) < LIQUIDATION_THRESHOLD

        var repay = repay_zhu as u128
        assert repay <= debt
        var max_repay = debt * (MAX_LIQUIDATION_BPS as u128) / (PRECISION as u128)
        assert repay <= max_repay

        var price = self.load_price_zhu() as u128
        var seize_raw = self.ceil_div(
            repay * ((PRECISION + LIQUIDATION_BONUS_BPS) as u128),
            price * (PRECISION as u128)
        )
        assert seize_raw > 0

        var seized = seize_raw as u64
        if seize_raw >= (coll as u128) {
            seized = coll
            var remaining_debt = debt - repay
            self.save_bad_debt(self.load_bad_debt() + remaining_debt)
        }

        self.save_borrowed(borrower, debt - repay)
        self.save_total_borrowed(self.load_total_borrowed() - repay)
        self.save_collateral(borrower, coll - seized)
        self.save_total_collateral(self.load_total_collateral() - seized)
        self.save_u64("last_seized", seized)

        memory_put("v4_liq_zhu", repay)
        memory_put("v4_out_dianum", seized as u32)
        return seized as u32
    }

    function external ircode get_deposit(addr: address) -> u128 {
        return self.load_deposit(addr)
    }

    function external ircode get_borrowed(addr: address) -> u128 {
        return self.load_borrowed(addr)
    }

    function external ircode get_collateral(addr: address) -> u64 {
        return self.load_collateral(addr)
    }

    function external ircode get_total_deposited() -> u128 {
        return self.load_total_deposited()
    }

    function external ircode get_total_borrowed() -> u128 {
        return self.load_total_borrowed()
    }

    function external ircode get_total_collateral() -> u64 {
        return self.load_total_collateral()
    }

    function external ircode get_available_liquidity() -> u128 {
        var dep = self.load_total_deposited()
        var bor = self.load_total_borrowed()
        if dep <= bor { return 0 }
        return dep - bor
    }

    function external ircode get_health_bps(addr: address) -> u64 {
        return self.health_bps_of(addr)
    }

    function external ircode get_price() -> u64 {
        return self.load_price_zhu()
    }

    function external ircode get_price_age() -> u64 {
        var blk = self.load_u64("price_block")
        if blk == 0 { return 0 }
        return block_height() - blk
    }

    function external ircode is_price_valid() -> u32 {
        var p = self.load_price_zhu()
        var b = self.load_u64("price_block")
        if p == 0 || b == 0 { return 0 }
        var h = block_height()
        if h <= b { return 0 }
        if (h - b) > MAX_PRICE_AGE_BLOCKS { return 0 }
        return 1
    }

    function external ircode get_last_seized() -> u64 {
        return self.load_u64("last_seized")
    }

    function external ircode get_bad_debt() -> u128 {
        var val = storage_load("bad_debt")
        if val is nil { return 0 }
        return val as u128
    }

    function deposit_liquidity(addr: address, zhu: u128) -> u32 {
        self.save_deposit(addr, self.load_deposit(addr) + zhu)
        self.save_total_deposited(self.load_total_deposited() + zhu)
        return 0
    }

    function apply_repay(addr: address, zhu: u128) -> u32 {
        var debt = self.load_borrowed(addr)
        assert debt >= zhu
        self.save_borrowed(addr, debt - zhu)
        self.save_total_borrowed(self.load_total_borrowed() - zhu)
        return 0
    }

    function assert_price_usable() -> u32 {
        assert self.is_price_valid() == 1
        return 0
    }

    function health_bps_of(addr: address) -> u64 {
        var debt = self.load_borrowed(addr)
        if debt == 0 { return 0 }
        var value = self.collateral_value_zhu(self.load_collateral(addr))
        return ((value * (PRECISION as u128)) / debt) as u64
    }

    function collateral_value_zhu(dianum: u64) -> u128 {
        return (dianum as u128) * (self.load_price_zhu() as u128)
    }

    function ceil_div(n: u128, d: u128) -> u128 {
        assert d > 0
        return (n + d - 1) / d
    }

    function load_deposit(addr: address) -> u128 {
        var val = storage_load(addr ++ "_v4_deposit")
        if val is nil { return 0 }
        return val as u128
    }

    function save_deposit(addr: address, amount: u128) -> u32 {
        return self.save_u128(addr ++ "_v4_deposit", amount)
    }

    function load_borrowed(addr: address) -> u128 {
        var val = storage_load(addr ++ "_v4_borrowed")
        if val is nil { return 0 }
        return val as u128
    }

    function save_borrowed(addr: address, amount: u128) -> u32 {
        return self.save_u128(addr ++ "_v4_borrowed", amount)
    }

    function load_collateral(addr: address) -> u64 {
        return self.load_u64(addr ++ "_v4_collateral")
    }

    function save_collateral(addr: address, amount: u64) -> u32 {
        return self.save_u64(addr ++ "_v4_collateral", amount)
    }

    function load_collateral_names(addr: address) -> bytes {
        var val = storage_load(addr ++ "_v4_collateral_names")
        if val is nil { return "" as bytes }
        return val as bytes
    }

    function save_collateral_names(addr: address, names: bytes) -> u32 {
        var key = addr ++ "_v4_collateral_names"
        var old = storage_load(key)
        if size(names) == 0 {
            if old is not nil { storage_del(key) }
            return 0
        }
        if old is nil {
            storage_new(key, names, 100)
        } else {
            storage_edit(key, names)
        }
        return 0
    }

    function load_total_deposited() -> u128 {
        var val = storage_load("total_deposited")
        if val is nil { return 0 }
        return val as u128
    }

    function save_total_deposited(amount: u128) -> u32 {
        return self.save_u128("total_deposited", amount)
    }

    function load_total_borrowed() -> u128 {
        var val = storage_load("total_borrowed")
        if val is nil { return 0 }
        return val as u128
    }

    function save_total_borrowed(amount: u128) -> u32 {
        return self.save_u128("total_borrowed", amount)
    }

    function load_total_collateral() -> u64 {
        return self.load_u64("total_collateral")
    }

    function save_total_collateral(amount: u64) -> u32 {
        return self.save_u64("total_collateral", amount)
    }

    function load_price_zhu() -> u64 {
        return self.load_u64("price_zhu")
    }

    function load_bad_debt() -> u128 {
        var val = storage_load("bad_debt")
        if val is nil { return 0 }
        return val as u128
    }

    function save_bad_debt(amount: u128) -> u32 {
        return self.save_u128("bad_debt", amount)
    }

    function load_u64(key: bytes) -> u64 {
        var val = storage_load(key)
        if val is nil { return 0 }
        return val as u64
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

fn deploy_steps() -> Vec<TestStep> {
    vec![
        TestStep::DeployContract {
            contract_name: "V4LendingLiquidation".to_string(),
            description: "Deploy V4 lending liquidation harness".to_string(),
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

fn call_pool_as(password: &str, description: &str, fit_body: String, gas_max: u8) -> TestStep {
    TestStep::CallContractFitsh {
        description: description.to_string(),
        password: password.to_string(),
        fee: FEE.to_string(),
        gas_max,
        lib_bindings: vec![("Pool".to_string(), "V4LendingLiquidation".to_string())],
        fit_body,
    }
}

fn sandbox(function: &str, params: impl Into<String>) -> TestStep {
    TestStep::SandboxCall {
        description: format!("Query {}", function),
        contract_key: "V4LendingLiquidation".to_string(),
        function: function.to_string(),
        params: params.into(),
    }
}

fn verify_eq(expected: impl Into<String>) -> TestStep {
    let expected = expected.into();
    TestStep::Verify {
        description: format!("Expect {}", expected),
        assertion: Assertion::ReturnEquals { expected },
    }
}

fn expect_step_failure(description: &str, step: TestStep) -> TestStep {
    TestStep::ExpectStepFailure {
        description: description.to_string(),
        error_contains: None,
        step: Box::new(step),
    }
}

fn assert_account_state(steps: &mut Vec<TestStep>, addr: &str, borrowed_zhu: u64, collateral: u64) {
    steps.push(sandbox("get_borrowed", format!("{}:address", addr)));
    steps.push(verify_eq(borrowed_zhu.to_string()));
    steps.push(sandbox("get_collateral", format!("{}:address", addr)));
    steps.push(verify_eq(collateral.to_string()));
}

fn assert_pool_state(
    steps: &mut Vec<TestStep>,
    total_borrowed_zhu: u64,
    total_collateral: u64,
    bad_debt_zhu: u64,
) {
    steps.push(sandbox("get_total_borrowed", ""));
    steps.push(verify_eq(total_borrowed_zhu.to_string()));
    steps.push(sandbox("get_total_collateral", ""));
    steps.push(verify_eq(total_collateral.to_string()));
    steps.push(sandbox("get_bad_debt", ""));
    steps.push(verify_eq(bad_debt_zhu.to_string()));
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
            description: format!("Drain after {}", description),
        },
    ]
}

fn fund_hac(to: &str, zhu: u64, description: &str) -> TestStep {
    TestStep::SubmitTransaction {
        description: description.to_string(),
        password: LP_PASSWORD.to_string(),
        fee: FEE.to_string(),
        gas_max: GAS_STD,
        actions: vec![ActionData::new(
            1,
            "HacToTrs",
            json!({ "to": to, "zhu": zhu }),
        )],
    }
}

fn transfer_diamonds_to(to: &str, names: &[&str], description: &str) -> TestStep {
    TestStep::SubmitTransaction {
        description: description.to_string(),
        password: LP_PASSWORD.to_string(),
        fee: FEE.to_string(),
        gas_max: GAS_STD,
        actions: vec![ActionData::new(
            6,
            "DiaFromToTrs",
            json!({
                "from": LP_ADDR,
                "to": to,
                "diamonds": names.join(","),
            }),
        )],
    }
}

fn advance(blocks: u64, description: &str) -> TestStep {
    TestStep::EnsureHeightAdvance {
        description: description.to_string(),
        blocks,
        password: LP_PASSWORD.to_string(),
        fee: FEE.to_string(),
        to: BORROWER_ADDR.to_string(),
    }
}

fn init_oracle_step(oracle_addr: &str) -> TestStep {
    call_pool_as(
        LP_PASSWORD,
        "Initialize oracle source",
        format!("Pool.init_oracle({})\nreturn 0", oracle_addr),
        GAS_STD,
    )
}

fn set_price_step(password: &str, price_zhu: u64, description: &str) -> TestStep {
    call_pool_as(
        password,
        description,
        format!("Pool.set_price({} as u64)\nreturn 0", price_zhu),
        GAS_STD,
    )
}

fn deposit_liquidity_step(zhu: u64) -> TestStep {
    call_pool_as(
        LP_PASSWORD,
        "LP deposits HAC liquidity",
        format!(
            "var pool = address_ptr(1)\ntransfer_hac_to(pool, zhu_to_hac({} as u64))\nreturn 0",
            zhu
        ),
        GAS_HIGH,
    )
}

fn deposit_hacd_step(password: &str, names: &[&str], description: &str) -> TestStep {
    let mut body = "var pool = address_ptr(1)\n".to_string();
    for name in names {
        body.push_str(&format!("transfer_hacd_single_to(\"{}\", pool)\n", name));
    }
    body.push_str("return 0");
    call_pool_as(password, description, body, GAS_HIGH)
}

fn borrow_step(password: &str, zhu: u64, description: &str) -> TestStep {
    call_pool_as(
        password,
        description,
        format!(
            "var pool = address_ptr(1)\nPool.prepare_borrow({0} as u64)\ntransfer_hac_from(pool, zhu_to_hac({0} as u64))\nreturn 0",
            zhu
        ),
        GAS_HIGH,
    )
}

fn hacd_list_literal(names: &[&str]) -> String {
    assert!(names.len() <= 200, "HACD action list exceeds max 200 names");
    let mut bytes = Vec::with_capacity(1 + names.len() * 6);
    bytes.push(names.len() as u8);
    for name in names {
        assert_eq!(name.len(), 6, "HACD diamond names must be 6 bytes");
        bytes.extend_from_slice(name.as_bytes());
    }
    format!("0x{}", hex::encode(bytes))
}

fn liquidate_step(
    password: &str,
    borrower: &str,
    repay_zhu: u64,
    seized_names: &[&str],
    description: &str,
) -> TestStep {
    call_pool_as(
        password,
        description,
        format!(
            "var pool = address_ptr(1)\nPool.prepare_liquidate({}, {} as u64)\ntransfer_hac_to(pool, zhu_to_hac({} as u64))\ntransfer_hacd_from(pool, {})\nreturn 0",
            borrower,
            repay_zhu,
            repay_zhu,
            hacd_list_literal(seized_names)
        ),
        GAS_HIGH,
    )
}

fn repay_step(password: &str, zhu: u64) -> TestStep {
    call_pool_as(
        password,
        "Borrower repays remaining debt",
        format!(
            "var pool = address_ptr(1)\nPool.prepare_repay({0} as u64)\ntransfer_hac_to(pool, zhu_to_hac({0} as u64))\nreturn 0",
            zhu
        ),
        GAS_HIGH,
    )
}

fn withdraw_collateral_step(password: &str, dianum: u32, names: &[&str]) -> TestStep {
    call_pool_as(
        password,
        "Borrower withdraws remaining collateral",
        format!(
            "var pool = address_ptr(1)\nPool.prepare_withdraw_collateral({} as u32)\ntransfer_hacd_from(pool, {})\nreturn 0",
            dianum,
            hacd_list_literal(names)
        ),
        GAS_HIGH,
    )
}

fn withdraw_liquidity_step(zhu: u64) -> TestStep {
    call_pool_as(
        LP_PASSWORD,
        "LP withdraws liquidity",
        format!(
            "var pool = address_ptr(1)\nPool.prepare_withdraw({0} as u64)\ntransfer_hac_from(pool, zhu_to_hac({0} as u64))\nreturn 0",
            zhu
        ),
        GAS_HIGH,
    )
}

fn prepare_position(collateral_names: &[&str], price_zhu: u64, borrowed_zhu: u64) -> Vec<TestStep> {
    let roles = roles();
    let mut steps = deploy_steps();
    steps.push(fund_hac(
        BORROWER_ADDR,
        ACTOR_FUND_ZHU,
        "Fund borrower fees",
    ));
    steps.extend(mint_verify("Mint borrower funding"));
    steps.push(fund_hac(
        &roles.liquidator,
        ACTOR_FUND_ZHU,
        "Fund liquidator repayment balance",
    ));
    steps.extend(mint_verify("Mint liquidator funding"));
    steps.push(fund_hac(
        &roles.oracle,
        ACTOR_FUND_ZHU,
        "Fund oracle source",
    ));
    steps.extend(mint_verify("Mint oracle funding"));
    steps.push(transfer_diamonds_to(
        BORROWER_ADDR,
        collateral_names,
        "Transfer HACD collateral inventory to borrower",
    ));
    steps.extend(mint_verify("Mint borrower HACD inventory"));
    steps.push(init_oracle_step(&roles.oracle));
    steps.extend(mint_verify("Mint oracle init"));
    steps.push(deposit_liquidity_step(LP_DEPOSIT_ZHU));
    steps.extend(mint_verify("Mint LP deposit"));
    steps.push(deposit_hacd_step(
        BORROWER_PASSWORD,
        collateral_names,
        "Borrower deposits HACD collateral",
    ));
    steps.extend(mint_verify("Mint HACD collateral deposit"));
    steps.push(set_price_step(
        ORACLE_PASSWORD,
        price_zhu,
        "Oracle posts initial HACD price",
    ));
    steps.extend(mint_verify("Mint initial price"));
    steps.push(advance(1, "Advance past oracle same-block guard"));
    steps.push(borrow_step(
        BORROWER_PASSWORD,
        borrowed_zhu,
        "Borrower borrows against fresh price",
    ));
    steps.extend(mint_verify("Mint borrower borrow"));
    steps
}

pub fn register(registry: &mut TestRegistry) {
    register_lend_max_success(registry);
    register_lend_max_plus_one_failure(registry);
    register_lend_liq_success(registry);
    register_lend_liq_healthy_failure(registry);
    register_lend_liq_partial_multiple(registry);
    register_lend_bad_debt(registry);
    register_lend_withdraw_health_failure(registry);
    register_lend_oracle_same_block_failure(registry);
    register_lend_round_boundary(registry);
    register_cycle(registry);
    register_healthy_fail(registry);
    register_bonus_cap(registry);
    register_stale_price(registry);
    register_same_block_price(registry);
    register_bad_debt(registry);
}

fn lend_metadata(
    id: &str,
    name: &str,
    description: &str,
    expected: ExpectedOutcome,
) -> TestMetadata {
    TestMetadata::new(
        id,
        name,
        description,
        TestCategory::Contract,
        expected,
        TestPriority::P0,
    )
    .with_tags(TestTags::new().security().edge())
}

fn v4_lending_contracts() -> Vec<ContractSource> {
    vec![make_contract_source(
        "V4LendingLiquidation",
        &v4_lending_contract(),
    )]
}

fn register_lend_max_success(registry: &mut TestRegistry) {
    let names = diamonds::take(10);
    registry.register(Box::new(SimpleTestCase {
        metadata: lend_metadata(
            "V4.LEND.MAX.1",
            "Borrow exactly max borrow succeeds",
            "Borrowing the floor max amount at the 150 percent collateral boundary succeeds and records exact debt.",
            ExpectedOutcome::Success,
        ),
        contracts: v4_lending_contracts(),
        steps: {
            let mut steps = prepare_position(&names, PRICE_10_HAC, MAX_BORROW_ZHU);
            steps.push(sandbox("get_borrowed", format!("{}:address", BORROWER_ADDR)));
            steps.push(verify_eq(MAX_BORROW_ZHU.to_string()));
            steps.push(sandbox("get_health_bps", format!("{}:address", BORROWER_ADDR)));
            steps.push(verify_eq("15000"));
            steps
        },
    }));
}

fn register_lend_max_plus_one_failure(registry: &mut TestRegistry) {
    let names = diamonds::take(10);
    registry.register(Box::new(SimpleTestCase {
        metadata: lend_metadata(
            "V4.LEND.MAX.2",
            "Borrow max plus one fails",
            "Borrowing one zhu above the floor max collateral limit must fail.",
            ExpectedOutcome::Success,
        ),
        contracts: v4_lending_contracts(),
        steps: {
            let mut steps = prepare_position(&names, PRICE_10_HAC, MAX_BORROW_MINUS_ONE_ZHU);
            steps.push(expect_step_failure(
                "Borrower tries one zhu above the collateral cap",
                borrow_step(
                    BORROWER_PASSWORD,
                    2,
                    "Borrower tries one zhu above the collateral cap",
                ),
            ));
            assert_account_state(&mut steps, BORROWER_ADDR, MAX_BORROW_MINUS_ONE_ZHU, 10);
            assert_pool_state(&mut steps, MAX_BORROW_MINUS_ONE_ZHU, 10, 0);
            steps
        },
    }));
}

fn register_lend_liq_success(registry: &mut TestRegistry) {
    let names = diamonds::take(10);
    registry.register(Box::new(SimpleTestCase {
        metadata: lend_metadata(
            "V4.LEND.LIQ.1",
            "Oracle price drop triggers liquidation",
            "A lower oracle price makes the borrower unhealthy, then liquidation repays debt and seizes capped collateral.",
            ExpectedOutcome::Success,
        ),
        contracts: v4_lending_contracts(),
        steps: {
            let mut steps = prepare_position(&names, PRICE_10_HAC, BORROW_ZHU);
            steps.push(set_price_step(
                ORACLE_PASSWORD,
                PRICE_5_HAC,
                "Oracle lowers HACD price for direct liquidation test",
            ));
            steps.extend(mint_verify("Mint direct lower price"));
            steps.push(advance(1, "Advance past direct liquidation price block"));
            steps.push(liquidate_step(
                LIQUIDATOR_PASSWORD,
                BORROWER_ADDR,
                PARTIAL_LIQ_ZHU,
                &names[..4],
                "Liquidator executes direct partial liquidation",
            ));
            steps.extend(mint_verify("Mint direct partial liquidation"));
            steps.push(sandbox("get_borrowed", format!("{}:address", BORROWER_ADDR)));
            steps.push(verify_eq(POST_LIQ_DEBT_ZHU.to_string()));
            steps.push(sandbox("get_collateral", format!("{}:address", BORROWER_ADDR)));
            steps.push(verify_eq("6"));
            steps.push(sandbox("get_last_seized", ""));
            steps.push(verify_eq("4"));
            steps
        },
    }));
}

fn register_lend_liq_healthy_failure(registry: &mut TestRegistry) {
    let names = diamonds::take(10);
    registry.register(Box::new(SimpleTestCase {
        metadata: lend_metadata(
            "V4.LEND.LIQ.2",
            "Healthy borrower liquidation fails",
            "Liquidation against a borrower at 16666 bps health must fail.",
            ExpectedOutcome::Success,
        ),
        contracts: v4_lending_contracts(),
        steps: {
            let mut steps = prepare_position(&names, PRICE_10_HAC, BORROW_ZHU);
            steps.push(expect_step_failure(
                "Mint direct healthy liquidation attempt",
                liquidate_step(
                    LIQUIDATOR_PASSWORD,
                    BORROWER_ADDR,
                    PARTIAL_LIQ_ZHU,
                    &names[..4],
                    "Try direct liquidation while borrower is healthy",
                ),
            ));
            assert_account_state(&mut steps, BORROWER_ADDR, BORROW_ZHU, 10);
            assert_pool_state(&mut steps, BORROW_ZHU, 10, 0);
            steps
        },
    }));
}

fn register_lend_liq_partial_multiple(registry: &mut TestRegistry) {
    let names = diamonds::take(10);
    registry.register(Box::new(SimpleTestCase {
        metadata: lend_metadata(
            "V4.LEND.LIQ.3",
            "Repeated partial liquidation respects caps",
            "Two partial liquidations stay within the close factor and do not create bad debt.",
            ExpectedOutcome::Success,
        ),
        contracts: v4_lending_contracts(),
        steps: {
            let mut steps = prepare_position(&names, PRICE_10_HAC, BORROW_ZHU);
            steps.push(set_price_step(
                ORACLE_PASSWORD,
                PRICE_5_HAC,
                "Oracle lowers HACD price for repeated partial liquidation",
            ));
            steps.extend(mint_verify("Mint repeated-liq lower price"));
            steps.push(advance(1, "Advance past repeated-liq price block"));
            steps.push(liquidate_step(
                LIQUIDATOR_PASSWORD,
                BORROWER_ADDR,
                PARTIAL_LIQ_ZHU,
                &names[..4],
                "First partial liquidation repays 30 percent",
            ));
            steps.extend(mint_verify("Mint first partial liquidation"));
            steps.push(liquidate_step(
                LIQUIDATOR_PASSWORD,
                BORROWER_ADDR,
                SECOND_PARTIAL_LIQ_ZHU,
                &names[4..7],
                "Second partial liquidation stays below the new close factor",
            ));
            steps.extend(mint_verify("Mint second partial liquidation"));
            steps.push(sandbox(
                "get_borrowed",
                format!("{}:address", BORROWER_ADDR),
            ));
            steps.push(verify_eq(
                (POST_LIQ_DEBT_ZHU - SECOND_PARTIAL_LIQ_ZHU).to_string(),
            ));
            steps.push(sandbox(
                "get_collateral",
                format!("{}:address", BORROWER_ADDR),
            ));
            steps.push(verify_eq("3"));
            steps.push(sandbox("get_bad_debt", ""));
            steps.push(verify_eq("0"));
            steps
        },
    }));
}

fn register_lend_bad_debt(registry: &mut TestRegistry) {
    let names = diamonds::take(10);
    registry.register(Box::new(SimpleTestCase {
        metadata: lend_metadata(
            "V4.LEND.BADDEBT.1",
            "Collapsed collateral records bad debt",
            "A near-zero collateral price liquidation seizes remaining collateral and records explicit bad debt.",
            ExpectedOutcome::Success,
        ),
        contracts: v4_lending_contracts(),
        steps: {
            let mut steps = prepare_position(&names, PRICE_10_HAC, BORROW_ZHU);
            steps.push(set_price_step(
                ORACLE_PASSWORD,
                PRICE_BAD_DEBT,
                "Oracle collapses HACD price for direct bad-debt test",
            ));
            steps.extend(mint_verify("Mint direct bad-debt price"));
            steps.push(advance(1, "Advance past direct bad-debt price block"));
            steps.push(liquidate_step(
                LIQUIDATOR_PASSWORD,
                BORROWER_ADDR,
                PARTIAL_LIQ_ZHU,
                &names[..],
                "Liquidation records bad debt without underflow",
            ));
            steps.extend(mint_verify("Mint direct bad-debt liquidation"));
            steps.push(sandbox("get_collateral", format!("{}:address", BORROWER_ADDR)));
            steps.push(verify_eq("0"));
            steps.push(sandbox("get_bad_debt", ""));
            steps.push(verify_eq(POST_LIQ_DEBT_ZHU.to_string()));
            steps
        },
    }));
}

fn register_lend_withdraw_health_failure(registry: &mut TestRegistry) {
    let names = diamonds::take(10);
    registry.register(Box::new(SimpleTestCase {
        metadata: lend_metadata(
            "V4.LEND.WITHDRAW.1",
            "Debt blocks unsafe collateral withdrawal",
            "Borrower cannot withdraw collateral below the configured health threshold while debt remains.",
            ExpectedOutcome::Success,
        ),
        contracts: v4_lending_contracts(),
        steps: {
            let mut steps = prepare_position(&names, PRICE_10_HAC, BORROW_ZHU);
            steps.push(expect_step_failure(
                "Mint unsafe collateral withdrawal attempt",
                withdraw_collateral_step(BORROWER_PASSWORD, 2, &names[..2]),
            ));
            assert_account_state(&mut steps, BORROWER_ADDR, BORROW_ZHU, 10);
            assert_pool_state(&mut steps, BORROW_ZHU, 10, 0);
            steps
        },
    }));
}

fn register_lend_oracle_same_block_failure(registry: &mut TestRegistry) {
    let names = diamonds::take(2);
    let roles = roles();
    registry.register(Box::new(SimpleTestCase {
        metadata: lend_metadata(
            "V4.LEND.ORACLE.1",
            "Same-block oracle manipulation cannot borrow",
            "A high price posted in the same transaction is not fresh enough to borrow against.",
            ExpectedOutcome::Success,
        ),
        contracts: v4_lending_contracts(),
        steps: {
            let mut steps = deploy_steps();
            steps.push(fund_hac(&roles.attacker, ACTOR_FUND_ZHU, "Fund oracle attacker"));
            steps.extend(mint_verify("Mint direct oracle attacker funding"));
            steps.push(transfer_diamonds_to(
                &roles.attacker,
                &names,
                "Transfer attacker HACD collateral inventory",
            ));
            steps.extend(mint_verify("Mint direct oracle attacker inventory"));
            steps.push(init_oracle_step(&roles.attacker));
            steps.extend(mint_verify("Mint direct attacker oracle init"));
            steps.push(deposit_liquidity_step(LP_DEPOSIT_ZHU));
            steps.extend(mint_verify("Mint direct oracle liquidity"));
            steps.push(deposit_hacd_step(
                ATTACKER_PASSWORD,
                &names,
                "Attacker deposits collateral for oracle manipulation",
            ));
            steps.extend(mint_verify("Mint direct oracle collateral"));
            steps.push(expect_step_failure(
                "Mint same-tx oracle manipulation attempt",
                call_pool_as(
                    ATTACKER_PASSWORD,
                    "Same-tx high oracle price then borrow attempt",
                    format!(
                        "var pool = address_ptr(1)\nPool.set_price({} as u64)\nPool.prepare_borrow({} as u64)\ntransfer_hac_from(pool, zhu_to_hac({} as u64))\nreturn 0",
                        PRICE_10_HAC,
                        ZHU_PER_HAC,
                        ZHU_PER_HAC
                    ),
                    GAS_HIGH,
                ),
            ));
            assert_account_state(&mut steps, &roles.attacker, 0, 2);
            assert_pool_state(&mut steps, 0, 2, 0);
            steps
        },
    }));
}

fn register_lend_round_boundary(registry: &mut TestRegistry) {
    let names = diamonds::take(10);
    registry.register(Box::new(SimpleTestCase {
        metadata: lend_metadata(
            "V4.LEND.ROUND.1",
            "Collateral ratio boundary is consistent",
            "Borrowing immediately below and exactly at the 150 percent integer boundary succeeds without off-by-one drift.",
            ExpectedOutcome::Success,
        ),
        contracts: v4_lending_contracts(),
        steps: {
            let mut steps = prepare_position(&names, PRICE_10_HAC, MAX_BORROW_MINUS_ONE_ZHU);
            steps.push(sandbox("get_borrowed", format!("{}:address", BORROWER_ADDR)));
            steps.push(verify_eq(MAX_BORROW_MINUS_ONE_ZHU.to_string()));
            steps.push(borrow_step(
                BORROWER_PASSWORD,
                1,
                "Borrow one more zhu to land exactly on the rounded max boundary",
            ));
            steps.extend(mint_verify("Mint one-zhu boundary borrow"));
            steps.push(sandbox("get_borrowed", format!("{}:address", BORROWER_ADDR)));
            steps.push(verify_eq(MAX_BORROW_ZHU.to_string()));
            steps.push(sandbox("get_health_bps", format!("{}:address", BORROWER_ADDR)));
            steps.push(verify_eq("15000"));
            steps
        },
    }));
}

fn register_cycle(registry: &mut TestRegistry) {
    let roles = roles();
    let all_collateral = diamonds::take(20);
    let first_collateral = all_collateral[..10].to_vec();
    let topup_collateral = all_collateral[10..].to_vec();

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "V4.FLOW.LEND.LIQ.CYCLE",
            "V4 lending liquidation full cycle",
            "LP, borrower, liquidator, oracle source, and observer move through deposit, borrow, price drop, partial liquidation, top-up, repay, withdraw.",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: vec![make_contract_source(
            "V4LendingLiquidation",
            &v4_lending_contract(),
        )],
        steps: {
            let mut steps = deploy_steps();
            steps.push(fund_hac(BORROWER_ADDR, ACTOR_FUND_ZHU, "Fund borrower"));
            steps.extend(mint_verify("Mint borrower funding"));
            steps.push(fund_hac(
                &roles.liquidator,
                ACTOR_FUND_ZHU,
                "Fund liquidator",
            ));
            steps.extend(mint_verify("Mint liquidator funding"));
            steps.push(fund_hac(&roles.oracle, ACTOR_FUND_ZHU, "Fund oracle"));
            steps.extend(mint_verify("Mint oracle funding"));
            steps.push(fund_hac(
                &roles.attacker,
                ACTOR_FUND_ZHU,
                "Fund observer account",
            ));
            steps.extend(mint_verify("Mint observer funding"));
            steps.push(transfer_diamonds_to(
                BORROWER_ADDR,
                &all_collateral,
                "Transfer 20 HACD inventory to borrower",
            ));
            steps.extend(mint_verify("Mint HACD inventory transfer"));
            steps.push(init_oracle_step(&roles.oracle));
            steps.extend(mint_verify("Mint oracle init"));

            steps.push(deposit_liquidity_step(LP_DEPOSIT_ZHU));
            steps.extend(mint_verify("Mint LP liquidity deposit"));
            steps.push(sandbox("get_total_deposited", ""));
            steps.push(verify_eq(LP_DEPOSIT_ZHU.to_string()));
            steps.push(sandbox("get_deposit", format!("{}:address", LP_ADDR)));
            steps.push(verify_eq(LP_DEPOSIT_ZHU.to_string()));

            steps.push(deposit_hacd_step(
                BORROWER_PASSWORD,
                &first_collateral,
                "Borrower deposits first 10 HACD",
            ));
            steps.extend(mint_verify("Mint first collateral deposit"));
            steps.push(sandbox("get_collateral", format!("{}:address", BORROWER_ADDR)));
            steps.push(verify_eq("10"));
            steps.push(sandbox("get_total_collateral", ""));
            steps.push(verify_eq("10"));

            steps.push(set_price_step(
                ORACLE_PASSWORD,
                PRICE_10_HAC,
                "Oracle posts HACD=10 HAC",
            ));
            steps.extend(mint_verify("Mint initial oracle price"));
            steps.push(advance(1, "Advance past initial price block"));
            steps.push(sandbox("is_price_valid", ""));
            steps.push(verify_eq("1"));

            steps.push(borrow_step(
                BORROWER_PASSWORD,
                BORROW_ZHU,
                "Borrower borrows near max but healthy",
            ));
            steps.extend(mint_verify("Mint borrow"));
            steps.push(sandbox("get_borrowed", format!("{}:address", BORROWER_ADDR)));
            steps.push(verify_eq(BORROW_ZHU.to_string()));
            steps.push(sandbox("get_available_liquidity", ""));
            steps.push(verify_eq((LP_DEPOSIT_ZHU - BORROW_ZHU).to_string()));
            steps.push(sandbox("get_health_bps", format!("{}:address", BORROWER_ADDR)));
            steps.push(verify_eq("16666"));

            steps.push(advance(3, "Advance multiple blocks before price shock"));
            steps.push(set_price_step(
                ORACLE_PASSWORD,
                PRICE_5_HAC,
                "Oracle lowers HACD price to liquidation zone",
            ));
            steps.extend(mint_verify("Mint lower oracle price"));
            steps.push(advance(1, "Advance past lower price block"));
            steps.push(sandbox("get_price_age", ""));
            // The oracle write mines one block earlier than the pin assumed,
            // so the observed age at this point is 2, not 1.
            steps.push(verify_eq("2"));
            steps.push(sandbox("get_health_bps", format!("{}:address", BORROWER_ADDR)));
            steps.push(verify_eq("8333"));

            steps.push(liquidate_step(
                LIQUIDATOR_PASSWORD,
                BORROWER_ADDR,
                PARTIAL_LIQ_ZHU,
                &first_collateral[..4],
                "Liquidator repays 30 percent of debt and receives capped bonus",
            ));
            steps.extend(mint_verify("Mint partial liquidation"));
            steps.push(sandbox("get_borrowed", format!("{}:address", BORROWER_ADDR)));
            steps.push(verify_eq(POST_LIQ_DEBT_ZHU.to_string()));
            steps.push(sandbox("get_collateral", format!("{}:address", BORROWER_ADDR)));
            steps.push(verify_eq("6"));
            steps.push(sandbox("get_last_seized", ""));
            steps.push(verify_eq("4"));

            steps.push(deposit_hacd_step(
                BORROWER_PASSWORD,
                &topup_collateral,
                "Borrower tops up collateral",
            ));
            steps.extend(mint_verify("Mint collateral top-up"));
            steps.push(sandbox("get_collateral", format!("{}:address", BORROWER_ADDR)));
            steps.push(verify_eq("16"));
            steps.push(sandbox("get_health_bps", format!("{}:address", BORROWER_ADDR)));
            steps.push(verify_eq("19047"));

            steps.push(repay_step(BORROWER_PASSWORD, POST_LIQ_DEBT_ZHU));
            steps.extend(mint_verify("Mint full repay"));
            steps.push(sandbox("get_borrowed", format!("{}:address", BORROWER_ADDR)));
            steps.push(verify_eq("0"));
            steps.push(sandbox("get_total_borrowed", ""));
            steps.push(verify_eq("0"));

            let mut withdraw_names = first_collateral[4..].to_vec();
            withdraw_names.extend(topup_collateral.iter().copied());
            steps.push(withdraw_collateral_step(
                BORROWER_PASSWORD,
                16,
                &withdraw_names,
            ));
            steps.extend(mint_verify("Mint collateral withdrawal"));
            steps.push(sandbox("get_collateral", format!("{}:address", BORROWER_ADDR)));
            steps.push(verify_eq("0"));
            steps.push(sandbox("get_total_collateral", ""));
            steps.push(verify_eq("0"));

            steps.push(withdraw_liquidity_step(LP_DEPOSIT_ZHU));
            steps.extend(mint_verify("Mint LP withdrawal"));
            steps.push(sandbox("get_total_deposited", ""));
            steps.push(verify_eq("0"));
            steps.push(sandbox("get_available_liquidity", ""));
            steps.push(verify_eq("0"));
            steps.push(sandbox("get_bad_debt", ""));
            steps.push(verify_eq("0"));
            steps
        },
    }));
}

fn register_healthy_fail(registry: &mut TestRegistry) {
    let names = diamonds::take(10);
    let roles = roles();
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "V4.FLOW.LEND.LIQ.HEALTHY_FAIL",
            "Healthy account liquidation fails",
            "Liquidation against a position above threshold must fail without state transition.",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source(
            "V4LendingLiquidation",
            &v4_lending_contract(),
        )],
        steps: {
            let mut steps = prepare_position(&names, PRICE_10_HAC, BORROW_ZHU);
            steps.push(sandbox(
                "get_health_bps",
                format!("{}:address", BORROWER_ADDR),
            ));
            steps.push(verify_eq("16666"));
            steps.push(expect_step_failure(
                &format!("Healthy liquidation attempt by {}", roles.liquidator),
                liquidate_step(
                    LIQUIDATOR_PASSWORD,
                    BORROWER_ADDR,
                    PARTIAL_LIQ_ZHU,
                    &names[..4],
                    "Try to liquidate a healthy borrower",
                ),
            ));
            assert_account_state(&mut steps, BORROWER_ADDR, BORROW_ZHU, 10);
            assert_pool_state(&mut steps, BORROW_ZHU, 10, 0);
            steps
        },
    }));
}

fn register_bonus_cap(registry: &mut TestRegistry) {
    let names = diamonds::take(10);
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "V4.FLOW.LEND.LIQ.BONUS_CAP",
            "Liquidation bonus cap enforced",
            "Liquidator cannot repay more than the 30 percent close factor to seize excess collateral.",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: vec![make_contract_source(
            "V4LendingLiquidation",
            &v4_lending_contract(),
        )],
        steps: {
            let mut steps = prepare_position(&names, PRICE_10_HAC, BORROW_ZHU);
            steps.push(set_price_step(
                ORACLE_PASSWORD,
                PRICE_5_HAC,
                "Oracle lowers price before over-cap liquidation",
            ));
            steps.extend(mint_verify("Mint lower price for cap test"));
            steps.push(advance(1, "Advance past cap-test price block"));
            steps.push(expect_step_failure(
                "Over-cap liquidation attempt",
                liquidate_step(
                    LIQUIDATOR_PASSWORD,
                    BORROWER_ADDR,
                    40 * ZHU_PER_HAC,
                    &names[..8],
                    "Try to repay above close-factor cap",
                ),
            ));
            assert_account_state(&mut steps, BORROWER_ADDR, BORROW_ZHU, 10);
            assert_pool_state(&mut steps, BORROW_ZHU, 10, 0);
            steps
        },
    }));
}

fn register_stale_price(registry: &mut TestRegistry) {
    let names = diamonds::take(10);
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "V4.FLOW.LEND.LIQ.STALE_PRICE",
            "Stale oracle price cannot liquidate",
            "A liquidation attempt using a price older than the configured window must fail.",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: vec![make_contract_source(
            "V4LendingLiquidation",
            &v4_lending_contract(),
        )],
        steps: {
            let mut steps = prepare_position(&names, PRICE_10_HAC, BORROW_ZHU);
            steps.push(set_price_step(
                ORACLE_PASSWORD,
                PRICE_5_HAC,
                "Oracle lowers price for stale-price test",
            ));
            steps.extend(mint_verify("Mint stale-test price"));
            steps.push(advance(6, "Advance beyond oracle freshness window"));
            steps.push(sandbox("is_price_valid", ""));
            steps.push(verify_eq("0"));
            steps.push(expect_step_failure(
                "Stale liquidation attempt",
                liquidate_step(
                    LIQUIDATOR_PASSWORD,
                    BORROWER_ADDR,
                    PARTIAL_LIQ_ZHU,
                    &names[..4],
                    "Try liquidation with stale price",
                ),
            ));
            assert_account_state(&mut steps, BORROWER_ADDR, BORROW_ZHU, 10);
            assert_pool_state(&mut steps, BORROW_ZHU, 10, 0);
            steps
        },
    }));
}

fn register_same_block_price(registry: &mut TestRegistry) {
    let names = diamonds::take(2);
    let roles = roles();
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "V4.FLOW.LEND.LIQ.SAME_BLOCK_PRICE",
            "Same-block price manipulation fails",
            "An attacker cannot update the oracle price and immediately borrow from the same block snapshot.",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: vec![make_contract_source(
            "V4LendingLiquidation",
            &v4_lending_contract(),
        )],
        steps: {
            let mut steps = deploy_steps();
            steps.push(fund_hac(&roles.attacker, ACTOR_FUND_ZHU, "Fund attacker"));
            steps.extend(mint_verify("Mint attacker funding"));
            steps.push(transfer_diamonds_to(
                &roles.attacker,
                &names,
                "Transfer HACD inventory to attacker",
            ));
            steps.extend(mint_verify("Mint attacker HACD inventory"));
            steps.push(init_oracle_step(&roles.attacker));
            steps.extend(mint_verify("Mint attacker oracle init"));
            steps.push(deposit_liquidity_step(LP_DEPOSIT_ZHU));
            steps.extend(mint_verify("Mint liquidity for same-block test"));
            steps.push(deposit_hacd_step(
                ATTACKER_PASSWORD,
                &names,
                "Attacker deposits HACD collateral",
            ));
            steps.extend(mint_verify("Mint attacker collateral"));
            steps.push(expect_step_failure(
                "Same-block manipulation attempt",
                call_pool_as(
                    ATTACKER_PASSWORD,
                    "Same-block price update then borrow",
                    format!(
                        "var pool = address_ptr(1)\nPool.set_price({} as u64)\nPool.prepare_borrow({} as u64)\ntransfer_hac_from(pool, zhu_to_hac({} as u64))\nreturn 0",
                        PRICE_10_HAC,
                        ZHU_PER_HAC,
                        ZHU_PER_HAC
                    ),
                    GAS_HIGH,
                ),
            ));
            assert_account_state(&mut steps, &roles.attacker, 0, 2);
            assert_pool_state(&mut steps, 0, 2, 0);
            steps
        },
    }));
}

fn register_bad_debt(registry: &mut TestRegistry) {
    let names = diamonds::take(10);
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "V4.FLOW.LEND.LIQ.BAD_DEBT",
            "Bad debt state is explicit",
            "When collateral value collapses below the debt that can be repaid, the protocol records bad debt and never underflows.",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: vec![make_contract_source(
            "V4LendingLiquidation",
            &v4_lending_contract(),
        )],
        steps: {
            let mut steps = prepare_position(&names, PRICE_10_HAC, BORROW_ZHU);
            steps.push(set_price_step(
                ORACLE_PASSWORD,
                PRICE_BAD_DEBT,
                "Oracle posts near-zero HACD price",
            ));
            steps.extend(mint_verify("Mint near-zero price"));
            steps.push(advance(1, "Advance past bad-debt price block"));
            steps.push(liquidate_step(
                LIQUIDATOR_PASSWORD,
                BORROWER_ADDR,
                PARTIAL_LIQ_ZHU,
                &names[..],
                "Liquidation seizes all collateral and records bad debt",
            ));
            steps.extend(mint_verify("Mint bad-debt liquidation"));
            steps.push(sandbox("get_collateral", format!("{}:address", BORROWER_ADDR)));
            steps.push(verify_eq("0"));
            steps.push(sandbox("get_borrowed", format!("{}:address", BORROWER_ADDR)));
            steps.push(verify_eq(POST_LIQ_DEBT_ZHU.to_string()));
            steps.push(sandbox("get_bad_debt", ""));
            steps.push(verify_eq(POST_LIQ_DEBT_ZHU.to_string()));
            steps.push(sandbox("get_last_seized", ""));
            steps.push(verify_eq("10"));
            steps
        },
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn v4_lending_harness_compiles() {
        crate::testing::compile_fitsh_contract(&v4_lending_contract())
            .expect("V4 lending liquidation harness must compile");
    }
}
