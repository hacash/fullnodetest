use crate::testing::contracts::amm_contract;
use crate::testing::diamonds;
use crate::testing::*;

const GAS_STD: u8 = 64;
const GAS_AMM: u8 = 160;
const GAS_MID: u8 = 96;

const GAS_FL: u8 = 255;
const FEE_EXT: &str = "1:248";
const FEE_NIL: &str = "";

const LP_SAT: u64 = 1000;
const LP_ZHU: u64 = 100_000_000;
const BUY_SAT: u64 = 100;
const SELL_SAT: u64 = 50;
const DEADLINE: u64 = 999999;

const LP_DEPOSIT_HAC: u64 = 1_000_000_000;
const LP_BORROW_ZHU: u64 = 100_000_000;

const VAULT_DEPOSIT_ZHU: u64 = 500_000_000;
const VAULT_PROFIT_ZHU: u64 = 100_000_000;

const FL_DEPOSIT_HAC: u64 = 1_000_000_000;
const FL_BORROW_ZHU: u64 = 100_000_000;
const FL_FEE_ZHU: u64 = 90_000;
const FL_REPAY_ZHU: u64 = FL_BORROW_ZHU + FL_FEE_ZHU;

fn flash_loan_pool_contract() -> String {
    include_str!("../../testing/contracts/flash_loan_pool.fitsh").to_string()
}
fn vault_contract() -> String {
    include_str!("../../testing/contracts/vault.fitsh").to_string()
}
fn timelock_contract() -> String {
    include_str!("../../testing/contracts/timelock.fitsh").to_string()
}
fn escrow_contract() -> String {
    include_str!("../../testing/contracts/escrow.fitsh").to_string()
}
fn lending_pool_contract() -> String {
    include_str!("../../testing/contracts/lending_pool.fitsh").to_string()
}

fn lending_pool_fixed_contract() -> String {
    let base = lending_pool_contract();
    let fix_func = r#"
    function external prepare_borrow_fixed(zhu: u64) -> u32 {
        assert zhu > 0; var addr = tx_main_addr(); self.accrue_interest()
        var uc = self.load_user_collateral(addr); var ub = self.load_user_borrowed(addr)
        assert uc > 0
        var cz = (uc as u128) * (HACD_PRICE_HAC as u128) * (ZHU_PER_HAC as u128)
        var mb = cz * (PRECISION as u128) / (MIN_COLLATERAL_RATIO as u128)
        var nb = ub + (zhu as u128); assert nb <= mb
        var td = self.load_total_deposited(); var tb = self.load_total_borrowed()
        assert td >= tb; var av = td - tb; assert av >= (zhu as u128)
        self.save_user_borrowed(addr, nb); self.save_total_borrowed(tb + (zhu as u128))
        memory_put("out_hac", zhu_to_hac(zhu))
        return 0
    }
"#;
    let trimmed = base.trim_end();
    if let Some(pos) = trimmed.rfind('}') {
        format!("{}{}{}", &trimmed[..pos], fix_func, "\n}")
    } else {
        format!("{}{}", trimmed, fix_func)
    }
}
fn governance_contract() -> String {
    include_str!("../../testing/contracts/governance.fitsh").to_string()
}

fn hacd_test_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract HacdTest {
    // Just receives HACD to verify if Fitsh->EXTACTION works
    abstract PayableHACD(from_addr: address, dianum: u32, diamonds: bytes) {
        return 0
    }
    function external ircode ping() -> u64 { return 1 }
}
"#
    .to_string()
}

fn d_steps(c: &str) -> Vec<TestStep> {
    vec![
        TestStep::DeployContract {
            contract_name: c.into(),
            description: format!("D {}", c),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "M".into(),
        },
        TestStep::MintBlockDrain {
            description: "Dr".into(),
        },
    ]
}

fn call_amm(body: &str) -> TestStep {
    TestStep::CallContractFitsh {
        description: "amm".into(),
        password: "123457".into(),
        fee: FEE_EXT.into(),
        gas_max: GAS_AMM,
        lib_bindings: vec![("HacSwap".to_string(), "AMM".to_string())],
        fit_body: body.to_string(),
    }
}

fn call_cc(c: &str, body: &str) -> TestStep {
    TestStep::CallContractFitsh {
        description: "tx".into(),
        password: "123457".into(),
        fee: FEE_EXT.into(),
        gas_max: GAS_MID,
        lib_bindings: vec![("C".to_string(), c.to_string())],
        fit_body: body.to_string(),
    }
}

fn call_cc_gas(c: &str, body: &str, gas: u8) -> TestStep {
    TestStep::CallContractFitsh {
        description: "tx".into(),
        password: "123457".into(),
        fee: FEE_EXT.into(),
        gas_max: gas,
        lib_bindings: vec![("C".to_string(), c.to_string())],
        fit_body: body.to_string(),
    }
}

fn sb(c: &str, f: &str, p: &str) -> TestStep {
    TestStep::SandboxCall {
        description: f.into(),
        contract_key: c.into(),
        function: f.into(),
        params: p.into(),
    }
}
fn v_ok() -> TestStep {
    TestStep::Verify {
        description: "ok".into(),
        assertion: Assertion::TxSuccess,
    }
}

fn expect_reject(what: &str, error_contains: &str) -> TestStep {
    TestStep::Verify {
        description: format!("Verify rejection: {what}"),
        assertion: Assertion::TxFailure {
            error_contains: Some(error_contains.to_string()),
        },
    }
}
fn v_eq(e: &str) -> TestStep {
    TestStep::Verify {
        description: "eq".into(),
        assertion: Assertion::ReturnEquals { expected: e.into() },
    }
}

fn mint_vfy() -> Vec<TestStep> {
    vec![
        TestStep::MintBlock {
            description: "M".into(),
        },
        TestStep::Verify {
            description: "ok".into(),
            assertion: Assertion::TxSuccess,
        },
    ]
}
fn mint_dr() -> TestStep {
    TestStep::MintBlockDrain {
        description: "Dr".into(),
    }
}

fn deploy_amm() -> Vec<TestStep> {
    vec![
        TestStep::DeployContract {
            contract_name: "AMM".into(),
            description: "D AMM".into(),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "M".into(),
        },
        TestStep::MintBlockDrain {
            description: "Dr".into(),
        },
    ]
}

fn amm_deposit_body() -> String {
    format!(
        "var sat = {} as u64\nvar max_zhu = {} as u128\nvar zhu = HacSwap.prepare(sat, max_zhu, {} as u64)\nvar adr = address_ptr(1)\ntransfer_hac_to(adr, zhu_to_hac(zhu))\ntransfer_sat_to(adr, sat)\nreturn 0",
        LP_SAT, LP_ZHU as u128, DEADLINE
    )
}

fn amm_deposit_second_body() -> String {
    format!(
        "var sat = {} as u64\nvar max_zhu = {} as u128\nvar zhu = HacSwap.prepare(sat, max_zhu, {} as u64)\nvar adr = address_ptr(1)\ntransfer_hac_to(adr, zhu_to_hac(zhu))\ntransfer_sat_to(adr, sat)\nreturn 0",
        1001u64, 100_100_000u128, DEADLINE
    )
}

fn amm_buy_body() -> String {
    format!(
        "var sat = {} as u64\nvar max_zhu = {} as u64\nvar zhu = HacSwap.buy(sat, max_zhu, {} as u64)\nassert zhu > 0\nvar pool = address_ptr(1)\ntransfer_hac_to(pool, zhu_to_hac(zhu))\ntransfer_sat_from(pool, sat)\nreturn 0",
        BUY_SAT, 100_000_000u64, DEADLINE
    )
}

fn amm_sell_body() -> String {
    format!(
        "var sat = {} as u64\nvar min_zhu = {} as u64\nvar zhu = HacSwap.sell(sat, min_zhu, {} as u64)\nassert zhu > 0\nvar pool = address_ptr(1)\ntransfer_sat_to(pool, sat)\ntransfer_hac_from(pool, zhu_to_hac(zhu))\nreturn 0",
        SELL_SAT, 1000u64, DEADLINE
    )
}

#[cfg(test)]
mod ct {
    use super::*;
    #[test]
    fn all_compile() {
        assert!(
            crate::testing::compile_fitsh_contract(&amm_contract()).is_ok(),
            "AMM"
        );
        assert!(
            crate::testing::compile_fitsh_contract(&flash_loan_pool_contract()).is_ok(),
            "FLPool"
        );
        assert!(
            crate::testing::compile_fitsh_contract(&vault_contract()).is_ok(),
            "Vault"
        );
        assert!(
            crate::testing::compile_fitsh_contract(&timelock_contract()).is_ok(),
            "Timelock"
        );
        assert!(
            crate::testing::compile_fitsh_contract(&escrow_contract()).is_ok(),
            "Escrow"
        );
        assert!(
            crate::testing::compile_fitsh_contract(&lending_pool_contract()).is_ok(),
            "LendingPool"
        );
        assert!(
            crate::testing::compile_fitsh_contract(&governance_contract()).is_ok(),
            "Governance"
        );
        assert!(
            crate::testing::compile_fitsh_contract(&hacd_test_contract()).is_ok(),
            "HacdTest"
        );
    }
}

pub fn register(r: &mut TestRegistry) {
    register_hacd_encoding_test(r);
    register_c1(r);
    register_c2(r);
    register_c3(r);
    register_c4(r);
    register_c5(r);
    register_c6(r);
    register_c7(r);
    register_c8(r);
    register_c9(r);
    register_c10(r);
    register_c11(r);
    register_c12(r);
    register_c13(r);
    register_c14(r);
    register_c15(r);
    register_c16(r);
    register_c17(r);
    register_c18(r);
}

fn register_hacd_encoding_test(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "HACD_ACTION.WORKING",
            "HACD transfer via TransferHACD step (working)",
            "Uses TestStep::TransferHACD which builds DiaSingleTrs directly in Rust. This is the working path.",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        ),
        contracts: vec![make_contract_source("H", &hacd_test_contract())],
        steps: {
            let mut s = d_steps("H");
            s.push(TestStep::TransferHACD {
                description: "HACD via step".into(), password: "123457".into(), fee: FEE_EXT.into(),
                contract_address: "{{H}}".into(), diamond_name: diamonds::next().into(), amount: 1,
            });
            s.extend(mint_vfy());
            s
        },
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "HACD_ACTION.ENCODE",
            "HACD via Fitsh EXTACTION (correct param order)",
            "Calls transfer_hacd_single_to(diamond, addr) in Fitsh with correct param order matching protocol field order { diamond, to }.",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        ),
        contracts: vec![make_contract_source("H", &hacd_test_contract())],
        steps: {
            let mut s = d_steps("H");

            let d = diamonds::next();

            s.push(call_cc_gas("H",
                &format!("var pool = address_ptr(1)\ntransfer_hacd_single_to(\"{}\", pool)\nreturn 0", d),
            GAS_STD));
            s.extend(mint_vfy());
            s
        },
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "HACD_ACTION.WRONGORDER",
            "HACD via Fitsh EXTACTION (wrong param order)",
            "transfer_hacd_single_to(addr, diamond) reversed vs protocol {diamond, to}. Should fail.",
            TestCategory::Contract,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("H", &hacd_test_contract())],
        steps: {
            let mut s = d_steps("H");
            let d2 = diamonds::next();
            s.push(call_cc_gas("H",
                &format!("var pool = address_ptr(1)\ntransfer_hacd_single_to(pool, \"{}\")\nreturn 0", d2),
            GAS_STD));
            s.push(expect_reject(
                "reversed EXTACTION diamond args refused",
                "ActCallError(604): diamond name",
            ));
            s
        },
    }));
}

fn register_c1(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "DEFI.AMM.FULL",
            "AMM full lifecycle",
            "",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        ),
        contracts: vec![make_contract_source("AMM", &amm_contract())],
        steps: {
            let mut s = deploy_amm();
            s.push(call_amm(&amm_deposit_body()));
            s.extend(mint_vfy());
            s.push(sb("AMM", "total", ""));
            s.push(v_ok());
            s.push(call_amm(&amm_buy_body()));
            s.extend(mint_vfy());
            s.push(call_amm(&amm_sell_body()));
            s.extend(mint_vfy());
            s
        },
    }));
}

fn register_c2(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new("DEFI.AMM.NOLIQ","AMM zero liquidity buy/sell","",TestCategory::Contract,ExpectedOutcome::Failure,TestPriority::P1),
        contracts: vec![make_contract_source("AMM", &amm_contract())],
        steps: {
            let mut s = deploy_amm();
            s.push(call_amm(&format!("var sat={} as u64\nvar max_zhu={} as u64\nvar z=HacSwap.buy(sat,max_zhu,{} as u64)\nreturn 0",BUY_SAT,100_000_000u64,DEADLINE)));
            s.push(expect_reject(
                "buy with zero liquidity",
                "ThrowAbort(652): VM return failed: nil",
            ));
            s
        },
    }));
}

fn register_c3(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "DEFI.AMM.FULLCYCLE",
            "AMM full cycle",
            "",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("AMM", &amm_contract())],
        steps: {
            let mut s = deploy_amm();
            s.push(call_amm(&amm_deposit_body()));
            s.extend(mint_vfy());

            s.push(call_amm(&amm_deposit_second_body()));
            s.extend(mint_vfy());
            s
        },
    }));
}

fn register_c4(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new("DEFI.LEND.FULL","LendingPool full cycle","Deposit→collateral→borrow→repay. Uses fixed prepare_borrow_fixed (adds missing out_hac).",TestCategory::Contract,ExpectedOutcome::Success,TestPriority::P0),
        contracts: vec![make_contract_source("LP", &lending_pool_fixed_contract())],
        steps: {
            let mut s = d_steps("LP");

            s.push(call_cc("LP", &format!("var pool=address_ptr(1)\ntransfer_hac_to(pool,zhu_to_hac({} as u64))\nreturn 0",LP_DEPOSIT_HAC)));
            s.extend(mint_vfy()); s.push(mint_dr());

            s.push(TestStep::TransferHACD {
                description: "HACD collateral".into(), password: "123457".into(), fee: FEE_EXT.into(),
                contract_address: "{{LP}}".into(), diamond_name: diamonds::next().into(), amount: 1,
            });
            s.extend(mint_vfy()); s.push(mint_dr());

            s.push(call_cc("LP", &format!("var pool=address_ptr(1)\nC.prepare_borrow_fixed({} as u64)\ntransfer_hac_from(pool,zhu_to_hac({} as u64))\nreturn 0",LP_BORROW_ZHU,LP_BORROW_ZHU)));
            s.extend(mint_vfy());

            s.push(call_cc("LP", &format!("var zhu={} as u64\nvar pool=address_ptr(1)\nC.prepare_repay(zhu)\ntransfer_hac_to(pool,zhu_to_hac(zhu))\nreturn 0",LP_BORROW_ZHU)));
            s.extend(mint_vfy());
            s
        },
    }));
}

fn register_c5(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new("DEFI.LEND.OVERBORROW","Over-borrow rejected","",TestCategory::Contract,ExpectedOutcome::Failure,TestPriority::P1),
        contracts: vec![make_contract_source("LP", &lending_pool_contract())],
        steps: {
            let mut s = d_steps("LP");
            s.push(call_cc("LP", &format!("var pool=address_ptr(1)\ntransfer_hac_to(pool,zhu_to_hac({} as u64))\nreturn 0",LP_DEPOSIT_HAC)));
            s.extend(mint_vfy());
            s.push(call_cc("LP", "var pool=address_ptr(1)\nC.prepare_borrow(10000000000 as u64)\ntransfer_hac_from(pool,zhu_to_hac(10000000000 as u64))\nreturn 0"));
            s.push(expect_reject(
                "borrow over collateral",
                "ThrowAbort(652): VM return failed: nil",
            ));
            s
        },
    }));
}

fn register_c6(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new("DEFI.LEND.OVERREPAY","Over-repay rejected","",TestCategory::Contract,ExpectedOutcome::Failure,TestPriority::P1),
        contracts: vec![make_contract_source("LP", &lending_pool_contract())],
        steps: {
            let mut s = d_steps("LP");
            s.push(call_cc("LP", "var pool=address_ptr(1)\nC.prepare_repay(50000000 as u64)\ntransfer_hac_to(pool,zhu_to_hac(50000000 as u64))\nreturn 0"));
            s.push(expect_reject(
                "repay without debt",
                "ThrowAbort(652): VM return failed: nil",
            ));
            s
        },
    }));
}

fn register_c7(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new("DEFI.LEND.NOCOLLATERAL","No collateral borrow","",TestCategory::Contract,ExpectedOutcome::Failure,TestPriority::P1),
        contracts: vec![make_contract_source("LP", &lending_pool_contract())],
        steps: {
            let mut s = d_steps("LP");
            s.push(call_cc("LP", &format!("var pool=address_ptr(1)\ntransfer_hac_to(pool,zhu_to_hac({} as u64))\nreturn 0",LP_DEPOSIT_HAC)));
            s.extend(mint_vfy());
            s.push(call_cc("LP", "var pool=address_ptr(1)\nC.prepare_borrow(50000000 as u64)\ntransfer_hac_from(pool,zhu_to_hac(50000000 as u64))\nreturn 0"));
            s.push(expect_reject(
                "borrow with no collateral",
                "ThrowAbort(652): VM return failed: nil",
            ));
            s
        },
    }));
}

fn register_c8(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new("DEFI.FL.FULL","FlashLoan full cycle","",TestCategory::Contract,ExpectedOutcome::Success,TestPriority::P0),
        contracts: vec![make_contract_source("FLPool", &flash_loan_pool_contract())],
        steps: {
            let mut s = d_steps("FLPool");
            s.push(call_cc_gas("FLPool", &format!("var pool=address_ptr(1)\ntransfer_hac_to(pool,zhu_to_hac({} as u64))\nreturn 0",FL_DEPOSIT_HAC), GAS_FL));
            s.extend(mint_vfy());
            s.push(call_cc_gas("FLPool", &format!("var amt={} as u64\nC.flash_loan(amt)\nvar pool=address_ptr(1)\ntransfer_hac_to(pool,zhu_to_hac({} as u64))\nC.settle_flash_loan()\nreturn 0",FL_BORROW_ZHU,FL_REPAY_ZHU), GAS_FL));
            s.extend(mint_vfy());
            s.push(sb("FLPool","accumulated_fees",""));
            s.push(v_eq(&FL_FEE_ZHU.to_string()));
            s
        },
    }));
}

fn register_c9(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new("DEFI.FL.NOREPAY","FlashLoan no repay","",TestCategory::Contract,ExpectedOutcome::Failure,TestPriority::P0),
        contracts: vec![make_contract_source("FLPool", &flash_loan_pool_contract())],
        steps: {
            let mut s = d_steps("FLPool");
            s.push(call_cc_gas("FLPool", &format!("var pool=address_ptr(1)\ntransfer_hac_to(pool,zhu_to_hac({} as u64))\nreturn 0",FL_DEPOSIT_HAC), GAS_FL));
            s.extend(mint_vfy());
            s.push(call_cc_gas("FLPool", &format!("var amt={} as u64\nC.flash_loan(amt)\nC.settle_flash_loan()\nreturn 0",FL_BORROW_ZHU), GAS_FL));
            s.push(expect_reject(
                "flash loan without repayment",
                "ThrowAbort(652): VM return failed: nil",
            ));
            s
        },
    }));
}

fn register_c10(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new("DEFI.VAULT.FULL","Vault full + profit","",TestCategory::Contract,ExpectedOutcome::Success,TestPriority::P0),
        contracts: vec![make_contract_source("V", &vault_contract())],
        steps: {
            let mut s = d_steps("V");
            s.push(call_cc("V", &format!("C.deposit_hac({} as u64)\nvar pool=address_ptr(1)\ntransfer_hac_to(pool,zhu_to_hac({} as u64))\nreturn 0",VAULT_DEPOSIT_ZHU,VAULT_DEPOSIT_ZHU)));
            s.extend(mint_vfy());

            s.push(call_cc("V", &format!("C.inject_profit({} as u64)\nvar pool=address_ptr(1)\ntransfer_hac_to(pool,zhu_to_hac({} as u64))\nreturn 0",VAULT_PROFIT_ZHU,VAULT_PROFIT_ZHU)));
            s.extend(mint_vfy());
            s
        },
    }));
}

fn register_c11(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new("DEFI.VAULT.EMPTY","Vault empty withdrawal","",TestCategory::Contract,ExpectedOutcome::Failure,TestPriority::P1),
        contracts: vec![make_contract_source("V", &vault_contract())],
        steps: {
            let mut s = d_steps("V");
            s.push(call_cc("V", "C.withdraw(100 as u128)\nvar pool=address_ptr(1)\ntransfer_hac_from(pool,zhu_to_hac(1))\nreturn 0"));
            s.push(expect_reject(
                "withdraw from empty vault",
                "ThrowAbort(652): VM return failed: nil",
            ));
            s
        },
    }));
}

fn register_c12(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "DEFI.TIMELOCK.FULL",
            "Timelock schedule+ready",
            "",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("TL", &timelock_contract())],
        steps: {
            let mut s = d_steps("TL");
            s.push(TestStep::CallContractFitsh {
                description: "schedule".into(),
                password: "123457".into(),
                fee: FEE_NIL.into(),
                gas_max: GAS_STD,
                lib_bindings: vec![("TL".to_string(), "TL".to_string())],
                fit_body: "TL.schedule(99999999 as u64, 1 as u64)\nreturn 0".to_string(),
            });
            s.extend(mint_vfy());
            s.push(sb("TL", "eta_of", "1:u64"));
            s.push(v_ok());
            s.push(sb("TL", "ready", "1:u64"));
            s.push(v_eq("0"));
            s
        },
    }));
}

fn register_c13(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "DEFI.TIMELOCK.ZERO",
            "Timelock invalid schedule",
            "",
            TestCategory::Contract,
            ExpectedOutcome::Failure,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("TL", &timelock_contract())],
        steps: {
            let mut s = d_steps("TL");
            s.push(TestStep::CallContractFitsh {
                description: "schedule zero".into(),
                password: "123457".into(),
                fee: FEE_NIL.into(),
                gas_max: GAS_STD,
                lib_bindings: vec![("TL".to_string(), "TL".to_string())],
                fit_body: "TL.schedule(0 as u64, 2 as u64)\nreturn 0".to_string(),
            });
            s.push(expect_reject(
                "zero-eta timelock schedule refused",
                "ThrowAbort(652): VM return failed: nil",
            ));
            s
        },
    }));
}

fn register_c14(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new("DEFI.CROSS.ARBITRAGE","AMM+LendingPool cross","",TestCategory::Contract,ExpectedOutcome::Success,TestPriority::P1),
        contracts: vec![
            make_contract_source("AMM", &amm_contract()),
            make_contract_source("LP", &lending_pool_contract()),
        ],
        steps: {
            let mut s = vec![
                TestStep::DeployContract { contract_name: "AMM".into(), description: "D AMM".into(), gas_max: None },
                TestStep::MintBlock { description: "M".into() }, TestStep::MintBlockDrain { description: "Dr".into() },
                TestStep::DeployContract { contract_name: "LP".into(), description: "D LP".into(), gas_max: None },
                TestStep::MintBlock { description: "M".into() }, TestStep::MintBlockDrain { description: "Dr".into() },
            ];
            s.push(call_amm(&amm_deposit_body()));
            s.extend(mint_vfy());
            s.push(call_cc("LP", &format!("var pool=address_ptr(1)\ntransfer_hac_to(pool,zhu_to_hac({} as u64))\nreturn 0",LP_DEPOSIT_HAC)));
            s.extend(mint_vfy());
            s
        },
    }));
}

fn register_c15(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "DEFI.AMM.RECYCLE",
            "AMM recycle",
            "",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("AMM", &amm_contract())],
        steps: {
            let mut s = deploy_amm();
            s.push(call_amm(&amm_deposit_body()));
            s.extend(mint_vfy());

            s.push(call_amm(&amm_deposit_second_body()));
            s.extend(mint_vfy());
            s
        },
    }));
}

fn register_c16(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new("DEFI.LEND.MULTIUSER","LendingPool multi-user","",TestCategory::Contract,ExpectedOutcome::Success,TestPriority::P1),
        contracts: vec![make_contract_source("LP", &lending_pool_contract())],
        steps: {
            let mut s = d_steps("LP");
            s.push(call_cc("LP", &format!("var pool=address_ptr(1)\ntransfer_hac_to(pool,zhu_to_hac({} as u64))\nreturn 0",500_000_000u64)));
            s.extend(mint_vfy()); s.push(mint_dr());
            s.push(call_cc("LP", &format!("var pool=address_ptr(1)\ntransfer_hac_to(pool,zhu_to_hac({} as u64))\nreturn 0",300_000_000u64)));
            s.extend(mint_vfy());
            s.push(sb("LP","get_total_deposited",""));
            s.push(v_ok());
            s
        },
    }));
}

fn register_c17(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new("DEFI.ESCROW.FULL","Escrow full cycle","",TestCategory::Contract,ExpectedOutcome::Success,TestPriority::P1),
        contracts: vec![make_contract_source("ESC", &escrow_contract())],
        steps: {
            let mut s = d_steps("ESC");
            s.push(call_cc("ESC",
                "C.create(1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9, 14400 as u64, 100000000 as u64)\nvar pool=address_ptr(1)\ntransfer_hac_to(pool, zhu_to_hac(100000000 as u64))\nreturn 0"
            ));
            s.extend(mint_vfy());
            s.push(sb("ESC","get_escrow_count",""));
            s.push(v_eq("1"));
            s.push(sb("ESC","get_escrow_status","0:u64"));
            s.push(v_eq("1"));
            s
        },
    }));
}

fn register_c18(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new("DEFI.GOV.FULL","Governance full cycle","",TestCategory::Contract,ExpectedOutcome::Success,TestPriority::P1),
        contracts: vec![make_contract_source("GOV", &governance_contract())],
        steps: {
            let mut s = d_steps("GOV");

            s.push(TestStep::TransferHACD {
                description: "lock HACD".into(), password: "123457".into(), fee: FEE_EXT.into(),
                contract_address: "{{GOV}}".into(), diamond_name: diamonds::next().into(), amount: 1,
            });
            s.extend(mint_vfy()); s.push(mint_dr());

            s.push(call_cc("GOV", "C.create_proposal(\"test_proposal\", 1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9, \"\")\nreturn 0"));
            s.extend(mint_vfy());

            s.push(sb("GOV","get_proposal_count",""));
            s.push(v_eq("1"));

            s.push(call_cc("GOV", "C.vote(0 as u64, 1 as u32)\nreturn 0"));
            s.extend(mint_vfy());

            s.push(call_cc("GOV", "C.execute(0 as u64)\nreturn 0"));
            s.extend(mint_vfy());
            s
        },
    }));
}
