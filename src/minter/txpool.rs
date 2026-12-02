fn impl_tx_pool_refresh(
    _this: &TestnetMinter,
    eng: &dyn EngineRead,
    txpool: &dyn TxPool,
    txs: Vec<Hash>,
    blkhei: u64,
) {
    if blkhei.is_multiple_of(60) {
        println!("{}.", txpool.print());
    }

    if !txs.is_empty() {
        let _ = txpool.drain(&txs);
    }

    if blkhei.is_multiple_of(30) {

        clean_invalid_txs(eng, txpool, blkhei);
    }
}

pub fn remove_packed_transactions_from_pool(txpool: &dyn TxPool, packed_tx_hashes: &[Hash]) {
    if !packed_tx_hashes.is_empty() {
        let _ = txpool.drain(packed_tx_hashes);
    }
}

fn clean_invalid_txs(eng: &dyn EngineRead, txpool: &dyn TxPool, blkhei: u64) {
    let pdhei = blkhei + 1;
    let mut sub_state = eng.fork_sub_state();

    let _ = txpool.retain_at(0, &mut |a: &TxPkg| {
        let exec = eng.try_execute_tx_by(a.tx_read(), pdhei, &mut sub_state);
        exec.is_ok()
    });
}
