//! Action scope, transfer and dispatch result records.

/// Where an action may run from (spec 4.4, three kinds on mainnet).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ExecFrom {
    #[default]
    Top,
    Ast,
    Call,
}

impl ExecFrom {
    pub fn name(self) -> &'static str {
        match self {
            ExecFrom::Top => "TOP",
            ExecFrom::Ast => "AST",
            ExecFrom::Call => "CALL",
        }
    }
}

impl std::fmt::Display for ExecFrom {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.name())
    }
}

/// Top-level presence rule checked at tx precheck (spec 4.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TopRule {
    None,
    Only,
    OnlyCanWithGuard,
    Unique,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ScopeKind {
    #[default]
    Top,
    Ast,
    Guard,
    Call,
}

/// Scope = kind + top rule + AST/call allowance (real base shape: private
/// kind field + the nine constants).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActScope {
    kind: ScopeKind,
    pub top: Option<TopRule>,
    pub allow_ast: bool,
    pub allow_call: bool,
}

impl Default for ActScope {
    fn default() -> Self {
        Self::TOP
    }
}

impl ActScope {
    pub const TOP: Self = Self {
        kind: ScopeKind::Top,
        top: Some(TopRule::None),
        allow_ast: false,
        allow_call: false,
    };
    pub const TOP_ONLY: Self = Self {
        kind: ScopeKind::Top,
        top: Some(TopRule::Only),
        allow_ast: false,
        allow_call: false,
    };
    pub const TOP_ONLY_CAN_WITH_GUARD: Self = Self {
        kind: ScopeKind::Top,
        top: Some(TopRule::OnlyCanWithGuard),
        allow_ast: false,
        allow_call: false,
    };
    pub const TOP_UNIQUE: Self = Self {
        kind: ScopeKind::Top,
        top: Some(TopRule::Unique),
        allow_ast: false,
        allow_call: false,
    };
    pub const AST: Self = Self {
        kind: ScopeKind::Ast,
        top: Some(TopRule::None),
        allow_ast: true,
        allow_call: false,
    };
    pub const GUARD: Self = Self {
        kind: ScopeKind::Guard,
        top: Some(TopRule::None),
        allow_ast: true,
        allow_call: false,
    };
    pub const TOP_GUARD_UNIQUE: Self = Self {
        kind: ScopeKind::Guard,
        top: Some(TopRule::Unique),
        allow_ast: false,
        allow_call: false,
    };
    pub const CALL: Self = Self {
        kind: ScopeKind::Call,
        top: Some(TopRule::None),
        allow_ast: true,
        allow_call: true,
    };
    pub const CALL_ONLY: Self = Self {
        kind: ScopeKind::Call,
        top: None,
        allow_ast: false,
        allow_call: true,
    };

    /// Top origins consult the top rule; Ast/Call consult the flags.
    pub fn allows(&self, from: ExecFrom) -> bool {
        match from {
            ExecFrom::Top => self.top.is_some(),
            ExecFrom::Ast => self.allow_ast,
            ExecFrom::Call => self.allow_call,
        }
    }

    pub const fn is_guard(self) -> bool {
        matches!(self.kind, ScopeKind::Guard)
    }

    pub fn top_rule(&self) -> Option<TopRule> {
        self.top
    }
}

/// Address reference inside intents: re-exported from field (the real
/// surface — transfer endpoint fields are `field::AddrOrPtr`).
pub use field::AddrOrPtr;

/// Repeat expansion shape (real base: `RepeatShape { repeats, cells }`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RepeatShape {
    pub repeats: u32,
    pub cells: u32,
}

/// The four transfer asset kinds. The mock narrows the payload types to what
/// the fixtures use (real: `Hac(Amount) / Sat(Satoshi) /
/// Diamond(DiamondNameListMax200) / Asset(AssetAmt)`; the Hacd payload wrap
/// emission is exercised only against the real field).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TransferAsset {
    Hac(field::Amount),
    Sat(field::Amount),
    Diamond(u64),
    Asset(u32),
}

/// Declared transfer intent; `None` endpoints mean the tx main account.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TransferIntent {
    pub from: Option<AddrOrPtr>,
    pub to: Option<AddrOrPtr>,
    pub asset: TransferAsset,
}

/// Output of a successful action (spec 4.1: gas for the caller to settle,
/// ret for the host call, hooks for the narrow list).
#[derive(Clone, Debug, PartialEq)]
pub struct ActOut {
    pub gas: u32,
    pub ret: Vec<u8>,
    pub op: Option<()>,
}

impl ActOut {
    pub fn none() -> Self {
        ActOut {
            gas: 0,
            ret: Vec::new(),
            op: None,
        }
    }
}

/// Nested branch report for precheck, signature collection and SDK trees.
pub struct NestedActions<'a, A> {
    pub depth_inc: usize,
    pub branches: Vec<Vec<&'a A>>,
}

impl<'a, A> NestedActions<'a, A> {
    /// All branch children flattened (branch order preserved).
    pub fn flatten(&self) -> Vec<&'a A> {
        let mut out = Vec::new();
        for branch in &self.branches {
            out.extend(branch.iter().copied());
        }
        out
    }
}
