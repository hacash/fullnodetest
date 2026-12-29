use super::ascii::{
    ASCII_CLASS_ALNUM, ASCII_CLASS_IDENT, ASCII_ERR_HEX_ODD, ASCII_ERR_INVALID_CHAR, ASCII_ERR_OK,
    ASCII_ERR_SPACE_CAP, TXT_FLAG_TO_LOWER, TXT_FLAG_TRIM_ASCII_WS,
};
use super::crypto::keccak256_digest;
use super::decimal::{DEC_FLAG_SUFFIX_CASE_INSENSITIVE, DEC_UNIT_K1E3, DEC_UNIT_M1E6};
use super::flat_kv::{KV_FLAG_ALLOW_INNER_WS, KV_FLAG_ALLOW_OUTER_WS, KV_FLAG_QUOTED_VALUE};
use crate::native::{call_ntfunc, call_ntfunc_packed, packed};
use vmwire::rt::{CompoItem, ItrErrCode, NativeFnEnv, NativeFunc, SpaceCap, Value, VmrtRes};

#[test]
fn exact_argument_errors_preserve_native_diagnostics() {
    use super::arguments::decode_exact;
    use field::Uint2;

    let trailing = decode_exact::<Uint2>(&[0, 42, 7], "sample").unwrap_err();
    assert_eq!(trailing.0, ItrErrCode::NativeFuncError);
    assert_eq!(
        trailing.1,
        "call sample parse length mismatch: used 2, total 3"
    );
    let truncated = decode_exact::<Uint2>(&[0], "sample").unwrap_err();
    assert_eq!(truncated.0, ItrErrCode::NativeFuncError);
    assert_eq!(truncated.1, "buffer too short for Uint2");
}

fn call_concat(cty: NativeFunc, buf: &[u8]) -> VmrtRes<(Value, i64)> {
    let cap = SpaceCap::new(0);
    call_ntfunc(
        NativeFnEnv::new(&cap, &crate::test_address_policy()),
        cty as u8,
        buf,
    )
}

fn call_packed(cty: NativeFunc, argv: Value) -> VmrtRes<(Value, i64)> {
    let cap = SpaceCap::new(0);
    call_ntfunc_packed(
        NativeFnEnv::new(&cap, &crate::test_address_policy()),
        cty as u8,
        argv,
    )
}

fn call_packed_args(cty: NativeFunc, args: Vec<Value>) -> VmrtRes<(Value, i64)> {
    call_packed(cty, packed(args))
}

fn list(items: Vec<Value>) -> Value {
    Value::Compo(CompoItem::from_list(items).unwrap())
}

fn hex(bytes: &[u8]) -> String {
    sys::ToHex::to_hex(bytes)
}

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}

#[test]
fn keccak_and_blake2_digest_vectors() {
    let (keccak, gas) = call_concat(NativeFunc::keccak256, b"abc").unwrap();
    assert_eq!(
        hex(&keccak.extract_bytes().unwrap()),
        "4e03657aea45a94fc7d47ba826c8d667c0d1e6e33a64a036ec44f58fa12d6c45"
    );
    assert_eq!(gas, NativeFunc::keccak256.gas_of());

    let (b2s, _) = call_concat(NativeFunc::blake2s256, b"abc").unwrap();
    assert_eq!(
        hex(&b2s.extract_bytes().unwrap()),
        "508c5e8c327c14e2e1a72ba34eeb452f37458b209ed63a294d999b4c86675982"
    );

    let (b2b, _) = call_concat(NativeFunc::blake2b256, b"abc").unwrap();
    assert_eq!(
        hex(&b2b.extract_bytes().unwrap()),
        "bddd813c634239723171ef3fee98579b94964e3bb1cb3e427262c8c068d52319"
    );
}

#[test]
fn merkle_multi_root_keccak_reference_vectors() {
    let leaves: [[u8; 32]; 3] =
        std::array::from_fn(|n| std::array::from_fn(|i| (i * 3 + n * 11 + 1) as u8));
    let proof: [[u8; 32]; 2] =
        std::array::from_fn(|n| std::array::from_fn(|i| (i * 5 + n * 19 + 7) as u8));
    let mut leaves_flat = Vec::new();
    for node in &leaves {
        leaves_flat.extend_from_slice(node);
    }
    let mut proof_flat = Vec::new();
    for node in &proof {
        proof_flat.extend_from_slice(node);
    }
    let (got, gas) = call_packed_args(
        NativeFunc::merkle_multi_root,
        vec![
            Value::U8(1),
            Value::Bytes(leaves_flat),
            Value::Bytes(proof_flat),
            Value::Bytes(vec![0b0000_1001]),
        ],
    )
    .unwrap();
    assert_eq!(
        hex(&got.extract_bytes().unwrap()),
        "d2a8325bf33e3750974057d4a555498bcc4e18907659224f4f0d26844a5abc7f"
    );
    assert_eq!(gas, 16 + 4 * 20);
}

#[test]
fn merkle_root_keccak_orders_pairs_by_path() {
    let leaf = [0u8; 32];
    let sibling = [1u8; 32];
    let (left_first, _) = call_packed_args(
        NativeFunc::merkle_root,
        vec![
            Value::U8(1),
            Value::U8(0),
            Value::Bytes(leaf.to_vec()),
            Value::Bytes(sibling.to_vec()),
            Value::U64(0),
        ],
    )
    .unwrap();
    let (right_first, gas) = call_packed_args(
        NativeFunc::merkle_root,
        vec![
            Value::U8(1),
            Value::U8(0),
            Value::Bytes(leaf.to_vec()),
            Value::Bytes(sibling.to_vec()),
            Value::U64(1),
        ],
    )
    .unwrap();
    let mut ordered = Vec::new();
    ordered.extend_from_slice(&leaf);
    ordered.extend_from_slice(&sibling);
    assert_eq!(
        left_first,
        Value::Bytes(keccak256_digest(&ordered).extract_bytes().unwrap())
    );
    assert_ne!(left_first, right_first);
    assert_eq!(gas, 16 + 20);
}

#[test]
fn p256_verify_accepts_high_s_vector_and_rejects_bad_lengths() {
    let input = unhex(concat!(
        "bb5a52f42f9c9261ed4361f59422a1e30036e7c32b270c8807a419feca605023",
        "2ba3a8be6b94d5ec80a6d9d1190a436effe50d85a1eee859b8cc6af9bd5c2e18",
        "4cd60b855d442f5b3c7b11eb6c4e0ae7525fe710fab9aa7c77a67f79e6fadd7",
        "62927b10512bae3eddcfe467828128bad2903269919f7086069c8c4df6c73283",
        "8c7787964eaac00e5921fb1498a60f4606766b3d9685001558d1a974e7341513e"
    ));
    let args = vec![
        Value::Bytes(input[..32].to_vec()),
        Value::Bytes(input[32..96].to_vec()),
        Value::Bytes(input[96..].to_vec()),
    ];
    let (ok, gas) = call_packed_args(NativeFunc::p256_verify, args.clone()).unwrap();
    assert_eq!(ok, Value::Bool(true));
    assert_eq!(gas, 40);
    let bad = call_packed_args(
        NativeFunc::p256_verify,
        vec![Value::Bytes(vec![0; 31]), args[1].clone(), args[2].clone()],
    )
    .unwrap_err();
    assert_eq!(bad.0, ItrErrCode::NativeFuncError);
    assert!(bad.1.contains("p256_verify digest must be 32 bytes"));
}

#[test]
fn patches_encodes_pause_insert_and_rejects_bad_shapes() {
    let (got, gas) = call_packed(
        NativeFunc::patches,
        list(vec![Value::U8(0), Value::U8(1), Value::U8(1)]),
    )
    .unwrap();
    assert_eq!(gas, 16);
    let mut expect = vec![1u8];
    expect.extend_from_slice(&0u16.to_be_bytes());
    expect.extend_from_slice(&1u16.to_be_bytes());
    expect.extend_from_slice(&1u16.to_be_bytes());
    expect.push(1);
    assert_eq!(got, Value::Bytes(expect));

    let (got, _) = call_packed(
        NativeFunc::patches,
        list(vec![
            Value::U8(0),
            Value::U8(0),
            Value::U64(0x0102_0304_0506_0708),
        ]),
    )
    .unwrap();
    let Value::Bytes(buf) = got else {
        panic!("expected bytes");
    };
    assert_eq!(&buf[7..], &[1, 2, 3, 4, 5, 6, 7, 8]);

    for bad in [
        list(vec![]),
        list(vec![
            Value::U8(0),
            Value::U8(0),
            Value::Bytes(vec![]),
            Value::U8(0),
        ]),
        list(vec![
            Value::U8(0),
            Value::U8(0),
            Value::Bytes(vec![]),
            Value::U8(0),
            Value::U8(0),
            Value::Bytes(vec![]),
        ]),
        Value::U8(1),
    ] {
        assert!(call_packed(NativeFunc::patches, bad).is_err());
    }
}

fn tuple_items(v: Value) -> Vec<Value> {
    let Value::Tuple(tp) = v else {
        panic!("must be tuple");
    };
    tp.to_vec()
}

#[test]
fn ascii_validate_transform_u128_hex_and_base58() {
    let (v, gas) = call_packed_args(
        NativeFunc::ascii_validate_transform,
        vec![
            Value::U8(ASCII_CLASS_IDENT),
            Value::U8(TXT_FLAG_TRIM_ASCII_WS | TXT_FLAG_TO_LOWER),
            Value::Bytes(b"  AbC_9  ".to_vec()),
        ],
    )
    .unwrap();
    assert_eq!(gas, 24);
    let res = tuple_items(v);
    assert_eq!(res[0], Value::U16(ASCII_ERR_OK));
    assert_eq!(res[1], Value::Bytes(b"abc_9".to_vec()));

    let (v, _) = call_packed_args(
        NativeFunc::ascii_u128_dec_unit,
        vec![
            Value::U8(DEC_UNIT_K1E3 | DEC_UNIT_M1E6),
            Value::U8(DEC_FLAG_SUFFIX_CASE_INSENSITIVE),
            Value::Bytes(b"21K".to_vec()),
        ],
    )
    .unwrap();
    let res = tuple_items(v);
    assert_eq!(res[0], Value::U16(ASCII_ERR_OK));
    assert_eq!(res[1], Value::U128(21_000));

    let (v, _) = call_concat(NativeFunc::ascii_hex_lower, b"AB12ef").unwrap();
    let res = tuple_items(v);
    assert_eq!(res[0], Value::U16(ASCII_ERR_OK));
    assert_eq!(res[1], Value::Bytes(b"ab12ef".to_vec()));
    let (v, _) = call_concat(NativeFunc::ascii_hex_lower, b"ABC").unwrap();
    assert_eq!(tuple_items(v)[0], Value::U16(ASCII_ERR_HEX_ODD));

    let (v, _) = call_concat(NativeFunc::ascii_base58_validate_or_echo, b"123ABCxyz").unwrap();
    let res = tuple_items(v);
    assert_eq!(res[0], Value::U16(ASCII_ERR_OK));
    assert_eq!(res[1], Value::Bytes(b"123ABCxyz".to_vec()));
    let (v, _) = call_concat(NativeFunc::ascii_base58_validate_or_echo, b"10OIl").unwrap();
    assert_eq!(tuple_items(v)[0], Value::U16(ASCII_ERR_INVALID_CHAR));
}

#[test]
fn ascii_parse_flat_kv_builds_map_and_quotes_values() {
    let flags = KV_FLAG_ALLOW_OUTER_WS | KV_FLAG_ALLOW_INNER_WS | KV_FLAG_QUOTED_VALUE;
    let (v, gas) = call_packed_args(
        NativeFunc::ascii_parse_flat_kv,
        vec![
            Value::U8(b'{'),
            Value::U8(b';'),
            Value::U8(b','),
            Value::U8(b'}'),
            Value::U8(ASCII_CLASS_ALNUM),
            Value::U8(ASCII_CLASS_ALNUM),
            Value::U8(flags),
            Value::Bytes(br#"{x;"a,b",y;z}"#.to_vec()),
        ],
    )
    .unwrap();
    assert_eq!(gas, 40);
    let res = tuple_items(v);
    assert_eq!(res[0], Value::U16(ASCII_ERR_OK));
    let Value::Compo(map) = &res[1] else {
        panic!("must be map");
    };
    map.with_map(|m| {
        assert_eq!(m.get(b"x".as_slice()), Some(&Value::Bytes(b"a,b".to_vec())));
        assert_eq!(m.get(b"y".as_slice()), Some(&Value::Bytes(b"z".to_vec())));
        Ok(())
    })
    .unwrap();

    let bad = call_packed_args(
        NativeFunc::ascii_parse_flat_kv,
        vec![
            Value::U8(b'{'),
            Value::U8(b'_'),
            Value::U8(b','),
            Value::U8(b'}'),
            Value::U8(ASCII_CLASS_IDENT),
            Value::U8(ASCII_CLASS_IDENT),
            Value::U8(0),
            Value::Bytes(b"{a_b}".to_vec()),
        ],
    )
    .unwrap_err();
    assert_eq!(bad.0, ItrErrCode::NativeFuncError);

    let mut cap = SpaceCap::new(1);
    cap.value_size = 2;
    let (err, _) = call_ntfunc_packed(
        NativeFnEnv::new(&cap, &crate::test_address_policy()),
        NativeFunc::ascii_parse_flat_kv as u8,
        packed(vec![
            Value::U8(b'{'),
            Value::U8(b';'),
            Value::U8(b','),
            Value::U8(b'}'),
            Value::U8(ASCII_CLASS_ALNUM),
            Value::U8(ASCII_CLASS_ALNUM),
            Value::U8(KV_FLAG_ALLOW_OUTER_WS | KV_FLAG_ALLOW_INNER_WS),
            Value::Bytes(b"{abc;d}".to_vec()),
        ]),
    )
    .unwrap();
    assert_eq!(tuple_items(err)[0], Value::U16(ASCII_ERR_SPACE_CAP));
}

#[test]
fn bitmap_find_scans_half_open_ranges_and_charges_for_touched_bytes() {
    let search = |start, end, target, reverse| {
        call_packed_args(
            NativeFunc::bitmap_find,
            vec![
                Value::Bytes(vec![0x81, 0x01]),
                Value::U64(start),
                Value::U64(end),
                Value::U8(target),
                Value::Bool(reverse),
            ],
        )
    };
    for (start, end, target, reverse, expected, touched) in [
        (1, 9, 1, false, Some(7), 2),
        (1, 9, 1, true, Some(8), 2),
        (7, 9, 0, false, None, 2),
        (0, 8, 0, true, Some(6), 1),
        (0, 1, 1, false, Some(0), 1),
        (16, 16, 1, true, None, 0),
    ] {
        let (result, gas) = search(start, end, target, reverse).unwrap();
        let Value::Tuple(result) = result else {
            panic!("expected (found, index)")
        };
        assert!(
            matches!(result.as_slice(), [Value::Bool(found), Value::U64(index)]
            if *found == expected.is_some() && *index == expected.unwrap_or(0))
        );
        assert_eq!(gas, NativeFunc::bitmap_find.gas_of() + touched * 2);
    }
    for (start, end, target) in [(0, 17, 1), (2, 1, 1), (0, 1, 2)] {
        assert_eq!(
            search(start, end, target, false).unwrap_err().0,
            ItrErrCode::NativeFuncError
        );
    }
}

#[test]
fn address_predicates_use_the_invoking_chain() {
    use field::Address;
    let cap = SpaceCap::new(0);
    for (account, contract, script) in [(7, 8, 9), (9, 7, 8)] {
        let policy = hvm_address::VmPolicy::bind_versions(
            chain_policy::ChainPolicy::from_bits(
                0x780,
                chain_policy::Signer::ReservedLow32(account),
            )
            .unwrap(),
            contract,
            script,
        )
        .unwrap();
        for (func, version) in [
            (NativeFunc::is_privkey, account),
            (NativeFunc::is_contract, contract),
            (NativeFunc::is_scriptmh, script),
        ] {
            for v in 7..=10 {
                let arg = Value::Address(Address::from([v; 21]));
                let (result, _) =
                    call_ntfunc_packed(NativeFnEnv::new(&cap, &policy), func as u8, arg).unwrap();
                assert_eq!(result, Value::Bool(v == version));
            }
        }
    }
}
