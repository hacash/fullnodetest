pub static TESTNET_PARAMS: hacash_params::HacashParams = hacash_params::HacashParams {
    mint: base::MintParams {
        each_block_target_time: 1,

        difficulty_adjust_blocks: 0x00ff_ffff_ffff_ffff,
        difficulty_group_blocks: 1,
        ..hacash_params::MAINNET_PARAMS.mint
    },
    ..hacash_params::MAINNET_PARAMS
};
