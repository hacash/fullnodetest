#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_decode_preserves_element_errors_and_consumed_length() {
        let err = ListW2::<Uint2>::decode(&[0xff, 0xff, 0], ()).unwrap_err();
        assert_eq!(err, Uint2::decode(&[0], ()).unwrap_err());

        let (values, used) = ListW2::<Uint2>::decode(&[0, 1, 0, 7, 99], ()).unwrap();
        assert_eq!(values.as_list(), &[Uint2::from(7)]);
        assert_eq!(used, values.size());
        assert_eq!(used, 4);

        let (empty_fields, used) = ListW1::<crate::Fixed<0>>::decode(&[3], ()).unwrap();
        assert_eq!(empty_fields.len(), 3);
        assert_eq!(used, 1);
    }

    #[test]
    fn list_w1_count_bounds() {
        let empty = ListW1::<Uint1>::from(vec![]).unwrap();
        assert_eq!(empty.encode(), vec![0]);
        assert_eq!(empty.size(), empty.encode().len());

        let one = ListW1::from(vec![Uint1::from(7)]).unwrap();
        assert_eq!(one.size(), one.encode().len());
        let (decoded, used) = ListW1::<Uint1>::decode(&one.encode(), ()).unwrap();
        assert_eq!(used, one.encode().len());
        assert_eq!(decoded.as_list(), one.as_list());

        let max = ListW1::from(vec![Uint1::from(1); u8::MAX as usize]).unwrap();
        assert_eq!(max.length(), u8::MAX as usize);
        assert_eq!(max.size(), max.encode().len());
        let (decoded, used) = ListW1::<Uint1>::decode(&max.encode(), ()).unwrap();
        assert_eq!(used, max.encode().len());
        assert_eq!(decoded.length(), u8::MAX as usize);

        assert!(ListW1::<Uint1>::from(vec![Uint1::from(1); u8::MAX as usize + 1]).is_err());
        let mut list = ListW1::from(vec![Uint1::from(1); u8::MAX as usize]).unwrap();
        assert!(list.push(Uint1::from(1)).is_err());
    }

    #[test]
    fn list_w2_count_bounds() {
        let empty = ListW2::<Uint1>::from(vec![]).unwrap();
        assert_eq!(empty.encode(), vec![0, 0]);
        assert_eq!(empty.size(), empty.encode().len());

        let one = ListW2::from(vec![Uint1::from(7)]).unwrap();
        assert_eq!(one.size(), one.encode().len());
        let (decoded, used) = ListW2::<Uint1>::decode(&one.encode(), ()).unwrap();
        assert_eq!(used, one.encode().len());
        assert_eq!(decoded.as_list(), one.as_list());

        let max = ListW2::from(vec![Uint1::from(1); u16::MAX as usize]).unwrap();
        assert_eq!(max.length(), u16::MAX as usize);
        assert_eq!(max.size(), max.encode().len());
        assert_eq!(&max.encode()[..2], &[0xff, 0xff]);

        assert!(ListW2::<Uint1>::from(vec![Uint1::from(1); u16::MAX as usize + 1]).is_err());
        let mut list = ListW2::from(vec![Uint1::from(1); u16::MAX as usize]).unwrap();
        assert!(list.push(Uint1::from(1)).is_err());
    }
}
