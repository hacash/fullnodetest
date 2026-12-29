//! Binary and JSON contracts used by generated action decoders.

use super::JSONFormater;

use sys::{Error, ErrorKind, Ret};

pub trait Encode {
    fn size(&self) -> usize;
    fn encode_to(&self, out: &mut Vec<u8>);
    fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.size());
        self.encode_to(&mut out);
        out
    }
}

pub trait Decode<C>: Sized {
    fn decode(buf: &[u8], ctx: C) -> Ret<(Self, usize)>;
    /// Check a manually constructed value under the same rules as decoding.
    fn validate(&self, ctx: C) -> Ret<()>;
}

pub trait ToJSON {
    fn to_json(&self) -> String {
        self.to_json_fmt(&JSONFormater::default())
    }

    fn to_json_fmt(&self, fmt: &JSONFormater) -> String;
}

/// In-place deserialization convention carried over from the old field crate.
#[allow(clippy::wrong_self_convention)]
pub trait FromJSON<C> {
    fn from_json(&mut self, json: &str, ctx: C) -> Ret<()>;
}

/// Byte cursor over a borrowed buffer.
pub struct Reader<'a, C> {
    buf: &'a [u8],
    pos: usize,
    ctx: C,
}

impl<'a, C: Copy> Reader<'a, C> {
    pub fn context(&self) -> C {
        self.ctx
    }
    pub fn new(buf: &'a [u8], ctx: C) -> Self {
        Self { buf, pos: 0, ctx }
    }

    pub fn read<T: Decode<C>>(&mut self) -> Ret<T> {
        let (v, used) = T::decode(&self.buf[self.pos..], self.ctx)?;
        self.pos += used;
        Ok(v)
    }

    pub fn skip(&mut self, n: usize) -> Ret<()> {
        if self.pos + n > self.buf.len() {
            return Err(Error::new(
                ErrorKind::Fault,
                format!(
                    "buffer too short: need {} got {}",
                    n,
                    self.buf.len() - self.pos
                ),
            ));
        }
        self.pos += n;
        Ok(())
    }

    pub fn read_bytes(&mut self, n: usize) -> Ret<&'a [u8]> {
        let start = self.pos;
        self.skip(n)?;
        Ok(&self.buf[start..self.pos])
    }

    /// Decode from the remaining slice, then advance by the reported length.
    pub fn read_with<T, F>(&mut self, decode: F) -> Ret<T>
    where
        F: FnOnce(&[u8]) -> Ret<(T, usize)>,
    {
        let (value, used) = decode(&self.buf[self.pos..])?;
        self.skip(used)?;
        Ok(value)
    }

    pub fn used(&self) -> usize {
        self.pos
    }

    /// Byte count left (the REAL field Reader returns `usize`, not a
    /// slice; the emitted code bounds-checks with it and reads through
    /// `read_bytes`).
    pub fn remaining(&self) -> usize {
        self.buf.len() - self.pos
    }
}

pub type Cursor<'a> = Reader<'a, DecodeContext>;
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DecodeContext;

#[derive(Clone, Copy)]
pub struct AddressPolicy;
