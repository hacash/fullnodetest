#[cfg(test)]
mod policy_tests {
    use crate::{AddrOrList, AddrOrPtr, Address, Decode};

    #[test]
    fn historical_policy_is_applied_at_the_original_address_boundary() {
        for version in 0u8..=u8::MAX {
            let mut raw = [0u8; Address::SIZE];
            raw[0] = version;
            let allowed = version < 20 && 35u32 & (1 << version) != 0;
            let decoded = Address::decode(&raw, crate::TEST_POLICY.context());
            assert_eq!(decoded.is_ok(), allowed, "version {version}");
            if !allowed {
                assert_eq!(
                    decoded.unwrap_err().msg,
                    format!("address version {version} invalid")
                );
            }
            // Truncation wins over an invalid version.
            assert_eq!(
                Address::decode(&raw[..Address::SIZE - 1], crate::TEST_POLICY.context())
                    .unwrap_err()
                    .msg,
                "buffer too short for Address"
            );
            if version < 20 {
                assert_eq!(
                    AddrOrList::decode(&raw, crate::TEST_POLICY.context()).is_ok(),
                    allowed
                );
                assert_eq!(
                    AddrOrPtr::decode(&raw, crate::TEST_POLICY.context()).is_ok(),
                    allowed
                );
            } else {
                assert_eq!(
                    AddrOrPtr::decode(&raw, crate::TEST_POLICY.context()).unwrap(),
                    (AddrOrPtr::Ptr(version - 20), 1)
                );
            }
        }
        assert_eq!(
            AddrOrList::decode(&[20], crate::TEST_POLICY.context())
                .unwrap_err()
                .msg,
            "AddrOrList list cannot be empty"
        );
        let mut list = [0u8; Address::SIZE + 1];
        list[0] = 22;
        list[1] = 20;
        assert_eq!(
            AddrOrList::decode(&list, crate::TEST_POLICY.context())
                .unwrap_err()
                .msg,
            "address version 20 invalid"
        );
    }
}

#[test]
fn policy_boundaries_are_identical_for_binary_hex_and_readable_addresses() {
    use crate::{AddrOrList, AddrOrPtr, AddressPolicy, FromJSON, ListW1};
    assert!(AddressPolicy::new(0).is_none());
    assert!(AddressPolicy::new(1 << 20).is_none());
    assert!(AddressPolicy::new(u32::MAX).is_none());
    for bits in [1u32, 35, 9, 1 << 19, (1 << 20) - 1] {
        let ctx = AddressPolicy::new(bits).unwrap().context();
        for version in 0..=u8::MAX {
            let mut raw = [7; 21];
            raw[0] = version;
            let expected = version < 20 && bits & (1 << version) != 0;
            let addr = Address::from(raw);
            assert_eq!(Address::decode(&raw, ctx).is_ok(), expected);
            assert_eq!(addr.validate(ctx).is_ok(), expected);
            let mut list = vec![1];
            list.extend(raw);
            assert_eq!(ListW1::<Address>::decode(&list, ctx).is_ok(), expected);
            list[0] = 21;
            assert_eq!(AddrOrList::decode(&list, ctx).is_ok(), expected);
            assert_eq!(
                AddrOrPtr::decode(&raw, ctx).is_ok(),
                version >= 20 || expected
            );
            for text in [addr.to_readable(), format!("0x{}", hex::encode(raw))] {
                let json = format!("\"{text}\"");
                assert_eq!(Address::default().from_json(&json, ctx).is_ok(), expected);
                assert_eq!(
                    AddrOrList::default()
                        .from_json(&format!("[{json}]"), ctx)
                        .is_ok(),
                    expected
                );
                assert_eq!(AddrOrPtr::default().from_json(&json, ctx).is_ok(), expected);
            }
        }
    }
}

/// ```
/// use field::{Address, AddressPolicy, Decode, FromJSON, ListW1, FieldCodec};
/// #[derive(Clone, FieldCodec)]
/// #[field_codec(schema = false)]
/// struct Batch { recipients: ListW1<Address> }
/// let policy = AddressPolicy::new(1).unwrap();
/// let _ = Batch::decode(&[0], policy.context()).unwrap();
/// let (addr, _) = Address::decode(&[0; 21], policy.context()).unwrap();
/// let mut nested = ListW1::<Address>::default();
/// nested.from_json("[]", policy.context()).unwrap();
/// ```
#[allow(dead_code)]
struct DocExample2;

/// ```compile_fail,E0061
/// use field::{Address, Decode};
/// Address::decode(&[0; 21]);
/// ```
#[allow(dead_code)]
struct DocExample3;

/// ```compile_fail,E0277
/// use field::{Address, Decode};
/// Address::decode(&[0; 21], ());
/// ```
#[allow(dead_code)]
struct DocExample4;

/// ```compile_fail
/// use field::{Address, FromJSON, ListW1};
/// ListW1::<Address>::default().from_json("[]", ());
/// ```
#[allow(dead_code)]
struct DocExample5;

/// ```compile_fail
/// use field::{Address, Decode, FieldCodec, ListW1};
/// #[derive(Clone, FieldCodec)]
/// #[field_codec(schema = false)]
/// struct Batch { recipients: ListW1<Address> }
/// Batch::decode(&[0], ());
/// ```
#[allow(dead_code)]
struct DocExample6;

/// ```compile_fail,E0061
/// field::Address::from_readable("1111111111111111111114oLvT2");
/// ```
#[allow(dead_code)]
struct DocExample7;
