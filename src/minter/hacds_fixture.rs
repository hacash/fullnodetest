use crate::tests::hacds_defi_4000::{
    CONTRACT_SRC, HACDS_SERIAL, HACDS_SUPPLY, SCORE_SUM_HCF1, SEED_NONCE,
};

pub(crate) fn seed_hacds_defi(db: &mut dyn StateLayer, genesis: &Address) -> Rerr {
    let refs: Vec<(&str, Vec<u8>)> = vec![("score_sum", SCORE_SUM_HCF1.to_vec())];
    let (compiled, warnings) = vm::fitshc::compile_with_rv64im_and_warnings(
        CONTRACT_SRC,
        &refs,
        db.decode_context().address_policy,
    )?;
    if !warnings.is_empty() {
        return Err(sys::errf!(
            "HacdsDeFi fixture compiled with {} warning(s), first: {}",
            warnings.len(),
            warnings[0]
        ));
    }
    let (contract_obj, _maps, _name) = compiled;
    let sto = contract_obj.into_sto();
    let caddr = vm::ContractAddress::calculate(
        genesis,
        &Uint4::from(SEED_NONCE),
        db.decode_context().address_policy,
    )?;

    {
        let mut vsta = hvm::state::VMState::wrap(db);
        vsta.contract_set_sync_edition(&caddr, &sto);
    }

    let contract_addr = caddr.to_addr();
    let mut state = CoreState::wrap(db);
    let metadata = AssetSmelt {
        serial: Fold64::from(HACDS_SERIAL)?,
        supply: Fold64::from(HACDS_SUPPLY)?,
        decimal: Uint1::from(0),
        issuer: contract_addr,
        ticket: BytesW1::from(b"HACDS4000".to_vec())?,
        name: BytesW1::from(b"HACDS".to_vec())?,
    };
    state.asset_set(&metadata.serial, &metadata);

    let mut bls = state.balance(&contract_addr)?.unwrap_or_default();
    let mut asset_amt = AssetAmt::from_serial(metadata.serial)?;
    asset_amt.amount = metadata.supply;
    bls.asset_set(asset_amt)?;
    state.balance_set(&contract_addr, &bls)?;
    Ok(())
}
