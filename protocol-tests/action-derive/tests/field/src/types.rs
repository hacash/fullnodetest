//! Field types used in macro fixtures.

use super::{
    json_expect_quoted_decoded, json_expect_uint_text, Decode, Encode, FromJSON, JSONFormater,
    ToJSON,
};

use std::borrow::Cow;

use sys::{Error, ErrorKind, Ret};

/// One byte unsigned integer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Uint1(pub u8);

impl Encode for Uint1 {
    fn size(&self) -> usize {
        1
    }
    fn encode_to(&self, out: &mut Vec<u8>) {
        out.push(self.0);
    }
}

impl<C: Copy> Decode<C> for Uint1 {
    fn validate(&self, _ctx: C) -> sys::Ret<()> {
        Ok(())
    }
    fn decode(buf: &[u8], _ctx: C) -> Ret<(Self, usize)> {
        let b = *buf
            .first()
            .ok_or_else(|| Error::new(ErrorKind::Fault, "Uint1 needs one byte"))?;
        Ok((Uint1(b), 1))
    }
}

impl ToJSON for Uint1 {
    fn to_json_fmt(&self, _fmt: &JSONFormater) -> String {
        self.0.to_string()
    }
}

impl<C: Copy> FromJSON<C> for Uint1 {
    fn from_json(&mut self, json: &str, _ctx: C) -> Ret<()> {
        self.0 = json_expect_uint_text(json)?
            .parse()
            .map_err(|_| Error::new(ErrorKind::Fault, "Uint1 value out of range"))?;
        Ok(())
    }
}

/// Two byte big-endian unsigned integer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Uint2(pub u16);

impl From<u16> for Uint2 {
    fn from(v: u16) -> Self {
        Uint2(v)
    }
}

impl Encode for Uint2 {
    fn size(&self) -> usize {
        2
    }
    fn encode_to(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.0.to_be_bytes());
    }
}

impl<C: Copy> Decode<C> for Uint2 {
    fn validate(&self, _ctx: C) -> sys::Ret<()> {
        Ok(())
    }
    fn decode(buf: &[u8], _ctx: C) -> Ret<(Self, usize)> {
        if buf.len() < 2 {
            return Err(Error::new(ErrorKind::Fault, "Uint2 needs two bytes"));
        }
        Ok((Uint2(u16::from_be_bytes([buf[0], buf[1]])), 2))
    }
}

impl ToJSON for Uint2 {
    fn to_json_fmt(&self, _fmt: &JSONFormater) -> String {
        self.0.to_string()
    }
}

impl<C: Copy> FromJSON<C> for Uint2 {
    fn from_json(&mut self, json: &str, _ctx: C) -> Ret<()> {
        self.0 = json_expect_uint_text(json)?
            .parse()
            .map_err(|_| Error::new(ErrorKind::Fault, "Uint2 value out of range"))?;
        Ok(())
    }
}

/// Hac address: one version byte plus 20 body bytes (spec 3 width).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Address([u8; 21]);

impl Address {
    pub const fn from_bytes(bytes: [u8; 21]) -> Self {
        Address(bytes)
    }

    pub const fn as_bytes(&self) -> &[u8; 21] {
        &self.0
    }
}

impl Encode for Address {
    fn size(&self) -> usize {
        21
    }
    fn encode_to(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.0);
    }
}

impl<C: Copy> Decode<C> for Address {
    fn validate(&self, _ctx: C) -> sys::Ret<()> {
        Ok(())
    }
    fn decode(buf: &[u8], _ctx: C) -> Ret<(Self, usize)> {
        if buf.len() < 21 {
            return Err(Error::new(ErrorKind::Fault, "Address needs 21 bytes"));
        }
        let mut bytes = [0u8; 21];
        bytes.copy_from_slice(&buf[..21]);
        Ok((Address(bytes), 21))
    }
}

impl ToJSON for Address {
    fn to_json_fmt(&self, _fmt: &JSONFormater) -> String {
        // Strict out: quoted hex string with the 0x prefix.
        let mut s = String::with_capacity(45);
        s.push('"');
        s.push_str("0x");
        for b in &self.0 {
            s.push_str(&format!("{b:02x}"));
        }
        s.push('"');
        s
    }
}

impl<C: Copy> FromJSON<C> for Address {
    fn from_json(&mut self, json: &str, _ctx: C) -> Ret<()> {
        let text = json_expect_quoted_decoded(json)?;
        let hex = text
            .strip_prefix("0x")
            .ok_or_else(|| Error::new(ErrorKind::Fault, "address hex must carry the 0x prefix"))?;
        if hex.len() != 42 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(Error::new(ErrorKind::Fault, "address hex must be 21 bytes"));
        }
        let mut bytes = [0u8; 21];
        for (i, byte) in bytes.iter_mut().enumerate() {
            *byte = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16)
                .map_err(|_| Error::new(ErrorKind::Fault, "address hex is invalid"))?;
        }
        self.0 = bytes;
        Ok(())
    }
}

/// Hac amount: u64 carried as 8 big-endian bytes in the mock (the real crate
/// ports the variable-length wire; the macros never look at it).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Amount(pub u64);

impl Amount {
    pub fn mei(n: u64) -> Self {
        Amount(n)
    }
}

impl Encode for Amount {
    fn size(&self) -> usize {
        8
    }
    fn encode_to(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.0.to_be_bytes());
    }
}

impl<C: Copy> Decode<C> for Amount {
    fn validate(&self, _ctx: C) -> sys::Ret<()> {
        Ok(())
    }
    fn decode(buf: &[u8], _ctx: C) -> Ret<(Self, usize)> {
        if buf.len() < 8 {
            return Err(Error::new(ErrorKind::Fault, "Amount needs 8 bytes"));
        }
        let mut bytes = [0u8; 8];
        bytes.copy_from_slice(&buf[..8]);
        Ok((Amount(u64::from_be_bytes(bytes)), 8))
    }
}

impl ToJSON for Amount {
    fn to_json_fmt(&self, fmt: &JSONFormater) -> String {
        // Strict out: quoted decimal text, unit suffix when configured.
        if fmt.unit.is_empty() {
            format!("\"{}\"", self.0)
        } else {
            format!("\"{}{}\"", self.0, fmt.unit)
        }
    }
}

impl<C: Copy> FromJSON<C> for Amount {
    fn from_json(&mut self, json: &str, _ctx: C) -> Ret<()> {
        // Lax in: quoted or unquoted decimal text (spec 10).
        let s = json.trim();
        let text = if s.starts_with('"') {
            Cow::Owned(json_expect_quoted_decoded(s)?)
        } else {
            Cow::Borrowed(s)
        };
        let text = text.trim_end_matches(|c: char| c.is_ascii_alphabetic());
        self.0 = text
            .parse()
            .map_err(|_| Error::new(ErrorKind::Fault, "Amount is not a decimal number"))?;
        Ok(())
    }
}

/// Minimal mirror of the real `field::Hash` (Fixed<32>): default is the
/// zero hash; the mock fixtures never hash.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Hash(pub [u8; 32]);

/// Schema placeholder (real: the field ActionSchema shape).
#[derive(Clone, Debug, Default)]
pub struct ActionSchema {
    pub name: &'static str,
}

/// Address-or-pointer wire type (the real field shape the transfer intent
/// endpoints address; mock carried no copy before the C7 seam change).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AddrOrPtr {
    Addr(Address),
    Ptr(u8),
}

impl Default for AddrOrPtr {
    fn default() -> Self {
        AddrOrPtr::Addr(Address::default())
    }
}

impl AddrOrPtr {
    pub const MAX_INDEX: u8 = u8::MAX - 20;

    pub fn from_addr(addr: Address) -> Self {
        AddrOrPtr::Addr(addr)
    }

    pub fn from_ptr(index: u8) -> Self {
        AddrOrPtr::Ptr(index)
    }

    pub fn real(&self, addrs: &[Address]) -> Ret<Address> {
        match self {
            AddrOrPtr::Addr(addr) => Ok(*addr),
            AddrOrPtr::Ptr(index) => addrs
                .get(*index as usize)
                .copied()
                .ok_or_else(|| Error::new(ErrorKind::Fault, "addr ptr index out of range")),
        }
    }
}

impl Encode for AddrOrPtr {
    fn size(&self) -> usize {
        match self {
            AddrOrPtr::Addr(addr) => addr.size(),
            AddrOrPtr::Ptr(_) => 1,
        }
    }

    fn encode_to(&self, out: &mut Vec<u8>) {
        match self {
            AddrOrPtr::Addr(addr) => addr.encode_to(out),
            AddrOrPtr::Ptr(index) => out.push(index + 20),
        }
    }
}

impl<C: Copy> Decode<C> for AddrOrPtr {
    fn validate(&self, _ctx: C) -> sys::Ret<()> {
        Ok(())
    }
    fn decode(buf: &[u8], _ctx: C) -> Ret<(Self, usize)> {
        let Some(&first) = buf.first() else {
            return Err(Error::new(
                ErrorKind::Fault,
                "buffer too short for AddrOrPtr",
            ));
        };
        if first < 20 {
            let (addr, used) = Address::decode(buf, crate::DecodeContext)?;
            return Ok((AddrOrPtr::Addr(addr), used));
        }
        Ok((AddrOrPtr::Ptr(first - 20), 1))
    }
}

impl ToJSON for AddrOrPtr {
    fn to_json_fmt(&self, _fmt: &JSONFormater) -> String {
        match self {
            AddrOrPtr::Addr(addr) => addr.to_json_fmt(_fmt),
            AddrOrPtr::Ptr(index) => index.to_string(),
        }
    }
}

impl<C: Copy> FromJSON<C> for AddrOrPtr {
    fn from_json(&mut self, json: &str, _ctx: C) -> Ret<()> {
        let raw = json.trim();
        if raw.starts_with('"') {
            let mut addr = Address::from_bytes([0u8; 21]);
            addr.from_json(raw, ())?;
            *self = AddrOrPtr::Addr(addr);
            return Ok(());
        }
        let index: u16 = raw
            .parse()
            .map_err(|_| Error::new(ErrorKind::Fault, "cannot parse AddrOrPtr"))?;
        *self = AddrOrPtr::Ptr(index as u8);
        Ok(())
    }
}
