fn create_genesis_block() -> base::BlockRef {
    use base::BlockBuild;

    let mut block = protocol::block_std::BlockV1::genesis(mint::block_hasher);
    block.height = field::BlockHeight::from(0);
    block.timestamp = field::Timestamp::from(1_767_517_675);
    block.update_mrklroot();
    std::sync::Arc::new(block)
}
