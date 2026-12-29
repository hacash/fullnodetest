//! Typed transaction helpers shared by the HTTP runner and the deployment UI.
use field::{Address, Amount, BytesW2, Uint1};
use mainnet::MainnetAction;
use protocol::{
    guard::*,
    mainnet::{asset::AssetCreate, inscription::*},
    tex::*,
    transfer::*,
};
use sys::Ret;
use vmwire::contract::*;

pub type Builder = base::types::TxBuilder<MainnetAction, mainnet::CoinbaseTx>;

pub fn curtimes() -> u64 {
    api::operations::now().expect("clock before Unix epoch")
}

pub fn main_call(codes: Vec<u8>) -> Ret<ContractMainCall> {
    Ok(ContractMainCall {
        marks: Default::default(),
        codeconf: Uint1::from(vm::CodeConf::from_type(vm::CodeType::Bytecode).raw()),
        codes: BytesW2::from(codes)?,
    })
}

pub fn deploy_action() -> ContractDeploy {
    ContractDeploy::new(
        Amount::zero(),
        Default::default(),
        Default::default(),
        Default::default(),
        Default::default(),
    )
}

pub fn update_action() -> ContractUpdate {
    ContractUpdate::new(
        Amount::zero(),
        Address::default(),
        Default::default(),
        Default::default(),
    )
}

pub fn checked_unlock(
    tree: &vm::action::P2shMerkleTree,
    height: u64,
    index: usize,
    witness: BytesW2,
) -> Ret<(Address, P2SHScriptProve)> {
    let spec = &tree
        .leaves()
        .get(index)
        .ok_or_else(|| sys::err("invalid P2SH leaf index"))?
        .spec;
    let cap = vm::SpaceCap::new(height);
    let merkels = tree.proof_for_index(index)?;
    if witness.len() > cap.value_size
        || spec.lockbox.len() > cap.p2sh_lockbox_size_max
        || merkels.as_list().len() > cap.p2sh_merkle_depth_max
    {
        return Err(sys::err("P2SH proof exceeds chain limits"));
    }
    let calc = vmwire::rt::calc_scriptmh_from_lockbox(
        &spec.adrlibs,
        spec.codeconf,
        &spec.lockbox,
        &merkels,
        &mainnet::params::address_policy(),
    )?;
    if calc.address != tree.address() {
        return Err(sys::err("P2SH proof does not match tree address"));
    }
    Ok((
        calc.address,
        P2SHScriptProve {
            argvkey: witness,
            adrlibs: spec.adrlibs.clone(),
            codeconf: Uint1::from(spec.codeconf.raw()),
            lockbox: spec.lockbox.clone(),
            merkels,
            marks: Default::default(),
        },
    ))
}

// Each builder returns a concrete action. Bind it to this node's closed
// action set before nesting it in an AST or appending it to a transaction.
pub trait TestAction {
    fn typed(self) -> MainnetAction;
}
pub fn typed(a: impl TestAction) -> MainnetAction {
    a.typed()
}
macro_rules! actions {
    ($($name:ident),* $(,)?) => {$(
        impl TestAction for $name {
            fn typed(self) -> MainnetAction { MainnetAction::$name(self) }
        }
    )*};
}
use mainnet::{AstIf, AstSelect};
actions!(
    AstIf,
    AstSelect,
    TransferHacTo,
    TransferHacFrom,
    TransferHacFromTo,
    TransferHacdTo,
    TransferHacdFrom,
    TransferHacdSingleTo,
    TransferHacdFromTo,
    TransferSatTo,
    TransferSatFrom,
    TransferSatFromTo,
    TransferAssetTo,
    TransferAssetFrom,
    TransferAssetFromTo,
    AssetCreate,
    HacdInscPush,
    HacdInscEdit,
    ContractMainCall,
    ContractDeploy,
    ContractUpdate,
    P2SHScriptProve,
    TexCellExecute,
    TexCellRepeat,
    Message,
    Blob,
    HeightScope,
    ChainAllow,
    BalanceFloor,
    RequiredSigners,
);
