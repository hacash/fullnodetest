//! Compatibility checks for small wire lists, execution reads and fee accounting.
use base::action::{ActScope, ActionConf, ActionWire};
use base::corestate::{base_total_key, with_base_total, BaseTotal, CoreState};
use base::state::{StateLayer, StateRead};
use base::types::{BlockHeader, BlockRef, Transaction, TxBuilder, TxProtocol};
use field::{AddrOrPtr, Address, Amount, Decode, Encode, Hash};
use protocol::{DefaultPreludeTx, TransferHacTo};
use std::cell::RefCell;
use sys::Ret;

#[cfg(feature = "execute")]
#[path = "fourth/accounting.rs"]
mod accounting;

fn address(i: u8) -> Address {
    let mut bytes = [i; Address::SIZE];
    bytes[0] = 0;
    Address::from(bytes)
}

#[test]
fn short_lists_preserve_consumed_bytes_and_bounded_errors() {
    type Tx = Transaction<TransferHacTo, DefaultPreludeTx>;
    type Block = BlockRef<TransferHacTo, DefaultPreludeTx>;
    let hash = |_: u64, intro: &[u8]| Hash::from(sys::calculate_hash(intro));
    for n in [0u32, 1, 2, 3, 4, 5] {
        let mut builder = TxBuilder::standard(2, address(1), Amount::zhu(2)).unwrap();
        for i in 0..n {
            builder
                .push_action(TransferHacTo::new(
                    AddrOrPtr::Addr(address(2)),
                    Amount::zhu(1 + i as u64),
                ))
                .unwrap();
        }
        let tx: Tx = builder.build();
        let bytes = tx.encode();
        let mut padded = bytes.clone();
        padded.push(0xaa);
        let (decoded, len) = Tx::decode(
            &padded,
            chain_policy::ChainPolicy::from_bits(
                fixtures::ADDRESS_VERSIONS,
                chain_policy::Signer::ReservedLow32(0),
            )
            .unwrap()
            .context(),
        )
        .unwrap();
        assert_eq!(len, bytes.len());
        assert_eq!(decoded.encode(), bytes);
        assert_eq!(decoded.actions().len(), n as usize);
        let mut wire = BlockHeader {
            tx_count: n,
            ..Default::default()
        }
        .encode_intro()
        .to_vec();
        wire.extend(bytes.repeat(n as usize));
        let mut over = wire.clone();
        over.push(0xab);
        let (block, used) = Block::decode(
            &over,
            hash,
            chain_policy::ChainPolicy::from_bits(
                fixtures::ADDRESS_VERSIONS,
                chain_policy::Signer::ReservedLow32(0),
            )
            .unwrap()
            .context(),
        )
        .unwrap();
        assert_eq!(used, wire.len());
        assert_eq!(block.bytes().as_ref(), wire);
        assert!(block
            .block()
            .txs
            .iter()
            .all(|t| t.bytes().as_ref() == bytes));
        let exact = Block::decode_exact(
            &over,
            hash,
            chain_policy::ChainPolicy::from_bits(
                fixtures::ADDRESS_VERSIONS,
                chain_policy::Signer::ReservedLow32(0),
            )
            .unwrap()
            .context(),
        )
        .err()
        .unwrap();
        assert_eq!(
            exact.msg,
            format!(
                "trailing bytes after block: consumed {} of {}",
                wire.len(),
                over.len()
            )
        );
        let mut faults = Vec::new();
        for count in [n + 1, u32::MAX] {
            let mut bad = BlockHeader {
                tx_count: count,
                ..Default::default()
            }
            .encode_intro()
            .to_vec();
            bad.extend(bytes.repeat(n as usize));
            faults.push(
                Block::decode(
                    &bad,
                    hash,
                    chain_policy::ChainPolicy::from_bits(
                        fixtures::ADDRESS_VERSIONS,
                        chain_policy::Signer::ReservedLow32(0),
                    )
                    .unwrap()
                    .context(),
                )
                .err()
                .unwrap(),
            );
        }
        assert_eq!(faults[0], faults[1]);

        // No signatures: strip the empty SignW2 and the two tail bytes.
        let mut prefix = bytes[..bytes.len() - 4].to_vec();
        let count_offset = 1 + field::Timestamp::SIZE + Address::SIZE + tx.fee().size();
        let missing = |prefix: &mut [u8], count: u16| {
            prefix[count_offset..count_offset + 2].copy_from_slice(&count.to_be_bytes());
            Tx::decode(
                prefix,
                chain_policy::ChainPolicy::from_bits(
                    fixtures::ADDRESS_VERSIONS,
                    chain_policy::Signer::ReservedLow32(0),
                )
                .unwrap()
                .context(),
            )
            .err()
            .unwrap()
        };
        assert_eq!(
            missing(&mut prefix, n as u16 + 1),
            missing(&mut prefix, u16::MAX)
        );
    }
}

#[derive(Clone)]
struct Probe(u16);
thread_local! {
    static EXTRAS: RefCell<Vec<u16>> = const { RefCell::new(Vec::new()) };
}
impl Encode for Probe {
    fn size(&self) -> usize {
        2
    }
    fn encode_to(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.0.to_be_bytes())
    }
}
impl<C: Copy> Decode<C> for Probe {
    fn validate(&self, _ctx: C) -> sys::Ret<()> {
        Ok(())
    }
    fn decode(b: &[u8], _ctx: C) -> Ret<(Self, usize)> {
        let (k, n) = field::Uint2::decode(b, ())?;
        Ok((Self(k.uint()), n))
    }
}
impl ActionWire for Probe {
    const NAME: &'static str = "probe";
}
impl ActionConf for Probe {
    const KIND: u16 = 0;
    const MIN_TX_TYPE: u8 = 1;
    const SCOPE: ActScope = ActScope::TOP_UNIQUE;
    fn kind(&self) -> u16 {
        self.0
    }
    fn scope(&self) -> ActScope {
        if self.0 == 99 {
            ActScope::CALL_ONLY
        } else {
            Self::SCOPE
        }
    }
    fn extra9(&self) -> bool {
        EXTRAS.with_borrow_mut(|v| v.push(self.0));
        self.0 == 17
    }
    fn req_sign(&self, table: &[Address]) -> Ret<Vec<Address>> {
        if self.0 == 40 {
            assert_eq!(table, [address(1), address(2), address(1)]);
        }
        if self.0 == 41 {
            base::action::resolve_ptr(&AddrOrPtr::Ptr(3), table)?;
        }
        Ok(vec![])
    }
}

#[test]
fn first_kind_other_kinds_and_duplicate_findings_stay_in_order() {
    let facts = |kinds: &[u16]| {
        protocol::level::topology_facts(
            2,
            &kinds.iter().copied().map(Probe).collect::<Vec<_>>(),
            None,
            4,
            200,
        )
    };
    assert!(facts(&[22]).findings.is_empty());
    assert!(facts(&[1, 2, 3, 4, 5]).findings.is_empty());
    let f = facts(&[22, 7, 22, 7]);
    assert_eq!(
        &f.findings[..4],
        [22, 7, 22, 7].map(|k| format!("tx topology invalid: action {k} must be unique in tx"))
    );
    assert_eq!(f.findings.len(), 5);
    assert_eq!(f.action_notes, vec![(2, f.findings[4].clone())]);
    let invalid = facts(&[99, 2, 2]);
    assert_eq!(invalid.action_notes, vec![(0, invalid.findings[0].clone())]);
    assert_eq!(invalid.findings.len(), 3);
    assert_eq!(invalid.findings[1], invalid.findings[2]);
}

#[test]
fn miner_fee_preserves_wire_units_and_extra9_short_circuit() {
    for ty in 1..=3 {
        for unit in [0, 1, 2, 232, 237, 238, 239, 240, 255] {
            for width in [0, 1, 16, 17, 127] {
                let fee = Amount::from_unit_byte(unit, vec![1; width]).unwrap();
                let mut builder =
                    TxBuilder::<Probe, DefaultPreludeTx>::standard(ty, address(1), fee.clone())
                        .unwrap();
                for k in [1, 17, 2] {
                    builder.push_action(Probe(k)).unwrap();
                }
                let tx = builder.build();
                EXTRAS.with_borrow_mut(Vec::clear);
                let expected = if ty != 3 && fee.unit() > 1 {
                    fee.unit_sub(1).unwrap()
                } else {
                    fee.clone()
                };
                assert_eq!(tx.fee_got().encode(), expected.encode());
                assert_eq!(tx.fee_pay().encode(), fee.encode());
                let calls = EXTRAS.with_borrow_mut(std::mem::take);
                assert_eq!(calls, if ty == 3 { vec![] } else { vec![1, 17] });
            }
        }
    }
}

struct Store {
    policy: chain_policy::ChainPolicy,
    raw: Ret<Option<Vec<u8>>>,
    writes: Vec<Vec<u8>>,
}
impl StateRead for Store {
    fn decode_context(&self) -> chain_policy::DecodeContext<'_> {
        self.policy.context()
    }
    fn get(&self, key: &[u8]) -> Ret<Option<Vec<u8>>> {
        assert_eq!(key, base_total_key());
        self.raw.clone()
    }
}
impl StateLayer for Store {
    fn set(&mut self, key: &[u8], v: Vec<u8>) {
        assert_eq!(key, base_total_key());
        self.writes.push(v)
    }
    fn del(&mut self, _: &[u8]) {
        panic!("unexpected deletion")
    }
}

#[test]
fn total_updates_match_typed_reads_and_never_write_on_failure() {
    let total = BaseTotal {
        contracts: base::ContractTotals {
            deploy_count: field::Uint8::from(77),
            ..Default::default()
        },
        ..Default::default()
    };
    let bytes = total.encode();
    let mut inputs = vec![
        Ok(None),
        Err(sys::Error::fault("storage unavailable")),
        Ok(Some([&bytes[..], &[8, 9]].concat())),
    ];
    inputs.extend((0..=bytes.len()).map(|n| Ok(Some(bytes[..n].to_vec()))));
    for raw in inputs {
        for fail in [false, true] {
            let mut store = Store {
                policy: chain_policy::ChainPolicy::from_bits(
                    fixtures::ADDRESS_VERSIONS,
                    chain_policy::Signer::ReservedLow32(0),
                )
                .unwrap(),
                raw: raw.clone(),
                writes: vec![],
            };
            let mut state = CoreState::wrap(&mut store);
            let update = |t: &mut BaseTotal| {
                t.tx_fee_got_total_238 = field::Uint12::from(9);
                if fail {
                    return Err(sys::Error::revert("callback failed"));
                }
                Ok(t.contracts.deploy_count.uint())
            };
            let mut expected = state.get_base_total();
            let should_call = expected.is_ok();
            let result = expected.as_mut().map_err(|e| e.clone()).and_then(update);
            let mut calls = 0;
            let actual = with_base_total(&mut state, |t| {
                calls += 1;
                update(t)
            });
            assert_eq!(calls, usize::from(should_call));
            assert_eq!(actual, result);
            if actual.is_ok() {
                assert_eq!(store.writes, [expected.unwrap().encode()]);
            } else {
                assert!(store.writes.is_empty());
            }
        }
    }
}

#[test]
fn standard_purity_preserves_saturation_and_extra9_observations() {
    for ty in 1..=3 {
        for unit in [0, 1, 2, 231, 232, 238, 255] {
            for width in [0, 1, 8, 16, 17, 127] {
                for kinds in [[1, 2, 3], [1, 17, 3], [17, 2, 17]] {
                    let fee = Amount::from_unit_byte(unit, vec![255; width]).unwrap();
                    let mut builder =
                        TxBuilder::<Probe, DefaultPreludeTx>::standard(ty, address(1), fee)
                            .unwrap();
                    for kind in kinds {
                        builder.push_action(Probe(kind)).unwrap();
                    }
                    let Transaction::Standard(tx) = builder.build() else {
                        unreachable!()
                    };
                    EXTRAS.with_borrow_mut(Vec::clear);
                    let expected = if ty == 3 {
                        tx.billing_size(&test_address_policy())
                            .and_then(|n| {
                                tx.fee()
                                    .to_unit_u128(field::UNIT_SHUO)
                                    .map(|v| (v / n as u128).min(u64::MAX as u128) as u64)
                            })
                            .unwrap_or(0)
                    } else {
                        tx.fee_purity_in(field::UNIT_SHUO, &test_address_policy())
                    };
                    let calls = EXTRAS.with_borrow_mut(std::mem::take);
                    for _ in 0..2 {
                        assert_eq!(tx.fee_purity(&test_address_policy()), expected);
                        assert_eq!(EXTRAS.with_borrow_mut(std::mem::take), calls);
                    }
                }
            }
        }
    }
}

fn test_address_policy() -> chain_policy::ChainPolicy {
    chain_policy::ChainPolicy::from_bits(35, chain_policy::Signer::ReservedLow32(0)).unwrap()
}
