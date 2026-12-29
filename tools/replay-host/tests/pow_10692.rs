//! Historical height 10692 compatibility regression.
//!
//! Default input is the public 131-byte fixture
//! `fixtures/pow-10692.hex`. Set `REPLAY_HOST_POW_10692_BODY` to opt in to
//! an external body file. Check historical V1 acceptance and a forged target.

#![forbid(unsafe_code)]

use mainnet::{Mainnet, MainnetHooks, MainnetRules};
use replay_host::store::ReplayStorage;

const FIXTURE_HEX: &str = include_str!("../fixtures/pow-10692.hex");

fn decode_hex(hex: &str) -> Vec<u8> {
    let hex = hex.trim();
    assert!(hex.len().is_multiple_of(2), "odd hex length");
    (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).expect("hex"))
        .collect()
}

fn load_body() -> Vec<u8> {
    if let Ok(path) = std::env::var("REPLAY_HOST_POW_10692_BODY") {
        return std::fs::read(&path).unwrap_or_else(|e| {
            panic!("REPLAY_HOST_POW_10692_BODY={path}: {e}");
        });
    }
    decode_hex(FIXTURE_HEX)
}

#[test]
fn height_10692_validate_stateless_pow_gate() {
    let body = load_body();
    assert_eq!(body.len(), 131, "historical 10692 body is 131 bytes");
    let engine = engine::Engine::open(Mainnet, ReplayStorage::new()).expect("open");
    let block = engine.decode_block(sys::Bytes::from_vec(body)).expect("decode 10692");
    assert_eq!(block.block().header.height, 10692);
    let chain = mainnet::Chain::new(
        engine.clone(),
        MainnetRules::new(),
        MainnetHooks::live(mainnet::params::mint_params()),
        base::consensus::LongestHeightForkChoice,
    );
    chain.validate_stateless(&block).expect("historical V1 target");
    let mut forged = load_body();
    // Replace only the compact target. Zero requires a virtually zero hash.
    forged[83..87].fill(0);
    let block = engine.decode_block(sys::Bytes::from_vec(forged)).unwrap();
    let err = chain.validate_stateless(&block).expect_err("forged PoW target");
    assert!(err.msg.contains("block data PoW check failed at height 10692"), "{}", err.msg);
}
