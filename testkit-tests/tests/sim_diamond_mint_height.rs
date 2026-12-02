//! Decision C-1: in the fitshc simulation a diamond mint succeeds at ANY
//! block height. `SimChain::tx_env` leaves `env.block.hash` at the default
//! (all-zero) hash, so the `pending_hash != Hash::default() && height % 5
//! != 0` gate in `mint-core/src/exec/diamond.rs` never fires — the %5
//! height rule that binds on mainnet is intentionally inert in sim. Do NOT
//! "fix" this by setting `env.block.hash` and do NOT touch the default-hash
//! bypass in `diamond.rs` (mainnet semantics stay untouched).
//!
//! The mint below uses a (prev_hash, nonce, name) triple mined OFFLINE for
//! diamond #1 against the sim caller address (`SIM_CALLER_PASSPHRASE`):
//! the name check (diamond_hash with 10 leading '0' chars) is real PoW, so
//! the constants were found once by a /tmp miner over the repo's `x16rs`
//! crate and are pinned here; the test itself is millisecond-cheap and
//! fully deterministic. Difficulty for number 1 passes trivially
//! (`check_diamond_difficulty`: no leading-zero demand, max-byte 255,
//! remaining_diff 0), the sequence check accepts number 1 on a fresh chain
//! and the prev-hash chain check is skipped for number 1 — exactly the
//! production checks, minus the height gate the default hash bypasses.
//!
//! What this test does NOT prove (also C-1): `born_hash` / `life_gene` of
//! a sim-minted diamond derive from the DEFAULT block hash. They carry no
//! on-chain authenticity; assertions over diamond genes in sim output must
//! never be read as on-chain equivalence. The `born_hash == Hash::default()`
//! pin below makes that derivation explicit.

use std::sync::Arc;

use base::CoreStateRead;
use field::{Address, Amount, DiamondName, DiamondNumber, Fixed8, Hash};
use mint_core::action::diamond::HacdMint;
use protocol::tx_std::StdTransaction;
use sys::Account;
use testkit::sim::simchain::{SIM_CALLER_PASSPHRASE, SimChain};

/// Offline-mined constants (diamond #1, sim caller address, nonce `[0; 8]`).
/// Regenerate with a miner calling `x16rs::mine_diamond(1, &prev, &nonce,
/// &addr, "")` until `diahx[..10]` are all '0'. Mined 2026-11-24: hit at
/// attempt ~2.9e9, diamond name `TMHTIX`.
const MINT_PREV_HASH: [u8; 32] = [
    0x00, 0x00, 0x00, 0x00, 0xAC, 0xD7, 0x5B, 0x6D, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
];
const MINT_NONCE: [u8; 8] = [0; 8];
const MINT_DIAMOND_NAME: &str = "TMHTIX";

/// `1 % 5 != 0`: mainnet would refuse this height outright (`diamond must
/// be in a block height that is divisible by 5`); the sim must not.
const MINT_HEIGHT: u64 = 1;

#[test]
fn diamond_mint_succeeds_at_arbitrary_height_in_sim() {
    let mut chain = SimChain::new().unwrap();
    let caller = Account::create_by(SIM_CALLER_PASSPHRASE).unwrap();
    let caller_addr = Address::from(*caller.address());

    // The caller must be able to pay the tx fee ("1:244" = 10^-4 HAC);
    // env writes do not consume a block, so the mint below still executes
    // at height 1.
    chain
        .set_balance_hac(&caller_addr, Amount::mei(50))
        .unwrap();
    assert_eq!(chain.height(), 0, "env writes must not consume a height");

    let mut act = HacdMint::with(
        DiamondName::from_readable(MINT_DIAMOND_NAME).unwrap(),
        DiamondNumber::from(1),
    );
    act.d.prev_hash = Hash::from(MINT_PREV_HASH);
    act.d.nonce = Fixed8::from(MINT_NONCE);
    act.d.address = caller_addr;
    let mut tx = StdTransaction::new_by(
        hacash_params::TX_TYPE_2,
        caller_addr,
        Amount::from("1:244").unwrap(),
        0, // stamped by `execute_signed`
    );
    tx.push_action_in(Arc::new(act));

    let receipt = chain.execute_signed(tx, &caller, &[]);
    assert_eq!(receipt.height, MINT_HEIGHT, "mint occupies height 1");
    assert!(
        receipt.success,
        "diamond #1 must mint at a non-%5 height in sim: {:?}",
        receipt.error
    );

    // The minted diamond's balance landed (diamond count 1).
    let balance = chain
        .balance(&caller_addr)
        .unwrap()
        .expect("caller balance");
    assert_eq!(
        balance.diamond.to_diamond().unwrap().uint(),
        1,
        "one diamond minted"
    );

    // C-1 second half: born_hash derives from the DEFAULT block hash —
    // proof the sim never fabricates on-chain-authentic mint metadata.
    let view = chain.read_view();
    let smelt = CoreStateRead::wrap(&view)
        .diamond_smelt(&DiamondName::from_readable(MINT_DIAMOND_NAME).unwrap())
        .unwrap()
        .expect("mint writes the diamond smelt");
    assert_eq!(
        smelt.born_hash,
        Hash::default(),
        "born_hash is the default block hash"
    );
    assert_eq!(smelt.born_height.uint(), MINT_HEIGHT);
}
