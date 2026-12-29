//! Compiler regression tests execute the emitted stream through the standalone HVM.
use base::context::TestContext;
use hvm::{
    Builtin, HvmConfig,
    diag::{ExitObservation, VmDiagLevel},
    gas::GasExtra,
    machine::VmEntry,
    state::VMState,
};
use sys::Ret;
use vmwire::rt::{AbstCall, ContractAddress, ContractSto, GasTable, SpaceCap, Value};

fn context(contract: Option<(ContractAddress, &ContractSto)>) -> TestContext {
    let mut ctx = TestContext::new(crate::test_address_policy());
    ctx.env.flags = ctx.env.flags.with(hvm::UPGRADE_FITSH_OPCODES);
    if let Some((addr, sto)) = contract {
        ctx.env.tx.addrs = vec![addr.to_addr()];
        VMState::wrap(ctx.layer()).contract_set_sync_edition(&addr, sto);
    }
    ctx
}

pub fn sandbox(codes: Vec<u8>, contract: Option<(ContractAddress, &ContractSto)>) -> Ret<Value> {
    sandbox_with_diag(codes, contract, VmDiagLevel::Off).0
}

pub fn sandbox_with_diag(
    codes: Vec<u8>,
    contract: Option<(ContractAddress, &ContractSto)>,
    level: VmDiagLevel,
) -> (Ret<Value>, Option<ExitObservation>) {
    let mut ctx = context(contract);
    let mut vm = HvmConfig::standalone(
        SpaceCap::default(),
        GasExtra::default(),
        GasTable::new(0),
        Builtin,
        crate::test_address_policy(),
    )
    .unwrap()
    .create_vm();
    vm.set_diag_level(level);
    let (ledger, gas) = ctx.split();
    let result = vm.run_sandbox(ledger, gas, codes.into(), None);
    (result, vm.take_exit_observation())
}

pub fn main(codes: Vec<u8>) -> Ret<Value> {
    let result = sandbox(codes, None)?;
    VmEntry::check_vm_return_value(&result, "main call")?;
    Ok(result)
}

pub fn construct(sto: &ContractSto) -> Ret<(i64, Value)> {
    let mut raw = [4; field::Address::SIZE];
    raw[0] = 1;
    let addr =
        ContractAddress::from_addr(field::Address::from(raw), &crate::test_address_policy())?;
    let mut ctx = context(Some((addr, sto)));
    let (ledger, gas) = ctx.split();
    let mut machine = HvmConfig::standalone(
        SpaceCap::default(),
        GasExtra::default(),
        GasTable::new(0),
        Builtin,
        crate::test_address_policy(),
    )
    .unwrap()
    .create_vm();
    let mut vm = machine.abst_entry(ledger, gas, 1)?;
    let result = vm.abst_call(addr, AbstCall::Construct, Value::Nil)?;
    Ok((ctx.gas().used(), result))
}
