//! Builders and runners for the `ComplexNestedScenario` enum: AST
//! if/select trees composed of probe maincalls, P2SH lockbox/unlock
//! flows, multi-tx P2SH tree bundles, plus the submission wrappers that
//! mint a block per tx and accumulate VM gas across bundles.
//!
//! Invariants: canonical trees must derive identical addresses/roots
//! regardless of leaf order (checked inline); duplicate leaves,
//! out-of-range unlock indexes and oversized witnesses must be rejected by
//! the P2SH tool; every derived script address must be `scriptmh`;
//! scenario routing in `run_complex_nested_scenario` is exhaustive —
//! bundle scenarios and multi-tx scenarios have dedicated paths and the
//! `unreachable!` guards pin them there. Probe/lockbox actions are built
//! through `compile.rs`; submissions post to the pool-only transaction
//! route and mint immediately afterwards.

use super::protocol;
use super::*;
use hvm_address::VmPolicyExt as _;

impl TestRunner {
    pub(super) fn build_scenario_ast_if_single_if_success(
        &self,
        contract_addr_str: &str,
    ) -> Result<Action, String> {
        let cond = self.build_probe_maincall_ok(contract_addr_str, "Probe.set_s1(101 as u64)")?;
        let br_if = self.build_probe_maincall_ok(contract_addr_str, "Probe.set_s2(202 as u64)")?;
        let br_else =
            self.build_probe_maincall_ok(contract_addr_str, "Probe.set_s3(303 as u64)")?;

        let act = protocol::action::AstIf::create_by(
            protocol::action::AstSelect::create_list(vec![typed(cond)]),
            protocol::action::AstSelect::create_list(vec![typed(br_if)]),
            protocol::action::AstSelect::create_list(vec![typed(br_else)]),
        );
        Ok(typed(act))
    }

    pub(super) fn build_scenario_ast_if_single_else_on_cond_fail(
        &self,
        contract_addr_str: &str,
    ) -> Result<Action, String> {
        let cond =
            self.build_probe_maincall_revert(contract_addr_str, "Probe.set_s1(111 as u64)")?;
        let br_if = self.build_probe_maincall_ok(contract_addr_str, "Probe.set_s2(222 as u64)")?;
        let br_else =
            self.build_probe_maincall_ok(contract_addr_str, "Probe.set_s3(333 as u64)")?;

        let act = protocol::action::AstIf::create_by(
            protocol::action::AstSelect::create_list(vec![typed(cond)]),
            protocol::action::AstSelect::create_list(vec![typed(br_if)]),
            protocol::action::AstSelect::create_list(vec![typed(br_else)]),
        );
        Ok(typed(act))
    }

    pub(super) fn build_scenario_ast_if_nested_inner_else(
        &self,
        contract_addr_str: &str,
    ) -> Result<Action, String> {
        let outer_cond =
            self.build_probe_maincall_ok(contract_addr_str, "Probe.set_s1(1 as u64)")?;
        let inner_cond =
            self.build_probe_maincall_revert(contract_addr_str, "Probe.set_s2(2 as u64)")?;
        let inner_if = self.build_probe_maincall_ok(contract_addr_str, "Probe.set_s3(3 as u64)")?;
        let inner_else =
            self.build_probe_maincall_ok(contract_addr_str, "Probe.set_s3(33 as u64)")?;
        let inner = protocol::action::AstIf::create_by(
            protocol::action::AstSelect::create_list(vec![typed(inner_cond)]),
            protocol::action::AstSelect::create_list(vec![typed(inner_if)]),
            protocol::action::AstSelect::create_list(vec![typed(inner_else)]),
        );

        let tail = self.build_probe_maincall_ok(contract_addr_str, "Probe.set_s4(44 as u64)")?;
        let outer_else =
            self.build_probe_maincall_ok(contract_addr_str, "Probe.set_s5(55 as u64)")?;
        let act = protocol::action::AstIf::create_by(
            protocol::action::AstSelect::create_list(vec![typed(outer_cond)]),
            protocol::action::AstSelect::create_list(vec![typed(inner), typed(tail)]),
            protocol::action::AstSelect::create_list(vec![typed(outer_else)]),
        );
        Ok(typed(act))
    }

    pub(super) fn build_scenario_ast_select_min0_all_fail(
        &self,
        contract_addr_str: &str,
    ) -> Result<Action, String> {
        let fail1 =
            self.build_probe_maincall_revert(contract_addr_str, "Probe.set_s1(1 as u64)")?;
        let fail2 =
            self.build_probe_maincall_revert(contract_addr_str, "Probe.set_s2(2 as u64)")?;
        let act = protocol::action::AstSelect::create_by(0, 2, vec![typed(fail1), typed(fail2)]);
        Ok(typed(act))
    }

    pub(super) fn build_scenario_ast_select_one_success(
        &self,
        contract_addr_str: &str,
    ) -> Result<Action, String> {
        let fail1 =
            self.build_probe_maincall_revert(contract_addr_str, "Probe.set_s1(10 as u64)")?;
        let ok = self.build_probe_maincall_ok(contract_addr_str, "Probe.set_s2(20 as u64)")?;
        let fail3 =
            self.build_probe_maincall_revert(contract_addr_str, "Probe.set_s3(30 as u64)")?;
        let act = protocol::action::AstSelect::create_by(
            1,
            3,
            vec![typed(fail1), typed(ok), typed(fail3)],
        );
        Ok(typed(act))
    }

    pub(super) fn build_scenario_ast_select_multi_success(
        &self,
        contract_addr_str: &str,
    ) -> Result<Action, String> {
        let ok1 = self.build_probe_maincall_ok(contract_addr_str, "Probe.set_s1(11 as u64)")?;
        let fail2 =
            self.build_probe_maincall_revert(contract_addr_str, "Probe.set_s2(22 as u64)")?;
        let ok3 = self.build_probe_maincall_ok(contract_addr_str, "Probe.set_s3(33 as u64)")?;
        let act = protocol::action::AstSelect::create_by(
            2,
            3,
            vec![typed(ok1), typed(fail2), typed(ok3)],
        );
        Ok(typed(act))
    }

    pub(super) fn build_scenario_ast_select_all_success(
        &self,
        contract_addr_str: &str,
    ) -> Result<Action, String> {
        let ok1 = self.build_probe_maincall_ok(contract_addr_str, "Probe.set_s1(101 as u64)")?;
        let ok2 = self.build_probe_maincall_ok(contract_addr_str, "Probe.set_s2(202 as u64)")?;
        let transfer_fitsh = format!(
            r#"
var to = {}
transfer_asset_to(to, pack_asset(1001 as u64, 5 as u64))
return 0
"#,
            contract_addr_str
        );
        let ok3 = self.build_maincall_action(&transfer_fitsh)?;
        let act =
            protocol::action::AstSelect::create_list(vec![typed(ok1), typed(ok2), typed(ok3)]);
        Ok(typed(act))
    }

    pub(super) fn build_scenario_ast_if_select_mixed_snapshot_recover(
        &self,
        contract_addr_str: &str,
    ) -> Result<Action, String> {
        let ok1 = self.build_probe_maincall_ok(contract_addr_str, "Probe.set_s1(10 as u64)")?;
        let inner_cond =
            self.build_probe_maincall_ok(contract_addr_str, "Probe.set_s2(20 as u64)")?;
        let inner_if_fail =
            self.build_probe_maincall_revert(contract_addr_str, "Probe.set_s3(30 as u64)")?;
        let inner_if = protocol::action::AstIf::create_by(
            protocol::action::AstSelect::create_list(vec![typed(inner_cond)]),
            protocol::action::AstSelect::create_by(1, 1, vec![typed(inner_if_fail)]),
            protocol::action::AstSelect::nop(),
        );
        let ok3 = self.build_probe_maincall_ok(contract_addr_str, "Probe.set_s4(40 as u64)")?;
        let act = protocol::action::AstSelect::create_by(
            2,
            3,
            vec![typed(ok1), typed(inner_if), typed(ok3)],
        );
        Ok(typed(act))
    }

    pub(super) fn build_scenario_ast_main_abst_p2sh_baseline(
        &self,
        contract_addr: &Address,
        contract_addr_str: &str,
    ) -> Result<Vec<Action>, String> {
        let p2sh_actions = self.build_probe_p2sh_transfer_action(
            contract_addr,
            contract_addr_str,
            "abst-ok",
            6,
            1,
        )?;
        let verify = self.build_probe_maincall_ok(
            contract_addr_str,
            r#"
if Probe.cb_count() != (1 as u64) { return 81 }
if Probe.cb_mem_nil() != (1 as u64) { return 82 }
if Probe.cb_glb_nil() != (1 as u64) { return 83 }
if Probe:probe_view() != 7 { return 84 }
"#,
        )?;
        let mut actions = p2sh_actions;
        actions.push(typed(verify));
        Ok(actions)
    }

    pub(super) fn build_scenario_ast_main_abst_p2sh_rollback_heavy(
        &self,
        contract_addr: &Address,
        contract_addr_str: &str,
    ) -> Result<Vec<Action>, String> {
        let fail_main = self.build_probe_maincall_revert(
            contract_addr_str,
            &format!(
                r#"
memory_put("ast_m", 1 as u64)
global_put("ast_g", 1 as u64)
Probe.bump_s6()
transfer_hac_to({}, zhu_to_hac(1))
"#,
                contract_addr_str
            ),
        )?;
        let p2sh_actions = self.build_probe_p2sh_transfer_action(
            contract_addr,
            contract_addr_str,
            "abst-ok",
            6,
            1,
        )?;
        let verify = self.build_probe_maincall_ok(
            contract_addr_str,
            r#"
if Probe.get_s6() != 0 { return 91 }
if Probe.cb_count() != (1 as u64) { return 92 }
if Probe.cb_mem_nil() != (1 as u64) { return 93 }
if Probe.cb_glb_nil() != (1 as u64) { return 94 }
"#,
        )?;
        let rollback_guard = protocol::action::AstSelect::create_by(0, 1, vec![typed(fail_main)]);
        let mut actions: Vec<Action> = vec![typed(rollback_guard)];
        actions.extend(p2sh_actions);
        actions.push(typed(verify));
        Ok(actions)
    }

    pub(super) fn build_scenario_ast_main_abst_p2sh_success(
        &self,
        contract_addr: &Address,
        contract_addr_str: &str,
    ) -> Result<Vec<Action>, String> {
        let contract_caddr =
            vm::ContractAddress::from_addr(*contract_addr, &mainnet::params::address_policy())
                .map_err(|e| format!("ContractAddress::from_addr: {}", e))?;

        let cond_main_fitsh = format!(
            r#"
lib Edge = 1: {}
var rt = Edge.mark_main()
if rt == (0 as u64) {{ return 0 }}
return 1
"#,
            contract_addr_str
        );
        let cond_main = self.build_maincall_action(&cond_main_fitsh)?;

        let tail_main_fitsh = format!(
            r#"
lib Edge = 1: {}
var chk = Edge:probe_view()
if chk == (7 as u64) {{ return 0 }}
return 1
"#,
            contract_addr_str
        );
        let tail_main = self.build_maincall_action(&tail_main_fitsh)?;

        let p2sh_fitsh = format!(
            r#"
lib Edge = 0: {}
var chk = Edge:probe_view()
if chk == (7 as u64) {{ return 0 }}
return 1
"#,
            contract_addr_str
        );
        let lockbox_codes = self.compile_fitsh_bytecode(&p2sh_fitsh)?;
        let lockbox =
            BytesW2::from(lockbox_codes).map_err(|e| format!("BytesW2 lockbox: {}", e))?;
        let adrlibs = vm::contract::ContractAddrListW1::from(vec![contract_caddr])
            .map_err(|e| format!("ContractAddrListW1::from: {}", e))?;
        let leaf = vm::action::P2shLeafSpec {
            adrlibs: adrlibs.clone(),
            codeconf: vm::CodeConf::from_type(vm::CodeType::Bytecode),
            lockbox: lockbox.clone(),
        };
        let tree = vm::action::P2shTool::build_canonical_tree(
            vec![leaf],
            &mainnet::params::address_policy(),
        )
        .map_err(|e| format!("P2shTool::build_canonical_tree: {}", e))?;
        let witness = BytesW2::from(vec![1u8]).map_err(|e| format!("BytesW2 witness: {}", e))?;
        let current_height = self.current_height_cached_or_query().unwrap_or(1).max(1);

        let (script_addr, unlock_action) = checked_unlock(&tree, current_height, 0, witness)
            .map_err(|e| format!("build_unlock_script_prove_checked: {}", e))?;

        let script_to_contract = protocol::action::HacFromToTrs::new(
            (script_addr).into(),
            (*contract_addr).into(),
            Amount::mei(2),
        );

        let mut actions: Vec<Action> = vec![typed(cond_main)];
        actions.push(typed(protocol::action::HacToTrs::create_by(
            script_addr,
            Amount::mei(6),
        )));
        actions.push(typed(unlock_action));
        actions.push(typed(script_to_contract));
        actions.push(typed(tail_main));
        Ok(actions)
    }

    pub(super) fn build_scenario_ast_nested_extaction_fail(
        &self,
        contract_addr_str: &str,
    ) -> Result<Action, String> {
        let fitsh = format!(
            r#"
lib Edge = 1: {}
Edge.ext_body()
return 0
"#,
            contract_addr_str
        );
        let main_action = self.build_maincall_action(&fitsh)?;
        Ok(typed(main_action))
    }

    pub(super) fn build_scenario_ast_callcode_extaction_fail(
        &self,
        contract_addr_str: &str,
    ) -> Result<Action, String> {
        let fitsh = format!(
            r#"
lib Edge = 1: {}
codecall Edge.0x0f0a824c
end
"#,
            contract_addr_str
        );
        let main_action = self.build_maincall_action(&fitsh)?;
        Ok(typed(main_action))
    }

    pub(super) fn build_scenario_ast_reentry_extaction_fail(
        &self,
        contract_addr_str: &str,
    ) -> Result<Action, String> {
        let fitsh = format!(
            r#"
lib Edge = 1: {}
var to = 1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9
Edge.set_reentry_target(to)
transfer_hac_to({}, zhu_to_hac(2))
return 0
"#,
            contract_addr_str, contract_addr_str
        );
        let main_action = self.build_maincall_action(&fitsh)?;
        Ok(typed(main_action))
    }

    pub(super) fn build_scenario_ast_select_max_zero_skips_all(
        &self,
        contract_addr_str: &str,
    ) -> Result<Action, String> {
        let ok1 = self.build_probe_maincall_ok(contract_addr_str, "Probe.set_s1(1 as u64)")?;
        let ok2 = self.build_probe_maincall_ok(contract_addr_str, "Probe.set_s2(2 as u64)")?;
        let act = protocol::action::AstSelect::create_by(0, 0, vec![typed(ok1), typed(ok2)]);
        Ok(typed(act))
    }

    pub(super) fn build_scenario_ast_if_cond_nop_takes_if_branch(
        &self,
        contract_addr_str: &str,
    ) -> Result<Action, String> {
        let br_if = self.build_probe_maincall_ok(contract_addr_str, "Probe.set_s1(111 as u64)")?;
        let br_else =
            self.build_probe_maincall_ok(contract_addr_str, "Probe.set_s2(222 as u64)")?;
        let act = protocol::action::AstIf::create_by(
            protocol::action::AstSelect::nop(),
            protocol::action::AstSelect::create_list(vec![typed(br_if)]),
            protocol::action::AstSelect::create_list(vec![typed(br_else)]),
        );
        Ok(typed(act))
    }

    pub(super) fn build_scenario_ast_select_min_n_stops_at_max(
        &self,
        contract_addr_str: &str,
    ) -> Result<Action, String> {
        let ok1 = self.build_probe_maincall_ok(contract_addr_str, "Probe.set_s1(1 as u64)")?;
        let ok2 = self.build_probe_maincall_ok(contract_addr_str, "Probe.set_s2(2 as u64)")?;
        let ok3 = self.build_probe_maincall_ok(contract_addr_str, "Probe.set_s3(3 as u64)")?;
        let act =
            protocol::action::AstSelect::create_by(2, 2, vec![typed(ok1), typed(ok2), typed(ok3)]);
        Ok(typed(act))
    }

    pub(super) fn build_scenario_ast_select_order_multi_success(
        &self,
        contract_addr_str: &str,
    ) -> Result<Action, String> {
        let ok1 = self.build_probe_maincall_ok(contract_addr_str, "Probe.set_s1(1 as u64)")?;
        let ok2 = self.build_probe_maincall_ok(contract_addr_str, "Probe.set_s2(2 as u64)")?;
        let ok3 = self.build_probe_maincall_ok(contract_addr_str, "Probe.set_s3(3 as u64)")?;
        let act =
            protocol::action::AstSelect::create_by(1, 3, vec![typed(ok1), typed(ok2), typed(ok3)]);
        Ok(typed(act))
    }

    pub(super) fn build_scenario_ast_if_deep_chain_depth4_all_success(
        &self,
        contract_addr_str: &str,
    ) -> Result<Action, String> {
        let s1 = self.build_probe_maincall_ok(contract_addr_str, "Probe.set_s1(10 as u64)")?;
        let s2 = self.build_probe_maincall_ok(contract_addr_str, "Probe.set_s2(20 as u64)")?;
        let s3 = self.build_probe_maincall_ok(contract_addr_str, "Probe.set_s3(30 as u64)")?;

        let inner2 = protocol::action::AstIf::create_by(
            protocol::action::AstSelect::create_list(vec![typed(s2)]),
            protocol::action::AstSelect::create_list(vec![typed(s3)]),
            protocol::action::AstSelect::nop(),
        );

        let inner1 = protocol::action::AstIf::create_by(
            protocol::action::AstSelect::create_list(vec![typed(s1)]),
            protocol::action::AstSelect::create_list(vec![typed(inner2)]),
            protocol::action::AstSelect::nop(),
        );

        let top_cond =
            self.build_probe_maincall_ok(contract_addr_str, "Probe.set_s4(40 as u64)")?;
        let act = protocol::action::AstIf::create_by(
            protocol::action::AstSelect::create_list(vec![typed(top_cond)]),
            protocol::action::AstSelect::create_list(vec![typed(inner1)]),
            protocol::action::AstSelect::nop(),
        );
        Ok(typed(act))
    }

    pub(super) fn build_scenario_ast_if_deep_inner_fail_isolated_by_select(
        &self,
        contract_addr_str: &str,
    ) -> Result<Action, String> {
        let ok1 = self.build_probe_maincall_ok(contract_addr_str, "Probe.set_s1(11 as u64)")?;

        let inner_cond =
            self.build_probe_maincall_ok(contract_addr_str, "Probe.set_s2(22 as u64)")?;
        let inner_if_fail =
            self.build_probe_maincall_revert(contract_addr_str, "Probe.set_s3(33 as u64)")?;
        let inner_else =
            self.build_probe_maincall_ok(contract_addr_str, "Probe.set_s4(44 as u64)")?;
        let inner_if = protocol::action::AstIf::create_by(
            protocol::action::AstSelect::create_list(vec![typed(inner_cond)]),
            protocol::action::AstSelect::create_list(vec![typed(inner_if_fail)]),
            protocol::action::AstSelect::create_list(vec![typed(inner_else)]),
        );
        let ok3 = self.build_probe_maincall_ok(contract_addr_str, "Probe.set_s5(55 as u64)")?;
        let act = protocol::action::AstSelect::create_by(
            2,
            2,
            vec![typed(ok1), typed(inner_if), typed(ok3)],
        );
        Ok(typed(act))
    }

    pub(super) fn build_scenario_ast_select_state_write_rollback(
        &self,
        contract_addr_str: &str,
    ) -> Result<Action, String> {
        let fail1 =
            self.build_probe_maincall_revert(contract_addr_str, "Probe.set_s1(99 as u64)")?;
        let fail2 =
            self.build_probe_maincall_revert(contract_addr_str, "Probe.set_s2(88 as u64)")?;
        let act = protocol::action::AstSelect::create_by(0, 2, vec![typed(fail1), typed(fail2)]);
        Ok(typed(act))
    }

    pub(super) fn build_scenario_ast_intent_defer_rollback(
        &self,
        contract_addr_str: &str,
    ) -> Result<Action, String> {
        let fail = self.build_probe_maincall_revert(
            contract_addr_str,
            &format!(
                r#"
transfer_hac_to({}, zhu_to_hac(42))
"#,
                contract_addr_str
            ),
        )?;
        let act = protocol::action::AstSelect::create_by(0, 1, vec![typed(fail)]);
        Ok(typed(act))
    }

    pub(super) fn build_scenario_ast_if_hac_transfer_branch(
        &self,
        contract_addr_str: &str,
    ) -> Result<Action, String> {
        let cond = self.build_probe_maincall_ok(contract_addr_str, "Probe.set_s1(1 as u64)")?;

        let if_body = format!(
            r#"
transfer_hac_to({}, zhu_to_hac(1))
Probe.set_s2(202 as u64)
"#,
            contract_addr_str
        );
        let br_if = self.build_probe_maincall_ok(contract_addr_str, &if_body)?;
        let br_else =
            self.build_probe_maincall_ok(contract_addr_str, "Probe.set_s3(303 as u64)")?;
        let act = protocol::action::AstIf::create_by(
            protocol::action::AstSelect::create_list(vec![typed(cond)]),
            protocol::action::AstSelect::create_list(vec![typed(br_if)]),
            protocol::action::AstSelect::create_list(vec![typed(br_else)]),
        );
        Ok(typed(act))
    }

    pub(super) fn build_scenario_ast_select_one_fail_three_success(
        &self,
        contract_addr_str: &str,
    ) -> Result<Action, String> {
        let fail1 =
            self.build_probe_maincall_revert(contract_addr_str, "Probe.set_s1(10 as u64)")?;
        let ok2 = self.build_probe_maincall_ok(contract_addr_str, "Probe.set_s2(20 as u64)")?;
        let ok3 = self.build_probe_maincall_ok(contract_addr_str, "Probe.set_s3(30 as u64)")?;
        let ok4 = self.build_probe_maincall_ok(contract_addr_str, "Probe.set_s4(40 as u64)")?;
        let act = protocol::action::AstSelect::create_by(
            3,
            4,
            vec![typed(fail1), typed(ok2), typed(ok3), typed(ok4)],
        );
        Ok(typed(act))
    }

    pub(super) fn build_scenario_ast_mixed_deep_gas_profile(
        &self,
        contract_addr_str: &str,
    ) -> Result<Action, String> {
        let inner_if_cond =
            self.build_probe_maincall_ok(contract_addr_str, "Probe.set_s1(1 as u64)")?;
        let inner_if_body_src = format!(
            r#"
Probe.set_s2(22 as u64)
transfer_hac_to({}, zhu_to_hac(1))
"#,
            contract_addr_str
        );
        let inner_if_body = self.build_probe_maincall_ok(contract_addr_str, &inner_if_body_src)?;
        let inner_if_else =
            self.build_probe_maincall_ok(contract_addr_str, "Probe.set_s3(33 as u64)")?;
        let inner_if = protocol::action::AstIf::create_by(
            protocol::action::AstSelect::create_list(vec![typed(inner_if_cond)]),
            protocol::action::AstSelect::create_list(vec![typed(inner_if_body)]),
            protocol::action::AstSelect::create_list(vec![typed(inner_if_else)]),
        );
        let ok4 = self.build_probe_maincall_ok(contract_addr_str, "Probe.set_s4(44 as u64)")?;
        let ok5 = self.build_probe_maincall_ok(contract_addr_str, "Probe.set_s5(55 as u64)")?;
        let act = protocol::action::AstSelect::create_by(
            2,
            3,
            vec![typed(inner_if), typed(ok4), typed(ok5)],
        );
        Ok(typed(act))
    }

    pub(super) fn build_scenario_ast_p2sh_fail_guarded_by_select(
        &self,
        contract_addr: &Address,
        contract_addr_str: &str,
    ) -> Result<Vec<Action>, String> {
        let fail_main =
            self.build_probe_maincall_revert(contract_addr_str, "Probe.set_s1(99 as u64)")?;
        let rollback_guard = protocol::action::AstSelect::create_by(0, 1, vec![typed(fail_main)]);

        let p2sh_ok = self.build_probe_p2sh_transfer_action(
            contract_addr,
            contract_addr_str,
            "abst-ok",
            6,
            1,
        )?;

        let verify = self.build_probe_maincall_ok(
            contract_addr_str,
            r#"
if Probe.get_s1() != (0 as u64) { return 91 }
if Probe.cb_count() != (1 as u64) { return 92 }
if Probe:probe_view() != 7 { return 93 }
"#,
        )?;
        let mut actions: Vec<Action> = vec![typed(rollback_guard)];
        actions.extend(p2sh_ok);
        actions.push(typed(verify));
        Ok(actions)
    }

    pub(super) fn build_scenario_p2sh_single_simple_unlock_success(
        &self,
        contract_addr: &Address,
        contract_addr_str: &str,
    ) -> Result<Vec<Action>, String> {
        let adrlibs = self.p2sh_empty_libs()?;
        let lockbox_fitsh = format!(
            r#"
param {{ witness kind to arg1 arg2 }}
if kind != (14 as u64) {{ return 101 }}
if to != {} {{ return 102 }}
if witness != "s1" {{ return 103 }}
return 0
"#,
            contract_addr_str
        );
        let lockbox = self.compile_lockbox_from_fitsh(&lockbox_fitsh)?;
        let leaf = vm::action::P2shLeafSpec {
            adrlibs: adrlibs.clone(),
            codeconf: vm::CodeConf::from_type(vm::CodeType::Bytecode),
            lockbox: lockbox.clone(),
        };
        let tree = vm::action::P2shTool::build_canonical_tree(
            vec![leaf],
            &mainnet::params::address_policy(),
        )
        .map_err(|e| format!("P2shTool::build_canonical_tree(simple): {}", e))?;
        let (script_addr, unlock_action) = self.p2sh_checked_unlock(&tree, 0, b"s1".to_vec())?;
        self.build_p2sh_unlock_flow_action(script_addr, unlock_action, contract_addr, 6, 2)
    }

    pub(super) fn build_scenario_p2sh_abst_callback_success(
        &self,
        contract_addr: &Address,
        contract_addr_str: &str,
    ) -> Result<Vec<Action>, String> {
        let mut actions = self
            .build_scenario_p2sh_single_simple_unlock_success(contract_addr, contract_addr_str)?;
        let verify = self.build_probe_maincall_ok(
            contract_addr_str,
            r#"
if Probe.cb_count() != (1 as u64) { return 121 }
if Probe.cb_mem_nil() != (1 as u64) { return 122 }
if Probe.cb_glb_nil() != (1 as u64) { return 123 }
if Probe:probe_view() != 7 { return 124 }
"#,
        )?;
        actions.push(typed(verify));
        Ok(actions)
    }

    pub(super) fn build_scenario_p2sh_single_complex_unlock_success(
        &self,
        contract_addr: &Address,
        contract_addr_str: &str,
    ) -> Result<Vec<Action>, String> {
        let adrlibs = self.p2sh_single_contract_libs(contract_addr)?;
        let lockbox_fitsh = format!(
            r#"
lib Edge = 0: {}
param {{ witness kind to arg1 arg2 }}
if witness != "complex-ok" {{ return 201 }}
if kind != (14 as u64) {{ return 202 }}
if to != {} {{ return 203 }}
var chk = Edge:probe_view()
if chk != (7 as u64) {{ return 204 }}
var li = list {{ 1, 2, 3, 4 }}
if length(li) != (4 as u64) {{ return 205 }}
if take_last(li) != 4 {{ return 206 }}
return 0
"#,
            contract_addr_str, contract_addr_str
        );
        let lockbox = self.compile_lockbox_from_fitsh(&lockbox_fitsh)?;
        let leaf = vm::action::P2shLeafSpec {
            adrlibs: adrlibs.clone(),
            codeconf: vm::CodeConf::from_type(vm::CodeType::Bytecode),
            lockbox: lockbox.clone(),
        };
        let tree = vm::action::P2shTool::build_canonical_tree(
            vec![leaf],
            &mainnet::params::address_policy(),
        )
        .map_err(|e| format!("P2shTool::build_canonical_tree(complex): {}", e))?;
        let (script_addr, unlock_action) =
            self.p2sh_checked_unlock(&tree, 0, b"complex-ok".to_vec())?;
        self.build_p2sh_unlock_flow_action(script_addr, unlock_action, contract_addr, 8, 2)
    }

    pub(super) fn build_scenario_p2sh_multi_leaf_canonical_unlock_success(
        &self,
        contract_addr: &Address,
        contract_addr_str: &str,
    ) -> Result<Vec<Action>, String> {
        let adrlibs = self.p2sh_empty_libs()?;

        let lockbox_a_fitsh = format!(
            r#"
param {{ witness kind to arg1 arg2 }}
if witness != "leaf-A" {{ return 301 }}
if kind != (14 as u64) {{ return 302 }}
if to != {} {{ return 303 }}
return 0
"#,
            contract_addr_str
        );
        let lockbox_b_fitsh = format!(
            r#"
param {{ witness kind to arg1 arg2 }}
if witness != "leaf-B" {{ return 311 }}
if kind != (14 as u64) {{ return 312 }}
if to != {} {{ return 313 }}
var li = list {{ 9, 8, 7 }}
if take_last(li) != 7 {{ return 314 }}
return 0
"#,
            contract_addr_str
        );

        let lockbox_a = self.compile_lockbox_from_fitsh(&lockbox_a_fitsh)?;
        let lockbox_b = self.compile_lockbox_from_fitsh(&lockbox_b_fitsh)?;

        let spec_a = vm::action::P2shLeafSpec {
            adrlibs: adrlibs.clone(),
            codeconf: vm::CodeConf::from_type(vm::CodeType::Bytecode),
            lockbox: lockbox_a.clone(),
        };
        let spec_b = vm::action::P2shLeafSpec {
            adrlibs: adrlibs.clone(),
            codeconf: vm::CodeConf::from_type(vm::CodeType::Bytecode),
            lockbox: lockbox_b.clone(),
        };

        let tree_ab = vm::action::P2shTool::build_canonical_tree(
            vec![spec_a.clone(), spec_b.clone()],
            &mainnet::params::address_policy(),
        )
        .map_err(|e| format!("P2shTool::build_canonical_tree(tree_ab): {}", e))?;
        let tree_ba = vm::action::P2shTool::build_canonical_tree(
            vec![spec_b.clone(), spec_a.clone()],
            &mainnet::params::address_policy(),
        )
        .map_err(|e| format!("P2shTool::build_canonical_tree(tree_ba): {}", e))?;

        if tree_ab.address() != tree_ba.address() || tree_ab.root_sha3() != tree_ba.root_sha3() {
            return Err("P2SH canonical tree mismatch under different leaf order".to_string());
        }

        let idx_b = tree_ba
            .select_index_by_spec(
                &adrlibs,
                vm::CodeConf::from_type(vm::CodeType::Bytecode),
                &lockbox_b,
            )
            .map_err(|e| format!("select_index_by_spec(leaf-B): {}", e))?;
        let (script_addr, unlock_action) =
            self.p2sh_checked_unlock(&tree_ba, idx_b, b"leaf-B".to_vec())?;
        self.build_p2sh_unlock_flow_action(script_addr, unlock_action, contract_addr, 8, 2)
    }

    fn build_p2sh_edge_flow(
        &self,
        contract_addr: &Address,
        contract_addr_str: &str,
        scenario: &ComplexNestedScenario,
    ) -> Result<Vec<Action>, String> {
        use ComplexNestedScenario::*;
        let (witness, check): (&[u8], &str) = match scenario {
            P2shEmptyWitnessFail => (b"", r#"if witness == "" { return 404 }"#),
            P2shMixedWitnessFail => (b"wrong", r#"if witness != "correct" { return 405 }"#),
            P2shStatusTrue => (b"status", r#"if witness == "status" { return true }"#),
            P2shStatusOne => (b"status", r#"if witness == "status" { return 1 }"#),
            _ => unreachable!("P2SH edge flow"),
        };
        let lockbox = self.compile_lockbox_from_fitsh(&format!(
            r#"
param {{ witness kind to arg1 arg2 }}
if kind != (14 as u64) {{ return 401 }}
if to != {contract_addr_str} {{ return 402 }}
{check}
return 0
"#,
        ))?;
        let leaf = vm::action::P2shLeafSpec {
            adrlibs: self.p2sh_empty_libs()?,
            codeconf: vm::CodeConf::from_type(vm::CodeType::Bytecode),
            lockbox,
        };
        let tree = vm::action::P2shTool::build_canonical_tree(
            vec![leaf],
            &mainnet::params::address_policy(),
        )
        .map_err(|e| format!("P2SH edge tree: {e}"))?;
        let (addr, proof) = self.p2sh_checked_unlock(&tree, 0, witness.to_vec())?;
        let mut flow = self.build_p2sh_unlock_flow_action(addr, proof, contract_addr, 6, 2)?;
        if matches!(scenario, P2shMixedWitnessFail) {
            let mut valid = self.build_scenario_p2sh_single_simple_unlock_success(
                contract_addr,
                contract_addr_str,
            )?;
            valid.extend(flow);
            return Ok(valid);
        }
        if matches!(scenario, P2shStatusTrue | P2shStatusOne) {
            // Proof registration is top-level. Only the attempted spend is conditional.
            let spend = flow.pop().ok_or("missing P2SH spend")?;
            let fallback =
                self.build_probe_maincall_ok(contract_addr_str, "Probe.set_s1(71 as u64)")?;
            flow.push(typed(protocol::action::AstSelect::create_by(
                1,
                1,
                vec![spend, typed(fallback)],
            )));
            flow.push(typed(self.build_probe_maincall_ok(
                contract_addr_str,
                r#"
if Probe.get_s1() != (71 as u64) { return 407 }
if Probe.cb_count() != (0 as u64) { return 408 }
"#,
            )?));
        }
        Ok(flow)
    }

    pub(super) fn build_scenario_p2sh_wrong_witness_fail(
        &self,
        contract_addr: &Address,
        contract_addr_str: &str,
    ) -> Result<Vec<Action>, String> {
        let adrlibs = self.p2sh_empty_libs()?;
        let lockbox_fitsh = format!(
            r#"
param {{ witness kind to arg1 arg2 }}
if kind != (14 as u64) {{ return 401 }}
if to != {} {{ return 402 }}
if witness != "expect-good" {{ return 403 }}
return 0
"#,
            contract_addr_str
        );
        let lockbox = self.compile_lockbox_from_fitsh(&lockbox_fitsh)?;
        let leaf = vm::action::P2shLeafSpec {
            adrlibs: adrlibs.clone(),
            codeconf: vm::CodeConf::from_type(vm::CodeType::Bytecode),
            lockbox: lockbox.clone(),
        };
        let tree = vm::action::P2shTool::build_canonical_tree(
            vec![leaf],
            &mainnet::params::address_policy(),
        )
        .map_err(|e| format!("P2shTool::build_canonical_tree(witness-fail): {}", e))?;
        let (script_addr, unlock_action) =
            self.p2sh_checked_unlock(&tree, 0, b"wrong-witness".to_vec())?;
        self.build_p2sh_unlock_flow_action(script_addr, unlock_action, contract_addr, 6, 2)
    }

    pub(super) fn build_scenario_p2sh_tool_edge_checks_success(
        &self,
        contract_addr: &Address,
        contract_addr_str: &str,
    ) -> Result<Vec<Action>, String> {
        let adrlibs = self.p2sh_empty_libs()?;
        let lockbox_fitsh = format!(
            r#"
param {{ witness kind to arg1 arg2 }}
if kind != (14 as u64) {{ return 501 }}
if to != {} {{ return 502 }}
if witness != "edge-ok" {{ return 503 }}
return 0
"#,
            contract_addr_str
        );
        let lockbox = self.compile_lockbox_from_fitsh(&lockbox_fitsh)?;
        let leaf = vm::action::P2shLeafSpec {
            adrlibs: adrlibs.clone(),
            codeconf: vm::CodeConf::from_type(vm::CodeType::Bytecode),
            lockbox: lockbox.clone(),
        };

        if vm::action::P2shTool::build_canonical_tree(
            vec![leaf.clone(), leaf.clone()],
            &mainnet::params::address_policy(),
        )
        .is_ok()
        {
            return Err("P2SH duplicate leaf hash was unexpectedly accepted".to_string());
        }

        let tree = vm::action::P2shTool::build_canonical_tree(
            vec![leaf.clone()],
            &mainnet::params::address_policy(),
        )
        .map_err(|e| format!("P2shTool::build_canonical_tree(edge): {}", e))?;
        let current_height = self.current_height_cached_or_query()?.max(1);
        let valid_witness = BytesW2::from(b"edge-ok".to_vec())
            .map_err(|e| format!("BytesW2 witness(edge-ok): {}", e))?;

        if checked_unlock(&tree, current_height, 1, valid_witness.clone()).is_ok() {
            return Err("P2SH out-of-range leaf index was unexpectedly accepted".to_string());
        }

        let oversized = BytesW2::from(vec![0x11u8; 1400])
            .map_err(|e| format!("BytesW2 witness(oversized): {}", e))?;
        if checked_unlock(&tree, current_height, 0, oversized).is_ok() {
            return Err("P2SH oversized witness was unexpectedly accepted".to_string());
        }

        let (script_addr, unlock_action) = checked_unlock(&tree, current_height, 0, valid_witness)
            .map_err(|e| format!("build_unlock_script_prove_checked(edge-final): {}", e))?;
        self.build_p2sh_unlock_flow_action(script_addr, unlock_action, contract_addr, 8, 2)
    }

    pub(super) fn build_scenario_p2sh_odd_leaf_tree_multi_unlock_actions(
        &self,
        contract_addr: &Address,
        contract_addr_str: &str,
    ) -> Result<Vec<Vec<Action>>, String> {
        let adrlibs = self.p2sh_empty_libs()?;
        let codeconf = vm::CodeConf::from_type(vm::CodeType::Bytecode);

        let spec_a = self.build_p2sh_leaf_spec_from_fitsh(
            adrlibs.clone(),
            codeconf,
            &format!(
                r#"
param {{ witness kind to arg1 arg2 }}
if kind != (14 as u64) {{ return 601 }}
if to != {} {{ return 602 }}
if witness != "odd-A" {{ return 603 }}
return 0
"#,
                contract_addr_str
            ),
        )?;
        let spec_b = self.build_p2sh_leaf_spec_from_fitsh(
            adrlibs.clone(),
            codeconf,
            &format!(
                r#"
param {{ witness kind to arg1 arg2 }}
if kind != (14 as u64) {{ return 611 }}
if to != {} {{ return 612 }}
if witness != "odd-B" {{ return 613 }}
var li = list {{ 4, 5, 6 }}
if take_last(li) != 6 {{ return 614 }}
return 0
"#,
                contract_addr_str
            ),
        )?;
        let spec_c = self.build_p2sh_leaf_spec_from_fitsh(
            adrlibs.clone(),
            codeconf,
            &format!(
                r#"
param {{ witness kind to arg1 arg2 }}
if kind != (14 as u64) {{ return 621 }}
if to != {} {{ return 622 }}
if witness != "odd-C" {{ return 623 }}
var n = 1 + 2
if n != 3 {{ return 624 }}
return 0
"#,
                contract_addr_str
            ),
        )?;

        let tree = vm::action::P2shTool::build_canonical_tree(
            vec![spec_a.clone(), spec_b.clone(), spec_c.clone()],
            &mainnet::params::address_policy(),
        )
        .map_err(|e| format!("P2shTool::build_canonical_tree(odd): {}", e))?;

        let expected_addr = tree.address();
        if !mainnet::params::address_policy().is_scriptmh(&expected_addr) {
            return Err(format!(
                "P2SH odd tree derived non-script address {}",
                expected_addr.to_readable()
            ));
        }

        let mut flows: Vec<Vec<Action>> = Vec::new();
        let unlock_cases = vec![
            ("odd-A", spec_a, "odd-A"),
            ("odd-B", spec_b, "odd-B"),
            ("odd-C", spec_c, "odd-C"),
        ];
        for (label, spec, witness) in unlock_cases {
            let idx = tree
                .select_index_by_spec(&spec.adrlibs, spec.codeconf, &spec.lockbox)
                .map_err(|e| format!("select_index_by_spec({}): {}", label, e))?;
            let (script_addr, unlock_action) =
                self.p2sh_checked_unlock(&tree, idx, witness.as_bytes().to_vec())?;
            if script_addr != expected_addr {
                return Err(format!(
                    "P2SH odd tree unlock {} derived {} but expected {}",
                    label,
                    script_addr.to_readable(),
                    expected_addr.to_readable()
                ));
            }
            flows.push(self.build_p2sh_unlock_flow_action(
                script_addr,
                unlock_action,
                contract_addr,
                6,
                2,
            )?);
        }

        Ok(flows)
    }

    pub(super) fn build_scenario_p2sh_even_leaf_tree_multi_unlock_actions(
        &self,
        contract_addr: &Address,
        contract_addr_str: &str,
    ) -> Result<Vec<Vec<Action>>, String> {
        let adrlibs = self.p2sh_empty_libs()?;
        let codeconf = vm::CodeConf::from_type(vm::CodeType::Bytecode);

        let spec_a = self.build_p2sh_leaf_spec_from_fitsh(
            adrlibs.clone(),
            codeconf,
            &format!(
                r#"
param {{ witness kind to arg1 arg2 }}
if kind != (14 as u64) {{ return 701 }}
if to != {} {{ return 702 }}
if witness != "even-A" {{ return 703 }}
return 0
"#,
                contract_addr_str
            ),
        )?;
        let spec_b = self.build_p2sh_leaf_spec_from_fitsh(
            adrlibs.clone(),
            codeconf,
            &format!(
                r#"
param {{ witness kind to arg1 arg2 }}
if kind != (14 as u64) {{ return 711 }}
if to != {} {{ return 712 }}
if witness != "even-B" {{ return 713 }}
var li = list {{ 9, 8, 7, 6 }}
if length(li) != (4 as u64) {{ return 714 }}
return 0
"#,
                contract_addr_str
            ),
        )?;
        let spec_c = self.build_p2sh_leaf_spec_from_fitsh(
            adrlibs.clone(),
            codeconf,
            &format!(
                r#"
param {{ witness kind to arg1 arg2 }}
if kind != (14 as u64) {{ return 721 }}
if to != {} {{ return 722 }}
if witness != "even-C" {{ return 723 }}
if (2 + 3) != 5 {{ return 724 }}
return 0
"#,
                contract_addr_str
            ),
        )?;
        let spec_d = self.build_p2sh_leaf_spec_from_fitsh(
            adrlibs.clone(),
            codeconf,
            &format!(
                r#"
param {{ witness kind to arg1 arg2 }}
if kind != (14 as u64) {{ return 731 }}
if to != {} {{ return 732 }}
if witness != "even-D" {{ return 733 }}
var v = "x" ++ "y"
if v != "xy" {{ return 734 }}
return 0
"#,
                contract_addr_str
            ),
        )?;

        let tree = vm::action::P2shTool::build_canonical_tree(
            vec![
                spec_a.clone(),
                spec_b.clone(),
                spec_c.clone(),
                spec_d.clone(),
            ],
            &mainnet::params::address_policy(),
        )
        .map_err(|e| format!("P2shTool::build_canonical_tree(even): {}", e))?;

        let expected_addr = tree.address();
        if !mainnet::params::address_policy().is_scriptmh(&expected_addr) {
            return Err(format!(
                "P2SH even tree derived non-script address {}",
                expected_addr.to_readable()
            ));
        }

        let mut flows: Vec<Vec<Action>> = Vec::new();
        let unlock_cases = vec![
            ("even-A", spec_a, "even-A"),
            ("even-B", spec_b, "even-B"),
            ("even-C", spec_c, "even-C"),
            ("even-D", spec_d, "even-D"),
        ];
        for (label, spec, witness) in unlock_cases {
            let idx = tree
                .select_index_by_spec(&spec.adrlibs, spec.codeconf, &spec.lockbox)
                .map_err(|e| format!("select_index_by_spec({}): {}", label, e))?;
            let (script_addr, unlock_action) =
                self.p2sh_checked_unlock(&tree, idx, witness.as_bytes().to_vec())?;
            if script_addr != expected_addr {
                return Err(format!(
                    "P2SH even tree unlock {} derived {} but expected {}",
                    label,
                    script_addr.to_readable(),
                    expected_addr.to_readable()
                ));
            }
            flows.push(self.build_p2sh_unlock_flow_action(
                script_addr,
                unlock_action,
                contract_addr,
                6,
                2,
            )?);
        }

        Ok(flows)
    }

    pub(super) fn build_scenario_p2sh_mixed_adrlibs_codeconf_unlock_actions(
        &self,
        contract_addr: &Address,
        contract_addr_str: &str,
    ) -> Result<Vec<Vec<Action>>, String> {
        let adrlibs_empty = self.p2sh_empty_libs()?;
        let adrlibs_single = self.p2sh_single_contract_libs(contract_addr)?;
        let conf_bytecode = vm::CodeConf::from_type(vm::CodeType::Bytecode);
        let conf_irnode = vm::CodeConf::from_type(vm::CodeType::IRNode);

        let spec_byte_empty = self.build_p2sh_leaf_spec_from_fitsh(
            adrlibs_empty.clone(),
            conf_bytecode,
            &format!(
                r#"
param {{ witness kind to arg1 arg2 }}
if kind != (14 as u64) {{ return 801 }}
if to != {} {{ return 802 }}
if witness != "mix-BE" {{ return 803 }}
return 0
"#,
                contract_addr_str
            ),
        )?;
        let spec_byte_single = self.build_p2sh_leaf_spec_from_fitsh(
            adrlibs_single.clone(),
            conf_bytecode,
            &format!(
                r#"
lib Edge = 0: {}
param {{ witness kind to arg1 arg2 }}
if kind != (14 as u64) {{ return 811 }}
if to != {} {{ return 812 }}
if witness != "mix-BS" {{ return 813 }}
if Edge:probe_view() != 7 {{ return 814 }}
return 0
"#,
                contract_addr_str, contract_addr_str
            ),
        )?;
        let spec_ir_empty = self.build_p2sh_leaf_spec_from_fitsh(
            adrlibs_empty.clone(),
            conf_irnode,
            &format!(
                r#"
param {{ witness kind to arg1 arg2 }}
if kind != (14 as u64) {{ return 821 }}
if to != {} {{ return 822 }}
if witness != "mix-IE" {{ return 823 }}
return 0
"#,
                contract_addr_str
            ),
        )?;
        let spec_ir_single = self.build_p2sh_leaf_spec_from_fitsh(
            adrlibs_single.clone(),
            conf_irnode,
            &format!(
                r#"
lib Edge = 0: {}
param {{ witness kind to arg1 arg2 }}
if kind != (14 as u64) {{ return 831 }}
if to != {} {{ return 832 }}
if witness != "mix-IS" {{ return 833 }}
if Edge:probe_view() != 7 {{ return 834 }}
return 0
"#,
                contract_addr_str, contract_addr_str
            ),
        )?;

        let tree = vm::action::P2shTool::build_canonical_tree(
            vec![
                spec_byte_empty.clone(),
                spec_byte_single.clone(),
                spec_ir_empty.clone(),
                spec_ir_single.clone(),
            ],
            &mainnet::params::address_policy(),
        )
        .map_err(|e| format!("P2shTool::build_canonical_tree(mixed): {}", e))?;

        let expected_addr = tree.address();
        if !mainnet::params::address_policy().is_scriptmh(&expected_addr) {
            return Err(format!(
                "P2SH mixed tree derived non-script address {}",
                expected_addr.to_readable()
            ));
        }

        let unlock_cases = vec![
            ("mix-BE", spec_byte_empty.clone(), "mix-BE"),
            ("mix-BS", spec_byte_single.clone(), "mix-BS"),
            ("mix-IE", spec_ir_empty.clone(), "mix-IE"),
            ("mix-IS", spec_ir_single.clone(), "mix-IS"),
        ];
        for (label, spec, witness) in unlock_cases {
            let idx = tree
                .select_index_by_spec(&spec.adrlibs, spec.codeconf, &spec.lockbox)
                .map_err(|e| format!("select_index_by_spec({}): {}", label, e))?;
            let (script_addr, _unlock_action) =
                self.p2sh_checked_unlock(&tree, idx, witness.as_bytes().to_vec())?;
            if script_addr != expected_addr {
                return Err(format!(
                    "P2SH mixed tree unlock {} derived {} but expected {}",
                    label,
                    script_addr.to_readable(),
                    expected_addr.to_readable()
                ));
            }
        }

        let mut flows: Vec<Vec<Action>> = Vec::new();
        let exec_cases = vec![
            ("mix-BE", spec_byte_empty.clone(), "mix-BE"),
            ("mix-BS", spec_byte_single.clone(), "mix-BS"),
            ("mix-IE", spec_ir_empty.clone(), "mix-IE"),
            ("mix-IS", spec_ir_single.clone(), "mix-IS"),
        ];
        for (label, spec, witness) in exec_cases {
            let idx = tree
                .select_index_by_spec(&spec.adrlibs, spec.codeconf, &spec.lockbox)
                .map_err(|e| format!("select_index_by_spec(exec-{}): {}", label, e))?;
            let (script_addr, unlock_action) =
                self.p2sh_checked_unlock(&tree, idx, witness.as_bytes().to_vec())?;
            if script_addr != expected_addr {
                return Err(format!(
                    "P2SH mixed tree exec {} derived {} but expected {}",
                    label,
                    script_addr.to_readable(),
                    expected_addr.to_readable()
                ));
            }
            flows.push(self.build_p2sh_unlock_flow_action(
                script_addr,
                unlock_action,
                contract_addr,
                8,
                2,
            )?);
        }

        Ok(flows)
    }

    pub(super) fn build_scenario_p2sh_usecode_storage_context(
        &self,
        contract_addr: &Address,
        contract_addr_str: &str,
        context: &mut TestContext,
    ) -> Result<Vec<Action>, String> {
        let adrlibs = self.p2sh_single_contract_libs(contract_addr)?;
        let lockbox_fitsh = format!(
            r#"
lib L = 0: {}
param {{ witness kind to arg1 arg2 }}
if kind != (14 as u64) {{ return 901 }}
if to != {} {{ return 902 }}
if witness != "p2sh-usecode" {{ return 903 }}
codecall L.cc_write_marker()
"#,
            contract_addr_str, contract_addr_str
        );
        let leaf = self.build_p2sh_leaf_spec_from_fitsh(
            adrlibs,
            vm::CodeConf::from_type(vm::CodeType::Bytecode),
            &lockbox_fitsh,
        )?;
        let tree = vm::action::P2shTool::build_canonical_tree(
            vec![leaf],
            &mainnet::params::address_policy(),
        )
        .map_err(|e| format!("P2shTool::build_canonical_tree(usecode): {}", e))?;
        let (script_addr, unlock_action) =
            self.p2sh_checked_unlock(&tree, 0, b"p2sh-usecode".to_vec())?;
        context.set_contract("P2shUsecodeScript", &script_addr.to_readable());
        self.build_p2sh_unlock_flow_action(script_addr, unlock_action, contract_addr, 8, 2)
    }

    pub(super) fn submit_complex_scenario_action(
        &self,
        contract_addr: &Address,
        root_action: Action,
        fee: &str,
        gas_max: u8,
    ) -> Result<(SubmitTxResult, u64, Option<VmGasStats>), String> {
        self.submit_complex_scenario_actions(contract_addr, vec![root_action], fee, gas_max)
    }

    pub(super) fn submit_complex_scenario_actions(
        &self,
        contract_addr: &Address,
        actions: Vec<Action>,
        fee: &str,
        gas_max: u8,
    ) -> Result<(SubmitTxResult, u64, Option<VmGasStats>), String> {
        if actions.is_empty() {
            return Err("complex scenario requires at least one action".to_string());
        }
        let acc = Account::create_by_password(MAIN_ACCOUNT_PASSWORD).unwrap();
        let main_addr = Address::from(*acc.address());
        let fee_amount = Amount::from(if fee.is_empty() { "24:244" } else { fee }).unwrap();
        let fallback_vm_gas = actions.iter().map(|a| a.size() as u64).sum::<u64>().max(1);

        let mut trs =
            Builder::standard_by(3, main_addr, fee_amount, self.next_unique_tx_timestamp())
                .expect("type-3 transaction");
        trs.set_addrlist(
            AddrOrList::from_list(vec![main_addr, *contract_addr])
                .map_err(|e| format!("AddrOrList::from_list: {:?}", e))?,
        )
        .map_err(|e| e.to_string())?;
        let normalized_gas = if gas_max == 0 {
            DEFAULT_GAS_MAX
        } else {
            gas_max
        };
        trs.set_gas_max(normalized_gas)
            .expect("standard transaction");
        for action in actions {
            trs.push_action(action)
                .map_err(|e| format!("push_action failed: {:?}", e))?;
        }
        trs.fill_sign_account(&acc, &mainnet::params::address_policy())
            .map_err(|e| format!("Signing failed: {:?}", e))?;

        let trs = trs.build();

        let tx_json = tx_json(&trs);
        let vm_gas_used = self
            .estimate_vm_gas_from_tx_json(&tx_json)
            .unwrap_or(None)
            .or(Some(vm_gas_from_total(fallback_vm_gas.max(1))));
        let txdata = trs.encode();
        let tx_hex = hex::encode(txdata.clone());
        let tx_id = trs.id().to_hex();
        let submit_url = format!(
            "{}submit/transaction?encoding=raw&only_insert_txpool=true",
            self.api_base
        );
        let submit_resp = self
            .client
            .post(&submit_url)
            .body(txdata)
            .send()
            .map_err(|e| format!("HTTP request failed: {}", e))?;
        check_submit_response(submit_resp)?;
        let height = self.mint_block()?;
        Ok((
            SubmitTxResult {
                tx_json,
                tx_hex,
                tx_id,
            },
            height,
            vm_gas_used,
        ))
    }

    pub(super) fn run_complex_nested_scenario_multi_tx(
        &self,
        contract_addr: &Address,
        action_bundles: Vec<Vec<Action>>,
        context: &mut TestContext,
        fee: &str,
        gas_max: u8,
    ) -> Result<(SubmitTxResult, u64, String, Option<VmGasStats>), String> {
        if action_bundles.is_empty() {
            return Err("multi-tx scenario has no actions".to_string());
        }
        let mut last_submitted: Option<SubmitTxResult> = None;
        let mut last_height = 0u64;
        let mut gas_sum = VmGasStats::default();
        let mut has_gas = false;
        let mut txs = 0usize;
        for actions in action_bundles {
            let (submitted, height, vm_gas_used) =
                self.submit_complex_scenario_actions(contract_addr, actions, fee, gas_max)?;
            record_submitted_tx(context, submitted.tx_id.clone());
            txs += 1;
            last_submitted = Some(submitted);
            last_height = height;
            if let Some(g) = vm_gas_used {
                gas_sum = vm_gas_saturating_add(gas_sum, g);
                has_gas = true;
            }
        }
        let vm_gas = if has_gas { Some(gas_sum) } else { None };
        let submitted =
            last_submitted.ok_or_else(|| "multi-tx scenario did not submit a tx".to_string())?;
        Ok((
            submitted,
            last_height,
            format!(r#"{{"ok":true,"height":{},"txs":{}}}"#, last_height, txs),
            vm_gas,
        ))
    }

    pub(super) fn run_complex_nested_scenario(
        &self,
        contract_key: &str,
        scenario: &ComplexNestedScenario,
        fee: &str,
        gas_max: u8,
        context: &mut TestContext,
    ) -> Result<(String, u64, String, Option<VmGasStats>), String> {
        let contract_addr_str = context
            .contracts
            .get(contract_key)
            .ok_or_else(|| format!("Contract {} not found in context", contract_key))?
            .clone();
        let contract_addr = Address::from_readable(
            &contract_addr_str,
            mainnet::params::address_policy().context(),
        )
        .map_err(|e| format!("Invalid contract address {}: {:?}", contract_addr_str, e))?;

        if matches!(
            scenario,
            ComplexNestedScenario::P2shOddLeafTreeMultiUnlockSuccess
                | ComplexNestedScenario::P2shEvenLeafTreeMultiUnlockSuccess
                | ComplexNestedScenario::P2shMixedAdrlibsCodeconfUnlockSuccess
        ) {
            let actions = match scenario {
                ComplexNestedScenario::P2shOddLeafTreeMultiUnlockSuccess => self
                    .build_scenario_p2sh_odd_leaf_tree_multi_unlock_actions(
                        &contract_addr,
                        &contract_addr_str,
                    )?,
                ComplexNestedScenario::P2shEvenLeafTreeMultiUnlockSuccess => self
                    .build_scenario_p2sh_even_leaf_tree_multi_unlock_actions(
                        &contract_addr,
                        &contract_addr_str,
                    )?,
                ComplexNestedScenario::P2shMixedAdrlibsCodeconfUnlockSuccess => self
                    .build_scenario_p2sh_mixed_adrlibs_codeconf_unlock_actions(
                        &contract_addr,
                        &contract_addr_str,
                    )?,
                _ => unreachable!("handled by matches! guard"),
            };
            let (submitted, height, mint_resp, vm_gas_used) =
                self.run_complex_nested_scenario_multi_tx(&contract_addr, actions, context, fee, gas_max)?;
            context.last_tx_hex = Some(submitted.tx_hex.clone());
            return Ok((submitted.tx_json, height, mint_resp, vm_gas_used));
        }

        if matches!(
            scenario,
            ComplexNestedScenario::AstMainAbstP2shBaseline
                | ComplexNestedScenario::AstMainAbstP2shRollbackHeavy
                | ComplexNestedScenario::AstMainAbstP2shSuccess
                | ComplexNestedScenario::P2shSingleSimpleUnlockSuccess
                | ComplexNestedScenario::P2shSingleComplexUnlockSuccess
                | ComplexNestedScenario::P2shMultiLeafCanonicalUnlockSuccess
                | ComplexNestedScenario::P2shWrongWitnessFail
                | ComplexNestedScenario::P2shEmptyWitnessFail
                | ComplexNestedScenario::P2shMixedWitnessFail
                | ComplexNestedScenario::P2shStatusTrue
                | ComplexNestedScenario::P2shStatusOne
                | ComplexNestedScenario::P2shAbstCallbackSuccess
                | ComplexNestedScenario::P2shToolEdgeChecksSuccess
                | ComplexNestedScenario::P2shUsecodeStorageContext
                | ComplexNestedScenario::AstP2shFailGuardedBySelect
        ) {
            let actions = match scenario {
                ComplexNestedScenario::AstMainAbstP2shBaseline => self
                    .build_scenario_ast_main_abst_p2sh_baseline(
                        &contract_addr,
                        &contract_addr_str,
                    )?,
                ComplexNestedScenario::AstMainAbstP2shRollbackHeavy => self
                    .build_scenario_ast_main_abst_p2sh_rollback_heavy(
                        &contract_addr,
                        &contract_addr_str,
                    )?,
                ComplexNestedScenario::AstMainAbstP2shSuccess => self
                    .build_scenario_ast_main_abst_p2sh_success(
                        &contract_addr,
                        &contract_addr_str,
                    )?,
                ComplexNestedScenario::P2shSingleSimpleUnlockSuccess => self
                    .build_scenario_p2sh_single_simple_unlock_success(
                        &contract_addr,
                        &contract_addr_str,
                    )?,
                ComplexNestedScenario::P2shSingleComplexUnlockSuccess => self
                    .build_scenario_p2sh_single_complex_unlock_success(
                        &contract_addr,
                        &contract_addr_str,
                    )?,
                ComplexNestedScenario::P2shMultiLeafCanonicalUnlockSuccess => self
                    .build_scenario_p2sh_multi_leaf_canonical_unlock_success(
                        &contract_addr,
                        &contract_addr_str,
                    )?,
                ComplexNestedScenario::P2shEmptyWitnessFail
                | ComplexNestedScenario::P2shMixedWitnessFail
                | ComplexNestedScenario::P2shStatusTrue
                | ComplexNestedScenario::P2shStatusOne => self.build_p2sh_edge_flow(
                    &contract_addr, &contract_addr_str, scenario,
                )?,
                ComplexNestedScenario::P2shWrongWitnessFail => {
                    self.build_scenario_p2sh_wrong_witness_fail(&contract_addr, &contract_addr_str)?
                }
                ComplexNestedScenario::P2shAbstCallbackSuccess => self
                    .build_scenario_p2sh_abst_callback_success(
                        &contract_addr,
                        &contract_addr_str,
                    )?,
                ComplexNestedScenario::P2shToolEdgeChecksSuccess => self
                    .build_scenario_p2sh_tool_edge_checks_success(
                        &contract_addr,
                        &contract_addr_str,
                    )?,
                ComplexNestedScenario::P2shUsecodeStorageContext => self
                    .build_scenario_p2sh_usecode_storage_context(
                        &contract_addr,
                        &contract_addr_str,
                        context,
                    )?,
                ComplexNestedScenario::AstP2shFailGuardedBySelect => self
                    .build_scenario_ast_p2sh_fail_guarded_by_select(
                        &contract_addr,
                        &contract_addr_str,
                    )?,
                _ => unreachable!("handled by matches! guard"),
            };
            let (submitted, height, vm_gas_used) =
                self.submit_complex_scenario_actions(&contract_addr, actions, fee, gas_max)?;
            context.last_tx_hex = Some(submitted.tx_hex.clone());
            record_submitted_tx(context, submitted.tx_id.clone());
            return Ok((
                submitted.tx_json,
                height,
                format!(r#"{{"ok":true,"height":{}}}"#, height),
                vm_gas_used,
            ));
        }

        let root_action: Action = match scenario {
            ComplexNestedScenario::AstIfSingleIfSuccess => {
                self.build_scenario_ast_if_single_if_success(&contract_addr_str)?
            }
            ComplexNestedScenario::AstIfSingleElseOnCondFail => {
                self.build_scenario_ast_if_single_else_on_cond_fail(&contract_addr_str)?
            }
            ComplexNestedScenario::AstIfNestedInnerElse => {
                self.build_scenario_ast_if_nested_inner_else(&contract_addr_str)?
            }
            ComplexNestedScenario::AstSelectMin0AllFail => {
                self.build_scenario_ast_select_min0_all_fail(&contract_addr_str)?
            }
            ComplexNestedScenario::AstSelectOneSuccess => {
                self.build_scenario_ast_select_one_success(&contract_addr_str)?
            }
            ComplexNestedScenario::AstSelectMultiSuccess => {
                self.build_scenario_ast_select_multi_success(&contract_addr_str)?
            }
            ComplexNestedScenario::AstSelectAllSuccess => {
                self.build_scenario_ast_select_all_success(&contract_addr_str)?
            }
            ComplexNestedScenario::AstIfSelectMixedSnapshotRecover => {
                self.build_scenario_ast_if_select_mixed_snapshot_recover(&contract_addr_str)?
            }
            ComplexNestedScenario::AstNestedExtActionFail => {
                self.build_scenario_ast_nested_extaction_fail(&contract_addr_str)?
            }
            ComplexNestedScenario::AstCallcodeExtActionFail => {
                self.build_scenario_ast_callcode_extaction_fail(&contract_addr_str)?
            }
            ComplexNestedScenario::AstReentryExtActionFail => {
                self.build_scenario_ast_reentry_extaction_fail(&contract_addr_str)?
            }
            ComplexNestedScenario::AstSelectMaxZeroSkipsAll => {
                self.build_scenario_ast_select_max_zero_skips_all(&contract_addr_str)?
            }
            ComplexNestedScenario::AstIfCondNopTakesIfBranch => {
                self.build_scenario_ast_if_cond_nop_takes_if_branch(&contract_addr_str)?
            }
            ComplexNestedScenario::AstSelectMinNStopsAtMax => {
                self.build_scenario_ast_select_min_n_stops_at_max(&contract_addr_str)?
            }
            ComplexNestedScenario::AstSelectOrderMultiSuccess => {
                self.build_scenario_ast_select_order_multi_success(&contract_addr_str)?
            }
            ComplexNestedScenario::AstIfDeepChainDepth4AllSuccess => {
                self.build_scenario_ast_if_deep_chain_depth4_all_success(&contract_addr_str)?
            }
            ComplexNestedScenario::AstIfDeepInnerFailIsolatedBySelect => {
                self.build_scenario_ast_if_deep_inner_fail_isolated_by_select(&contract_addr_str)?
            }
            ComplexNestedScenario::AstSelectStateWriteRollback => {
                self.build_scenario_ast_select_state_write_rollback(&contract_addr_str)?
            }
            ComplexNestedScenario::AstIntentDeferRollback => {
                self.build_scenario_ast_intent_defer_rollback(&contract_addr_str)?
            }
            ComplexNestedScenario::AstIfHacTransferBranch => {
                self.build_scenario_ast_if_hac_transfer_branch(&contract_addr_str)?
            }
            ComplexNestedScenario::AstSelectOneFailThreeSuccess => {
                self.build_scenario_ast_select_one_fail_three_success(&contract_addr_str)?
            }
            ComplexNestedScenario::AstMixedDeepGasProfile => {
                self.build_scenario_ast_mixed_deep_gas_profile(&contract_addr_str)?
            }
            ComplexNestedScenario::AstMainAbstP2shBaseline
            | ComplexNestedScenario::AstMainAbstP2shRollbackHeavy
            | ComplexNestedScenario::AstMainAbstP2shSuccess
            | ComplexNestedScenario::P2shSingleSimpleUnlockSuccess
            | ComplexNestedScenario::P2shSingleComplexUnlockSuccess
            | ComplexNestedScenario::P2shMultiLeafCanonicalUnlockSuccess
            | ComplexNestedScenario::P2shWrongWitnessFail
            | ComplexNestedScenario::P2shEmptyWitnessFail
            | ComplexNestedScenario::P2shMixedWitnessFail
            | ComplexNestedScenario::P2shStatusTrue
            | ComplexNestedScenario::P2shStatusOne
            | ComplexNestedScenario::P2shAbstCallbackSuccess
            | ComplexNestedScenario::P2shToolEdgeChecksSuccess
            | ComplexNestedScenario::P2shUsecodeStorageContext
            | ComplexNestedScenario::AstP2shFailGuardedBySelect => {
                return Err("internal: top-level bundle scenario was not routed".to_string());
            }
            ComplexNestedScenario::P2shOddLeafTreeMultiUnlockSuccess
            | ComplexNestedScenario::P2shEvenLeafTreeMultiUnlockSuccess
            | ComplexNestedScenario::P2shMixedAdrlibsCodeconfUnlockSuccess => {
                return Err("internal: multi-tx P2SH scenario was not routed".to_string());
            }
        };

        let (submitted, height, vm_gas_used) =
            self.submit_complex_scenario_action(&contract_addr, root_action, fee, gas_max)?;
        context.last_tx_hex = Some(submitted.tx_hex.clone());
        record_submitted_tx(context, submitted.tx_id.clone());
        Ok((
            submitted.tx_json,
            height,
            format!(r#"{{"ok":true,"height":{}}}"#, height),
            vm_gas_used,
        ))
    }
}
