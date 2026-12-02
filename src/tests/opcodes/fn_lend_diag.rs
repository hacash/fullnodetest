use crate::testing::diamonds;
use crate::testing::*;

const GAS_MID: u8 = 96;

const FEE_EXT: &str = "1:248";

const LP_DEPOSIT_HAC: u64 = 1_000_000_000;
const LP_BORROW_ZHU: u64 = 100_000_000;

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
        // * THE FIX: set out_hac so PermitHAC can validate the transfer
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
        fit_body: format!("{}\nreturn 0", body),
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

#[cfg(test)]
mod ct {
    use super::*;
    #[test]
    fn contract_compiles() {
        assert!(
            crate::testing::compile_fitsh_contract(&lending_pool_contract()).is_ok(),
            "LendingPool"
        );
        assert!(
            crate::testing::compile_fitsh_contract(&lending_pool_fixed_contract()).is_ok(),
            "LendingPoolFixed"
        );
    }
}

pub fn register(r: &mut TestRegistry) {
    register_confirm_bug(r);
    register_fix_proof(r);
}

fn register_confirm_bug(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        // The shared lending_pool.fitsh source now ships the out_hac fix, so
        // the historical bug no longer reproduces: prepare_borrow authorizes
        // the outbound transfer and PermitHAC accepts it.
        metadata: TestMetadata::new("LEND.BUG.ORIG","prepare_borrow authorizes borrow (bug fixed upstream)","Historical bug regression marker: prepare_borrow now sets out_hac, so PermitHAC accepts the borrow instead of ThrowAbort(151).",TestCategory::CallLogic,ExpectedOutcome::Success,TestPriority::P0),
        contracts: vec![make_contract_source("LP", &lending_pool_contract())],
        steps: {
            let mut s = d_steps("LP");

            s.push(tx("LP", &format!("var pool=address_ptr(1)\ntransfer_hac_to(pool,zhu_to_hac({} as u64))",LP_DEPOSIT_HAC)));
            s.extend(mint_vfy()); s.push(mint_dr());

            s.push(TestStep::TransferHACD {
                description: "HACD collateral".into(), password: "123457".into(), fee: FEE_EXT.into(),
                contract_address: "{{LP}}".into(), diamond_name: diamonds::next().into(), amount: 1,
            });
            s.extend(mint_vfy()); s.push(mint_dr());

            s.push(TestStep::CallContractFitsh {
                description: "borrow".into(), password: "123457".into(), fee: FEE_EXT.into(), gas_max: GAS_MID,
                lib_bindings: vec![("C".to_string(), "LP".to_string())],
                fit_body: format!("var pool=address_ptr(1)\nC.prepare_borrow({} as u64)\ntransfer_hac_from(pool,zhu_to_hac({} as u64))\nreturn 0",
                    LP_BORROW_ZHU, LP_BORROW_ZHU),
            });
            s.push(TestStep::Verify {
                description: "borrow executes: PermitHAC accepts the authorized transfer".into(),
                assertion: Assertion::TxSuccess,
            });
            s
        },
    }));
}

fn register_fix_proof(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new("LEND.BUG.FIXED","prepare_borrow_fixed with out_hac","Fixed version adds memory_put('out_hac',...). Borrow now succeeds.",TestCategory::CallLogic,ExpectedOutcome::Success,TestPriority::P0),
        contracts: vec![make_contract_source("LP", &lending_pool_fixed_contract())],
        steps: {
            let mut s = d_steps("LP");

            s.push(tx("LP", &format!("var pool=address_ptr(1)\ntransfer_hac_to(pool,zhu_to_hac({} as u64))",LP_DEPOSIT_HAC)));
            s.extend(mint_vfy()); s.push(mint_dr());

            s.push(TestStep::TransferHACD {
                description: "HACD collateral".into(), password: "123457".into(), fee: FEE_EXT.into(),
                contract_address: "{{LP}}".into(), diamond_name: diamonds::next().into(), amount: 1,
            });
            s.extend(mint_vfy()); s.push(mint_dr());

            s.push(TestStep::CallContractFitsh {
                description: "borrow_fixed".into(), password: "123457".into(), fee: FEE_EXT.into(), gas_max: GAS_MID,
                lib_bindings: vec![("C".to_string(), "LP".to_string())],
                fit_body: format!("var pool=address_ptr(1)\nC.prepare_borrow_fixed({} as u64)\ntransfer_hac_from(pool,zhu_to_hac({} as u64))\nreturn 0",
                    LP_BORROW_ZHU, LP_BORROW_ZHU),
            });
            s.extend(mint_vfy());
            s
        },
    }));
}
