#![cfg(feature = "execute")]
use base::context::TestContext;
use field::{Encode, Uint1, Uint2};
use hvm::envfunc::*;
use vmwire::envfunc::*;

#[test]
fn sibling_syscalls_happy_and_error_paths() {
    let mut ctx = TestContext::new(test_address_policy());
    ctx.env.height = 1;
    ctx.env.tx.ty = 3;
    ctx.messages = Some(vec![b"hello".to_vec(), b"world".to_vec()]);
    ctx.blobs = Some(vec![vec![0xAA, 0xBB, 0xCC, 0xDD]]);

    {
        let out = tx_message(
            &TxMessage {
                idx: Uint1::from(1u8),
            },
            &mut ctx,
        )
        .unwrap();
        assert_eq!(out.ret, b"world");
        let e = tx_message(
            &TxMessage {
                idx: Uint1::from(2u8),
            },
            &mut ctx,
        )
        .unwrap_err();
        assert_eq!(e.msg, "transaction message index 2 out of range");

        // …and refused with two.
        let e = tx_message_single(&TxMessageSingle {}, &mut ctx).unwrap_err();
        assert_eq!(e.msg, "transaction must contain exactly one message");

        // TxBlob byte range (inclusive start, exclusive end) + bounds.
        let out = tx_blob(
            &TxBlob {
                idx: Uint1::from(0u8),
                start: Uint2::from(1u16),
                end: Uint2::from(3u16),
            },
            &mut ctx,
        )
        .unwrap();
        assert_eq!(out.ret, vec![0xBB, 0xCC]);
        let e = tx_blob(
            &TxBlob {
                idx: Uint1::from(0u8),
                start: Uint2::from(2u16),
                end: Uint2::from(9u16),
            },
            &mut ctx,
        )
        .unwrap_err();
        assert_eq!(e.msg, "blob range [2..9] out of range for size 4");

        // TxBlobSize u16 BE.
        let out = tx_blob_size(
            &TxBlobSize {
                idx: Uint1::from(0u8),
            },
            &mut ctx,
        )
        .unwrap();
        assert_eq!(out.ret, 4u16.to_be_bytes().to_vec());

        // TxMessageNum / TxBlobNum u8 counts.
        let out = tx_message_num(&TxMessageNum {}, &mut ctx).unwrap();
        assert_eq!(out.ret, vec![2u8]);
        let out = tx_blob_num(&TxBlobNum {}, &mut ctx).unwrap();
        assert_eq!(out.ret, vec![1u8]);
    }
    ctx.messages = Some(vec![b"solo".to_vec()]);
    let out = tx_message_single(&TxMessageSingle {}, &mut ctx).unwrap();
    assert_eq!(out.ret, b"solo");

    ctx.messages = None;
    ctx.blobs = None;
    let e = tx_message(
        &TxMessage {
            idx: Uint1::from(0u8),
        },
        &mut ctx,
    )
    .unwrap_err();
    assert_eq!(
        e.msg,
        "message/blob syscalls need the sibling adapter of the execution session"
    );
}

#[test]
fn env_height_host_preserves_wire_cost_and_height() {
    let mut ctx = TestContext::new(test_address_policy());
    ctx.env.height = 1;
    ctx.env.tx.ty = 3;
    let a = EnvHeight {};
    let out = base::action_runtime::host(&mut ctx, &a, env_height).unwrap();
    assert_eq!(out.ret, 1u64.to_be_bytes());
    let out = env_height(&a, &mut ctx).unwrap();
    assert_eq!(out.ret, 1u64.to_be_bytes());
    assert_eq!(out.gas as usize, a.size());
}

fn test_address_policy() -> chain_policy::ChainPolicy {
    hvm_address::VmPolicy::bind_versions(
        chain_policy::ChainPolicy::from_bits(35, chain_policy::Signer::ReservedLow32(0)).unwrap(),
        1,
        5,
    )
    .unwrap()
}
