//! Expectations captured before changing temporary buffers or ownership.
use base::corestate::*;
use base::state::{LayeredState, MemState, StateRead};
use base::types::{
    calculate_mrkl_prelude_modify, calculate_mrkl_prelude_update, calculate_mrklroot, BlockBuilder,
    BlockHeader, TxBuilder, TxProtocol, TxRef, TxSign,
};
use field::{
    AddrOrList, AddrOrPtr, Address, Amount, BlockHeight, BytesW4, DiamondName,
    DiamondNameListMax200, DiamondNumber, DiamondOwnedForm, Encode, Hash,
};
use protocol::{DefaultPreludeTx, TransferHacFrom};
use std::sync::Arc;

fn address(n: u8) -> Address {
    let mut bytes = [n; Address::SIZE];
    bytes[0] = 0;
    Address::from(bytes)
}

#[test]
fn transaction_address_table_keeps_order_duplicates_and_pointer_errors() {
    let main = address(7);
    let other = address(8);
    for ty in 1..=3 {
        for n in [1, 2, 32, 235] {
            let mut addresses = vec![main; n];
            if n > 1 {
                addresses[n - 1] = other;
            }
            let mut builder =
                TxBuilder::<TransferHacFrom, DefaultPreludeTx>::standard(ty, main, Amount::zhu(2))
                    .unwrap();
            builder
                .set_addrlist(AddrOrList::from_list(addresses.clone()).unwrap())
                .unwrap();
            builder
                .push_action(TransferHacFrom::new(
                    AddrOrPtr::Ptr((n - 1) as u8),
                    Amount::zhu(1),
                ))
                .unwrap();
            let tx = builder
                .finalize(
                    chain_policy::ChainPolicy::from_bits(
                        fixtures::ADDRESS_VERSIONS,
                        chain_policy::Signer::ReservedLow32(0),
                    )
                    .unwrap()
                    .context(),
                )
                .unwrap();
            let decoded = TxRef::<TransferHacFrom, DefaultPreludeTx>::decode(
                tx.bytes(),
                chain_policy::ChainPolicy::from_bits(
                    fixtures::ADDRESS_VERSIONS,
                    chain_policy::Signer::ReservedLow32(0),
                )
                .unwrap()
                .context(),
            )
            .unwrap();
            let t = decoded.tx();
            assert_eq!(t.main(), main);
            assert_eq!(t.addrs(), addresses);
            assert_eq!(
                t.req_sign(&test_address_policy()).unwrap(),
                if n == 1 {
                    vec![main]
                } else {
                    vec![main, other]
                }
            );
            assert_eq!(t.encode(), tx.bytes().as_ref());
            assert_eq!(decoded.id(), tx.id());
            assert_eq!(decoded.hash(), tx.hash());
            let mut bad = TxBuilder::from_tx_ref(&tx);
            bad.push_action(TransferHacFrom::new(
                AddrOrPtr::Ptr(n as u8),
                Amount::zhu(1),
            ))
            .unwrap();
            assert_eq!(
                bad.build()
                    .req_sign(&test_address_policy())
                    .unwrap_err()
                    .msg,
                format!("addr ptr index {n} out of range")
            );
        }
    }
}

#[test]
fn fixed_keys_match_generic_codec_and_marker_reads_and_deletes() {
    let mut layer = LayeredState::new(Arc::new(MemState::new(
        chain_policy::ChainPolicy::from_bits(
            fixtures::ADDRESS_VERSIONS,
            chain_policy::Signer::ReservedLow32(0),
        )
        .unwrap()
        .context(),
    )));
    for i in 0..=255 {
        let a = address(i);
        let name = DiamondName::from([i; 6]);
        let h = Hash::from([i; 32]);
        assert_eq!(balance_key(&a).as_slice(), numeric_state_key(0x0b, &a));
        assert_eq!(
            diamond_key(&name).as_slice(),
            numeric_state_key(0x0d, &name)
        );
        assert_eq!(
            diamond_smelt_key(&name).as_slice(),
            numeric_state_key(0x0f, &name)
        );
        assert_eq!(
            diamond_owned_key(&a).as_slice(),
            numeric_state_key(0x10, &a)
        );
        let height = BlockHeight::from(i as u64 + 1);
        let key = numeric_state_key(0x0a, &h);
        CoreState::wrap(&mut layer).tx_exist_set(&h, &height);
        assert_eq!(layer.get(&key).unwrap(), Some(height.encode()));
        assert_eq!(
            CoreStateRead::wrap(&layer).tx_exist(&h).unwrap(),
            Some(height)
        );
        CoreState::wrap(&mut layer).tx_exist_del(&h);
        assert_eq!(layer.get(&key).unwrap(), None);
    }
    for n in [0, 255, 256, 65535, 65536, DiamondNumber::MAX] {
        let num = DiamondNumber::from(n);
        assert_eq!(
            diamond_name_key(num).as_slice(),
            numeric_state_key(0x0e, &num)
        );
    }
}

fn reference_tree(mut layer: Vec<Hash>) -> (Hash, Vec<Hash>) {
    let mut siblings = Vec::new();
    while layer.len() > 1 {
        siblings.push(layer[1]);
        layer = layer
            .chunks(2)
            .map(|pair| {
                let right = pair.last().unwrap();
                Hash::from(sys::calculate_hash(
                    [pair[0].as_ref(), right.as_ref()].concat(),
                ))
            })
            .collect();
    }
    (layer.first().copied().unwrap_or_default(), siblings)
}

#[test]
fn merkle_matches_out_of_place_reference_at_layer_boundaries() {
    let data: Vec<_> = (0..=1024u32)
        .map(|n| Hash::from(sys::calculate_hash(n.to_be_bytes())))
        .collect();
    for n in [
        0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 15, 16, 17, 31, 32, 33, 63, 64, 65, 255, 256, 257, 1023,
        1024, 1025,
    ] {
        let leaves = &data[..n];
        let (root, path) = reference_tree(leaves.to_vec());
        assert_eq!(calculate_mrklroot(leaves), root, "root {n}");
        if n == 0 {
            continue;
        }
        assert_eq!(calculate_mrkl_prelude_modify(leaves), path, "path {n}");
        let mut changed = leaves.to_vec();
        changed[0] = Hash::from([0xa5; 32]);
        assert_eq!(
            calculate_mrkl_prelude_update(changed[0], &path),
            reference_tree(changed).0
        );
    }
    let mut builder =
        BlockBuilder::<TransferHacFrom, DefaultPreludeTx>::new(BlockHeader::default());
    for i in 0..17 {
        let tx = TxBuilder::standard(2, address(i), Amount::zhu(i as u64 + 1))
            .unwrap()
            .finalize(
                chain_policy::ChainPolicy::from_bits(
                    fixtures::ADDRESS_VERSIONS,
                    chain_policy::Signer::ReservedLow32(0),
                )
                .unwrap()
                .context(),
            )
            .unwrap();
        builder.push_transaction(tx).unwrap();
    }
    builder.update_mrklroot();
    let block = builder.build();
    assert_eq!(block.header.mrkl_root, reference_tree(block.tx_hashes()).0);
}

#[test]
#[should_panic(expected = "merkle prelude list is empty")]
fn prelude_path_still_requires_a_leaf() {
    calculate_mrkl_prelude_modify(&[]);
}

#[test]
fn owned_diamonds_keep_swap_order_and_error_side_effects() {
    let a = DiamondName::from(*b"WWWWWW");
    let b = DiamondName::from(*b"TTTTTT");
    let c = DiamondName::from(*b"YYYYYY");
    let d = DiamondName::from(*b"UUUUUU");
    let list = DiamondNameListMax200::from(vec![a, b, c]).unwrap();
    assert_eq!(list.form(), b"WWWWWWTTTTTTYYYYYY");
    let mut form = DiamondOwnedForm::default();
    form.push(&list).unwrap();
    form.push(&list).unwrap();
    assert_eq!(form.names.as_ref(), list.form());
    let mut partial = form.clone();
    let missing = DiamondNameListMax200::from(vec![a, d]).unwrap();
    let err = partial.drop(&missing).unwrap_err();
    assert_eq!(err.msg, "diamond names not found in owned form");
    // The current implementation restores the original length after a failed search,
    // including any tail copies already made.
    assert_eq!(partial.names.as_ref(), b"YYYYYYTTTTTTYYYYYY");
    assert_eq!(form.drop_one(&a).unwrap(), 1);
    assert_eq!(form.names.as_ref(), b"YYYYYYTTTTTT");
    form.names = BytesW4::from(vec![1]).unwrap();
    assert_eq!(
        form.drop(&list).unwrap_err().msg,
        "DiamondOwnedForm names length invalid"
    );
    assert_eq!(form.names.as_ref(), &[1]);
    form.push_one(&a).unwrap();
    assert_eq!(form.names.as_ref(), b"\x01WWWWWW");
}

fn test_address_policy() -> chain_policy::ChainPolicy {
    chain_policy::ChainPolicy::from_bits(35, chain_policy::Signer::ReservedLow32(0)).unwrap()
}
