#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oversized_lengths_leave_the_cursor_at_the_last_valid_field() {
        struct Overreported;

        impl<C: Copy> Decode<C> for Overreported {
            fn validate(&self, _ctx: C) -> sys::Ret<()> {
                Ok(())
            }
            fn decode(_: &[u8], _ctx: C) -> Ret<(Self, usize)> {
                Ok((Self, usize::MAX))
            }
        }

        let mut reader = Reader::new(&[17, 23], ());
        reader.skip(1).unwrap();
        assert!(reader
            .skip(usize::MAX)
            .unwrap_err()
            .is(sys::codes::INVALID_FORMAT));
        assert!(reader.read_bytes(usize::MAX).is_err());
        assert!(reader.read_with(|_| Ok(((), usize::MAX))).is_err());
        assert!(reader.read::<Overreported>().is_err());
        assert_eq!(reader.used(), 1);
        assert_eq!(reader.read_bytes(1).unwrap(), &[23]);
    }

    #[test]
    fn skip_and_read_with_advance_the_cursor() {
        let buf = [1u8, 2, 3, 4];
        let mut r = Reader::new(&buf, ());
        r.skip(1).unwrap();
        assert_eq!(r.used(), 1);
        let n: u8 = r
            .read_with(|rest| {
                assert_eq!(rest, &[2, 3, 4]);
                Ok((rest[0], 1usize))
            })
            .unwrap();
        assert_eq!(n, 2);
        assert_eq!(r.used(), 2);
        let err = r.skip(8).unwrap_err();
        assert_eq!(err.msg, "buffer too short: need 8 got 2");
    }
}
