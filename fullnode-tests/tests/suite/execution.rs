use engine::ExecutionConfig;
use field::Hash;
use hvm::UPGRADE_FITSH_OPCODES;
use protocol::exec::TxRuleContext;

use engine::EngineConfig;
use field::{Address, DiamondName, DiamondNumber, Fixed8};
use mainnet::{diamond::DiamondRound, Mainnet};

#[test]
fn diamond_index_is_local_and_has_no_vm_query() {
    assert!(mainnet::MainnetAction::host_fn(0x0613).is_none());
    let indexed = Mainnet { diamond_form: true };
    for height in [1, 800_000, 802_500] {
        let flags = Mainnet.flags_at(height).0;
        assert_eq!(flags & hacash_params::DIAMOND_FORM_FLAG, 0);
        assert_eq!(
            indexed.flags_at(height).0,
            flags | hacash_params::DIAMOND_FORM_FLAG
        );
    }
}

#[test]
fn historical_duplicate_requires_the_recorded_hash_and_height() {
    let mainnet = Mainnet;
    let rules = mainnet.tx_rules();
    let context = TxRuleContext {
        chain_id: mainnet.chain_id(),
        block_hash: Hash::default(),
        height: 63_450,
        tx_index: Some(1),
    };
    let historical = [
        0xf2, 0x2d, 0xeb, 0x27, 0xdd, 0x28, 0x93, 0x39, 0x7c, 0x2b, 0xc2, 0x03, 0xdd, 0xc9, 0xbc,
        0x90, 0x34, 0xe4, 0x55, 0xfe, 0x63, 0x0d, 0x8e, 0xe3, 0x10, 0xe8, 0xb5, 0xec, 0xc6, 0xdc,
        0x56, 0x28,
    ];
    let hash = Hash::from(historical);
    let mut different = historical;
    different[31] ^= 1;

    assert!(rules.allow_duplicate(&context, &hash, 63_448));
    assert!(!rules.allow_duplicate(&context, &Hash::from(different), 63_448));
    assert!(!rules.allow_duplicate(&context, &hash, 63_447));
    assert!(!rules.allow_duplicate(&context, &hash, 63_449));
}

#[test]
fn compatibility_switches_follow_mainnet_height_boundaries() {
    let mainnet = Mainnet;
    for (height, skip_balance_check) in [(199_999, true), (200_000, false)] {
        assert_eq!(
            mainnet
                .protocol_rules_at(height)
                .skip_hac_self_transfer_balance_check,
            skip_balance_check,
            "HAC self-transfer balance check at height {height}"
        );
    }

    for (height, fitsh_enabled) in [
        (799_999, true),
        (800_000, false),
        (802_499, false),
        (802_500, true),
    ] {
        assert_eq!(
            mainnet.flags_at(height).has(UPGRADE_FITSH_OPCODES),
            fitsh_enabled,
            "Fitsh opcodes at height {height}"
        );
    }
}

#[test]
fn all_mainnet_host_rows_have_registered_execution_functions() {
    let params = Mainnet.params().unwrap();
    let config = Mainnet
        .bind_execution(&params, &hacash_params::address_policy())
        .expect("mainnet host bindings");
    assert_eq!(
        config.host_catalog().rows().collect::<Vec<_>>(),
        hvm::hosts::host_catalog().rows().collect::<Vec<_>>()
    );
}

#[test]
fn node_binds_the_shared_execution_profile_without_overriding_it() {
    let profile = mainnet_exec_params::execution_profile();
    assert_eq!(Mainnet.chain_id(), profile.chain_id);
    assert_eq!(Mainnet.mint_params(), profile.mint);
    assert_eq!(mainnet::params::MAX_TX_SIZE, profile.mint.max_tx_size);
    let params = Mainnet.params().unwrap();
    assert_eq!(params.encode_all(), profile.params.encode_all());
    let protocol = params.get::<protocol::ProtocolParams>().unwrap();
    assert_eq!(
        profile.limits.map(|n| protocol.decode_gas_budget(n)),
        [
            mainnet::params::COMPUTE_LIMIT_BYTE,
            mainnet::params::RESOURCE_LIMIT_BYTE,
            mainnet::params::STORAGE_LIMIT_BYTE
        ]
        .map(|n| protocol.decode_gas_budget(n))
    );
    for height in [199_999, 200_000, 799_999, 800_000, 802_499, 802_500] {
        assert_eq!(Mainnet.flags_at(height).0, (profile.flags_at)(height).0);
        assert_eq!(
            Mainnet
                .protocol_rules_at(height)
                .skip_hac_self_transfer_balance_check,
            (profile.protocol_rules_at)(height).skip_hac_self_transfer_balance_check
        );
    }
}

#[test]
fn first_mainnet_diamond_proof_uses_the_shared_hash_backend() {
    // First HACD mint transaction in mainnet block 35,135.
    let round = DiamondRound {
        number: DiamondNumber::from(1),
        prev_hash: Hash::from(mainnet::params::GENESIS_HASH),
    };
    let nonce = Fixed8::from(sys::fixed_from_hex::<8>(b"0100000001552c71").unwrap());
    let reward = Address::from(
        sys::fixed_from_hex::<21>(b"000c1aaa4e6007cc58cfb932052ac0ec25ca356183").unwrap(),
    );
    let mint = round.mint(reward, nonce, Hash::default()).unwrap();
    assert_eq!(mint.d.diamond, DiamondName::from(*b"NHMYYM"));
}
