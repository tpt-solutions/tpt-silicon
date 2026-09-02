use serde::{Deserialize, Serialize};

/// Index of a [`Signal`] within its owning [`Module::signals`] arena.
pub type NetId = u32;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Ty {
    pub width: u32,
    pub signed: bool,
}

impl Ty {
    pub fn bit() -> Self {
        Ty { width: 1, signed: false }
    }
    pub fn uint(width: u32) -> Self {
        Ty { width, signed: false }
    }
    pub fn int(width: u32) -> Self {
        Ty { width, signed: true }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ConstValue {
    /// Two's-complement bit pattern, truncated to `ty.width` bits.
    pub value: i128,
    pub ty: Ty,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PortDirection {
    Input,
    Output,
    InOut,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Port {
    pub name: String,
    pub direction: PortDirection,
    pub ty: Ty,
    /// Index into `Module::signals` for this port's backing net.
    pub net: NetId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SignalKind {
    Wire,
    Reg,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Signal {
    pub name: String,
    pub kind: SignalKind,
    pub ty: Ty,
    /// Power-on value for `Reg`-kind signals (e.g. Silica's `Reg<u8>(0)`
    /// literal initializer), consumed by `tpt-silicon-synth`'s elaboration pass to
    /// populate `Register::init`. `None` means "starts as X in simulation".
    /// Meaningless for `Wire`-kind signals.
    pub init: Option<ConstValue>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Edge {
    Rising,
    Falling,
}

/// A reference to a net-level value: a signal, a constant, or a structural
/// combination of the two. Used by primitive/structural nodes ([`crate::Gate`],
/// [`crate::Mux`], [`crate::Register`], [`crate::Memory`]) which, unlike
/// [`crate::Expr`], only ever operate on already-elaborated nets.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum NetRef {
    Net(NetId),
    Const(ConstValue),
    Slice { base: Box<NetRef>, hi: u32, lo: u32 },
    Concat(Vec<NetRef>),
}

impl NetRef {
    pub fn net(id: NetId) -> Self {
        NetRef::Net(id)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    LogAnd,
    LogOr,
    BitAnd,
    BitOr,
    BitXor,
    Eq,
    Ne,
    Lt,
    Gt,
    Le,
    Ge,
    Shl,
    Shr,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum UnOp {
    LogNot,
    BitNot,
    Neg,
}

/// A pre-elaboration RTL expression tree, as produced by an HDL frontend
/// (e.g. `tpt-silica-tptir`). [`crate::Elaborate`] in `tpt-silicon-synth` lowers `Expr`
/// trees (and the [`crate::Stmt`]/[`crate::Always`] control flow around them)
/// into flat, net-only structural nodes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Expr {
    Const(ConstValue),
    Ref(NetId),
    Binary {
        op: BinOp,
        lhs: Box<Expr>,
        rhs: Box<Expr>,
    },
    Unary {
        op: UnOp,
        expr: Box<Expr>,
    },
    /// Reinterpret/resize `expr` as `ty` (sign-extend, zero-extend, or truncate).
    Cast {
        expr: Box<Expr>,
        ty: Ty,
    },
    Slice {
        base: Box<Expr>,
        hi: u32,
        lo: u32,
    },
    /// A dynamically-indexed single bit/element, e.g. array or bit-select by
    /// a non-constant expression. `tpt-silicon-synth`'s elaboration pass lowers this
    /// to a `Mux` selecting among the statically-sliced alternatives.
    Index {
        base: Box<Expr>,
        index: Box<Expr>,
    },
    Concat(Vec<Expr>),
    /// Ternary-style select, lowered from `if`/`match`/`when` chains.
    Cond {
        arms: Vec<(Expr, Expr)>,
        default: Box<Expr>,
    },
}
