//! fitsh compilation and name/address resolution for the deploy, call and
//! P2SH paths: `{{contract}}` placeholder substitution, `library` /
//! `inherit` address splitting, lockbox / leaf-spec / unlock-flow builders
//! and the ok/fail probe maincall builders consumed by `scenarios.rs`.
//!
//! Invariants (BTP: addresses never appear in fitsh source): the deploy
//! path strips member addresses out of the text via `split_link_addresses`
//! and hands them to the compiler as `addr_overrides`; a member with no
//! recorded address still compiles against the deterministic simulation
//! placeholder and only fails loudly at link time on chain. Compile-only
//! snippet entries (`types.rs`) always use placeholders and must never be
//! used for deployment. P2SH unlock flows always emit the
//! fund-script -> unlock-prove -> script-pays-target triple.

use super::protocol;
use super::*;
use hvm_address::VmPolicyExt as _;

pub(super) fn compile_and_call_fitsh(
    context: &TestContext,
    lib_bindings: &[(String, String)],
    fit_body: &str,
) -> Result<Vec<u8>, String> {
    let mut parts = Vec::new();
    let mut body = fit_body.to_string();
    for (index, (lib_name, contract_key)) in lib_bindings.iter().enumerate() {
        let addr = context
            .contracts
            .get(contract_key)
            .ok_or_else(|| format!("Contract {} not found in context", contract_key))?;
        parts.push(format!("lib {} = {}: {}", lib_name, index + 1, addr));
        body = body.replace(&format!("{{{{{}}}}}", contract_key), addr);
    }

    body = resolve_contract_placeholders(&body, &context.contracts)?;
    let full_fitsh = format!("{}\n{}", parts.join("\n"), body);
    let ircode = vm::lang::lang_to_ircode(&full_fitsh, &mainnet::params::address_policy())
        .map_err(|e| format!("lang_to_ircode: {:?}", e))?;
    let bytecode = vm::ir::convert_ir_to_bytecode(&ircode)
        .map_err(|e| format!("convert_ir_to_bytecode: {:?}", e))?;
    Ok(bytecode)
}

pub(super) fn resolve_lib_addrs(
    context: &TestContext,
    lib_bindings: &[(String, String)],
) -> Result<Option<Vec<Address>>, String> {
    if lib_bindings.is_empty() {
        return Ok(None);
    }

    let addrs = lib_bindings
        .iter()
        .map(|(_, contract_key)| {
            let addr_str = context
                .contracts
                .get(contract_key)
                .ok_or_else(|| format!("Contract {} not found in context", contract_key))?;
            Address::from_readable(addr_str, mainnet::params::address_policy().context())
                .map_err(|e| format!("Invalid address {}: {:?}", addr_str, e))
        })
        .collect::<Result<Vec<Address>, String>>()?;

    Ok(Some(addrs))
}

pub(super) fn resolve_contract_placeholders(
    template: &str,
    contracts: &HashMap<String, String>,
) -> Result<String, String> {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;

    loop {
        let Some(start) = rest.find("{{") else {
            out.push_str(rest);
            break;
        };

        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        let Some(end) = after.find("}}") else {
            return Err("Unclosed placeholder: missing '}}'".to_string());
        };

        let key = after[..end].trim();
        if key.is_empty() {
            return Err("Empty contract placeholder '{{}}' is not allowed".to_string());
        }

        let addr = contracts.get(key).ok_or_else(|| {
            format!(
                "Contract placeholder '{{{{{}}}}}' not found in context",
                key
            )
        })?;
        out.push_str(addr);
        rest = &after[end + 2..];
    }

    Ok(out)
}

/// Split the address half off `library [..]` / `inherit [..]` members.
///
/// The language forbids addresses in fitsh source; the deploy path keeps the
/// member name in the text and returns `(name, address)` pairs for the
/// compiler's `addr_overrides`. Two shapes are recognised per member (the
/// list may be single-line or multi-line):
///   * `Name: <readable address>` (a source that already carried one),
///   * `Name` (bare) — resolved from `link_addrs` (the deployed contract of
///     that name) when available, otherwise left to the simulation
///     placeholder.
pub(super) fn split_link_addresses(
    code: &str,
    link_addrs: &[(String, String)],
) -> Result<(String, Vec<(String, field::Address)>), String> {
    let lookup = |name: &str| -> Option<&str> {
        link_addrs
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, a)| a.as_str())
    };
    let mut out = String::with_capacity(code.len());
    let mut overrides: Vec<(String, field::Address)> = Vec::new();
    let mut rest = code;
    while let Some(hit) = ["library [", "inherit ["]
        .iter()
        .filter_map(|kw| rest.find(kw).map(|i| (i, *kw)))
        .min_by_key(|(i, _)| *i)
    {
        let (at, kw) = hit;
        let open = at + kw.len() - 1;
        out.push_str(&rest[..open + 1]);
        let after = &rest[open + 1..];
        let Some(close) = after.find(']') else {
            out.push_str(after);
            return Ok((out, overrides));
        };
        let inner = &after[..close];
        let mut rebuilt = String::new();
        // Members are separated by `,` or by newlines (the snapshot fixtures
        // use both); indentation and separators are preserved verbatim.
        for atom in inner.split_inclusive(|c| c == ',' || c == '\n') {
            let (body, sep) = if let Some(b) = atom.strip_suffix(',') {
                (b, ",")
            } else if let Some(b) = atom.strip_suffix('\n') {
                (b, "\n")
            } else {
                (atom, "")
            };
            let trimmed = body.trim();
            if trimmed.is_empty() {
                rebuilt.push_str(body);
                rebuilt.push_str(sep);
                continue;
            }
            let indent = &body[..body.len() - body.trim_start().len()];
            let (name, addr_text) = match trimmed.split_once(':') {
                Some((n, a)) => (n.trim(), Some(a.trim().to_string())),
                None => (trimmed, None),
            };
            let valid =
                !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
            if !valid {
                rebuilt.push_str(body);
                rebuilt.push_str(sep);
                continue;
            }
            let addr_text = addr_text.or_else(|| lookup(name).map(|a| a.to_string()));
            match addr_text {
                Some(text) => {
                    let addr = field::Address::from_readable(
                        &text,
                        mainnet::params::address_policy().context(),
                    )
                    .map_err(|e| format!("link address for '{name}' ('{text}'): {e}"))?;
                    overrides.push((name.to_string(), addr));
                    rebuilt.push_str(indent);
                    rebuilt.push_str(name);
                    rebuilt.push_str(sep);
                }
                None => {
                    // Bare name with no recorded address: the compiler's
                    // simulation path assigns a placeholder.
                    rebuilt.push_str(body);
                    rebuilt.push_str(sep);
                }
            }
        }
        out.push_str(&rebuilt);
        out.push(']');
        rest = &after[close + 1..];
    }
    out.push_str(rest);
    Ok((out, overrides))
}

pub(super) fn resolve_action_placeholders(
    action: &ActionData,
    contracts: &HashMap<String, String>,
) -> Result<ActionData, String> {
    fn resolve_value(
        value: &serde_json::Value,
        contracts: &HashMap<String, String>,
    ) -> Result<serde_json::Value, String> {
        match value {
            serde_json::Value::String(text) => Ok(serde_json::Value::String(
                resolve_contract_placeholders(text, contracts)?,
            )),
            serde_json::Value::Array(values) => values
                .iter()
                .map(|value| resolve_value(value, contracts))
                .collect::<Result<Vec<_>, _>>()
                .map(serde_json::Value::Array),
            serde_json::Value::Object(values) => values
                .iter()
                .map(|(key, value)| Ok((key.clone(), resolve_value(value, contracts)?)))
                .collect::<Result<serde_json::Map<_, _>, String>>()
                .map(serde_json::Value::Object),
            value => Ok(value.clone()),
        }
    }

    Ok(ActionData {
        kind: action.kind,
        name: action.name.clone(),
        params: resolve_value(&action.params, contracts)?,
    })
}

impl TestRunner {
    pub(super) fn resolve_contract_address(
        &self,
        addr_template: &str,
        context: &TestContext,
    ) -> String {
        if addr_template.starts_with("{{") && addr_template.ends_with("}}") {
            let contract_key = &addr_template[2..addr_template.len() - 2];
            if let Some(addr) = context.contracts.get(contract_key) {
                return addr.clone();
            }
        }
        addr_template.to_string()
    }

    pub(super) fn compile_fitsh_bytecode(&self, fitsh_code: &str) -> Result<Vec<u8>, String> {
        let ircode = vm::lang::lang_to_ircode(fitsh_code, &mainnet::params::address_policy())
            .map_err(|e| format!("lang_to_ircode: {:?}", e))?;
        vm::ir::convert_ir_to_bytecode(&ircode)
            .map_err(|e| format!("convert_ir_to_bytecode: {:?}", e))
    }

    pub(super) fn compile_contract_source(
        code: &str,
        bindings: &[(String, Vec<u8>)],
        link_addrs: &[(String, String)],
    ) -> Result<(vm::contract::Contract, Vec<(String, vm::SourceMap)>, String), String> {
        // vm::fitshc::compile_with_rv64im returns (contract, source maps,
        // contract name); the `deploy { .. }` production is gone from the
        // language (its data lives in fitsh.toml [deploy]).
        //
        // Addresses do not belong in fitsh source either: the deploy path
        // strips the `library [..]` / `inherit [..]` members' addresses off
        // the text (see `split_link_addresses`) and hands them to the
        // compiler as `addr_overrides` here.
        let (source, overrides) = split_link_addresses(code, link_addrs)?;
        let refs: Vec<(&str, Vec<u8>)> = bindings
            .iter()
            .map(|(name, bytes)| (name.as_str(), bytes.clone()))
            .collect();
        // `allow_tests_only = true` opens the simulation path: a member whose
        // address the caller did not supply still compiles against the
        // deterministic placeholder (and fails loudly at link time on chain).
        vm::fitshc::compile_with_rv64im_and_tests_at(
            None,
            &source,
            &refs,
            &[],
            &[],
            &overrides,
            &mainnet::params::address_policy(),
        )
        .map(|(out, _tests, _warnings)| out)
        .map_err(|e| format!("{:?}", e))
    }

    pub(super) fn compile_fitsh_by_codeconf(
        &self,
        fitsh_code: &str,
        codeconf: vm::CodeConf,
    ) -> Result<Vec<u8>, String> {
        match codeconf.code_type() {
            vm::CodeType::Bytecode => self.compile_fitsh_bytecode(fitsh_code),
            vm::CodeType::IRNode => {
                vm::lang::lang_to_ircode(fitsh_code, &mainnet::params::address_policy())
                    .map_err(|e| format!("lang_to_ircode(IRNode): {:?}", e))
            }

            vm::CodeType::RV64IM => {
                Err("rv64im container function has no fitsh source body".to_string())
            }
        }
    }

    pub(super) fn build_maincall_action(
        &self,
        fitsh_code: &str,
    ) -> Result<::vmwire::contract::ContractMainCall, String> {
        let bytecode = self.compile_fitsh_bytecode(fitsh_code)?;
        crate::wire::main_call(bytecode)
            .map_err(|e| format!("ContractMainCall::from_bytecode: {:?}", e))
    }

    pub(super) fn compile_lockbox_from_fitsh(&self, fitsh_code: &str) -> Result<BytesW2, String> {
        let lockbox_codes = self.compile_fitsh_bytecode(fitsh_code)?;
        BytesW2::from(lockbox_codes).map_err(|e| format!("BytesW2 lockbox: {}", e))
    }

    pub(super) fn compile_lockbox_from_fitsh_with_codeconf(
        &self,
        fitsh_code: &str,
        codeconf: vm::CodeConf,
    ) -> Result<BytesW2, String> {
        let lockbox_codes = self.compile_fitsh_by_codeconf(fitsh_code, codeconf)?;
        BytesW2::from(lockbox_codes)
            .map_err(|e| format!("BytesW2 lockbox(codeconf={}): {}", codeconf.raw(), e))
    }

    pub(super) fn build_p2sh_leaf_spec_from_fitsh(
        &self,
        adrlibs: vm::contract::ContractAddrListW1,
        codeconf: vm::CodeConf,
        fitsh_code: &str,
    ) -> Result<vm::action::P2shLeafSpec, String> {
        let lockbox = self.compile_lockbox_from_fitsh_with_codeconf(fitsh_code, codeconf)?;
        Ok(vm::action::P2shLeafSpec {
            adrlibs,
            codeconf,
            lockbox,
        })
    }

    pub(super) fn p2sh_empty_libs(&self) -> Result<vm::contract::ContractAddrListW1, String> {
        vm::contract::ContractAddrListW1::from(vec![])
            .map_err(|e| format!("ContractAddrListW1::from(empty): {}", e))
    }

    pub(super) fn p2sh_single_contract_libs(
        &self,
        contract_addr: &Address,
    ) -> Result<vm::contract::ContractAddrListW1, String> {
        let contract_caddr =
            vm::ContractAddress::from_addr(*contract_addr, &mainnet::params::address_policy())
                .map_err(|e| format!("ContractAddress::from_addr: {}", e))?;
        vm::contract::ContractAddrListW1::from(vec![contract_caddr])
            .map_err(|e| format!("ContractAddrListW1::from(single): {}", e))
    }

    pub(super) fn p2sh_checked_unlock(
        &self,
        tree: &vm::action::P2shMerkleTree,
        idx: usize,
        witness_bytes: Vec<u8>,
    ) -> Result<(Address, ::vmwire::contract::P2SHScriptProve), String> {
        let witness =
            BytesW2::from(witness_bytes).map_err(|e| format!("BytesW2 witness: {}", e))?;
        let current_height = self.current_height_cached_or_query()?.max(1);

        let (script_addr, unlock_action) = checked_unlock(&tree, current_height, idx, witness)
            .map_err(|e| format!("build_unlock_script_prove_checked: {}", e))?;
        if !mainnet::params::address_policy().is_scriptmh(&script_addr) {
            return Err(format!(
                "P2SH derived address {} is not scriptmh",
                script_addr.to_readable()
            ));
        }
        Ok((script_addr, unlock_action))
    }

    pub(super) fn build_p2sh_unlock_flow_action(
        &self,
        script_addr: Address,
        unlock_action: ::vmwire::contract::P2SHScriptProve,
        to_addr: &Address,
        fund_mei: u64,
        transfer_mei: u64,
    ) -> Result<Vec<Action>, String> {
        if !mainnet::params::address_policy().is_scriptmh(&script_addr) {
            return Err(format!(
                "P2SH unlock source {} is not scriptmh",
                script_addr.to_readable()
            ));
        }

        let fund_script = protocol::action::HacToTrs::create_by(script_addr, Amount::mei(fund_mei));
        let script_to_target = protocol::action::HacFromToTrs::new(
            (script_addr).into(),
            (*to_addr).into(),
            Amount::mei(transfer_mei),
        );

        Ok(vec![
            typed(fund_script),
            typed(unlock_action),
            typed(script_to_target),
        ])
    }

    pub(super) fn build_probe_maincall_ok(
        &self,
        contract_addr_str: &str,
        body: &str,
    ) -> Result<::vmwire::contract::ContractMainCall, String> {
        let fitsh = format!(
            r#"
lib Probe = 1: {}
{}
return 0
"#,
            contract_addr_str, body
        );
        self.build_maincall_action(&fitsh)
    }

    // Only a boolean true is a catchable MainCall status. Nonzero integers are faults.
    pub(super) fn build_probe_maincall_revert(
        &self,
        contract_addr_str: &str,
        body: &str,
    ) -> Result<::vmwire::contract::ContractMainCall, String> {
        let fitsh = format!(
            r#"
lib Probe = 1: {}
{}
return true
"#,
            contract_addr_str, body
        );
        self.build_maincall_action(&fitsh)
    }

    pub(super) fn build_probe_p2sh_transfer_action(
        &self,
        contract_addr: &Address,
        contract_addr_str: &str,
        witness_tag: &str,
        fund_mei: u64,
        transfer_mei: u64,
    ) -> Result<Vec<Action>, String> {
        let adrlibs = self.p2sh_empty_libs()?;
        let lockbox_fitsh = format!(
            r#"
param {{ witness kind to arg1 arg2 }}
if kind != (14 as u64) {{ return 701 }}
if to != {} {{ return 702 }}
if witness != "{}" {{ return 703 }}
return 0
"#,
            contract_addr_str, witness_tag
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
        .map_err(|e| format!("P2shTool::build_canonical_tree(ast-probe): {}", e))?;
        let (script_addr, unlock_action) =
            self.p2sh_checked_unlock(&tree, 0, witness_tag.as_bytes().to_vec())?;
        self.build_p2sh_unlock_flow_action(
            script_addr,
            unlock_action,
            contract_addr,
            fund_mei,
            transfer_mei,
        )
    }
}
