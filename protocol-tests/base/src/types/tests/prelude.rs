//! Encode and decode the test prelude used in genesis block fixtures.

use super::*;

/// Stand-in for mint's `CoinbaseTx` (spec 5.2): wire = ty(0) || address
/// || reward || message (Fixed16) || exist(1); exist=1 extends with
/// miner_nonce(32) + witness_count(Uint1). The genesis fixture's
/// coinbase has exist=0 and encodes to exactly
/// `GENESIS_COINBASE_TX_HEX`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct TestPreludeTx {
    pub(super) address: Address,
    pub(super) reward: Amount,
    pub(super) message: field::Fixed16,
    pub(super) exist: bool,
    pub(super) miner_nonce: Hash,
    pub(super) witness_count: u8,
}

impl TestPreludeTx {
    /// The genesis fixture's coinbase, typed.
    pub(super) fn genesis_fixture() -> Self {
        TestPreludeTx {
            address: Address::from(fixed_arr::<21>(&hex_decode(
                fx_genesis::GENESIS_REWARD_ADDRESS_HEX,
            ))),
            reward: Amount::decode(&hex_decode(fx_genesis::GENESIS_COINBASE_REWARD_HEX), ())
                .expect("reward")
                .0,
            message: field::Fixed16::from(fixed_arr::<16>(&hex_decode(
                fx_genesis::GENESIS_COINBASE_MESSAGE_HEX,
            ))),
            exist: false,
            miner_nonce: Hash::default(),
            witness_count: 0,
        }
    }
}

impl Encode for TestPreludeTx {
    fn size(&self) -> usize {
        let base = 1 + self.address.size() + self.reward.size() + self.message.size() + 1;
        if self.exist {
            base + self.miner_nonce.size() + 1
        } else {
            base
        }
    }

    fn encode_to(&self, out: &mut Vec<u8>) {
        field::Uint1::from(TX_TYPE_PRELUDE).encode_to(out);
        self.address.encode_to(out);
        self.reward.encode_to(out);
        self.message.encode_to(out);
        field::Uint1::from(u8::from(self.exist)).encode_to(out);
        if self.exist {
            self.miner_nonce.encode_to(out);
            field::Uint1::from(self.witness_count).encode_to(out);
        }
    }
}

impl Decode<chain_policy::DecodeContext<'_>> for TestPreludeTx {
    fn validate(&self, ctx: chain_policy::DecodeContext) -> sys::Ret<()> {
        self.address.validate(ctx)
    }
    fn decode(buf: &[u8], ctx: chain_policy::DecodeContext) -> Ret<(Self, usize)> {
        let mut r = Reader::new(buf, ctx);
        let ty: field::Uint1 = r.read()?;
        if ty.uint() != TX_TYPE_PRELUDE {
            return Err(errc(
                codes::INVALID_FORMAT,
                format!("prelude codec got type {}", ty.uint()),
            ));
        }
        let address: Address = r.read()?;
        let reward: Amount = r.read()?;
        let message: field::Fixed16 = r.read()?;
        let exist: field::Uint1 = r.read()?;
        let exist = exist.uint() != 0;
        let (miner_nonce, witness_count) = if exist {
            let nonce: Hash = r.read()?;
            let count: field::Uint1 = r.read()?;
            (nonce, count.uint())
        } else {
            (Hash::default(), 0)
        };
        Ok((
            TestPreludeTx {
                address,
                reward,
                message,
                exist,
                miner_nonce,
                witness_count,
            },
            r.used(),
        ))
    }
}

impl TxProtocol for TestPreludeTx {
    type Action = TestAction;

    fn ty(&self) -> u8 {
        TX_TYPE_PRELUDE
    }
    fn main(&self) -> Address {
        self.address
    }
    fn fee(&self) -> &Amount {
        Amount::zero_ref()
    }
    fn fee_pay(&self) -> Amount {
        Amount::zero()
    }
    fn fee_got(&self) -> Amount {
        Amount::zero()
    }
    fn author(&self) -> Option<Address> {
        Some(self.address)
    }
    fn block_reward(&self) -> Option<&Amount> {
        Some(&self.reward)
    }
    fn block_message(&self) -> Option<&field::Fixed16> {
        Some(&self.message)
    }
    fn fee_receiver(&self) -> Option<Address> {
        Some(self.address)
    }
    fn mempool_policy(&self) -> MempoolPolicy {
        MempoolPolicy::Forbidden
    }
    fn is_block_prelude(&self) -> bool {
        true
    }
}

impl TxSign for TestPreludeTx {
    fn id(&self) -> Hash {
        Hash::from(sys::calculate_hash(self.encode()))
    }
    fn verify_signature(&self, _policy: &chain_policy::ChainPolicy) -> Rerr {
        Err(sys::errf!("cannot verify signature on prelude tx"))
    }
}
