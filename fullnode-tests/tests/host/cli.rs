use engine::receipts;
use fullnode::test_support::{parse_receipt, parse_settings};
use sys::ini::Ini;
#[test]
fn receipt_collection_resolves_groups_and_specific_overrides() {
    let mut ini = Ini::parse(concat!(
        "[receipt]\nenable=true\nopen_height=7\nkeep_blocks=30\n",
        "[receipt.collect]\ncore=true\ngas=false\nlog=true\n",
        "[receipt.collect.hvm]\nlog=false\nmaincall_return=true\n",
        "[receipt.collect.hacd]\nmint=true\n",
    ))
    .unwrap();
    let (enabled, r) = parse_receipt(&mut ini).unwrap();
    assert!(enabled && r.features.any(receipts::FEE));
    assert_eq!((r.open_height, r.keep_blocks), (7, 30));
    assert!(!r.features.any(receipts::GAS));
    assert!(r.features.any(mainnet::receipt::DIAMOND_MINT));
    assert!(r.features.any(receipts::LOG));
    assert!(!r.features.any(mainnet::receipt::CONTRACT_LOG));
    assert!(r.features.any(mainnet::receipt::MAINCALL_RETURN));
}

#[test]
fn misplaced_collection_flags_are_errors() {
    for config in [
        "[receipt]\ngas=true",
        "[receipt]\ncontract_log=true",
        "[vm]\nlog_enable=true",
        "[vm]\nlog_open_height=3",
        "[receipt.collect]\nmaincall_return=false",
        "[receipt.collect]\ndiamond_mint=true",
        "[receipt.collect.hvm]\nlog=invalid",
    ] {
        let mut ini = Ini::parse(config).unwrap();
        assert!(
            parse_settings(&mut ini, &mut Vec::new()).is_err(),
            "{config}"
        );
    }
}

#[cfg(not(feature = "mining"))]
#[test]
fn rejects_mining_when_unavailable() {
    for config in ["[miner]\nenable=true", "[diamond_miner]\nauto_bid=true"] {
        let mut ini = Ini::parse(config).unwrap();
        let error = parse_settings(&mut ini, &mut vec![]).err().unwrap();
        assert!(error.msg.contains("mining feature"));
    }
}

#[cfg(not(feature = "http-api"))]
#[test]
fn rejects_http_when_unavailable() {
    let mut ini = Ini::parse("[server]\nenable=true").unwrap();
    let error = parse_settings(&mut ini, &mut vec![]).err().unwrap();
    assert!(error.msg.contains("http-api feature"));
}

#[test]
fn disabled_services_accept_known_options_and_reject_unknown_keys() {
    let mut ini = Ini::parse(
        "[miner]\nenable=false\nrefresh_after_secs=0\n[server]\nenable=false\nlisten_port=8082",
    )
    .unwrap();
    parse_settings(&mut ini, &mut vec![]).unwrap();
    for section in ["miner", "diamond_miner", "server"] {
        let config = format!("[{section}]\nenabel=true");
        let mut ini = Ini::parse(&config).unwrap();
        let error = parse_settings(&mut ini, &mut vec![]).err().unwrap();
        assert!(error.msg.contains("unknown field enabel"));
    }
}

#[test]
fn old_ancestor_setting_is_ignored_with_a_warning() {
    let mut ini = Ini::parse("[p2p]\nmax_ancestor_num=80\n").unwrap();
    let mut warnings = Vec::new();
    parse_settings(&mut ini, &mut warnings).unwrap();
    assert!(warnings.iter().any(|w| w.contains("max_ancestor_num")));
}

#[test]
fn chain_and_display_are_the_only_sources_for_their_settings() {
    let mut ini = Ini::parse("[engine]\nunstable_block=99\nfast_sync=true\nrecent_blocks=false\n[chain]\nunstable_block=7\nfast_sync=false\n[display]\nrecent_blocks=true\n").unwrap();
    let mut warnings = Vec::new();
    let settings = parse_settings(&mut ini, &mut warnings).unwrap();
    assert_eq!(settings.chain.unstable_block, 7);
    assert!(!settings.p2p.fast_sync);
    assert!(settings.chain.options.recent_blocks);
    ini.warn_unused(&mut warnings);
    assert!(warnings.iter().any(|w| w.contains("[engine]")));
}

#[cfg(feature = "mining")]
#[test]
fn diamond_bid_rewards_control_follow_up_bids_for_a_shared_account() {
    let address = |name| {
        let account = sys::Account::create_by_password(name).unwrap();
        field::Address::from(*account.address())
    };
    let local = address("local reward");
    let remote = address("remote reward");
    let a = local.to_readable();
    let b = remote.to_readable();
    let parse = |extra: &str| {
        let text = format!(
            "[diamond_miner]\nenable=false\nauto_bid=true\nreward={a}\nbid_password=test\n{extra}"
        );
        parse_settings(&mut Ini::parse(&text).unwrap(), &mut vec![])
            .map(|settings| settings.mining.bid.unwrap())
    };
    assert_eq!(parse("").unwrap().config.bid_rewards(), &[local]);
    assert_eq!(
        parse("bid_rewards=").unwrap().config.bid_rewards(),
        &[local]
    );
    let bid = parse(&format!("bid_rewards={a}, {b}")).unwrap();
    assert!(bid.auto_bid && !bid.diamond);
    assert_eq!(bid.config.reward(), local);
    assert_eq!(bid.config.bid_rewards(), &[local, remote]);
    for list in [
        String::from("\"\""),
        b.clone(),
        format!("{a},{a}"),
        format!("{a},"),
        format!("{a},,{b}"),
        format!("{a},invalid"),
    ] {
        assert!(parse(&format!("bid_rewards={list}")).is_err(), "{list}");
    }
}

#[test]
fn startup_supply_audit_is_opt_in_and_independent_of_display() {
    for (input, enabled) in [
        ("", false),
        ("[chain]\nsupply_audit=false", false),
        ("[chain]\nsupply_audit=true\n[display]\nenable=false", true),
    ] {
        let mut ini = Ini::parse(input).unwrap();
        let settings = parse_settings(&mut ini, &mut vec![]).unwrap();
        assert_eq!(settings.chain.supply_audit, enabled);
    }
    let mut ini = Ini::parse("[chain]\nsupply_audit=invalid").unwrap();
    assert!(parse_settings(&mut ini, &mut vec![]).is_err());
}
