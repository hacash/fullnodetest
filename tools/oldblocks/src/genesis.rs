//! Mainnet genesis resolution.
//!
//! The old node's `KvBlockStore` NEVER persists height 0 (`put_block`
//! rejects it, old/db/src/block_store.rs), so a block store normally has no
//! height-0 entry. The genesis block lives in constants.
//!
//! Constants provenance (copied verbatim, read-only inspection):
//! - `old/mint/src/consensus/genesis.rs` — `GENESIS_BLOCK_HASH` and
//!   `GENESIS_BLOCK_BODY_HEX`, self-checked there by `check_genesis_bytes`
//!   against the constructed block;
//! - identical constants are pinned in this workspace's
//!   `protocol/fixtures/src/genesis.rs` and asserted by the x16rs genesis
//!   test (`fullnode/x16rs/tests/genesis_block_hash.rs`).

use crate::error::{Error, Result};
use crate::store::OldBlockStore;

/// Mainnet genesis block hash (x16rs over the 89-byte intro).
pub const GENESIS_HASH_HEX: &str =
    "000000077790ba2fcdeaef4a4299d9b667135bac577ce204dee8388f1b97f7e6";

/// Full serialized mainnet genesis block: 131 bytes = 89-byte intro +
/// 42-byte coinbase (message "hardertodobetter", reward 1 HAC).
pub const GENESIS_BLOCK_HEX: &str = "010000000000005c57b08c0000000000000000000000000000000000000000000000000000000000000000ad557702fc70afaf70a855e7b8a4400159643cb5a7fc8a89ba2bce6f818a9b0100000001098b344500000000000000000c1aaa4e6007cc58cfb932052ac0ec25ca356183f80101686172646572746f646f62657474657200";

/// Height of the genesis block.
pub const GENESIS_HEIGHT: u64 = 0;

/// Genesis block hash bytes.
pub fn genesis_hash() -> [u8; 32] {
    let bytes = crate::hexutil::decode(GENESIS_HASH_HEX).expect("genesis hash hex constant");
    bytes.try_into().expect("genesis hash is 32 bytes")
}

/// Serialized genesis block bytes from the constants.
pub fn genesis_body() -> Result<Vec<u8>> {
    crate::hexutil::decode(GENESIS_BLOCK_HEX)
        .map_err(|e| Error::corrupt(format!("genesis body hex constant: {}", e)))
}

/// Where a resolved genesis came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GenesisOrigin {
    /// Height 0 was present in the store (unusual for the old BlockStore).
    Database,
    /// Height 0 was absent; the bytes come from the locked constants.
    Constants,
}

impl GenesisOrigin {
    pub fn as_str(&self) -> &'static str {
        match self {
            GenesisOrigin::Database => "database",
            GenesisOrigin::Constants => "constants",
        }
    }
}

/// Resolved genesis: origin + hash + full serialized body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedGenesis {
    pub origin: GenesisOrigin,
    pub hash: [u8; 32],
    pub body: Vec<u8>,
}

/// Resolves height 0. When `store` is given and holds a height-0 index
/// entry, the body behind it is used and MUST exist (a dangling entry is an
/// error, not a silent fallback); otherwise — the normal case — the
/// constant bytes are returned and the caller is told so.
pub fn resolve_genesis(store: Option<&OldBlockStore>) -> Result<ResolvedGenesis> {
    let hash = genesis_hash();
    let body = genesis_body()?;
    if let Some(store) = store {
        if let Some(db_hash) = store.hash_by_height(GENESIS_HEIGHT)? {
            if db_hash != hash {
                return Err(Error::corrupt(format!(
                    "store holds a height-0 entry with hash {} instead of the mainnet genesis {}",
                    crate::hexutil::encode(&db_hash),
                    GENESIS_HASH_HEX
                )));
            }
            let Some(db_body) = store.read_by_hash(&hash)? else {
                return Err(Error::corrupt(
                    "store holds a height-0 index entry but the genesis body is missing",
                ));
            };
            return Ok(ResolvedGenesis {
                origin: GenesisOrigin::Database,
                hash,
                body: db_body,
            });
        }
    }
    Ok(ResolvedGenesis {
        origin: GenesisOrigin::Constants,
        hash,
        body,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_shape() {
        let body = genesis_body().unwrap();
        assert_eq!(body.len(), 131, "genesis block = 89-byte intro + 42-byte coinbase");
        // version byte 1, height 0 (5-byte BE)
        assert_eq!(body[0], 0x01);
        assert_eq!(&body[1..6], &[0, 0, 0, 0, 0]);
        assert_eq!(crate::hexutil::encode(&genesis_hash()), GENESIS_HASH_HEX);
    }
}
