//! TEX (trustless-exchange) builders: the JSON cell-id -> `TexCell`
//! translation table (pay/get cells, condition cells, directed variants
//! with address-or-pointer targets), signed `TexCellExecute` /
//! `TexCellRepeat` actions, and `ContractEdit` builders for ContractUpdate
//! actions.
//!
//! Invariants: cell ids 1..=36 map 1:1 onto the protocol cells and any
//! other id fails closed; directed cells accept either a quoted readable
//! address or a bare pointer index bounded by `u8::MAX - 20`;
//! `TexCellExecute` is signed by the `addr_password` account and a
//! separately supplied `addr` must match it; repeat times are u16-bounded;
//! edits always carry a `new_revision`. Routing: `actions.rs` forwards
//! kinds 22/23 here and reuses `build_contract_edit` for kind 41.

use super::protocol;
use super::*;

impl TestRunner {
    pub(super) fn build_tex_cell(
        &self,
        cell: &serde_json::Value,
    ) -> Result<protocol::action_std::TexCell, String> {
        use protocol::action_std::TexCell;
        let cellid = Self::json_optional_u64(cell, "cellid")?
            .or(Self::json_optional_u64(cell, "kind")?)
            .ok_or_else(|| "tex cell must include 'cellid'".to_string())?
            as u16;

        match cellid {
            1 => {
                let zhu = Self::json_required_u64(cell, "haczhu")?;
                let f = Fold64::from(zhu).map_err(|e| format!("invalid haczhu: {}", e))?;
                Ok(TexCell::ZhuPay { haczhu: f })
            }
            2 => {
                let zhu = Self::json_required_u64(cell, "haczhu")?;
                let f = Fold64::from(zhu).map_err(|e| format!("invalid haczhu: {}", e))?;
                Ok(TexCell::ZhuGet { haczhu: f })
            }
            3 => {
                let sat = Self::json_required_u64(cell, "satnum")?;
                let f = Fold64::from(sat).map_err(|e| format!("invalid satnum: {}", e))?;
                Ok(TexCell::SatPay { satnum: f })
            }
            4 => {
                let sat = Self::json_required_u64(cell, "satnum")?;
                let f = Fold64::from(sat).map_err(|e| format!("invalid satnum: {}", e))?;
                Ok(TexCell::SatGet { satnum: f })
            }
            5 => {
                let diamonds = Self::json_required_str(cell, "diamonds")?;
                let list = DiamondNameListMax200::from_readable(&diamonds)
                    .map_err(|e| format!("invalid diamonds '{}': {}", diamonds, e))?;
                Ok(TexCell::DiaPay { diamonds: list })
            }
            6 => {
                let dianum = Self::json_required_u64(cell, "dianum")?;
                if dianum > u32::MAX as u64 {
                    return Err(format!("invalid dianum overflow: {}", dianum));
                }
                Ok(TexCell::DiaGet {
                    dianum: dianum as u32,
                })
            }
            7 => {
                let (serial, amount) = Self::parse_asset_serial_amount(cell)?;
                let asset = Self::asset_amount(serial, amount)?;
                Ok(TexCell::AssetPay { asset })
            }
            8 => {
                let (serial, amount) = Self::parse_asset_serial_amount(cell)?;
                let asset = Self::asset_amount(serial, amount)?;
                Ok(TexCell::AssetGet { asset })
            }
            11 => {
                let zhu = Self::json_required_u64(cell, "haczhu")?;
                let f = Fold64::from(zhu).map_err(|e| format!("invalid haczhu: {}", e))?;
                Ok(TexCell::CondZhuAtMost { haczhu: f })
            }
            12 => {
                let zhu = Self::json_required_u64(cell, "haczhu")?;
                let f = Fold64::from(zhu).map_err(|e| format!("invalid haczhu: {}", e))?;
                Ok(TexCell::CondZhuAtLeast { haczhu: f })
            }
            13 => {
                let zhu = Self::json_required_u64(cell, "haczhu")?;
                let f = Fold64::from(zhu).map_err(|e| format!("invalid haczhu: {}", e))?;
                Ok(TexCell::CondZhuEq { haczhu: f })
            }
            14 => {
                let sat = Self::json_required_u64(cell, "satoshi")?;
                let f = Fold64::from(sat).map_err(|e| format!("invalid satoshi: {}", e))?;
                Ok(TexCell::CondSatAtMost { satoshi: f })
            }
            15 => {
                let sat = Self::json_required_u64(cell, "satoshi")?;
                let f = Fold64::from(sat).map_err(|e| format!("invalid satoshi: {}", e))?;
                Ok(TexCell::CondSatAtLeast { satoshi: f })
            }
            16 => {
                let sat = Self::json_required_u64(cell, "satoshi")?;
                let f = Fold64::from(sat).map_err(|e| format!("invalid satoshi: {}", e))?;
                Ok(TexCell::CondSatEq { satoshi: f })
            }
            17 => {
                let dia = Self::json_required_u64(cell, "diamond")?;
                let f = Fold64::from(dia).map_err(|e| format!("invalid diamond: {}", e))?;
                Ok(TexCell::CondDiaActualAtMost { diamond: f })
            }
            18 => {
                let dia = Self::json_required_u64(cell, "diamond")?;
                let f = Fold64::from(dia).map_err(|e| format!("invalid diamond: {}", e))?;
                Ok(TexCell::CondDiaActualAtLeast { diamond: f })
            }
            19 => {
                let dia = Self::json_required_u64(cell, "diamond")?;
                let f = Fold64::from(dia).map_err(|e| format!("invalid diamond: {}", e))?;
                Ok(TexCell::CondDiaActualEq { diamond: f })
            }
            20 => {
                let (serial, amount) = Self::parse_asset_serial_amount(cell)?;
                let asset = Self::asset_amount(serial, amount)?;
                Ok(TexCell::CondAssetAtMost { asset })
            }
            21 => {
                let (serial, amount) = Self::parse_asset_serial_amount(cell)?;
                let asset = Self::asset_amount(serial, amount)?;
                Ok(TexCell::CondAssetAtLeast { asset })
            }
            22 => {
                let (serial, amount) = Self::parse_asset_serial_amount(cell)?;
                let asset = Self::asset_amount(serial, amount)?;
                Ok(TexCell::CondAssetEq { asset })
            }
            23 => {
                let height = Self::json_required_u64(cell, "height")?;
                Ok(TexCell::CondHeightAtMost {
                    height: BlockHeight::from(height),
                })
            }
            24 => {
                let height = Self::json_required_u64(cell, "height")?;
                Ok(TexCell::CondHeightAtLeast {
                    height: BlockHeight::from(height),
                })
            }
            25 => {
                let chainid = Self::json_required_u64(cell, "chainid")?;
                if chainid > u32::MAX as u64 {
                    return Err(format!("invalid chainid overflow: {}", chainid));
                }
                Ok(TexCell::CondChainIdEq {
                    chainid: Uint4::from(chainid as u32),
                })
            }
            26 => {
                let dia = Self::json_required_u64(cell, "diamond")?;
                let f = Fold64::from(dia).map_err(|e| format!("invalid diamond: {}", e))?;
                Ok(TexCell::CondDiaProjectedAtMost { diamond: f })
            }
            27 => {
                let dia = Self::json_required_u64(cell, "diamond")?;
                let f = Fold64::from(dia).map_err(|e| format!("invalid diamond: {}", e))?;
                Ok(TexCell::CondDiaProjectedAtLeast { diamond: f })
            }
            28 => {
                let dia = Self::json_required_u64(cell, "diamond")?;
                let f = Fold64::from(dia).map_err(|e| format!("invalid diamond: {}", e))?;
                Ok(TexCell::CondDiaProjectedEq { diamond: f })
            }
            29 => {
                let to = Self::parse_tex_addr_or_ptr(cell, "to")?;
                let zhu = Self::json_required_u64(cell, "haczhu")?;
                let f = Fold64::from(zhu).map_err(|e| format!("invalid haczhu: {}", e))?;
                Ok(TexCell::DirectedZhuPay { to, haczhu: f })
            }
            30 => {
                let from = Self::parse_tex_addr_or_ptr(cell, "from")?;
                let zhu = Self::json_required_u64(cell, "haczhu")?;
                let f = Fold64::from(zhu).map_err(|e| format!("invalid haczhu: {}", e))?;
                Ok(TexCell::DirectedZhuGet { from, haczhu: f })
            }
            31 => {
                let to = Self::parse_tex_addr_or_ptr(cell, "to")?;
                let sat = Self::json_required_u64(cell, "satnum")?;
                let f = Fold64::from(sat).map_err(|e| format!("invalid satnum: {}", e))?;
                Ok(TexCell::DirectedSatPay { to, satnum: f })
            }
            32 => {
                let from = Self::parse_tex_addr_or_ptr(cell, "from")?;
                let sat = Self::json_required_u64(cell, "satnum")?;
                let f = Fold64::from(sat).map_err(|e| format!("invalid satnum: {}", e))?;
                Ok(TexCell::DirectedSatGet { from, satnum: f })
            }
            33 => {
                let to = Self::parse_tex_addr_or_ptr(cell, "to")?;
                let diamonds = Self::json_required_str(cell, "diamonds")?;
                let list = DiamondNameListMax200::from_readable(&diamonds)
                    .map_err(|e| format!("invalid diamonds '{}': {}", diamonds, e))?;
                Ok(TexCell::DirectedDiaPay { to, diamonds: list })
            }
            34 => {
                let from = Self::parse_tex_addr_or_ptr(cell, "from")?;
                let diamonds = Self::json_required_str(cell, "diamonds")?;
                let list = DiamondNameListMax200::from_readable(&diamonds)
                    .map_err(|e| format!("invalid diamonds '{}': {}", diamonds, e))?;
                Ok(TexCell::DirectedDiaGet {
                    from,
                    diamonds: list,
                })
            }
            35 => {
                let to = Self::parse_tex_addr_or_ptr(cell, "to")?;
                let (serial, amount) = Self::parse_asset_serial_amount(cell)?;
                let asset = Self::asset_amount(serial, amount)?;
                Ok(TexCell::DirectedAssetPay { to, asset })
            }
            36 => {
                let from = Self::parse_tex_addr_or_ptr(cell, "from")?;
                let (serial, amount) = Self::parse_asset_serial_amount(cell)?;
                let asset = Self::asset_amount(serial, amount)?;
                Ok(TexCell::DirectedAssetGet { from, asset })
            }
            _ => Err(format!("unsupported tex cell id {}", cellid)),
        }
    }

    pub(super) fn parse_tex_addr_or_ptr(
        cell: &serde_json::Value,
        key: &str,
    ) -> Result<AddrOrPtr, String> {
        let v = cell
            .get(key)
            .ok_or_else(|| format!("tex directed cell must include '{}'", key))?;
        if let Some(s) = v.as_str() {
            let addr = Address::from_readable(s, mainnet::params::address_policy().context())
                .map_err(|e| format!("invalid tex directed cell {} '{}': {}", key, s, e))?;
            return Ok(AddrOrPtr::from_addr(addr));
        }
        if let Some(ix) = v.as_u64() {
            let max_ix = u8::MAX as u64 - 20;
            if ix > max_ix {
                return Err(format!(
                    "tex directed cell {} ptr index {} exceeds max {}",
                    key, ix, max_ix
                ));
            }
            return Ok(AddrOrPtr::from_ptr(ix as u8));
        }
        Err(format!(
            "tex directed cell '{}' must be a quoted readable address or a bare integer ptr index",
            key
        ))
    }

    pub(super) fn build_tex_action(
        &self,
        params: &serde_json::Value,
    ) -> Result<protocol::action_std::TexCellExecute, String> {
        let addr_password = Self::json_required_str(params, "addr_password")?;
        let acc = Account::create_by_password(&addr_password)
            .map_err(|e| format!("invalid addr_password '{}': {}", addr_password, e))?;
        let addr = Address::from(*acc.address());
        if let Some(addr_str) = params.get("addr").and_then(|v| v.as_str()) {
            let parsed =
                Address::from_readable(addr_str, mainnet::params::address_policy().context())
                    .map_err(|e| format!("invalid tex addr '{}': {}", addr_str, e))?;
            if parsed != addr {
                return Err(format!(
                    "tex addr mismatch: addr_password derives {}, but params.addr is {}",
                    addr.to_readable(),
                    parsed.to_readable()
                ));
            }
        }

        let cells = params
            .get("cells")
            .and_then(|v| v.as_array())
            .ok_or_else(|| "tex action params must contain 'cells' array".to_string())?;
        if cells.is_empty() {
            return Err("tex action 'cells' cannot be empty".to_string());
        }

        let cells = cells
            .iter()
            .map(|cell| self.build_tex_cell(cell))
            .collect::<Result<Vec<_>, _>>()?;
        protocol::action_std::TexCellExecute::create_signed(addr, cells, &acc)
            .map_err(|e| format!("tex sign failed: {}", e))
    }

    pub(super) fn build_tex_repeat_action(
        &self,
        params: &serde_json::Value,
    ) -> Result<protocol::action_std::TexCellRepeat, String> {
        let times = Self::json_required_u64(params, "times")?;
        if times > u16::MAX as u64 {
            return Err(format!("tex repeat times {} exceeds u16 range", times));
        }
        let exec = self.build_tex_action(params)?;
        protocol::action_std::TexCellRepeat::from_signed(&exec, times as u16)
            .map_err(|e| format!("tex repeat build failed: {:?}", e))
    }

    pub(super) fn build_contract_edit(
        params: &serde_json::Value,
    ) -> Result<vm::contract::ContractEdit, String> {
        use vm::contract::{ContractAddrListW1, ContractAddrReplaceAt, ContractEdit};

        fn contract_addr(readable: &str) -> Result<vm::ContractAddress, String> {
            let addr =
                Address::from_readable(readable, mainnet::params::address_policy().context())
                    .map_err(|e| format!("invalid contract address '{}': {:?}", readable, e))?;
            vm::ContractAddress::from_addr(addr, &mainnet::params::address_policy())
                .map_err(|e| format!("address '{}' is not a contract address: {:?}", readable, e))
        }

        let mut edit = ContractEdit::default();
        let revision = params
            .get("new_revision")
            .and_then(|v| v.as_u64())
            .ok_or_else(|| "ContractUpdate.edit requires \"new_revision\"".to_string())?;
        edit.new_revision = field::Uint2::from(revision as u16);

        let parse_addr_list = |key: &str, list: &mut ContractAddrListW1| -> Result<(), String> {
            if let Some(items) = params.get(key).and_then(|v| v.as_array()) {
                for item in items {
                    let readable = item
                        .as_str()
                        .ok_or_else(|| format!("{}.entries must be address strings", key))?;
                    list.push(contract_addr(readable)?)
                        .map_err(|e| format!("{}.push failed: {:?}", key, e))?;
                }
            }
            Ok(())
        };
        parse_addr_list("inherit_add", &mut edit.inherit_add)?;
        parse_addr_list("library_add", &mut edit.library_add)?;

        let parse_replace_list =
            |key: &str, list: &mut vm::contract::ContractAddrReplaceAtList| -> Result<(), String> {
                if let Some(items) = params.get(key).and_then(|v| v.as_array()) {
                    for item in items {
                        let idx = item
                            .get("idx")
                            .and_then(|v| v.as_u64())
                            .ok_or_else(|| format!("{}.entries need an \"idx\"", key))?;
                        let readable = item
                            .get("address")
                            .and_then(|v| v.as_str())
                            .ok_or_else(|| format!("{}.entries need an \"address\"", key))?;
                        list.push(ContractAddrReplaceAt {
                            idx: field::Uint1::from(idx as u8),
                            addr: contract_addr(readable)?,
                        })
                        .map_err(|e| format!("{}.push failed: {:?}", key, e))?;
                    }
                }
                Ok(())
            };
        parse_replace_list("inherit_replace_at", &mut edit.inherit_replace_at)?;
        parse_replace_list("library_replace_at", &mut edit.library_replace_at)?;

        Ok(edit)
    }
}
