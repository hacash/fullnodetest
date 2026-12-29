#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Fixed, JSONBinaryFormat};

    fn sample_sign() -> Sign {
        Sign {
            publickey: Fixed::from([0x02; Sign::PUBLICKEY_SIZE]),
            signature: Fixed::from([0xab; Sign::SIGNATURE_SIZE]),
        }
    }

    fn sample_sign_json() -> String {
        let pk = hex::encode([0x02u8; 33]);
        let sig = hex::encode([0xabu8; 64]);
        format!("{{\"publickey\":\"0x{pk}\",\"signature\":\"0x{sig}\"}}")
    }

    #[test]
    fn sign_json_matches_old_object_form() {
        let sign = sample_sign();
        let json = sign.to_json();
        let pk = sign.publickey.to_json();
        let sig = sign.signature.to_json();
        assert_eq!(json, format!("{{\"publickey\":{pk},\"signature\":{sig}}}"));

        let mut back = Sign::default();
        back.from_json(&json, ()).unwrap();
        assert_eq!(back, sign);
    }

    #[test]
    fn sign_json_rejects_concatenated_hex_and_incomplete_objects() {
        let mut sign = Sign::default();
        let hex = format!(
            "\"0x{}{}\"",
            hex::encode([0x02u8; 33]),
            hex::encode([0xabu8; 64])
        );
        assert!(sign.from_json(&hex, ()).is_err());
        assert!(sign.from_json("{}", ()).is_err());
        assert!(sign
            .from_json(
                &format!("{{\"publickey\":\"0x{}\"}}", hex::encode([0x02u8; 33])),
                ()
            )
            .is_err());
        assert!(sign
            .from_json(
                &format!("{{\"signature\":\"0x{}\"}}", hex::encode([0xabu8; 64])),
                ()
            )
            .is_err());
        assert!(sign
            .from_json(
                &format!(
                    "{{\"publickey\":\"0x{}\",\"signature\":\"0x{}\",\"junk\":1}}",
                    hex::encode([0x02u8; 33]),
                    hex::encode([0xabu8; 64])
                ),
                ()
            )
            .is_err());

        sign.from_json(&sample_sign_json(), ()).unwrap();
        assert_eq!(sign, sample_sign());
    }

    #[test]
    fn sign_json_b64_follows_fixed_formatter() {
        use base64::prelude::*;

        let sign = sample_sign();
        let fmt = JSONFormater {
            binary: JSONBinaryFormat::Base64,
            ..Default::default()
        };
        let json = sign.to_json_fmt(&fmt);
        let pk = format!("b64:{}", BASE64_STANDARD.encode([0x02u8; 33]));
        let sig = format!("b64:{}", BASE64_STANDARD.encode([0xabu8; 64]));
        assert_eq!(
            json,
            format!("{{\"publickey\":\"{pk}\",\"signature\":\"{sig}\"}}")
        );

        let mut back = Sign::default();
        back.from_json(&json, ()).unwrap();
        assert_eq!(back, sign);
    }

    #[test]
    fn address_json_accepts_hex_and_readable_forms() {
        let addr = Address::from([0u8; Address::SIZE]);
        let readable = format!("\"{}\"", addr.to_readable());
        let hex = format!("\"0x{}\"", hex::encode(addr.as_bytes()));

        let mut back = Address::default();
        back.from_json(&readable, crate::TEST_POLICY.context())
            .unwrap();
        assert_eq!(back, addr);
        back.from_json(&hex, crate::TEST_POLICY.context()).unwrap();
        assert_eq!(back, addr);
        back.from_json(&hex.replace("0x", "0X"), crate::TEST_POLICY.context())
            .unwrap();
        assert_eq!(back, addr);

        // Wrong length and invalid hex are rejected.
        assert!(back
            .from_json(
                &format!("\"0x{}\"", hex::encode([0u8; 20])),
                crate::TEST_POLICY.context()
            )
            .is_err());
        assert!(back
            .from_json("\"0xzz\"", crate::TEST_POLICY.context())
            .is_err());
        // Unsupported version byte is rejected like the readable path.
        let mut raw = [0u8; Address::SIZE];
        raw[0] = 0x09;
        assert!(back
            .from_json(
                &format!("\"0x{}\"", hex::encode(raw)),
                crate::TEST_POLICY.context()
            )
            .is_err());
        assert_eq!(back, addr);
    }

    #[test]
    fn diamond_name_json_rejects_wire_hex() {
        let mut name = DiamondName::default();
        assert!(name.from_json("\"0x575459554941\"", ()).is_err());
        name.from_json("\"WTYUIA\"", ()).unwrap();
        assert_eq!(name.to_readable(), "WTYUIA");
    }

    #[test]
    fn diamond_name_list_json_matches_old_csv_string() {
        let a = DiamondName::from_readable("WTYUIA").unwrap();
        let b = DiamondName::from_readable("HYXYHY").unwrap();
        let list = DiamondNameListMax200::from(vec![a, b]).unwrap();
        assert_eq!(list.to_json(), "\"WTYUIA,HYXYHY\"");

        let mut parsed = DiamondNameListMax200::default();
        parsed.from_json("\"WTYUIA,HYXYHY\"", ()).unwrap();
        assert_eq!(parsed, list);
        parsed.from_json("\"WTYUIAHYXYHY\"", ()).unwrap();
        assert_eq!(parsed, list);
        parsed.from_json("[\"WTYUIA\",\"HYXYHY\"]", ()).unwrap();
        assert_eq!(parsed, list);

        assert!(parsed.from_json("[]", ()).is_err());
        assert!(parsed.from_json("[\"WTYUIA\",\"WTYUIA\"]", ()).is_err());

        let wide = DiamondNameListMax60000::from(vec![a, b]).unwrap();
        assert_eq!(wide.to_json(), "\"WTYUIA,HYXYHY\"");
        let mut wide_parsed = DiamondNameListMax60000::default();
        wide_parsed.from_json("\"WTYUIA,HYXYHY\"", ()).unwrap();
        assert_eq!(wide_parsed, wide);

        let addrs = AddressW1::from(vec![Address::default()]).unwrap();
        assert!(addrs.to_json().starts_with('['));
    }

    #[test]
    fn diamond_name_list_json_csv_option() {
        let a = DiamondName::from_readable("WTYUIA").unwrap();
        let b = DiamondName::from_readable("HYXYHY").unwrap();
        let list = DiamondNameListMax200::from(vec![a, b]).unwrap();

        assert_eq!(list.to_json(), "\"WTYUIA,HYXYHY\"");
        let no_csv = JSONFormater {
            diamond_list_csv: false,
            ..Default::default()
        };
        assert_eq!(list.to_json_fmt(&no_csv), "\"WTYUIAHYXYHY\"");
        // The concatenated output is still accepted on input.
        let mut back = DiamondNameListMax200::default();
        back.from_json("\"WTYUIAHYXYHY\"", ()).unwrap();
        assert_eq!(back, list);
    }
}
