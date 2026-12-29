use super::*;
use base::ActionConf as _;
use field::{AddrOrPtr, DiamondNameListMax200, Fold64};
use field::{AssetAmt, Decode};

fn sample_sign() -> Sign {
    Sign {
        publickey: field::Fixed::from([0x02u8; 33]),
        signature: field::Fixed::from([0xabu8; 64]),
    }
}

fn zhu_pay(v: u64) -> TexCell {
    TexCell::ZhuPay {
        haczhu: Fold64::from(v).unwrap(),
    }
}

fn exec_action() -> TexCellExecute {
    TexCellExecute {
        addr: Address::default(),
        cells: ListW1::from(vec![zhu_pay(1)]).unwrap(),
        sign: sample_sign(),
    }
}

fn repeat(times: u16, cells: Vec<TexCell>) -> TexCellRepeat {
    TexCellRepeat {
        times: Uint2::from(times),
        addr: Address::default(),
        cells: ListW1::from(cells).unwrap(),
        sign: sample_sign(),
    }
}

/// Wire roundtrips keep the kind prefix, the maker-byte layout
/// (`times` is an operator prefix before the maker bytes) and the
/// signature trailer (old tests).
#[test]
fn tex_wire_roundtrips() {
    let action = exec_action();
    assert_eq!(TexCellExecute::KIND, 22);
    assert_eq!(action.size(), action.encode().len());
    let wire = action.encode();
    let (decoded, used) = TexCellExecute::decode(&wire, crate::test_policy().context()).unwrap();
    assert_eq!(used, wire.len());
    assert_eq!(decoded.encode(), wire);
    assert_eq!(TexCellExecute::SCOPE, ActScope::TOP);
    assert_eq!(TexCellExecute::MIN_TX_TYPE, 3);

    let rep = repeat(100, vec![zhu_pay(1), zhu_pay(2)]);
    assert_eq!(TexCellRepeat::KIND, 23);
    let wire = rep.encode();
    assert_eq!(wire[0], 0);
    assert_eq!(wire[1], 23);
    assert_eq!(&wire[2..4], &[0, 100]);
    let (decoded, used) = TexCellRepeat::decode(&wire, crate::test_policy().context()).unwrap();
    assert_eq!(used, wire.len());
    assert_eq!(decoded.encode(), wire);
}

/// Directed diamond/asset cells carry the endpoint before the payload
/// (encode, size and tx hash must include it).
#[test]
fn directed_dia_and_asset_cells_roundtrip_with_endpoint() {
    let diamond = DiamondNameListMax200::from_readable("WTYUIA").unwrap();
    let asset = field::AssetAmt {
        serial: Fold64::from(77).unwrap(),
        amount: Fold64::from(5).unwrap(),
    };
    let cases = vec![
        TexCell::DirectedDiaPay {
            to: AddrOrPtr::from_ptr(0),
            diamonds: diamond.clone(),
        },
        TexCell::DirectedDiaGet {
            from: AddrOrPtr::from_ptr(1),
            diamonds: diamond.clone(),
        },
        TexCell::DirectedAssetPay {
            to: AddrOrPtr::from_ptr(2),
            asset: asset.clone(),
        },
        TexCell::DirectedAssetGet {
            from: AddrOrPtr::Addr(Address::from([0u8; 21])),
            asset: asset.clone(),
        },
    ];
    for cell in cases {
        let wire = cell.encode();
        assert_eq!(wire.len(), cell.size(), "size mismatch for {cell:?}");
        assert_eq!(wire[0], cell.cell_id());
        let (decoded, used) = TexCell::decode(&wire, crate::test_policy().context()).unwrap();
        assert_eq!(used, wire.len());
        assert_eq!(decoded.cell_id(), cell.cell_id());
        assert_eq!(decoded.encode(), wire);
    }
    let ptr0 = TexCell::DirectedDiaPay {
        to: AddrOrPtr::from_ptr(0),
        diamonds: DiamondNameListMax200::from_readable("WTYUIA").unwrap(),
    }
    .encode();
    assert_eq!(ptr0[0], 33);
    assert_eq!(ptr0[1], 0x14, "Ptr(0) is marker base 20 + index 0");
}

/// Decode-level repeat rules: times 0/1 refused, named diamonds
/// refused, Uint2-range times decode (the ceilings are runtime).
#[test]
fn repeat_decode_rules() {
    let wire = repeat(0, vec![zhu_pay(1)]).encode();
    let e = TexCellRepeat::decode(&wire, crate::test_policy().context()).unwrap_err();
    assert!(e.msg.contains("must be at least 2"), "{e}");
    let wire = repeat(1, vec![zhu_pay(1)]).encode();
    assert!(TexCellRepeat::decode(&wire, crate::test_policy().context()).is_err());
    for times in [2u16, 200, 201, 65_535] {
        let wire = repeat(times, vec![zhu_pay(1)]).encode();
        let (decoded, used) = TexCellRepeat::decode(&wire, crate::test_policy().context()).unwrap();
        assert_eq!(used, wire.len());
        assert_eq!(decoded.times_count(), times);
    }
    // Named diamonds cannot repeat.
    let dia = TexCell::DiaPay {
        diamonds: DiamondNameListMax200::from_readable("WTYUIA").unwrap(),
    };
    let wire = repeat(2, vec![dia]).encode();
    let e = TexCellRepeat::decode(&wire, crate::test_policy().context()).unwrap_err();
    assert!(e.msg.contains("cannot repeat"), "{e}");
}

/// Runtime caps (old `check_repeat_action_caps` + tx-level sums live in
/// exec.rs tests): per-action times ceiling and expanded-cell ceiling.
#[test]
fn repeat_runtime_caps() {
    let params = ProtocolParams::default();
    let err = check_repeat_action_caps(&params, &repeat(201, vec![zhu_pay(1)])).unwrap_err();
    assert!(err.msg.contains("exceeds max 200"), "{err}");
    check_repeat_action_caps(&params, &repeat(200, vec![zhu_pay(1)])).unwrap();
    let err =
        check_repeat_action_caps(&params, &repeat(171, (0..6).map(zhu_pay).collect())).unwrap_err();
    assert!(err.msg.contains("exceeding max 1024"), "{err}");
    check_repeat_action_caps(&params, &repeat(170, (0..6).map(zhu_pay).collect())).unwrap();

    let roomy = ProtocolParams {
        tex_repeat_times_max: 500,
        tex_repeat_cells_max: 4096,
        ..ProtocolParams::default()
    };
    check_repeat_action_caps(&roomy, &repeat(201, vec![zhu_pay(1)])).unwrap();
    assert!(check_repeat_action_caps(&roomy, &repeat(501, vec![zhu_pay(1)])).is_err());
}

/// from_signed keeps the maker signature valid (digest excludes kind
/// and times) and re-runs the floor plus the ceilings.
#[test]
fn from_signed_keeps_maker_signature() {
    let account = sys::Account::create_by_password("repeat wrapper").unwrap();
    let addr = Address::from(*account.address());
    let bundle = TexCellExecute::create_signed(addr, vec![zhu_pay(1_000_000)], &account).unwrap();
    let rep = TexCellRepeat::from_signed(&bundle, 100).unwrap();
    assert_eq!(rep.sign_hash(), bundle.sign_hash());
    assert!(sys::Account::verify_signature(
        rep.sign_hash().as_array(),
        bundle.sign.publickey.as_array(),
        bundle.sign.signature.as_array(),
    ));
    assert!(TexCellRepeat::from_signed(&bundle, 201).is_err());
    assert!(TexCellRepeat::from_signed(&bundle, 1).is_err());
    TexCellRepeat::from_signed(&bundle, 2).unwrap();
}

/// repeat_expand (§8.8 reader) exposes the precheck shape.
#[test]
fn repeat_expand_shape() {
    let rep = repeat(50, vec![zhu_pay(1), zhu_pay(2)]);
    let shape = rep.repeat_expand().unwrap();
    assert_eq!(
        shape,
        RepeatShape {
            repeats: 50,
            cells: 2
        }
    );
    assert!(exec_action().repeat_expand().is_none());
    assert!(!rep.extra9(), "plain zhu cells are not extra9");
    assert!(rep.req_sign(&[]).unwrap().is_empty());

    let asset_cell = TexCell::AssetPay {
        asset: AssetAmt {
            serial: Fold64::from(11).unwrap(),
            amount: Fold64::from(5).unwrap(),
        },
    };
    let with_asset = repeat(2, vec![asset_cell]);
    assert!(with_asset.extra9(), "asset cells ride the extra9 tier");
}

/// Cell ids keep the legacy numbering (17/18/19 actual, 26/27/28
/// projected — old drift test).
#[test]
fn legacy_and_projected_cell_ids() {
    let cases = [
        (
            TexCell::CondDiaActualAtMost {
                diamond: Fold64::from(7).unwrap(),
            },
            17u8,
        ),
        (
            TexCell::CondDiaActualAtLeast {
                diamond: Fold64::from(8).unwrap(),
            },
            18,
        ),
        (
            TexCell::CondDiaActualEq {
                diamond: Fold64::from(9).unwrap(),
            },
            19,
        ),
        (
            TexCell::CondDiaProjectedAtMost {
                diamond: Fold64::from(10).unwrap(),
            },
            26,
        ),
        (
            TexCell::CondDiaProjectedAtLeast {
                diamond: Fold64::from(11).unwrap(),
            },
            27,
        ),
        (
            TexCell::CondDiaProjectedEq {
                diamond: Fold64::from(12).unwrap(),
            },
            28,
        ),
    ];
    for (cell, id) in cases {
        assert_eq!(cell.cell_id(), id);
        let wire = cell.encode();
        let (back, used) = TexCell::decode(&wire, crate::test_policy().context()).unwrap();
        assert_eq!(used, wire.len());
        assert_eq!(back.encode(), wire);
    }
    // Unknown id refused.
    let mut unknown = zhu_pay(1).encode();
    unknown[0] = 99;
    assert!(TexCell::decode(&unknown, crate::test_policy().context()).is_err());
}
