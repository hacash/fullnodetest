use crate::testing::contracts::amm_contract;
use crate::testing::diamonds;
use crate::testing::*;

const GAS_AMM: u8 = 160;
const GAS_MID: u8 = 96;

const GAS_FL: u8 = 255;
const FEE_EXT: &str = "1:248";

const DEADLINE: u64 = 999999;

const AMM_SAT: u64 = 1000;
const AMM_ZHU: u64 = 100_000_000;
const FL_DEPOSIT_HAC: u64 = 1_000_000_000;
const FL_BORROW_ZHU: u64 = 100_000_000;
const FL_FEE_ZHU: u64 = 90_000;
const FL_REPAY_ZHU: u64 = FL_BORROW_ZHU + FL_FEE_ZHU;
const LP_DEPOSIT_HAC: u64 = 1_000_000_000;
const LP_BORROW_ZHU: u64 = 100_000_000;
const VAULT_ZHU: u64 = 500_000_000;

fn flash_loan_pool_contract() -> String {
    include_str!("../../testing/contracts/flash_loan_pool.fitsh").to_string()
}
fn vault_contract() -> String {
    include_str!("../../testing/contracts/vault.fitsh").to_string()
}
fn lending_pool_contract() -> String {
    include_str!("../../testing/contracts/lending_pool.fitsh").to_string()
}

fn lending_pool_fixed_contract() -> String {
    let base = lending_pool_contract();
    let fix = r#"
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
        format!("{}{}{}", &trimmed[..pos], fix, "\n}")
    } else {
        format!("{}{}", trimmed, fix)
    }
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

fn tx(c: &str, body: &str) -> TestStep {
    TestStep::CallContractFitsh {
        description: "tx".into(),
        password: "123457".into(),
        fee: FEE_EXT.into(),
        gas_max: GAS_MID,
        lib_bindings: vec![("C".to_string(), c.to_string())],
        fit_body: body.to_string(),
    }
}

fn tx_gas(c: &str, body: &str, gas: u8) -> TestStep {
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

fn deploy_amm(cname: &str) -> Vec<TestStep> {
    vec![
        TestStep::DeployContract {
            contract_name: cname.into(),
            description: format!("D {}", cname),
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
            crate::testing::compile_fitsh_contract(&lending_pool_fixed_contract()).is_ok(),
            "LPFixed"
        );
        assert!(
            crate::testing::compile_fitsh_contract(&vault_contract()).is_ok(),
            "Vault"
        );
    }
}

pub fn register(r: &mut TestRegistry) {
    register_f1(r);
    register_f2(r);
    register_f3(r);
    register_f4(r);
    register_f5(r);
    register_g1(r);
    register_g2(r);
    register_g3(r);
    register_g4(r);
}

fn register_f1(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new("DEFI.ARB.FLASH","FlashLoan+AMM arbitrage","Single tx: borrow 1 HAC ->buy SAT from AMM ->sell SAT ->repay ->settle. Cross-protocol.",TestCategory::Contract,ExpectedOutcome::Success,TestPriority::P0),
        contracts: vec![
            make_contract_source("FLPool", &flash_loan_pool_contract()),
            make_contract_source("AMM", &amm_contract()),
        ],
        steps: {
            let mut s = vec![
                TestStep::DeployContract { contract_name: "FLPool".into(), description: "D FL".into(), gas_max: None },
                TestStep::MintBlock { description: "M".into() }, TestStep::MintBlockDrain { description: "Dr".into() },
                TestStep::DeployContract { contract_name: "AMM".into(), description: "D AMM".into(), gas_max: None },
                TestStep::MintBlock { description: "M".into() }, TestStep::MintBlockDrain { description: "Dr".into() },
            ];

            s.push(tx_gas("FLPool", &format!("var pool=address_ptr(1)\ntransfer_hac_to(pool,zhu_to_hac({} as u64))\nreturn 0",FL_DEPOSIT_HAC), GAS_FL));
            s.extend(mint_vfy()); s.push(mint_dr());

            s.push(TestStep::CallContractFitsh {
                description: "amm dep".into(), password: "123457".into(), fee: FEE_EXT.into(), gas_max: GAS_AMM,
                lib_bindings: vec![("HacSwap".to_string(), "AMM".to_string())],
                fit_body: format!("var sat={} as u64\nvar max_zhu={} as u128\nvar zhu=HacSwap.prepare(sat,max_zhu,{} as u64)\nvar adr=address_ptr(1)\ntransfer_hac_to(adr,zhu_to_hac(zhu))\ntransfer_sat_to(adr,sat)\nreturn 0",AMM_SAT,AMM_ZHU as u128,DEADLINE),
            });
            s.extend(mint_vfy()); s.push(mint_dr());

            s.push(TestStep::CallContractFitsh {
                description: "arb".into(), password: "123457".into(), fee: FEE_EXT.into(), gas_max: GAS_FL,
                lib_bindings: vec![
                    ("Pool".to_string(), "FLPool".to_string()),
                    ("HacSwap".to_string(), "AMM".to_string()),
                ],
                fit_body: format!(
                    "var amt={} as u64\nvar result=Pool.flash_loan(amt)\nvar amm=address_ptr(2)\nvar flpool=address_ptr(1)\nvar sat=100 as u64\nvar max_zhu=100000000 as u64\nvar zhu=HacSwap.buy(sat,max_zhu,{} as u64)\nassert zhu>0\ntransfer_hac_to(amm,zhu_to_hac(zhu))\ntransfer_sat_from(amm,sat)\nvar sell_sat=50 as u64\nvar min_zhu=1000 as u64\nvar out_zhu=HacSwap.sell(sell_sat,min_zhu,{} as u64)\nassert out_zhu>0\ntransfer_sat_to(amm,sell_sat)\ntransfer_hac_from(amm,zhu_to_hac(out_zhu))\ntransfer_hac_to(flpool,zhu_to_hac({} as u64))\nPool.settle_flash_loan()\nreturn 0",
                    FL_BORROW_ZHU, DEADLINE, DEADLINE, FL_REPAY_ZHU
                ),
            });
            s.extend(mint_vfy());
            s
        },
    }));
}

fn register_f2(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new("DEFI.CROSS.MARGIN","AMM+LP cross margin","AMM→LP fund→collateral→borrow→trade→repay",TestCategory::Contract,ExpectedOutcome::Success,TestPriority::P0),
        contracts: vec![
            make_contract_source("AMM", &amm_contract()),
            make_contract_source("LP", &lending_pool_fixed_contract()),
        ],
        steps: {
            let mut s = vec![
                TestStep::DeployContract { contract_name: "AMM".into(), description: "D AMM".into(), gas_max: None },
                TestStep::MintBlock { description: "M".into() }, TestStep::MintBlockDrain { description: "Dr".into() },
                TestStep::DeployContract { contract_name: "LP".into(), description: "D LP".into(), gas_max: None },
                TestStep::MintBlock { description: "M".into() }, TestStep::MintBlockDrain { description: "Dr".into() },
            ];

            s.push(TestStep::CallContractFitsh {
                description: "amm dep".into(), password: "123457".into(), fee: FEE_EXT.into(), gas_max: GAS_AMM,
                lib_bindings: vec![("HacSwap".to_string(), "AMM".to_string())],
                fit_body: format!("var sat={} as u64\nvar max_zhu={} as u128\nvar zhu=HacSwap.prepare(sat,max_zhu,{} as u64)\nvar adr=address_ptr(1)\ntransfer_hac_to(adr,zhu_to_hac(zhu))\ntransfer_sat_to(adr,sat)\nreturn 0",AMM_SAT,AMM_ZHU as u128,DEADLINE),
            });
            s.extend(mint_vfy()); s.push(mint_dr());

            s.push(tx("LP", &format!("var pool=address_ptr(1)\ntransfer_hac_to(pool,zhu_to_hac({} as u64))\nreturn 0",LP_DEPOSIT_HAC)));
            s.extend(mint_vfy()); s.push(mint_dr());

            s.push(TestStep::TransferHACD {
                description: "HACD coll".into(), password: "123457".into(), fee: FEE_EXT.into(),
                contract_address: "{{LP}}".into(), diamond_name: diamonds::next().into(), amount: 1,
            });
            s.extend(mint_vfy()); s.push(mint_dr());

            s.push(tx("LP", &format!("var pool=address_ptr(1)\nC.prepare_borrow_fixed({} as u64)\ntransfer_hac_from(pool,zhu_to_hac({} as u64))\nreturn 0",LP_BORROW_ZHU,LP_BORROW_ZHU)));
            s.extend(mint_vfy()); s.push(mint_dr());

            s.push(TestStep::CallContractFitsh {
                description: "amm buy".into(), password: "123457".into(), fee: FEE_EXT.into(), gas_max: GAS_AMM,
                lib_bindings: vec![("HacSwap".to_string(), "AMM".to_string())],
                fit_body: format!("var sat=100 as u64\nvar max_zhu={} as u64\nvar zhu=HacSwap.buy(sat,max_zhu,{} as u64)\nassert zhu>0\nvar pool=address_ptr(1)\ntransfer_hac_to(pool,zhu_to_hac(zhu))\ntransfer_sat_from(pool,sat)\nreturn 0",100_000_000u64,DEADLINE),
            });
            s.extend(mint_vfy()); s.push(mint_dr());

            s.push(tx("LP", &format!("var pool=address_ptr(1)\nC.prepare_repay({} as u64)\ntransfer_hac_to(pool,zhu_to_hac({} as u64))\nreturn 0",LP_BORROW_ZHU,LP_BORROW_ZHU)));
            s.extend(mint_vfy());
            s
        },
    }));
}

fn register_f3(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new("DEFI.CROSS.TRICH","Vault+AMM+LP triple chain","Vault→AMM→LP triple protocol chain",TestCategory::Contract,ExpectedOutcome::Success,TestPriority::P1),
        contracts: vec![
            make_contract_source("V", &vault_contract()),
            make_contract_source("AMM", &amm_contract()),
            make_contract_source("LP", &lending_pool_fixed_contract()),
        ],
        steps: {
            let mut s = vec![
                TestStep::DeployContract { contract_name: "V".into(), description: "D V".into(), gas_max: None },
                TestStep::MintBlock { description: "M".into() }, TestStep::MintBlockDrain { description: "Dr".into() },
                TestStep::DeployContract { contract_name: "AMM".into(), description: "D AMM".into(), gas_max: None },
                TestStep::MintBlock { description: "M".into() }, TestStep::MintBlockDrain { description: "Dr".into() },
                TestStep::DeployContract { contract_name: "LP".into(), description: "D LP".into(), gas_max: None },
                TestStep::MintBlock { description: "M".into() }, TestStep::MintBlockDrain { description: "Dr".into() },
            ];

            s.push(tx("V", &format!("C.deposit_hac({} as u64)\nvar pool=address_ptr(1)\ntransfer_hac_to(pool,zhu_to_hac({} as u64))\nreturn 0",VAULT_ZHU,VAULT_ZHU)));
            s.extend(mint_vfy()); s.push(mint_dr());

            s.push(TestStep::CallContractFitsh {
                description: "amm dep".into(), password: "123457".into(), fee: FEE_EXT.into(), gas_max: GAS_AMM,
                lib_bindings: vec![("HacSwap".to_string(), "AMM".to_string())],
                fit_body: format!("var sat={} as u64\nvar max_zhu={} as u128\nvar zhu=HacSwap.prepare(sat,max_zhu,{} as u64)\nvar adr=address_ptr(1)\ntransfer_hac_to(adr,zhu_to_hac(zhu))\ntransfer_sat_to(adr,sat)\nreturn 0",AMM_SAT,AMM_ZHU as u128,DEADLINE),
            });
            s.extend(mint_vfy()); s.push(mint_dr());

            s.push(tx("LP", &format!("var pool=address_ptr(1)\ntransfer_hac_to(pool,zhu_to_hac({} as u64))\nreturn 0",LP_DEPOSIT_HAC)));
            s.extend(mint_vfy()); s.push(mint_dr());

            s.push(TestStep::TransferHACD {
                description: "HACD coll".into(), password: "123457".into(), fee: FEE_EXT.into(),
                contract_address: "{{LP}}".into(), diamond_name: diamonds::next().into(), amount: 1,
            });
            s.extend(mint_vfy()); s.push(mint_dr());

            s.push(tx("LP", &format!("var pool=address_ptr(1)\nC.prepare_borrow_fixed({} as u64)\ntransfer_hac_from(pool,zhu_to_hac({} as u64))\nreturn 0",LP_BORROW_ZHU,LP_BORROW_ZHU)));
            s.extend(mint_vfy());
            s
        },
    }));
}

fn register_f4(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new("DEFI.AMM.MIGRATE","AMM migrate liquidity","AMM1 deposit→withdraw→AMM2 re-deposit. Pool migration.",TestCategory::Contract,ExpectedOutcome::Success,TestPriority::P1),
        contracts: vec![
            make_contract_source("AMM1", &amm_contract()),
            make_contract_source("AMM2", &amm_contract()),
        ],
        steps: {
            let mut s = vec![
                TestStep::DeployContract { contract_name: "AMM1".into(), description: "D AMM1".into(), gas_max: None },
                TestStep::MintBlock { description: "M".into() }, TestStep::MintBlockDrain { description: "Dr".into() },
                TestStep::DeployContract { contract_name: "AMM2".into(), description: "D AMM2".into(), gas_max: None },
                TestStep::MintBlock { description: "M".into() }, TestStep::MintBlockDrain { description: "Dr".into() },
            ];

            s.push(TestStep::CallContractFitsh {
                description: "dep amm1".into(), password: "123457".into(), fee: FEE_EXT.into(), gas_max: GAS_AMM,
                lib_bindings: vec![("HacSwap".to_string(), "AMM1".to_string())],
                fit_body: format!("var sat={} as u64\nvar max_zhu={} as u128\nvar zhu=HacSwap.prepare(sat,max_zhu,{} as u64)\nvar adr=address_ptr(1)\ntransfer_hac_to(adr,zhu_to_hac(zhu))\ntransfer_sat_to(adr,sat)\nreturn 0",AMM_SAT,AMM_ZHU as u128,DEADLINE),
            });
            s.extend(mint_vfy()); s.push(mint_dr());

            s.push(TestStep::CallContractFitsh {
                description: "wd amm1".into(), password: "123457".into(), fee: FEE_EXT.into(), gas_max: GAS_AMM,
                lib_bindings: vec![("HacSwap".to_string(), "AMM1".to_string())],
                fit_body: "var tt=HacSwap.total()\nvar shares=item_get(tt,0) as u128\nif shares>0 {\n  var caller=tx_main_addr()\n  var res=HacSwap.withdraw(caller,shares)\n  var sat_amt=item_get(res,0)\n  var zhu_amt=item_get(res,1)\n  var pool=address_ptr(1)\n  transfer_sat_from(pool,sat_amt)\n  transfer_hac_from(pool,zhu_to_hac(zhu_amt))\n}\nreturn 0".to_string(),
            });
            s.extend(mint_vfy()); s.push(mint_dr());

            s.push(sb("AMM1","total",""));
            s.push(v_ok());

            s.push(TestStep::CallContractFitsh {
                description: "dep amm2".into(), password: "123457".into(), fee: FEE_EXT.into(), gas_max: GAS_AMM,
                lib_bindings: vec![("HacSwap".to_string(), "AMM2".to_string())],
                fit_body: format!("var sat=1000 as u64\nvar max_zhu={} as u128\nvar zhu=HacSwap.prepare(sat,max_zhu,999999 as u64)\nvar adr=address_ptr(1)\ntransfer_hac_to(adr,zhu_to_hac(zhu))\ntransfer_sat_to(adr,sat)\nreturn 0",AMM_ZHU),
            });
            s.extend(mint_vfy());
            s
        },
    }));
}

fn register_f5(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new("DEFI.LEND.BORROWMAX.OVER","Over-borrow rejected","1 HACD(val 10 HAC)→borrow 6 HAC→try 1 more→rejected",TestCategory::Contract,ExpectedOutcome::Failure,TestPriority::P0),
        contracts: vec![make_contract_source("LP", &lending_pool_fixed_contract())],
        steps: {
            let mut s = d_steps("LP");
            s.push(tx("LP", &format!("var pool=address_ptr(1)\ntransfer_hac_to(pool,zhu_to_hac({} as u64))\nreturn 0",5000_000_000u64)));
            s.extend(mint_vfy()); s.push(mint_dr());
            s.push(TestStep::TransferHACD {
                description: "HACD coll".into(), password: "123457".into(), fee: FEE_EXT.into(),
                contract_address: "{{LP}}".into(), diamond_name: diamonds::next().into(), amount: 1,
            });
            s.extend(mint_vfy()); s.push(mint_dr());

            s.push(tx("LP", &format!("var pool=address_ptr(1)\nC.prepare_borrow_fixed({} as u64)\ntransfer_hac_from(pool,zhu_to_hac({} as u64))\nreturn 0",600_000_000u64,600_000_000u64)));
            s.extend(mint_vfy()); s.push(mint_dr());

            s.push(tx("LP", "var pool=address_ptr(1)\nC.prepare_borrow_fixed(100000000 as u64)\ntransfer_hac_from(pool,zhu_to_hac(100000000 as u64))\nreturn 0"));
            s.push(expect_reject(
                "borrow over collateral ceiling",
                "ThrowAbort(151): VM return failed: nil",
            ));
            s
        },
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new("DEFI.LEND.BORROWMAX.MORE","Add collateral + borrow more","Borrow 6→add 1 HACD→borrow 1 more→accepted",TestCategory::Contract,ExpectedOutcome::Success,TestPriority::P0),
        contracts: vec![make_contract_source("LP", &lending_pool_fixed_contract())],
        steps: {
            let mut s = d_steps("LP");
            s.push(tx("LP", &format!("var pool=address_ptr(1)\ntransfer_hac_to(pool,zhu_to_hac({} as u64))\nreturn 0",5000_000_000u64)));
            s.extend(mint_vfy()); s.push(mint_dr());

            s.push(TestStep::TransferHACD {
                description: "HACD coll1".into(), password: "123457".into(), fee: FEE_EXT.into(),
                contract_address: "{{LP}}".into(), diamond_name: diamonds::next().into(), amount: 1,
            });
            s.extend(mint_vfy()); s.push(mint_dr());
            s.push(TestStep::TransferHACD {
                description: "HACD coll2".into(), password: "123457".into(), fee: FEE_EXT.into(),
                contract_address: "{{LP}}".into(), diamond_name: diamonds::next().into(), amount: 1,
            });
            s.extend(mint_vfy()); s.push(mint_dr());

            s.push(tx("LP", &format!("var pool=address_ptr(1)\nC.prepare_borrow_fixed({} as u64)\ntransfer_hac_from(pool,zhu_to_hac({} as u64))\nreturn 0",600_000_000u64,600_000_000u64)));
            s.extend(mint_vfy()); s.push(mint_dr());

            s.push(tx("LP", "var pool=address_ptr(1)\nC.prepare_borrow_fixed(100000000 as u64)\ntransfer_hac_from(pool,zhu_to_hac(100000000 as u64))\nreturn 0"));
            s.extend(mint_vfy());
            s
        },
    }));
}

fn register_g1(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new("DEFI.AMM.MICROPOOL","Minimal pool + buy 1 SAT","prepare(1000,10000) minimum, buy(1) edge case",TestCategory::Contract,ExpectedOutcome::Success,TestPriority::P1),
        contracts: vec![make_contract_source("AMM", &amm_contract())],
        steps: {
            let mut s = deploy_amm("AMM");
            s.push(TestStep::CallContractFitsh {
                description: "micro dep".into(), password: "123457".into(), fee: FEE_EXT.into(), gas_max: GAS_AMM,
                lib_bindings: vec![("HacSwap".to_string(), "AMM".to_string())],
                fit_body: "var sat=1000 as u64\nvar max_zhu=10000 as u128\nvar zhu=HacSwap.prepare(sat,max_zhu,999999 as u64)\nvar adr=address_ptr(1)\ntransfer_hac_to(adr,zhu_to_hac(zhu))\ntransfer_sat_to(adr,sat)\nreturn 0".to_string(),
            });
            s.extend(mint_vfy()); s.push(mint_dr());
            s.push(TestStep::CallContractFitsh {
                description: "buy 1".into(), password: "123457".into(), fee: FEE_EXT.into(), gas_max: GAS_AMM,
                lib_bindings: vec![("HacSwap".to_string(), "AMM".to_string())],
                fit_body: "var sat=1 as u64\nvar max_zhu=1000000 as u64\nvar zhu=HacSwap.buy(sat,max_zhu,999999 as u64)\nassert zhu>0\nvar pool=address_ptr(1)\ntransfer_hac_to(pool,zhu_to_hac(zhu))\ntransfer_sat_from(pool,sat)\nreturn 0".to_string(),
            });
            s.extend(mint_vfy());
            s
        },
    }));
}

fn register_g2(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new("DEFI.AMM.MEGASWAP","Large swap 95% depth","Pool 10000 SAT+1 HAC, buy 9500 SAT (95%)",TestCategory::Contract,ExpectedOutcome::Success,TestPriority::P1),
        contracts: vec![make_contract_source("AMM", &amm_contract())],
        steps: {
            let mut s = deploy_amm("AMM");
            s.push(TestStep::CallContractFitsh {
                description: "big dep".into(), password: "123457".into(), fee: FEE_EXT.into(), gas_max: GAS_AMM,
                lib_bindings: vec![("HacSwap".to_string(), "AMM".to_string())],
                fit_body: "var sat=10000 as u64\nvar max_zhu=100000000 as u128\nvar zhu=HacSwap.prepare(sat,max_zhu,999999 as u64)\nvar adr=address_ptr(1)\ntransfer_hac_to(adr,zhu_to_hac(zhu))\ntransfer_sat_to(adr,sat)\nreturn 0".to_string(),
            });
            s.extend(mint_vfy()); s.push(mint_dr());
            s.push(TestStep::CallContractFitsh {
                description: "buy 9500".into(), password: "123457".into(), fee: FEE_EXT.into(), gas_max: GAS_AMM,
                lib_bindings: vec![("HacSwap".to_string(), "AMM".to_string())],
                fit_body: "var sat=9500 as u64\nvar max_zhu=2000000000 as u64\nvar zhu=HacSwap.buy(sat,max_zhu,999999 as u64)\nassert zhu>0\nvar pool=address_ptr(1)\ntransfer_hac_to(pool,zhu_to_hac(zhu))\ntransfer_sat_from(pool,sat)\nreturn 0".to_string(),
            });
            s.extend(mint_vfy());
            s
        },
    }));
}

fn register_g3(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new("DEFI.AMM.REVERSAL","Buy→sell→buy same tx","One maincall: buy 200→sell 100→buy 50 SAT",TestCategory::Contract,ExpectedOutcome::Success,TestPriority::P1),
        contracts: vec![make_contract_source("AMM", &amm_contract())],
        steps: {
            let mut s = deploy_amm("AMM");
            s.push(TestStep::CallContractFitsh {
                description: "dep".into(), password: "123457".into(), fee: FEE_EXT.into(), gas_max: GAS_AMM,
                lib_bindings: vec![("HacSwap".to_string(), "AMM".to_string())],
                fit_body: "var sat=1000 as u64\nvar max_zhu=100000000 as u128\nvar zhu=HacSwap.prepare(sat,max_zhu,999999 as u64)\nvar adr=address_ptr(1)\ntransfer_hac_to(adr,zhu_to_hac(zhu))\ntransfer_sat_to(adr,sat)\nreturn 0".to_string(),
            });
            s.extend(mint_vfy()); s.push(mint_dr());
            s.push(TestStep::CallContractFitsh {
                description: "rev".into(), password: "123457".into(), fee: FEE_EXT.into(), gas_max: GAS_AMM,
                lib_bindings: vec![("HacSwap".to_string(), "AMM".to_string())],
                fit_body: "var pool=address_ptr(1)\nvar zhu1=HacSwap.buy(200 as u64,100000000 as u64,999999 as u64)\nassert zhu1>0\ntransfer_hac_to(pool,zhu_to_hac(zhu1))\ntransfer_sat_from(pool,200 as u64)\nvar zhu2=HacSwap.sell(100 as u64,1000 as u64,999999 as u64)\nassert zhu2>0\ntransfer_sat_to(pool,100 as u64)\ntransfer_hac_from(pool,zhu_to_hac(zhu2))\nvar zhu3=HacSwap.buy(50 as u64,100000000 as u64,999999 as u64)\nassert zhu3>0\ntransfer_hac_to(pool,zhu_to_hac(zhu3))\ntransfer_sat_from(pool,50 as u64)\nreturn 0".to_string(),
            });
            s.extend(mint_vfy());
            s
        },
    }));
}

fn register_g4(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new("DEFI.AMM.SLIPPAGE","Prepare insufficient zhu","Pool 1000 SAT+1HAC. prepare(1000,5000): ratio needs 100M zhu, only 5000 ->assert fails",TestCategory::Contract,ExpectedOutcome::Failure,TestPriority::P1),
        contracts: vec![make_contract_source("AMM", &amm_contract())],
        steps: {
            let mut s = deploy_amm("AMM");
            s.push(TestStep::CallContractFitsh {
                description: "dep".into(), password: "123457".into(), fee: FEE_EXT.into(), gas_max: GAS_AMM,
                lib_bindings: vec![("HacSwap".to_string(), "AMM".to_string())],
                fit_body: "var sat=1000 as u64\nvar max_zhu=100000000 as u128\nvar zhu=HacSwap.prepare(sat,max_zhu,999999 as u64)\nvar adr=address_ptr(1)\ntransfer_hac_to(adr,zhu_to_hac(zhu))\ntransfer_sat_to(adr,sat)\nreturn 0".to_string(),
            });
            s.extend(mint_vfy()); s.push(mint_dr());
            s.push(TestStep::CallContractFitsh {
                description: "slippage".into(), password: "123457".into(), fee: FEE_EXT.into(), gas_max: GAS_AMM,
                lib_bindings: vec![("HacSwap".to_string(), "AMM".to_string())],
                fit_body: "var sat=1000 as u64\nvar zhu=5000 as u128\nHacSwap.prepare(sat,zhu,999999 as u64)\nreturn 0".to_string(),
            });
            s.push(expect_reject(
                "insufficient zhu for pool ratio",
                "ThrowAbort(151): VM return failed: nil",
            ));
            s
        },
    }));
}
