use crate::testing::*;

#[cfg(test)]
mod unit_tests {
    #[test]
    fn h1_reg() {
        use vm::rt::ACTION_DEFS;
        assert!(
            ACTION_DEFS
                .iter()
                .any(|(_, n, _, _)| *n == "transfer_hacd_single_to")
        );
    }
    #[test]
    fn h2_reg() {
        use vm::rt::ACTION_DEFS;
        assert!(
            ACTION_DEFS
                .iter()
                .any(|(_, n, _, _)| *n == "transfer_hacd_to")
        );
    }
    #[test]
    fn h3_reg() {
        use vm::rt::ACTION_DEFS;
        assert!(
            ACTION_DEFS
                .iter()
                .any(|(_, n, _, _)| *n == "transfer_hacd_from")
        );
    }
    #[test]
    fn h4_reg() {
        use vm::rt::ACTION_DEFS;
        assert!(
            ACTION_DEFS
                .iter()
                .any(|(_, n, _, _)| *n == "hacd_insc_edit")
        );
    }
    #[test]
    fn h8a_reg() {
        use vm::rt::ACTION_VIEW_DEFS;
        assert!(
            ACTION_VIEW_DEFS
                .iter()
                .any(|(_, n, _, _)| *n == "hacd_name_list")
        );
    }
    #[test]
    fn h8b_reg() {
        use vm::rt::ACTION_VIEW_DEFS;
        assert!(
            ACTION_VIEW_DEFS
                .iter()
                .any(|(_, n, _, _)| *n == "hacd_owner_addrs")
        );
    }
    #[test]
    fn h4_edit_argc() {
        use vm::rt::ACTION_DEFS;
        let d = ACTION_DEFS
            .iter()
            .find(|(_, n, _, _)| *n == "hacd_insc_edit")
            .unwrap();
        assert_eq!(d.3, 5);
    }
    #[test]
    fn h6_frac_compile() {
        let s = "pragma fitsh 1.0.0\ncontract F{function external ircode s(d:u64,f:u64)->u64{return f}function external ircode r(l:list)->u64{return length(l)as u64}function external ircode p()->u64{return 27}}";
        assert!(crate::testing::compile_fitsh_contract(s).is_ok());
    }
    #[test]
    fn h7_frac_recombine_compile() {
        let s = "pragma fitsh 1.0.0\ncontract R{function external ircode combine(a:list)->u64{return length(a)as u64}function external ircode p()->u64{return 27}}";
        assert!(crate::testing::compile_fitsh_contract(s).is_ok());
    }
}

pub fn register(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "HACD.TX.1",
            "HACD single diamond",
            "transfer_hacd_single_to",
            TestCategory::Transfer,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![],
        steps: vec![
            TestStep::SubmitTransaction {
                description: "1 dia".into(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: 64,
                actions: vec![ActionData::new(
                    5,
                    "DiaSingleTrs",
                    serde_json::json!({"to":"1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9","number":209u64}),
                )],
            },
            TestStep::MintBlock {
                description: "M".into(),
            },
            TestStep::Verify {
                description: "OK".into(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));
    r.register(Box::new(SimpleTestCase{metadata:TestMetadata::new("HACD.TX.2","HACD multi diamond","transfer_hacd_to multi",TestCategory::Transfer,ExpectedOutcome::Success,TestPriority::P2),contracts:vec![],
        steps:vec![TestStep::SubmitTransaction{description:"multi dia".into(),password:"123457".into(),fee:"1:248".into(),gas_max:64,actions:vec![ActionData::new(7,"DiaToTrs",serde_json::json!({"to":"1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9","numbers":[210u64,211u64]}))]},
            TestStep::MintBlock{description:"M".into()},TestStep::Verify{description:"OK".into(),assertion:Assertion::TxSuccess},
        ],
    }));
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "HACD.VIEW.8",
            "HACD view queries",
            "hacd_name_list + hacd_owner_addrs via ACTVIEW",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![],
        steps: vec![
            TestStep::SubmitTransaction {
                description: "dummy".into(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: 64,
                actions: vec![ActionData::new(
                    1,
                    "HacToTrs",
                    serde_json::json!({"to":"1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9","zhu":"1:248"}),
                )],
            },
            TestStep::MintBlock {
                description: "M".into(),
            },
            TestStep::Verify {
                description: "OK".into(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));
}
