use super::*;

#[test]
fn block_owned_codecs_retain_input_and_transaction_ranges() {
    let wire = hex_decode(fx_genesis::GENESIS_BLOCK_HEX);
    let bytes = sys::Bytes::from_vec(wire.repeat(2));
    type Ref = BlockRef<TestAction, TestPreludeTx>;
    let (first, used) = Ref::decode_owned(
        bytes.clone(),
        sys_block_hasher,
        crate::test_policy().context(),
    )
    .unwrap();
    assert_eq!(used, wire.len());
    let other = chain_policy::ChainPolicy::from_bits(35, chain_policy::Signer::Version(0)).unwrap();
    assert!(first.block().txs[0].validate_for(other.context()).is_err());
    assert!(first.block().txs[0]
        .validate_for(crate::test_policy().context())
        .is_ok());
    assert_eq!(first.bytes().as_ptr(), bytes.as_ptr());
    assert_eq!(
        first.block().txs[0].bytes().as_ptr(),
        bytes[BLOCK_INTRO_SIZE..].as_ptr()
    );
    assert!(Ref::decode_exact_owned(
        bytes.clone(),
        sys_block_hasher,
        chain_policy::ChainPolicy::from_bits(1, chain_policy::Signer::Version(0))
            .unwrap()
            .context()
    )
    .is_err());
    let second = Ref::decode_exact_owned(
        bytes.slice(used, used),
        sys_block_hasher,
        chain_policy::ChainPolicy::from_bits(1, chain_policy::Signer::Version(0))
            .unwrap()
            .context(),
    )
    .unwrap();
    assert_eq!(second.bytes().as_ptr(), bytes[used..].as_ptr());
    assert_eq!(second.hash(), first.hash());
    assert!(Ref::decode_owned(
        bytes.slice(0, used - 1),
        sys_block_hasher,
        crate::test_policy().context()
    )
    .is_err());
}

/// Genesis block fixture: intro fields, coinbase prelude decode, intro
/// re-encode identity, and the single-leaf merkle root over the
/// coinbase `hash()`. The block hash itself is x16rs on mainnet
/// (out of this wave's scope per the orchestrator note), so only the
/// hasher-delegation fact is asserted (via the injected test hasher).
#[test]
fn genesis_block_intro_coinbase_and_merkle_leaf() {
    let block_bytes = hex_decode(fx_genesis::GENESIS_BLOCK_HEX);
    assert_eq!(block_bytes.len(), 131);

    // Intro-only decode matches the sliced consts.
    let intro = hex_decode(fx_genesis::GENESIS_INTRO_HEX);
    let header = BlockHeader::decode_intro(&intro).expect("intro decode");
    assert_eq!(header.version, 1);
    assert_eq!(header.height, fx_genesis::GENESIS_HEIGHT);
    assert_eq!(header.timestamp.value(), fx_genesis::GENESIS_TIMESTAMP);
    assert_eq!(header.prev_hash, Hash::default());
    assert_eq!(
        hex_encode(header.mrkl_root.as_ref()),
        fx_genesis::GENESIS_MRKL_ROOT_HEX
    );
    assert_eq!(header.tx_count, 1);
    assert_eq!(header.nonce, fx_genesis::GENESIS_NONCE);
    assert_eq!(header.difficulty, fx_genesis::GENESIS_DIFFICULTY);
    assert_eq!(header.witness_stage, fx_genesis::GENESIS_WITNESS_STAGE);
    // Re-encode intro == original bytes (spec 7.3 invariant).
    assert_eq!(
        hex_encode(&header.encode_intro()),
        fx_genesis::GENESIS_INTRO_HEX
    );

    // Full block prefix decode (self-delimiting tx after the intro).
    let (block, used) = decode_block_prefix::<TestAction, TestPreludeTx>(
        &block_bytes,
        crate::test_policy().context(),
    )
    .expect("genesis decode");
    assert_eq!(used, block_bytes.len());
    assert_eq!(block.header, header);
    assert_eq!(block.txs.len(), 1);

    // The coinbase decodes as the Prelude variant with the genesis
    // reward address / 1 HAC reward / message, exist flag clear.
    let cb = &block.txs[0];
    assert_eq!(
        hex_encode(cb.bytes().as_ref()),
        fx_genesis::GENESIS_COINBASE_TX_HEX
    );
    match cb.tx() {
        Transaction::Prelude(p) => {
            assert_eq!(p, &TestPreludeTx::genesis_fixture());
            assert_eq!(p.ty(), TX_TYPE_PRELUDE);
            assert!(p.is_block_prelude());
            assert_eq!(p.mempool_policy(), MempoolPolicy::Forbidden);
            assert_eq!(
                hex_encode(p.block_reward().expect("reward").encode().as_slice()),
                fx_genesis::GENESIS_COINBASE_REWARD_HEX
            );
            let msg = p.block_message().expect("message");
            assert_eq!(
                msg.as_bytes(),
                fx_genesis::GENESIS_COINBASE_MESSAGE.as_bytes()
            );
            assert!(
                p.verify_signature(&crate::test_policy()).is_err(),
                "prelude has no signature"
            );
        }
        Transaction::Standard(_) => panic!("genesis coinbase must decode as Prelude"),
    }

    // Prelude hash mirror: hash() == id() == sha3(full encode).
    assert_eq!(cb.id(), cb.hash());
    assert_eq!(
        hex_encode(cb.hash().as_ref()),
        hex_encode(&sys::calculate_hash(cb.bytes().as_ref()))
    );

    // Single-leaf merkle root equals the genesis mrkl-root const.
    assert_eq!(
        calculate_mrklroot(&[cb.hash()]),
        Hash::from(fixed_arr::<32>(&hex_decode(
            fx_genesis::GENESIS_MRKL_ROOT_HEX
        )))
    );

    // Genesis block hash: the mainnet value needs x16rs (not ported in
    // this wave). With the injected TEST hasher the pkg hash is exactly
    // hasher(height, intro) — the delegation fact, not the PoW value.
    let gref = BlockRef::<TestAction, TestPreludeTx>::decode_exact(
        &block_bytes,
        sys_block_hasher,
        chain_policy::ChainPolicy::from_bits(1, chain_policy::Signer::Version(0))
            .unwrap()
            .context(),
    )
    .expect("genesis block ref");
    assert_eq!(
        gref.hash(),
        sys_block_hasher(fx_genesis::GENESIS_HEIGHT, &header.encode_intro())
    );
    // Sealed bytes == intro || tx bytes (spec 9.2 invariant).
    let mut expect_bytes = header.encode_intro().to_vec();
    expect_bytes.extend_from_slice(cb.bytes().as_ref());
    assert_eq!(gref.bytes().as_ref(), &expect_bytes[..]);
}

/// Batch decode: genesis + a synthetic height-1 block split correctly
/// by the consumed length; single-block decode rejects trailing bytes;
/// version != 1 is rejected; the builder assembles bytes once and the
/// block hash delegates to the injected hasher; the intro width checks
/// make a re-encoded intro equal the read bytes.
#[test]
fn block_batch_prefix_decode_exact_and_version_rules() {
    let genesis = hex_decode(fx_genesis::GENESIS_BLOCK_HEX);
    let intro = hex_decode(fx_genesis::GENESIS_INTRO_HEX);

    // Synthetic height-1 block with one signed type-2 tx (real keys).
    let acc = Account::create_by_secret_key_value([7u8; 32]).unwrap();
    let main = Address::from(*acc.address());
    let mut tb = TxBuilder::<TestAction, TestPreludeTx>::standard_by(
        TX_TYPE_2,
        main,
        Amount::mei(1),
        1_755_223_765,
    )
    .unwrap();
    tb.push_action(TestAction::Transfer(TransferToAction::new(
        main,
        Amount::mei(1),
    )))
    .unwrap();
    tb.fill_sign_account(&acc, &crate::test_policy()).unwrap();
    let txref = tb.finalize(crate::test_policy().context()).unwrap();
    let mut bb = BlockBuilder::new(BlockHeader {
        height: 1,
        prev_hash: Hash::from(sys::calculate_hash(&genesis[..89])),
        timestamp: field::Timestamp::from(1_755_223_770),
        ..BlockHeader::default()
    });
    bb.push_transaction(txref).expect("push tx");
    bb.update_mrklroot();
    let second = bb
        .finalize(sys_block_hasher, crate::test_policy().context())
        .unwrap();

    // Sealed bytes = intro || tx bytes (assembled once, spec 9.1), and
    // the header tx count stays in sync with the pushed transactions.
    let mut expect = second.block().header.encode_intro().to_vec();
    expect.extend_from_slice(&second.bytes().as_ref()[89..]);
    assert_eq!(second.bytes().as_ref(), &expect[..]);
    assert_eq!(second.block().header.tx_count, 1);
    // The pkg hash delegates: hasher(height, intro).
    assert_eq!(
        second.hash(),
        sys_block_hasher(1, &second.block().header.encode_intro())
    );

    // Batch: prefix decode splits exactly at the genesis boundary.
    let mut batch = genesis.clone();
    batch.extend_from_slice(second.bytes().as_ref());
    let (g1, used) =
        decode_block_prefix::<TestAction, TestPreludeTx>(&batch, crate::test_policy().context())
            .expect("batch block 1");
    assert_eq!(used, genesis.len(), "prefix consumed the whole first block");
    assert_eq!(g1.txs.len(), 1);
    // The genesis tx bytes are sub-ranges of the block's own buffer.
    assert_eq!(
        hex_encode(g1.txs[0].bytes().as_ref()),
        fx_genesis::GENESIS_COINBASE_TX_HEX
    );

    let (b2, used2) = decode_block_prefix::<TestAction, TestPreludeTx>(
        &batch[used..],
        crate::test_policy().context(),
    )
    .expect("batch block 2");
    assert_eq!(used + used2, batch.len(), "batch fully consumed");
    assert_eq!(b2.header.height, 1);
    assert_eq!(b2.txs.len(), 1);
    assert_eq!(b2.txs[0].id(), second.block().txs[0].id());

    // Single-block decode rejects trailing bytes (whole batch input) ...
    assert!(
        BlockRef::<TestAction, TestPreludeTx>::decode_exact(
            &batch,
            sys_block_hasher,
            chain_policy::ChainPolicy::from_bits(1, chain_policy::Signer::Version(0))
                .unwrap()
                .context()
        )
        .is_err(),
        "trailing bytes after one block must fail"
    );
    // ... but each block alone decodes exactly.
    BlockRef::<TestAction, TestPreludeTx>::decode_exact(
        &genesis,
        sys_block_hasher,
        chain_policy::ChainPolicy::from_bits(1, chain_policy::Signer::Version(0))
            .unwrap()
            .context(),
    )
    .expect("genesis exact");
    let b2ref = BlockRef::<TestAction, TestPreludeTx>::decode_exact(
        &batch[used..],
        sys_block_hasher,
        chain_policy::ChainPolicy::from_bits(1, chain_policy::Signer::Version(0))
            .unwrap()
            .context(),
    )
    .expect("second exact");
    assert_eq!(b2ref.bytes().as_ref(), &batch[used..]);

    // version != 1 rejected at the intro read.
    let mut bad = genesis.clone();
    bad[0] = 2;
    assert!(
        decode_block_prefix::<TestAction, TestPreludeTx>(&bad, crate::test_policy().context())
            .is_err()
    );
    assert!(BlockRef::<TestAction, TestPreludeTx>::decode_exact(
        &bad,
        sys_block_hasher,
        chain_policy::ChainPolicy::from_bits(1, chain_policy::Signer::Version(0))
            .unwrap()
            .context()
    )
    .is_err());

    // Intro width checks: truncated / overlong intros are rejected, and
    // ANY 89-byte version-1 intro round-trips byte-identically (nonce,
    // difficulty and witness_stage are opaque fields, spec 7.3).
    assert!(BlockHeader::decode_intro(&intro[..88]).is_err());
    let mut over = intro.clone();
    over.push(0);
    assert!(BlockHeader::decode_intro(&over).is_err());
    let mut patched = intro.clone();
    patched[80] = 0xAB; // inside the nonce field
    patched[88] = 0x07; // witness stage byte 2
    let back = BlockHeader::decode_intro(&patched).unwrap();
    assert_eq!(back.encode_intro().to_vec(), patched);
}

/// Merkle math (spec 7.4): empty = zero, single = identity, pairwise
/// merge with odd self-merge, and the prelude modify/update helpers
/// equal a full recompute after a coinbase change (2..5 leaves).
#[test]
fn merkle_pairwise_odd_empty_and_prelude_helpers() {
    let leaf = |i: u8| Hash::from(sys::calculate_hash([i]));
    let merge = |l: &Hash, r: &Hash| {
        let mut pair = Vec::with_capacity(64);
        pair.extend_from_slice(l.as_ref());
        pair.extend_from_slice(r.as_ref());
        Hash::from(sys::calculate_hash(pair))
    };

    // Empty list is the zero hash; a single leaf is its own root.
    assert_eq!(calculate_mrklroot(&[]), Hash::default());
    let l0 = leaf(0);
    assert_eq!(calculate_mrklroot(&[l0]), l0);

    // Odd count: the last leaf merges with itself.
    let (a, b, c) = (leaf(1), leaf(2), leaf(3));
    let layer = [merge(&a, &b), merge(&c, &c)];
    assert_eq!(calculate_mrklroot(&[a, b, c]), merge(&layer[0], &layer[1]));

    // Even count: plain pairwise.
    let (d, e, f, g) = (leaf(4), leaf(5), leaf(6), leaf(7));
    let layer = [merge(&d, &e), merge(&f, &g)];
    assert_eq!(
        calculate_mrklroot(&[d, e, f, g]),
        merge(&layer[0], &layer[1])
    );

    // Prelude helpers: update(new_cb, modify(old)) == root of the list
    // with leaf 0 replaced (old codec/block.rs:303-331 port).
    for n in [2usize, 3, 4, 5] {
        let leaves: Vec<Hash> = (0..n as u8).map(leaf).collect();
        let new_cb = leaf(200);
        let modified = calculate_mrkl_prelude_modify(&leaves);
        let updated = calculate_mrkl_prelude_update(new_cb, &modified);
        let mut rebuilt = vec![new_cb];
        rebuilt.extend_from_slice(&leaves[1..]);
        assert_eq!(updated, calculate_mrklroot(&rebuilt), "n = {}", n);
    }
    // A single-leaf block has no modify entries.
    assert!(calculate_mrkl_prelude_modify(&[l0]).is_empty());
}
