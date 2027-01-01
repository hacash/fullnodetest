//! Wire compatibility against the original ordered readers and list checks.
use base::corestate::BaseTotal;
use field::{
    Amount, AssetAmtW1, Balance, Decode, DiamondName, DiamondNameListMax200 as Batch,
    DiamondNameListMax60000 as LongBatch, Encode, Reader,
};
use sys::{Error, Ret};

const LETTERS: &[u8; 16] = b"WTYUIAHXVMEKBSZN";

#[test]
fn name_alphabet_length_and_first_error_are_exact() {
    for n in 0..=12 {
        assert_eq!(DiamondName::is_valid(&vec![b'W'; n]), n == 6);
    }
    for i in 0..6 {
        for b in 0..=255 {
            let mut name = *b"WTYUIA";
            name[i] = b;
            assert_eq!(DiamondName::is_valid(&name), LETTERS.contains(&b));
        }
    }
    // The final two bytes must disambiguate all names sharing a prefix.
    let names: Vec<_> = (0..201)
        .map(|i| DiamondName::from([b'W', b'W', b'W', b'W', LETTERS[i / 16], LETTERS[i % 16]]))
        .collect();
    let invalid = DiamondName::from(*b"ZZZZZ0");
    for n in [1, 2, 8, 9, 16, 17, 64, 199, 200] {
        let mut v = names[..n].to_vec();
        let batch = Batch::from(v.clone()).unwrap();
        assert_eq!(
            Batch::decode(&batch.encode(), ()).unwrap(),
            (batch.clone(), batch.size())
        );
        if n < 3 {
            continue;
        }
        v[n - 2] = v[0];
        v[n - 1] = invalid;
        let duplicate = Error::fault("diamond name WWWWWW is duplicated");
        assert_eq!(Batch::from(v.clone()).unwrap_err(), duplicate);
        assert_eq!(LongBatch::from(v.clone()).unwrap_err(), duplicate);
        // On the wire every name is decoded before list-level duplicate checks.
        let mut bytes = vec![n as u8];
        for name in &v {
            name.encode_to(&mut bytes);
        }
        assert_eq!(
            Batch::decode(&bytes, ()).unwrap_err(),
            DiamondName::decode(invalid.as_ref(), ()).unwrap_err()
        );
        v.swap(n - 2, n - 1);
        assert_eq!(
            Batch::from(v).unwrap_err(),
            Error::fault("diamond name ZZZZZ0 is not valid")
        );
    }
    let mut over = names;
    over[0] = invalid;
    assert_eq!(
        Batch::from(over).unwrap_err(),
        Error::fault("diamonds quantity cannot exceed 200")
    );
}

fn original_balance(bytes: &[u8]) -> Ret<(Balance, usize)> {
    let mut r = Reader::new(bytes, ());
    let hacash: Amount = r.read()?;
    let satoshi = r.read()?;
    let diamond = r.read()?;
    let assets: AssetAmtW1 = r.read()?;
    if assets.length() > 20 {
        return Err(Error::fault("balance asset item quantity cannot exceed 20"));
    }
    let mut seen = Vec::new();
    for a in assets.as_list() {
        a.clone().checked()?;
        if seen.contains(&a.serial.uint()) {
            return Err(Error::fault(format!(
                "balance asset serial {} duplicated",
                a.serial
            )));
        }
        seen.push(a.serial.uint());
    }
    Ok((
        Balance {
            hacash,
            satoshi,
            diamond,
            assets,
        },
        r.used(),
    ))
}

fn check_balance(buf: &[u8]) {
    let wire = |(v, used): (Balance, usize)| (v.encode(), used);
    // The one deliberate change to the original reader: a signed negative
    // amount fails before any suffix is consumed, even on a truncated row.
    let expected = match Amount::decode(buf, ()) {
        Ok((amount, _)) if amount.is_negative() => {
            Err(Error::fault("balance hacash cannot be negative"))
        }
        _ => original_balance(buf),
    };
    assert_eq!(
        Balance::decode(buf, ()).map(wire),
        expected.map(wire),
        "{buf:?}"
    );
}

#[test]
fn balance_preserves_amount_errors_and_suffix_consumption() {
    for dist in 0..=255u8 {
        for unit in [0, 238, 255] {
            let mut raw = vec![unit, dist];
            raw.resize(2 + (dist as i8).unsigned_abs() as usize, 1);
            for head in [0, 1, 255] {
                if dist != 0 {
                    raw[2] = head;
                }
                for tail in [
                    &[][..],
                    &[0, 0],
                    &[0, 0, 0],
                    &[0, 0, 0, 9],
                    &[32, 0, 0, 0],
                    &[0, 0, 1, 1, 1],
                ] {
                    check_balance(&[raw.as_slice(), tail].concat());
                }
            }
        }
    }
}

#[test]
fn asset_decode_failures_precede_count_and_duplicate_errors() {
    for n in [1u8, 2, 3, 19, 20, 21, 255] {
        for last in [0, 1, 22] {
            let mut buf = vec![0, 0, 0, 0, n];
            for i in 1..=n {
                buf.extend([if i == n { last } else { i % 30 + 1 }, 1]);
            }
            if n >= 3 && last != 22 {
                buf[7] = buf[5];
            }
            for end in 0..=buf.len() {
                check_balance(&buf[..end]);
            }
        }
    }
}

fn original_total(buf: &[u8]) -> Ret<(BaseTotal, usize)> {
    let mut r = Reader::new(buf, ());
    let total = BaseTotal {
        tx_fee_burn90_238: r.read()?,
        ast_vm_gas_burn_238: r.read()?,
        contracts: base::ContractTotals {
            protocol_cost_burn_238: r.read()?,
            deploy_count: r.read()?,
            update_count: r.read()?,
            charge_bytes_total: r.read()?,
        },
        tx_fee_pay_total_238: r.read()?,
        tx_fee_got_total_238: r.read()?,
        blackhole_hac_burn_238: r.read()?,
        blackhole_sat_burn: r.read()?,
        blackhole_asset_burn_count: r.read()?,
        blackhole_hacd_burn_count: r.read()?,
    };
    Ok((total, r.used()))
}

#[test]
fn totals_keep_field_order_truncation_errors_and_suffix() {
    assert_eq!(BaseTotal::default().size(), 124);
    for bytes in [vec![0; 127], vec![255; 127], (0..127).collect()] {
        for end in 0..=bytes.len() {
            let raw = &bytes[..end];
            let got = BaseTotal::decode(raw, ());
            assert_eq!(got, original_total(raw));
            if let Ok((value, n)) = got {
                assert_eq!(n, 124);
                assert_eq!(value.encode(), &bytes[..n]);
            }
        }
    }
}
