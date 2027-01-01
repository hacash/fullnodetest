//! Action translation: `ActionData` (kind + name + raw JSON params) ->
//! concrete protocol action boxes for SubmitTransaction-style steps.
//!
//! Routing is kind-first; the alphanumeric-lowercased `name` is only a
//! fallback hint (the dialect tests in runner.rs pin that an unimplemented
//! kind must fail closed instead of being routed to a wrong builder, and
//! that TEX builds from kind 22 alone). Delegation: TEX kinds 22/23 go to
//! `tex.rs`, ContractUpdate edits + protocol cost to `tex.rs` / `gas.rs`;
//! ContractMainCall fit bodies are compiled here via `vm::lang`. Field
//! decoding (amounts, diamonds, assets) comes from `values.rs`.

use super::protocol;
use super::*;

impl TestRunner {
    pub(super) fn build_action_from_data(
        &self,
        action: &ActionData,
        fee: &Amount,
    ) -> Result<Action, String> {
        let params = &action.params;
        let name_key = action
            .name
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .collect::<String>()
            .to_ascii_lowercase();

        if action.kind == 26 {
            let branch = |key: &str| -> Result<paction::AstSelect, String> {
                let node: ActionData = serde_json::from_value(params[key].clone())
                    .map_err(|e| format!("AstIf.{key}: {e}"))?;
                match self.build_action_from_data(&node, fee)? {
                    Action::AstSelect(branch) => Ok(branch),
                    _ => Err(format!("AstIf.{key} requires AstSelect")),
                }
            };
            return Ok(typed(paction::AstIf::new(
                branch("condition")?,
                branch("yes")?,
                branch("no")?,
            )));
        }
        if action.kind == 25 {
            let bound = |key| {
                u8::try_from(Self::json_required_u64(params, key)?)
                    .map_err(|_| format!("AstSelect.{key} exceeds u8"))
            };
            let children: Vec<ActionData> = serde_json::from_value(params["actions"].clone())
                .map_err(|e| format!("AstSelect.actions: {e}"))?;
            let actions = children
                .iter()
                .map(|child| self.build_action_from_data(child, fee))
                .collect::<Result<Vec<_>, _>>()?;
            return paction::AstSelect::new(bound("min")?, bound("max")?, actions)
                .map(typed)
                .map_err(|e| format!("AstSelect: {e}"));
        }

        // Test cases with typed constructors retain their exact field encodings.
        if matches!(action.kind, 2 | 3 | 33 | 35 | 36) {
            use base::action::ActionConf;
            let bytes = hex::decode(Self::json_required_str(params, "wire_hex")?)
                .map_err(|e| format!("Invalid action hex: {e}"))?;
            let (decoded, used) =
                Action::decode(&bytes, mainnet::params::address_policy().context())
                    .map_err(|e| format!("Invalid encoded action: {e}"))?;
            if decoded.kind() != action.kind || used != bytes.len() {
                return Err("Action kind mismatch or trailing bytes".to_string());
            }
            return Ok(decoded);
        }

        if action.kind == 1 || name_key == "hactotrs" {
            let to = Self::json_required_str(params, "to")?;
            let to_addr = Address::from_readable(&to, mainnet::params::address_policy().context())
                .map_err(|e| format!("invalid HacToTrs.to '{}': {}", to, e))?;
            let hacash = Self::parse_hac_amount(params, "HacToTrs")?;
            return Ok(typed(protocol::action::HacToTrs::create_by(
                to_addr.into(),
                hacash,
            )));
        }

        if action.kind == 14 || name_key == "hacfromtotrs" {
            let from = Self::json_required_str(params, "from")?;
            let from_addr =
                Address::from_readable(&from, mainnet::params::address_policy().context())
                    .map_err(|e| format!("invalid HacFromToTrs.from '{}': {}", from, e))?;
            let to = Self::json_required_str(params, "to")?;
            let to_addr = Address::from_readable(&to, mainnet::params::address_policy().context())
                .map_err(|e| format!("invalid HacFromToTrs.to '{}': {}", to, e))?;
            let hacash = Self::parse_hac_amount(params, "HacFromToTrs")?;
            return Ok(typed(protocol::action::HacFromToTrs::new(
                from_addr.into(),
                to_addr.into(),
                hacash,
            )));
        }

        if action.kind == 13 || name_key == "hacfromtrs" {
            let from = Self::json_required_str(params, "from")?;
            let from_addr =
                Address::from_readable(&from, mainnet::params::address_policy().context())
                    .map_err(|e| format!("invalid HacFromTrs.from '{}': {}", from, e))?;
            let hacash = Self::parse_hac_amount(params, "HacFromTrs")?;
            return Ok(typed(paction::TransferHacFrom::new(
                from_addr.into(),
                hacash,
            )));
        }

        if action.kind == 10 || name_key == "sattotrs" {
            let to = Self::json_required_str(params, "to")?;
            let to_addr = Address::from_readable(&to, mainnet::params::address_policy().context())
                .map_err(|e| format!("invalid SatToTrs.to '{}': {}", to, e))?;
            let sat = Self::parse_satoshi_amount(params)?;
            return Ok(typed(paction::TransferSatTo::new(
                to_addr.into(),
                Satoshi::from(sat),
            )));
        }

        if action.kind == 11 || name_key == "satfromtrs" {
            let from = Self::json_required_str(params, "from")?;
            let from_addr =
                Address::from_readable(&from, mainnet::params::address_policy().context())
                    .map_err(|e| format!("invalid SatFromTrs.from '{}': {}", from, e))?;
            let sat = Self::parse_satoshi_amount(params)?;
            return Ok(typed(paction::TransferSatFrom::new(
                from_addr.into(),
                Satoshi::from(sat),
            )));
        }

        if action.kind == 12 || name_key == "satfromtotrs" {
            let from = Self::json_required_str(params, "from")?;
            let from_addr =
                Address::from_readable(&from, mainnet::params::address_policy().context())
                    .map_err(|e| format!("invalid SatFromToTrs.from '{}': {}", from, e))?;
            let to = Self::json_required_str(params, "to")?;
            let to_addr = Address::from_readable(&to, mainnet::params::address_policy().context())
                .map_err(|e| format!("invalid SatFromToTrs.to '{}': {}", to, e))?;
            let sat = Self::parse_satoshi_amount(params)?;
            return Ok(typed(paction::TransferSatFromTo::new(
                from_addr.into(),
                to_addr.into(),
                Satoshi::from(sat),
            )));
        }

        if action.kind == 7 || name_key == "diatotrs" {
            let to = Self::json_required_str(params, "to")?;
            let to_addr = Address::from_readable(&to, mainnet::params::address_policy().context())
                .map_err(|e| format!("invalid DiaToTrs.to '{}': {}", to, e))?;
            let diamonds = Self::parse_diamond_list(params)?;
            let dia_list = DiamondNameListMax200::from_readable(&diamonds)
                .map_err(|e| format!("invalid DiaToTrs.diamonds '{}': {}", diamonds, e))?;
            return Ok(typed(paction::TransferHacdTo::new(
                to_addr.into(),
                dia_list,
            )));
        }

        if action.kind == 5 || name_key == "diasingletrs" {
            let to = Self::json_required_str(params, "to")?;
            let to_addr = Address::from_readable(&to, mainnet::params::address_policy().context())
                .map_err(|e| format!("invalid DiaSingleTrs.to '{}': {}", to, e))?;
            let diamond_name = Self::parse_diamond_name(params)?;
            let upper = diamond_name.to_ascii_uppercase();
            let bytes: [u8; 6] = upper
                .as_bytes()
                .try_into()
                .map_err(|_| format!("diamond must be 6 chars, got '{}'", diamond_name))?;
            return Ok(typed(paction::TransferHacdSingleTo::new(
                DiamondName::from(bytes),
                to_addr.into(),
            )));
        }

        if action.kind == 6 || name_key == "diafromtotrs" {
            let from = Self::json_required_str(params, "from")?;
            let from_addr =
                Address::from_readable(&from, mainnet::params::address_policy().context())
                    .map_err(|e| format!("invalid DiaFromToTrs.from '{}': {}", from, e))?;
            let to = Self::json_required_str(params, "to")?;
            let to_addr = Address::from_readable(&to, mainnet::params::address_policy().context())
                .map_err(|e| format!("invalid DiaFromToTrs.to '{}': {}", to, e))?;
            let diamonds = Self::parse_diamond_list(params)?;
            let dia_list = DiamondNameListMax200::from_readable(&diamonds)
                .map_err(|e| format!("invalid DiaFromToTrs.diamonds '{}': {}", diamonds, e))?;
            return Ok(typed(paction::TransferHacdFromTo::new(
                from_addr.into(),
                to_addr.into(),
                dia_list,
            )));
        }

        if action.kind == 8 || name_key == "diafromtrs" {
            let from = Self::json_required_str(params, "from")?;
            let from_addr =
                Address::from_readable(&from, mainnet::params::address_policy().context())
                    .map_err(|e| format!("invalid DiaFromTrs.from '{}': {}", from, e))?;
            let diamonds = Self::parse_diamond_list(params)?;
            let dia_list = DiamondNameListMax200::from_readable(&diamonds)
                .map_err(|e| format!("invalid DiaFromTrs.diamonds '{}': {}", diamonds, e))?;
            return Ok(typed(paction::TransferHacdFrom::new(
                from_addr.into(),
                dia_list,
            )));
        }

        if action.kind == 17 || name_key == "assettotrs" {
            let to = Self::json_required_str(params, "to")?;
            let to_addr = Address::from_readable(&to, mainnet::params::address_policy().context())
                .map_err(|e| format!("invalid AssetToTrs.to '{}': {}", to, e))?;
            let (serial, amount) = Self::parse_asset_serial_amount(params)?;
            let asset = Self::asset_amount(serial, amount)?;
            return Ok(typed(paction::TransferAssetTo::new(to_addr.into(), asset)));
        }

        if action.kind == 16 || name_key == "assetcreate" {
            let serial = Self::json_required_u64(params, "serial")?;
            let supply = Self::json_required_u64(params, "supply")?;
            let decimal = Self::json_required_u64(params, "decimal")?;
            if decimal > u8::MAX as u64 {
                return Err(format!("AssetCreate.decimal overflow: {}", decimal));
            }
            let issuer = Self::json_required_str(params, "issuer")?;
            let issuer =
                Address::from_readable(&issuer, mainnet::params::address_policy().context())
                    .map_err(|e| format!("invalid AssetCreate.issuer '{}': {}", issuer, e))?;
            let ticket = Self::json_required_str(params, "ticket")?;
            let name = Self::json_required_str(params, "name")?;
            let ticket = BytesW1::from(ticket.into_bytes())
                .map_err(|e| format!("invalid AssetCreate.ticket: {}", e))?;
            let name = BytesW1::from(name.into_bytes())
                .map_err(|e| format!("invalid AssetCreate.name: {}", e))?;
            let protocol_cost = params
                .get("protocol_cost")
                .and_then(|v| v.as_str())
                .map(Amount::from)
                .transpose()
                .map_err(|e| format!("invalid AssetCreate.protocol_cost: {}", e))?
                .unwrap_or_else(Amount::zero);
            let metadata = AssetSmelt {
                serial: Fold64::from(serial).map_err(|e| format!("AssetCreate.serial: {}", e))?,
                supply: Fold64::from(supply).map_err(|e| format!("AssetCreate.supply: {}", e))?,
                decimal: Uint1::from(decimal as u8),
                issuer,
                ticket,
                name,
            };
            let create = ::protocol::mainnet::asset::AssetCreate::new(metadata, protocol_cost);
            return Ok(typed(create));
        }

        if action.kind == 41 || name_key == "contractupdate" {
            let address = Self::json_required_str(params, "address")?;
            let address =
                Address::from_readable(&address, mainnet::params::address_policy().context())
                    .map_err(|e| format!("invalid ContractUpdate.address '{}': {}", address, e))?;
            let mut update = crate::wire::update_action();
            update.address = address;
            if let Some(edit_val) = params.get("edit") {
                update.edit = Self::build_contract_edit(edit_val)?;
                update.protocol_cost = estimate_contract_update_protocol_cost(&fee, &update.edit);
            }
            return Ok(typed(update));
        }

        if action.kind == 18 || name_key == "assetfromtrs" {
            let from = Self::json_required_str(params, "from")?;
            let from_addr =
                Address::from_readable(&from, mainnet::params::address_policy().context())
                    .map_err(|e| format!("invalid AssetFromTrs.from '{}': {}", from, e))?;
            let (serial, amount) = Self::parse_asset_serial_amount(params)?;
            let asset = Self::asset_amount(serial, amount)?;
            return Ok(typed(paction::TransferAssetFrom::new(
                from_addr.into(),
                asset,
            )));
        }

        if action.kind == 19 || name_key == "assetfromtotrs" {
            let from = Self::json_required_str(params, "from")?;
            let from_addr =
                Address::from_readable(&from, mainnet::params::address_policy().context())
                    .map_err(|e| format!("invalid AssetFromToTrs.from '{}': {}", from, e))?;
            let to = Self::json_required_str(params, "to")?;
            let to_addr = Address::from_readable(&to, mainnet::params::address_policy().context())
                .map_err(|e| format!("invalid AssetFromToTrs.to '{}': {}", to, e))?;
            let (serial, amount) = Self::parse_asset_serial_amount(params)?;
            let asset = Self::asset_amount(serial, amount)?;
            return Ok(typed(paction::TransferAssetFromTo::new(
                from_addr.into(),
                to_addr.into(),
                asset,
            )));
        }

        if action.kind == 32 || name_key == "diainscpush" {
            let diamonds = Self::json_required_str(params, "diamonds")?;
            let dia_list = DiamondNameListMax200::from_readable(&diamonds)
                .map_err(|e| format!("invalid DiaInscPush.diamonds '{}': {}", diamonds, e))?;
            let protocol_cost = match params.get("protocol_cost").and_then(|v| v.as_str()) {
                Some(v) if !v.trim().is_empty() && v.trim() != "0" => Amount::from(v)
                    .map_err(|e| format!("invalid DiaInscPush.protocol_cost '{}': {}", v, e))?,
                _ => Amount::zero(),
            };
            let engraved_type = Self::json_required_u64(params, "engraved_type")?;
            let engraved_content = Self::json_required_str(params, "engraved_content")?;
            let engraved_content =
                BytesW1::from(engraved_content.as_bytes().to_vec()).map_err(|e| {
                    format!(
                        "invalid DiaInscPush.engraved_content '{}': {}",
                        engraved_content, e
                    )
                })?;
            return Ok(typed(maction::HacdInscPush::new(
                dia_list,
                protocol_cost.into(),
                Uint1::from(engraved_type as u8),
                engraved_content,
            )));
        }

        if action.kind == 34 || name_key == "diainscedit" {
            let diamond = Self::json_required_str(params, "diamond")?;
            let dia = DiamondName::from_readable(&diamond)
                .map_err(|e| format!("invalid DiaInscEdit.diamond '{}': {}", diamond, e))?;
            let index = Self::json_required_u64(params, "index")?;
            if index > u8::MAX as u64 {
                return Err(format!("DiaInscEdit.index overflow: {}", index));
            }
            let protocol_cost = match params.get("protocol_cost").and_then(|v| v.as_str()) {
                Some(v) if !v.trim().is_empty() && v.trim() != "0" => Amount::from(v)
                    .map_err(|e| format!("invalid DiaInscEdit.protocol_cost '{}': {}", v, e))?,
                _ => Amount::zero(),
            };
            let engraved_type = Self::json_required_u64(params, "engraved_type")?;
            if engraved_type > u8::MAX as u64 {
                return Err(format!(
                    "DiaInscEdit.engraved_type overflow: {}",
                    engraved_type
                ));
            }
            let engraved_content = Self::json_required_str(params, "engraved_content")?;
            let engraved_content =
                BytesW1::from(engraved_content.as_bytes().to_vec()).map_err(|e| {
                    format!(
                        "invalid DiaInscEdit.engraved_content '{}': {}",
                        engraved_content, e
                    )
                })?;
            return Ok(typed(maction::HacdInscEdit::new(
                dia,
                Uint1::from(index as u8),
                protocol_cost.into(),
                Uint1::from(engraved_type as u8),
                engraved_content,
            )));
        }

        if action.kind == 44 || name_key == "contractmaincall" {
            let fit_body = Self::json_required_str(params, "fit_body")?;
            let ircode = vm::lang::lang_to_ircode(&fit_body, &mainnet::params::address_policy())
                .map_err(|e| format!("ContractMainCall fit_body compile: {:?}", e))?;
            let bytecode = vm::ir::convert_ir_to_bytecode(&ircode)
                .map_err(|e| format!("ContractMainCall bytecode: {:?}", e))?;
            let call = crate::wire::main_call(bytecode)
                .map_err(|e| format!("Failed to create ContractMainCall: {:?}", e))?;
            return Ok(typed(call));
        }

        if action.kind == 22 || name_key == "texcellact" {
            return Ok(typed(self.build_tex_action(params)?));
        }

        if action.kind == 23 || name_key == "texcellrepeat" {
            return Ok(typed(self.build_tex_repeat_action(params)?));
        }

        if action.kind == 0x0401 || name_key == "message" {
            let data = if let Some(hex_data) = params.get("data_hex").and_then(|v| v.as_str()) {
                hex::decode(hex_data.trim_start_matches("0x"))
                    .map_err(|e| format!("invalid Message.data_hex: {}", e))?
            } else {
                Self::json_required_str(params, "data")?.into_bytes()
            };
            let w1 = BytesW1::from(data).map_err(|e| format!("invalid Message.data: {}", e))?;
            return Ok(typed(paction::Message::new(w1)));
        }

        if action.kind == 0x0402 || name_key == "blob" {
            let data = if let Some(hex_data) = params.get("data_hex").and_then(|v| v.as_str()) {
                hex::decode(hex_data.trim_start_matches("0x"))
                    .map_err(|e| format!("invalid Blob.data_hex: {}", e))?
            } else {
                Self::json_required_str(params, "data")?.into_bytes()
            };
            let w2 = BytesW2::from(data).map_err(|e| format!("invalid Blob.data: {}", e))?;
            return Ok(typed(paction::Blob::new(w2)));
        }

        if action.kind == 0x0411 || name_key == "chainallow" {
            let chains = params
                .get("chains")
                .and_then(|v| v.as_array())
                .ok_or_else(|| "ChainAllow requires \"chains\" [u32]".to_string())?;
            let ids = chains
                .iter()
                .map(|v| {
                    v.as_u64()
                        .and_then(|n| u32::try_from(n).ok())
                        .map(Uint4::from)
                        .ok_or_else(|| "ChainAllow.chains entries must be u32".to_string())
                })
                .collect::<Result<Vec<_>, _>>()?;
            let list = ChainIDList::from(ids).map_err(|e| format!("ChainAllow.chains: {}", e))?;
            return Ok(typed(paction::ChainAllow::new(list)));
        }

        if action.kind == 0x0412 || name_key == "heightscope" {
            let start = Self::json_required_u64(params, "start")?;
            let end = params.get("end").and_then(|v| v.as_u64()).unwrap_or(0);
            return Ok(typed(paction::HeightScope::new(
                BlockHeight::from(start),
                BlockHeight::from(end),
            )));
        }

        if action.kind == 0x0413 || name_key == "balancefloor" {
            let addr = Self::json_required_str(params, "addr")?;
            let addr = Address::from_readable(&addr, mainnet::params::address_policy().context())
                .map_err(|e| format!("invalid BalanceFloor.addr '{}': {}", addr, e))?;
            let hacash = match params.get("hacash").and_then(|v| v.as_str()) {
                Some(v) => Amount::from(v)
                    .map_err(|e| format!("invalid BalanceFloor.hacash '{}': {}", v, e))?,
                None => Amount::zero(),
            };
            let satoshi = Satoshi::from(Self::json_optional_u64(params, "satoshi")?.unwrap_or(0));
            let diamond_num = Self::json_optional_u64(params, "diamond")?.unwrap_or(0);
            if diamond_num > u32::MAX as u64 {
                return Err(format!("BalanceFloor.diamond overflow: {}", diamond_num));
            }
            let diamond = DiamondNumber::from(diamond_num as u32);
            let mut floor =
                paction::BalanceFloor::new(AddrOrPtr::Addr(addr), hacash, satoshi, diamond);
            if let Some(items) = params.get("assets").and_then(|v| v.as_array()) {
                let mut assets = Vec::with_capacity(items.len());
                for item in items {
                    let serial = item
                        .get("serial")
                        .and_then(|v| v.as_u64())
                        .ok_or_else(|| "BalanceFloor.assets entries need \"serial\"".to_string())?;
                    let amount = item
                        .get("amount")
                        .and_then(|v| v.as_u64())
                        .ok_or_else(|| "BalanceFloor.assets entries need \"amount\"".to_string())?;
                    assets.push(Self::asset_amount(serial, amount)?);
                }
                floor.assets =
                    AssetAmtW1::from(assets).map_err(|e| format!("BalanceFloor.assets: {}", e))?;
            }
            return Ok(typed(floor));
        }

        if action.kind == 0x0414 || name_key == "requiredsigners" {
            let signers = params
                .get("signers")
                .and_then(|v| v.as_array())
                .ok_or_else(|| "RequiredSigners requires \"signers\" [address]".to_string())?;
            let ptrs = signers
                .iter()
                .map(|v| {
                    let readable = v
                        .as_str()
                        .ok_or_else(|| "RequiredSigners.signers must be addresses".to_string())?;
                    Ok(AddrOrPtr::Addr(
                        Address::from_readable(
                            readable,
                            mainnet::params::address_policy().context(),
                        )
                        .map_err(|e| {
                            format!("invalid RequiredSigners address '{}': {}", readable, e)
                        })?,
                    ))
                })
                .collect::<Result<Vec<_>, String>>()?;
            let guard = paction::RequiredSigners::create_by(ptrs)
                .map_err(|e| format!("RequiredSigners: {}", e))?;
            return Ok(typed(guard));
        }

        Err(format!(
            "unsupported action '{}'(kind={}) in SubmitTransaction",
            action.name, action.kind
        ))
    }
}
