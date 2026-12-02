use crate::testing::*;

const GAS_STD: u8 = 64;

const FEE_EXT: &str = "1:248";
const FEE_NIL: &str = "";

fn update_cb_v1() -> String {
    format!(
        r#"pragma fitsh 1.0.0
contract UpdCbV1 {{
    abstract Change() {{ return 0 }}
    abstract Append() {{ return 0 }}
    abstract PayableHAC(from_addr: address, amount: bytes) {{
        var old = storage_load("cb_marker")
        if old is nil {{ storage_new("cb_marker", "cb_v1", 100) }} else {{ storage_edit("cb_marker", "cb_v1") }}
        return 0
    }}
    function external ircode read_marker() -> bytes {{
        var v = storage_load("cb_marker")
        if v is nil {{ return "" }}
        return v
    }}
}}"#
    )
}

fn update_cb_v2() -> String {
    format!(
        r#"pragma fitsh 1.0.0
contract UpdCbV2 {{
    abstract Change() {{ return 0 }}
    abstract Append() {{ return 0 }}
    abstract PayableHAC(from_addr: address, amount: bytes) {{
        var old = storage_load("cb_marker")
        if old is nil {{ storage_new("cb_marker", "cb_v2", 100) }} else {{ storage_edit("cb_marker", "cb_v2") }}
        return 0
    }}
    function external ircode read_marker() -> bytes {{
        var v = storage_load("cb_marker")
        if v is nil {{ return "" }}
        return v
    }}
}}"#
    )
}

fn update_chain_v1() -> String {
    format!(
        r#"pragma fitsh 1.0.0
contract UpdChainV1 {{
    abstract Change() {{ return 0 }}
    abstract Append() {{ return 0 }}
    function external ircode write_k1() -> u64 {{
        var old = storage_load("k1"); if old is nil {{ storage_new("k1", "v1", 100) }} else {{ storage_edit("k1", "v1") }}
        return 1
    }}
    function external ircode read_k1() -> bytes {{
        var v = storage_load("k1"); if v is nil {{ return "" }}; return v
    }}
}}"#
    )
}

fn update_chain_v2() -> String {
    format!(
        r#"pragma fitsh 1.0.0
contract UpdChainV2 {{
    abstract Change() {{ return 0 }}
    abstract Append() {{ return 0 }}
    function external ircode write_k2() -> u64 {{
        var old = storage_load("k2"); if old is nil {{ storage_new("k2", "v2", 100) }} else {{ storage_edit("k2", "v2") }}
        return 1
    }}
    function external ircode read_k2() -> bytes {{
        var v = storage_load("k2"); if v is nil {{ return "" }}; return v
    }}
}}"#
    )
}

fn update_chain_v3() -> String {
    format!(
        r#"pragma fitsh 1.0.0
contract UpdChainV3 {{
    abstract Change() {{ return 0 }}
    abstract Append() {{ return 0 }}
    function external ircode write_k3() -> u64 {{
        var old = storage_load("k3"); if old is nil {{ storage_new("k3", "v3", 100) }} else {{ storage_edit("k3", "v3") }}
        return 1
    }}
    function external ircode read_k1() -> bytes {{
        var v = storage_load("k1"); if v is nil {{ return "" }}; return v
    }}
    function external ircode read_k2() -> bytes {{
        var v = storage_load("k2"); if v is nil {{ return "" }}; return v
    }}
    function external ircode read_k3() -> bytes {{
        var v = storage_load("k3"); if v is nil {{ return "" }}; return v
    }}
}}"#
    )
}

fn update_func_v1() -> String {
    format!(
        r#"pragma fitsh 1.0.0
contract UpdFuncV1 {{
    abstract Change() {{ return 0 }}
    abstract Append() {{ return 0 }}
    function external ircode f1() -> u64 {{ return 111 }}
    function external ircode f2() -> u64 {{ return 222 }}
}}"#
    )
}

fn update_func_v2() -> String {
    format!(
        r#"pragma fitsh 1.0.0
contract UpdFuncV2 {{
    abstract Change() {{ return 0 }}
    abstract Append() {{ return 0 }}
    function external ircode f1() -> u64 {{ return 0 }}
    function external ircode f2() -> u64 {{ return 222 }}
    function external ircode ping_v2() -> u64 {{ return 2 }}
}}"#
    )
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

fn cc_fee(c: &str, body: &str) -> TestStep {
    TestStep::CallContractFitsh {
        description: "tx".into(),
        password: "123457".into(),
        fee: FEE_EXT.into(),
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

fn update(cname: &str, new_src_name: &str) -> TestStep {
    TestStep::UpdateContract {
        description: format!("{}->{}", cname, new_src_name),
        contract_key: cname.into(),
        new_contract_name: new_src_name.into(),
        gas_max: None,
    }
}

#[cfg(test)]
mod ct {
    use super::*;
    #[test]
    fn all_compile() {
        assert!(
            crate::testing::compile_fitsh_contract(&update_cb_v1()).is_ok(),
            "UpdCbV1"
        );
        assert!(
            crate::testing::compile_fitsh_contract(&update_cb_v2()).is_ok(),
            "UpdCbV2"
        );
        assert!(
            crate::testing::compile_fitsh_contract(&update_chain_v1()).is_ok(),
            "UpdChainV1"
        );
        assert!(
            crate::testing::compile_fitsh_contract(&update_chain_v2()).is_ok(),
            "UpdChainV2"
        );
        assert!(
            crate::testing::compile_fitsh_contract(&update_chain_v3()).is_ok(),
            "UpdChainV3"
        );
        assert!(
            crate::testing::compile_fitsh_contract(&update_func_v1()).is_ok(),
            "UpdFuncV1"
        );
        assert!(
            crate::testing::compile_fitsh_contract(&update_func_v2()).is_ok(),
            "UpdFuncV2"
        );
    }
}

pub fn register(r: &mut TestRegistry) {
    register_i1(r);
    register_i2(r);
    register_i3(r);
    register_i3_modify(r);
}

fn register_i1(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "UPDATE.CALLBACK.V2",
            "Update PayableHAC code",
            "V1 PayableHAC writes cb_v1. Update V2 PayableHAC writes cb_v2.",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![
            make_contract_source("UpdCbV1", &update_cb_v1()),
            make_contract_source("UpdCbV2", &update_cb_v2()),
        ],
        steps: {
            let mut s = d_steps("UpdCbV1");
            s.push(cc_fee(
                "UpdCbV1",
                "var adr=address_ptr(1)\ntransfer_hac_to(adr,zhu_to_hac(10))",
            ));
            s.extend(mint_vfy());
            s.push(sb("UpdCbV1", "read_marker", ""));
            s.push(v_eq("cb_v1"));
            s.push(mint_dr());
            s.push(update("UpdCbV1", "UpdCbV2"));
            s.extend(mint_vfy());
            s.push(cc_fee(
                "UpdCbV1",
                "var adr=address_ptr(1)\ntransfer_hac_to(adr,zhu_to_hac(5))",
            ));
            s.extend(mint_vfy());
            s.push(sb("UpdCbV1", "read_marker", ""));
            s.push(v_eq("cb_v2"));
            s
        },
    }));
}

fn register_i2(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "UPDATE.STORAGE.CHAIN",
            "Update chain storage",
            "V1 k1 -> V2 k2 -> V3 k3. All persist.",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![
            make_contract_source("UpdChainV1", &update_chain_v1()),
            make_contract_source("UpdChainV2", &update_chain_v2()),
            make_contract_source("UpdChainV3", &update_chain_v3()),
        ],
        steps: {
            let mut s = d_steps("UpdChainV1");
            let c = "UpdChainV1";
            let call = |func: &str| TestStep::CallContractFitsh {
                description: func.into(),
                password: "123457".into(),
                fee: FEE_NIL.into(),
                gas_max: GAS_STD,
                lib_bindings: vec![("C".to_string(), c.to_string())],
                fit_body: format!("C.{}()\nreturn 0", func),
            };
            s.push(call("write_k1"));
            s.extend(mint_vfy());
            s.push(mint_dr());
            s.push(update(c, "UpdChainV2"));
            s.extend(mint_vfy());
            s.push(mint_dr());
            s.push(call("write_k2"));
            s.extend(mint_vfy());
            s.push(mint_dr());
            s.push(update(c, "UpdChainV3"));
            s.extend(mint_vfy());
            s.push(mint_dr());
            s.push(call("write_k3"));
            s.extend(mint_vfy());
            s.push(mint_dr());
            s.push(sb(c, "read_k1", ""));
            s.push(v_eq("v1"));
            s.push(sb(c, "read_k2", ""));
            s.push(v_eq("v2"));
            s.push(sb(c, "read_k3", ""));
            s.push(v_eq("v3"));
            s
        },
    }));
}

fn register_i3(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "UPDATE.FUNC.DEL",
            "Overwrite f1 with empty body",
            "V1 f1=111 -> V2 overwrites f1 with return 0 (empty body). After update: f1 returns 0.",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![
            make_contract_source("UpdFuncV1", &update_func_v1()),
            make_contract_source("UpdFuncV2", &update_func_v2()),
        ],
        steps: {
            let mut s = d_steps("UpdFuncV1");
            s.push(sb("UpdFuncV1", "f1", ""));
            s.push(v_eq("111"));
            s.push(mint_dr());
            s.push(update("UpdFuncV1", "UpdFuncV2"));
            s.extend(mint_vfy());
            s.push(mint_dr());

            s.push(sb("UpdFuncV1", "f1", ""));
            s.push(v_eq("0"));

            s.push(sb("UpdFuncV1", "f2", ""));
            s.push(v_eq("222"));

            s.push(sb("UpdFuncV1", "ping_v2", ""));
            s.push(v_eq("2"));
            s
        },
    }));
}

fn register_i3_modify(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "UPDATE.FUNC.MODIFY",
            "Overwrite f1 with new logic",
            "V1 f1=111 -> V2 overwrites f1 with return 333. After update: f1 returns 333.",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![
            make_contract_source("UpdFuncV1", &update_func_v1()),
            make_contract_source(
                "UpdFuncV2_Mod",
                &format!(
                    r#"pragma fitsh 1.0.0
contract UpdFuncV2_Mod {{
    abstract Change() {{ return 0 }}
    abstract Append() {{ return 0 }}
    function external ircode f1() -> u64 {{ return 333 }}
    function external ircode f2() -> u64 {{ return 222 }}
}}"#
                ),
            ),
        ],
        steps: {
            let mut s = d_steps("UpdFuncV1");
            s.push(sb("UpdFuncV1", "f1", ""));
            s.push(v_eq("111"));
            s.push(mint_dr());
            s.push(TestStep::UpdateContract {
                description: "UpdFuncV1->V2_Mod".into(),
                contract_key: "UpdFuncV1".into(),
                new_contract_name: "UpdFuncV2_Mod".into(),
                gas_max: None,
            });
            s.extend(mint_vfy());
            s.push(mint_dr());
            s.push(sb("UpdFuncV1", "f1", ""));
            s.push(v_eq("333"));
            s
        },
    }));
}
