fn impl_blk_verify(
    _this: &TestnetMinter,
    curblk: &dyn BlockRead,
    _prevblk: &dyn BlockRead,
    _src: &dyn BlockIntroSource,
) -> Rerr {

    let txs = curblk.transactions();
    let Some(cbtx) = txs.first() else {
        return errf!("missing block prelude transaction")
    };
    let cbtx = cbtx.as_read();
    if 1 != cbtx.reward().to_mei_u64().unwrap_or(0) {
        return errf!("coinbase reward must 1 HAC")
    }
    Ok(())
}
