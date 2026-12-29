#[cfg(test)]
mod tests {
    use super::*;
    use crate::Uint2;

    #[test]
    fn exact_decode_distinguishes_trailing_bytes_from_decode_errors() {
        let input = [0, 42, 7];
        let (value, used) = Uint2::decode(&input, ()).unwrap();
        assert_eq!(used, 2);
        let mismatch = |read, total| sys::err(format!("used {read} of {total}"));
        assert_eq!(
            decode_exact::<Uint2, _, _>(&input[..2], (), mismatch).unwrap(),
            value
        );
        let trailing = decode_exact::<Uint2, _, _>(&input, (), mismatch).unwrap_err();
        assert_eq!(trailing.msg, "used 2 of 3");
        let short = decode_exact::<Uint2, _, _>(&input[..1], (), mismatch).unwrap_err();
        assert!(short.is(sys::codes::INVALID_FORMAT));
        assert_eq!(short.msg, Uint2::decode(&input[..1], ()).unwrap_err().msg);
    }

    #[test]
    fn exact_decode_rejects_an_overreported_length() {
        #[derive(Debug)]
        struct Overreported;
        impl<C: Copy> Decode<C> for Overreported {
            fn validate(&self, _ctx: C) -> sys::Ret<()> {
                Ok(())
            }
            fn decode(_: &[u8], _ctx: C) -> Ret<(Self, usize)> {
                Ok((Self, usize::MAX))
            }
        }
        let error = decode_exact::<Overreported, _, _>(&[], (), |used, total| {
            assert_eq!((used, total), (usize::MAX, 0));
            sys::err("invalid length")
        })
        .unwrap_err();
        assert_eq!(error.msg, "invalid length");
    }
}

/// ```compile_fail,E0046
/// use hacash_field::Decode;
/// struct Incomplete;
/// impl Decode<()> for Incomplete {
///     fn decode(_: &[u8], _: ()) -> sys::Ret<(Self, usize)> { Ok((Self, 0)) }
/// }
/// ```
#[allow(dead_code)]
struct CompileFail1;
