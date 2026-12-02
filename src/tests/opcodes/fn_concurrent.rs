use crate::testing::diamonds;
use crate::testing::*;

const GAS_STD: u8 = 64;

const GAS_HIGH: u8 = 200;
const FEE_EXT: &str = "1:248";
const FEE_NIL: &str = "";

fn order_contract() -> String {
    simple_contract(
        "OrderRecorder",
        r#"
function external ircode write_order(id: bytes) -> u64 {
    var old = storage_load("order")
    if old is nil { storage_new("order", id, 100) } else { storage_edit("order", id) }
    return 1
}
function external ircode read_order() -> bytes {
    var v = storage_load("order")
    if v is nil { return "" }
    return v
}
"#,
    )
}

fn intent_tx_contract() -> String {
    simple_contract(
        "IntentTx",
        r#"
function external ircode make_intent(tag: bytes) -> u64 {
    var h = intent_new(tag)
    intent_use(h)
    intent_put("created", "yes")
    return 1
}
function external ircode read_intent(tag: bytes) -> bytes {
    var h = intent_new(tag)
    intent_use(h)
    var v = intent_get("created")
    if v is nil { return "" }
    intent_destroy()
    return v
}
"#,
    )
}

fn upd_v1() -> String {
    format!(
        r#"pragma fitsh 1.0.0
contract UpdJ3 {{
    abstract Change() {{ return 0 }}
    function external ircode ping() -> u64 {{ return 1 }}
}}"#
    )
}
fn upd_v2() -> String {
    format!(
        r#"pragma fitsh 1.0.0
contract UpdJ3V2 {{
    abstract Change() {{ return 0 }}
    function external ircode ping_v2() -> u64 {{ return 2 }}
}}"#
    )
}

fn lending_pool_fixed_contract() -> String {
    let base = include_str!("../../testing/contracts/lending_pool.fitsh");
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

fn call(c: &str, body: &str) -> TestStep {
    TestStep::CallContractFitsh {
        description: "tx".into(),
        password: "123457".into(),
        fee: FEE_NIL.into(),
        gas_max: GAS_STD,
        lib_bindings: vec![("C".to_string(), c.to_string())],
        fit_body: format!("{}\nreturn 0", body),
    }
}

fn call_hi(c: &str, body: &str) -> TestStep {
    TestStep::CallContractFitsh {
        description: "tx_hi".into(),
        password: "123457".into(),
        fee: "24:244".into(),
        gas_max: GAS_STD,
        lib_bindings: vec![("C".to_string(), c.to_string())],
        fit_body: format!("{}\nreturn 0", body),
    }
}

fn call_mid(c: &str, body: &str) -> TestStep {
    TestStep::CallContractFitsh {
        description: "tx_mid".into(),
        password: "123457".into(),
        fee: "12:244".into(),
        gas_max: GAS_STD,
        lib_bindings: vec![("C".to_string(), c.to_string())],
        fit_body: format!("{}\nreturn 0", body),
    }
}

fn call_lo(c: &str, body: &str) -> TestStep {
    TestStep::CallContractFitsh {
        description: "tx_lo".into(),
        password: "123457".into(),
        fee: "1:248".into(),
        gas_max: GAS_STD,
        lib_bindings: vec![("C".to_string(), c.to_string())],
        fit_body: format!("{}\nreturn 0", body),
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

fn mint_one() -> TestStep {
    TestStep::MintBlock {
        description: "M all".into(),
    }
}

#[cfg(test)]
mod ct {
    use super::*;
    #[test]
    fn all_compile() {
        assert!(
            crate::testing::compile_fitsh_contract(&order_contract()).is_ok(),
            "Order"
        );
        assert!(
            crate::testing::compile_fitsh_contract(&intent_tx_contract()).is_ok(),
            "IntentTx"
        );
        assert!(
            crate::testing::compile_fitsh_contract(&upd_v1()).is_ok(),
            "UpdV1"
        );
        assert!(
            crate::testing::compile_fitsh_contract(&upd_v2()).is_ok(),
            "UpdV2"
        );
        assert!(
            crate::testing::compile_fitsh_contract(&lending_pool_fixed_contract()).is_ok(),
            "LPFixed"
        );
    }
}

pub fn register(r: &mut TestRegistry) {
    register_j1(r);
    register_j2(r);
    register_j3(r);
    register_j4a(r);
    register_j4b(r);
}

fn register_j1(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CONC.TX.ORDER3",
            "3 tx different fee ordering",
            "Submit A(hi) B(mid) C(lo) same block. Record actual execution order.",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("O", &order_contract())],
        steps: {
            let mut s = d_steps("O");

            s.push(call_hi("O", r#"C.write_order("A")"#));
            s.push(call_mid("O", r#"C.write_order("B")"#));
            s.push(call_lo("O", r#"C.write_order("C")"#));
            s.push(mint_one());
            s.push(v_ok());

            s.push(sb("O", "read_order", ""));
            s.push(v_ok());
            s
        },
    }));
}

fn register_j2(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CONC.INTENT.TX3",
            "3 tx intent isolation same block",
            "Each tx creates own intent. Intents are tx-local, independent.",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("IT", &intent_tx_contract())],
        steps: {
            let mut s = d_steps("IT");
            s.push(call("IT", r#"C.make_intent("t1")"#));
            s.push(call("IT", r#"C.make_intent("t2")"#));
            s.push(call("IT", r#"C.make_intent("t3")"#));
            s.push(mint_one());
            s.push(v_ok());
            s
        },
    }));
}

fn register_j3(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new("CONC.UPDATE.CALLS","Update then Call next block","Update fee 16:248(tx large,low purity) + Call 1:248(tx tiny,hi purity). Fee purity cannot guarantee order. Use separate blocks.",TestCategory::CallLogic,ExpectedOutcome::Success,TestPriority::P1),
        contracts: vec![
            make_contract_source("UpdJ3", &upd_v1()),
            make_contract_source("UpdJ3V2", &upd_v2()),
        ],
        steps: {
            let mut s = d_steps("UpdJ3");
            s.push(TestStep::UpdateContract {
                description: "Upd".into(),
                contract_key: "UpdJ3".into(),
                new_contract_name: "UpdJ3V2".into(),
                gas_max: None,
            });
            s.push(mint_one());
            s.push(mint_dr());
            s.push(call_lo("UpdJ3", "C.ping_v2()"));
            s.push(mint_one());
            s.push(mint_dr());
            s.push(v_ok());
            s
        },
    }));
}

fn register_j4a(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new("CONC.LEND.DEPOSIT","Lending deposit+borrow","3 HACD coll→dep 50 HAC→borrow 15→verify",TestCategory::CallLogic,ExpectedOutcome::Success,TestPriority::P1),
        contracts: vec![make_contract_source("LP", &lending_pool_fixed_contract())],
        steps: {
            let mut s = d_steps("LP");
            for diamond in diamonds::take(3) {
                s.push(TestStep::TransferHACD {
                    description: format!("HACD {}", diamond), password: "123457".into(), fee: FEE_EXT.into(),
                    contract_address: "{{LP}}".into(), diamond_name: diamond.into(), amount: 1,
                });
            }
            s.extend(mint_vfy()); s.push(mint_dr());
            s.push(TestStep::CallContractFitsh {
                description: "dep".into(), password: "123457".into(), fee: FEE_EXT.into(), gas_max: GAS_HIGH,
                lib_bindings: vec![("C".to_string(), "LP".to_string())],
                fit_body: format!("var pool=address_ptr(1)\ntransfer_hac_to(pool,zhu_to_hac({} as u64))\nreturn 0",5000_000_000u64),
            });
            s.extend(mint_vfy()); s.push(mint_dr());
            s.push(TestStep::CallContractFitsh {
                description: "borrow".into(), password: "123457".into(), fee: FEE_EXT.into(), gas_max: GAS_HIGH,
                lib_bindings: vec![("C".to_string(), "LP".to_string())],
                fit_body: format!("var pool=address_ptr(1)\nC.prepare_borrow_fixed({} as u64)\ntransfer_hac_from(pool,zhu_to_hac({} as u64))\nreturn 0",1500_000_000u64,1500_000_000u64),
            });
            s.extend(mint_vfy());
            s
        },
    }));
}

fn register_j4b(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new("CONC.LEND.OVERBORROW","Over-borrow after existing debt","Borrowed 15→try 10 more→fail (25>20 max)",TestCategory::CallLogic,ExpectedOutcome::Failure,TestPriority::P1),
        contracts: vec![make_contract_source("LP", &lending_pool_fixed_contract())],
        steps: {
            let mut s = d_steps("LP");
            for diamond in diamonds::take(3) {
                s.push(TestStep::TransferHACD {
                    description: format!("HACD {}", diamond), password: "123457".into(), fee: FEE_EXT.into(),
                    contract_address: "{{LP}}".into(), diamond_name: diamond.into(), amount: 1,
                });
            }
            s.extend(mint_vfy()); s.push(mint_dr());
            s.push(TestStep::CallContractFitsh {
                description: "dep".into(), password: "123457".into(), fee: FEE_EXT.into(), gas_max: GAS_HIGH,
                lib_bindings: vec![("C".to_string(), "LP".to_string())],
                fit_body: format!("var pool=address_ptr(1)\ntransfer_hac_to(pool,zhu_to_hac({} as u64))\nreturn 0",5000_000_000u64),
            });
            s.extend(mint_vfy()); s.push(mint_dr());
            s.push(TestStep::CallContractFitsh {
                description: "borrow".into(), password: "123457".into(), fee: FEE_EXT.into(), gas_max: GAS_HIGH,
                lib_bindings: vec![("C".to_string(), "LP".to_string())],
                fit_body: format!("var pool=address_ptr(1)\nC.prepare_borrow_fixed({} as u64)\ntransfer_hac_from(pool,zhu_to_hac({} as u64))\nreturn 0",1500_000_000u64,1500_000_000u64),
            });
            s.extend(mint_vfy()); s.push(mint_dr());

            s.push(TestStep::CallContractFitsh {
                description: "over".into(), password: "123457".into(), fee: FEE_EXT.into(), gas_max: GAS_HIGH,
                lib_bindings: vec![("C".to_string(), "LP".to_string())],
                fit_body: format!("var pool=address_ptr(1)\nC.prepare_borrow_fixed({} as u64)\ntransfer_hac_from(pool,zhu_to_hac({} as u64))\nreturn 0",1000_000_000u64,1000_000_000u64),
            });
            s.push(TestStep::Verify {
                description: "Verify rejection: over-borrow beyond max debt".into(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("ThrowAbort(151): VM return failed: nil".into()),
                },
            });
            s
        },
    }));
}
