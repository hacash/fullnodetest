//! Run unchanged against both the post-batch-one source and the trial implementation.
use base::types::{Block, BlockHeader, BlockPkg, TxBuilder, TxProtocol, TxRef, TxSign};
use field::{
    AddrOrList, AddrOrPtr, Address, Amount, BytesW4, DiamondName, DiamondNameListMax200,
    DiamondOwnedForm, Encode, Hash,
};
use protocol::{DefaultPreludeTx, TransferHacTo};

fn addr(ver: u8, n: u8) -> Address {
    let mut raw = [n; Address::SIZE];
    raw[0] = ver;
    Address::from(raw)
}
fn intro_hash(height: u64, intro: &[u8]) -> Hash {
    assert_eq!(intro.len(), 89);
    assert_eq!(height, 1234);
    Hash::from(sys::calculate_hash(intro))
}

#[test]
fn sealed_slices_keep_digests_and_assembled_wire() {
    let mut block = Block::<TransferHacTo, DefaultPreludeTx>::new(BlockHeader {
        height: 1234,
        ..Default::default()
    });
    let mut raw = Vec::new();
    for ty in 1..=3 {
        for count in [0, 1, 32, 235] {
            for width in [0, 1, 16, 27, 64, 127] {
                let mut b = TxBuilder::<TransferHacTo, DefaultPreludeTx>::standard(
                    ty,
                    addr(0, 1),
                    Amount::from_unit_byte(235, vec![1; width]).unwrap(),
                )
                .unwrap();
                if count > 0 {
                    b.set_addrlist(AddrOrList::from_list(vec![addr(0, 1); count]).unwrap())
                        .unwrap();
                }
                b.push_action(TransferHacTo::new(
                    AddrOrPtr::Addr(addr(0, 2)),
                    Amount::zhu(9),
                ))
                .unwrap();
                if ty == 3 {
                    b.set_gas_max(77).unwrap();
                }
                let t = b.build();
                let image = t.encode();
                raw.extend_from_slice(&image);
                let mut padded = vec![0x91; 11];
                padded.extend_from_slice(&image);
                padded.push(0x73);
                let s = TxRef::decode(
                    sys::Bytes::from_vec(padded).slice(11, image.len()),
                    chain_policy::ChainPolicy::from_bits(
                        fixtures::ADDRESS_VERSIONS,
                        chain_policy::Signer::ReservedLow32(0),
                    )
                    .unwrap()
                    .context(),
                )
                .unwrap();
                assert_eq!(s.bytes().as_ref(), image);
                assert_eq!(
                    (s.id(), s.hash(), s.fee_purity()),
                    (
                        t.id(),
                        t.hash(),
                        t.fee_purity(
                            &chain_policy::ChainPolicy::from_bits(
                                35,
                                chain_policy::Signer::ReservedLow32(0)
                            )
                            .unwrap()
                        )
                    )
                );
                block.txs.push(s);
            }
        }
    }
    block.header.tx_count = block.txs.len() as u32;
    assert_eq!(block.tx_bytes_len(), raw.len());
    let intro = block.header.encode_intro();
    let sealed = BlockPkg::from_block(
        block,
        intro_hash,
        chain_policy::ChainPolicy::from_bits(
            fixtures::ADDRESS_VERSIONS,
            chain_policy::Signer::ReservedLow32(0),
        )
        .unwrap()
        .context(),
    )
    .unwrap();
    assert_eq!(sealed.hash(), intro_hash(1234, &intro));
    assert_eq!(sealed.bytes().as_ref(), [intro.as_slice(), &raw].concat());
}

fn name(mut n: usize) -> DiamondName {
    let mut b = [0; 6];
    for byte in &mut b {
        *byte = b"WTYUIAHXVMEKBSZN"[n % 16];
        n /= 16;
    }
    DiamondName::from(b)
}
#[test]
fn diamond_batches_match_sequential_push() {
    for len in [0, 1, 20, 256, 1000, 4198] {
        for count in [1, 63, 64, 65, 200] {
            for start in [0, len / 2, len] {
                let list =
                    DiamondNameListMax200::from((start..start + count).rev().map(name).collect())
                        .unwrap();
                for suffix in [0, 1, 5] {
                    let mut buf = Vec::new();
                    for n in 0..len {
                        buf.extend_from_slice(name(n).as_ref());
                    }
                    buf.extend_from_slice(&[0x44; 5][..suffix]);
                    let mut actual = DiamondOwnedForm {
                        names: BytesW4::from(buf).unwrap(),
                    };
                    let mut expected = actual.clone();
                    for n in &list {
                        expected.push_one(n).unwrap();
                    }
                    actual.push(&list).unwrap();
                    assert_eq!(actual.names.as_ref(), expected.names.as_ref());
                }
            }
        }
    }
}

#[cfg(feature = "execute")]
mod exec {
    use super::*;
    use base::action::{RepeatShape, TransferAsset, TransferIntent};
    use base::{context::TestContext, ActScope, ActionConf, ActionWire};
    use std::cell::RefCell;
    #[test]
    fn transfer_endpoints() {
        let mut ctx = TestContext::new(
            chain_policy::ChainPolicy::from_bits(
                fixtures::ADDRESS_VERSIONS,
                chain_policy::Signer::ReservedLow32(0),
            )
            .unwrap(),
        );
        let mut intent = TransferIntent {
            from: None,
            to: Some(AddrOrPtr::Ptr(1)),
            asset: TransferAsset::Hac(Amount::zhu(4)),
        };
        for f in [0, 1, 5] {
            for t in [0, 1, 5] {
                ctx.env.tx.main = addr(f, 1);
                ctx.env.tx.addrs = vec![addr(f, 1), addr(t, 2)];
                let (from, to) = intent.resolve_endpoints(&ctx).unwrap();
                assert_eq!((from, to), (addr(f, 1), addr(t, 2)));
            }
        }
        intent.from = Some(AddrOrPtr::Ptr(17));
        intent.to = Some(AddrOrPtr::Ptr(18));
        assert_eq!(
            intent.resolve_endpoints(&ctx).unwrap_err().msg,
            "addr ptr index 17 out of range"
        );
    }
    thread_local! {static LOG:RefCell<Vec<(u8,u8)>>=const{RefCell::new(Vec::new())};}
    struct Traced(u8);
    impl Encode for Traced {
        fn size(&self) -> usize {
            3
        }
        fn encode_to(&self, v: &mut Vec<u8>) {
            v.extend_from_slice(&Self::KIND.to_be_bytes());
            v.push(self.0);
        }
    }
    impl<C: Copy> field::Decode<C> for Traced {
        fn validate(&self, _ctx: C) -> sys::Ret<()> {
            Ok(())
        }
        fn decode(_: &[u8], _ctx: C) -> sys::Ret<(Self, usize)> {
            unreachable!()
        }
    }
    impl ActionWire for Traced {
        const NAME: &'static str = "traced";
    }
    impl ActionConf for Traced {
        const KIND: u16 = 61000;
        const SCOPE: ActScope = ActScope::TOP;
        const MIN_TX_TYPE: u8 = 1;
        fn repeat_expand(&self) -> Option<RepeatShape> {
            LOG.with_borrow_mut(|v| v.push((self.0, 0)));
            (self.0 > 0).then_some(RepeatShape {
                repeats: self.0 as u32,
                cells: 1,
            })
        }
        fn extra9(&self) -> bool {
            LOG.with_borrow_mut(|v| v.push((self.0, 1)));
            false
        }
    }
    #[test]
    fn precheck_observes_each_callback_before_checking_caps() {
        use base::types::Transaction;
        let mut params = protocol::ProtocolParams::default();
        params.tex_repeat_times_max = 3;
        let mut env = base::tx_view::Env::new(
            chain_policy::ChainPolicy::from_bits(
                fixtures::ADDRESS_VERSIONS,
                chain_policy::Signer::ReservedLow32(0),
            )
            .unwrap(),
        );
        env.height = 810000;
        for seq in [vec![0], vec![2], vec![4], vec![0, 4, 2]] {
            let mut b =
                TxBuilder::<Traced, DefaultPreludeTx>::standard(3, addr(0, 1), Amount::zhu(5))
                    .unwrap();
            for &n in &seq {
                b.push_action(Traced(n)).unwrap();
            }
            let Transaction::Standard(tx) = b.build() else {
                unreachable!()
            };
            LOG.with_borrow_mut(|v| v.clear());
            let result = protocol::exec::precheck_tx(&tx, &params, &env);
            let log = LOG.with_borrow_mut(std::mem::take);
            assert_eq!(
                log,
                seq.iter()
                    .flat_map(|n| [(*n, 0), (*n, 1)])
                    .collect::<Vec<_>>()
            );
            if seq.contains(&4) {
                assert!(result.unwrap_err().msg.contains("times 4 exceeds max 3"));
            } else if seq.contains(&2) {
                assert!(result.unwrap_err().msg.contains("requires gas_max > 0"));
            } else {
                result.unwrap();
            }
        }
    }
}
