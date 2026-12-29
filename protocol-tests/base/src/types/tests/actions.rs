//! Test action wire formats and dispatch for signing fixtures.

use super::*;

/// Stand-in for the mainnet `TransferHacTo` (kind 1): wire = kind u16 BE
/// || to AddrOrPtr::Addr (21) || hacash Amount. Its encoding for the
/// fixture values is byte-identical to `STD_TX_ACTION_PAYLOAD_HEX`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct TransferToAction {
    pub(super) to: Address,
    pub(super) hacash: Amount,
}

impl TransferToAction {
    pub(super) fn new(to: Address, hacash: Amount) -> Self {
        TransferToAction { to, hacash }
    }
}

impl Encode for TransferToAction {
    fn size(&self) -> usize {
        2 + field::AddrOrPtr::Addr(self.to).size() + self.hacash.size()
    }
    fn encode_to(&self, out: &mut Vec<u8>) {
        field::Uint2::from(Self::KIND).encode_to(out);
        field::AddrOrPtr::Addr(self.to).encode_to(out);
        self.hacash.encode_to(out);
    }
}

impl Decode<chain_policy::DecodeContext<'_>> for TransferToAction {
    fn validate(&self, ctx: chain_policy::DecodeContext) -> sys::Ret<()> {
        self.to.validate(ctx)
    }
    fn decode(buf: &[u8], ctx: chain_policy::DecodeContext) -> Ret<(Self, usize)> {
        let mut r = Reader::new(buf, ctx);
        let kind: field::Uint2 = r.read()?;
        if kind.uint() != Self::KIND {
            return Err(errc(
                codes::INVALID_FORMAT,
                format!("kind {} is not {}", kind.uint(), Self::KIND),
            ));
        }
        let to: field::AddrOrPtr = r.read()?;
        let hacash: Amount = r.read()?;
        let to = to.real(&[])?;
        Ok((TransferToAction { to, hacash }, r.used()))
    }
}

impl ActionWire for TransferToAction {
    const NAME: &'static str = "transfer_hac_to";
}

impl ActionConf for TransferToAction {
    const KIND: u16 = 1;
    const SCOPE: ActScope = ActScope::TOP;
    const MIN_TX_TYPE: u8 = TX_TYPE_1;
}

/// Action whose `req_sign` declares extra targets resolved against the
/// tx address table (old `TransferHacFromTo` shape, kind kept off the
/// reserved 0x0414). `extra9` mirrors the legacy discount flag.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct ReqSignAction {
    pub(super) targets: Vec<field::AddrOrPtr>,
    pub(super) extra9: bool,
}

impl Encode for ReqSignAction {
    fn size(&self) -> usize {
        2 + field::Uint1::SIZE + self.targets.iter().map(|t| t.size()).sum::<usize>()
    }
    fn encode_to(&self, out: &mut Vec<u8>) {
        field::Uint2::from(Self::KIND).encode_to(out);
        field::ListW1::from(self.targets.clone())
            .expect("req_sign targets overflow")
            .encode_to(out);
    }
}

impl Decode<chain_policy::DecodeContext<'_>> for ReqSignAction {
    fn validate(&self, ctx: chain_policy::DecodeContext) -> sys::Ret<()> {
        self.targets.iter().try_for_each(|v| v.validate(ctx))
    }
    fn decode(buf: &[u8], ctx: chain_policy::DecodeContext) -> Ret<(Self, usize)> {
        let mut r = Reader::new(buf, ctx);
        let kind: field::Uint2 = r.read()?;
        if kind.uint() != Self::KIND {
            return Err(errc(
                codes::INVALID_FORMAT,
                format!("kind {} is not {}", kind.uint(), Self::KIND),
            ));
        }
        let targets: field::ListW1<field::AddrOrPtr> = r.read()?;
        Ok((
            ReqSignAction {
                targets: targets.into_vec(),
                extra9: false,
            },
            r.used(),
        ))
    }
}

impl ActionWire for ReqSignAction {
    const NAME: &'static str = "req_sign_test";
}

impl ActionConf for ReqSignAction {
    const KIND: u16 = 0x0901;
    const SCOPE: ActScope = ActScope::TOP;
    const MIN_TX_TYPE: u8 = TX_TYPE_1;

    fn req_sign(&self, addrs: &[Address]) -> Ret<Vec<Address>> {
        self.targets
            .iter()
            .map(|ptr| resolve_ptr(ptr, addrs))
            .collect()
    }

    fn extra9(&self) -> bool {
        self.extra9
    }
}

/// Stand-in for the `RequiredSigners` guard (kind 0x0414): declares the
/// type-3 extra signer set E through [`ActionConf::extra_signers`].
/// C5-ADAPTER: carries INLINE addresses because the pinned
/// `extra_signers()` signature has no address table (see module docs).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct RequiredSignersAction {
    pub(super) signers: Vec<Address>,
}

impl Encode for RequiredSignersAction {
    fn size(&self) -> usize {
        2 + field::Uint2::SIZE + self.signers.iter().map(|t| t.size()).sum::<usize>()
    }
    fn encode_to(&self, out: &mut Vec<u8>) {
        field::Uint2::from(Self::KIND).encode_to(out);
        field::ListW2::from(self.signers.clone())
            .expect("RequiredSigners overflow")
            .encode_to(out);
    }
}

impl Decode<chain_policy::DecodeContext<'_>> for RequiredSignersAction {
    fn validate(&self, ctx: chain_policy::DecodeContext) -> sys::Ret<()> {
        self.signers.iter().try_for_each(|v| v.validate(ctx))
    }
    fn decode(buf: &[u8], ctx: chain_policy::DecodeContext) -> Ret<(Self, usize)> {
        let mut r = Reader::new(buf, ctx);
        let kind: field::Uint2 = r.read()?;
        if kind.uint() != Self::KIND {
            return Err(errc(
                codes::INVALID_FORMAT,
                format!("kind {} is not {}", kind.uint(), Self::KIND),
            ));
        }
        let signers: field::ListW2<Address> = r.read()?;
        Ok((
            RequiredSignersAction {
                signers: signers.into_vec(),
            },
            r.used(),
        ))
    }
}

impl ActionWire for RequiredSignersAction {
    const NAME: &'static str = "required_signers_test";
}

impl ActionConf for RequiredSignersAction {
    const KIND: u16 = REQUIRED_SIGNERS_KIND;
    const SCOPE: ActScope = ActScope::TOP_GUARD_UNIQUE;
    const MIN_TX_TYPE: u8 = TX_TYPE_2;

    fn extra_signers(
        &self,
        _addrs: &[Address],
        _policy: &chain_policy::ChainPolicy,
    ) -> Ret<Vec<Address>> {
        Ok(self.signers.clone())
    }
}

/// The closed test action set — the stand-in shape of the leaf's
/// macro-generated enum: per-instance kind dispatch, fail-closed
/// trait consts (contract #3 convention), Encode/Decode keeping the
/// kind prefix, unlisted kinds rejected.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum TestAction {
    Transfer(TransferToAction),
    ReqSign(ReqSignAction),
    Signers(RequiredSignersAction),
}

impl Encode for TestAction {
    fn size(&self) -> usize {
        match self {
            Self::Transfer(a) => a.size(),
            Self::ReqSign(a) => a.size(),
            Self::Signers(a) => a.size(),
        }
    }
    fn encode_to(&self, out: &mut Vec<u8>) {
        match self {
            Self::Transfer(a) => a.encode_to(out),
            Self::ReqSign(a) => a.encode_to(out),
            Self::Signers(a) => a.encode_to(out),
        }
    }
}

impl Decode<chain_policy::DecodeContext<'_>> for TestAction {
    fn validate(&self, ctx: chain_policy::DecodeContext) -> sys::Ret<()> {
        match self {
            Self::Transfer(v) => v.validate(ctx),
            Self::ReqSign(v) => v.validate(ctx),
            Self::Signers(v) => v.validate(ctx),
        }
    }
    fn decode(buf: &[u8], ctx: chain_policy::DecodeContext) -> Ret<(Self, usize)> {
        if buf.len() < 2 {
            return Err(errc(codes::INVALID_FORMAT, "truncated action kind"));
        }
        let kind = u16::from_be_bytes([buf[0], buf[1]]);
        match kind {
            TransferToAction::KIND => {
                let (a, used) = TransferToAction::decode(buf, ctx)?;
                Ok((Self::Transfer(a), used))
            }
            ReqSignAction::KIND => {
                let (a, used) = ReqSignAction::decode(buf, ctx)?;
                Ok((Self::ReqSign(a), used))
            }
            RequiredSignersAction::KIND => {
                let (a, used) = RequiredSignersAction::decode(buf, ctx)?;
                Ok((Self::Signers(a), used))
            }
            other => Err(errc(
                codes::INVALID_FORMAT,
                format!("kind {} is not on the TestAction list", other),
            )),
        }
    }
}

impl ActionWire for TestAction {
    const NAME: &'static str = "TestAction";
}

impl ActionConf for TestAction {
    // Fail-closed placeholders (contract #3 convention): the enum
    // dispatches per instance; these exist only to satisfy the bound.
    const KIND: u16 = 0;
    const SCOPE: ActScope = ActScope::CALL_ONLY;
    const MIN_TX_TYPE: u8 = u8::MAX;

    fn req_sign(&self, addrs: &[Address]) -> Ret<Vec<Address>> {
        match self {
            Self::Transfer(a) => a.req_sign(addrs),
            Self::ReqSign(a) => a.req_sign(addrs),
            Self::Signers(a) => a.req_sign(addrs),
        }
    }

    fn extra_signers(
        &self,
        addrs: &[Address],
        policy: &chain_policy::ChainPolicy,
    ) -> Ret<Vec<Address>> {
        match self {
            Self::Transfer(a) => a.extra_signers(addrs, policy),
            Self::ReqSign(a) => a.extra_signers(addrs, policy),
            Self::Signers(a) => a.extra_signers(addrs, policy),
        }
    }

    fn extra9(&self) -> bool {
        match self {
            Self::Transfer(a) => a.extra9(),
            Self::ReqSign(a) => a.extra9(),
            Self::Signers(a) => a.extra9(),
        }
    }
}
