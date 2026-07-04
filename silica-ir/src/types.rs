use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum IrType {
    Bit,
    Clock,
    Reset,
    UInt(u32),
    IInt(u32),
    /// Total width, fractional width.
    Fixed(u32, u32),
    Array(Box<IrType>, u32),
    /// A named enum type; its bit layout lives in [`EnumLayout`].
    Named(String),
}

impl IrType {
    /// Bit width of this type once lowered to Verilog, given enum layouts for
    /// resolving `Named` types.
    pub fn width(&self, enums: &std::collections::HashMap<String, EnumLayout>) -> u32 {
        match self {
            IrType::Bit | IrType::Clock | IrType::Reset => 1,
            IrType::UInt(w) | IrType::IInt(w) => *w,
            IrType::Fixed(w, _) => *w,
            IrType::Array(elem, len) => elem.width(enums) * len,
            IrType::Named(name) => enums.get(name).map(|e| e.total_width).unwrap_or(1),
        }
    }

    pub fn is_signed(&self) -> bool {
        matches!(self, IrType::IInt(_))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum PortDirection {
    In,
    Out,
    InOut,
    Clock,
    Reset,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IrPort {
    pub name: String,
    pub direction: PortDirection,
    pub ty: IrType,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum SignalKind {
    Reg,
    Wire,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IrSignal {
    pub name: String,
    pub kind: SignalKind,
    pub ty: IrType,
    /// Initial/driving value: reset value for `Reg`, driving expression for `Wire`.
    pub init: IrExpr,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IrInstance {
    pub name: String,
    pub module: String,
    pub connections: Vec<(String, IrExpr)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Edge {
    Rising,
    Falling,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IrProcess {
    pub clock: String,
    pub edge: Edge,
    pub body: Vec<IrStmt>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IrAssign {
    pub target: String,
    pub value: IrExpr,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum IrStmt {
    Assign(IrAssign),
    If {
        cond: IrExpr,
        then_branch: Vec<IrStmt>,
        else_branch: Option<Vec<IrStmt>>,
    },
    /// Lowered from `match`: a case split on the enum discriminant bits.
    Case {
        scrutinee: IrExpr,
        arms: Vec<CaseArm>,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CaseArm {
    /// `None` means the default/wildcard arm.
    pub discriminant: Option<u64>,
    pub body: Vec<IrStmt>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    And,
    Or,
    BitAnd,
    BitOr,
    BitXor,
    Eq,
    Ne,
    Lt,
    Gt,
    Le,
    Ge,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum UnOp {
    Not,
    Neg,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum IrExpr {
    IntLit(i128, IrType),
    BoolLit(bool),
    Ident(String),
    Binary {
        op: BinOp,
        lhs: Box<IrExpr>,
        rhs: Box<IrExpr>,
    },
    Unary {
        op: UnOp,
        expr: Box<IrExpr>,
    },
    Cast {
        expr: Box<IrExpr>,
        ty: IrType,
    },
    Index {
        base: Box<IrExpr>,
        index: Box<IrExpr>,
    },
    /// A bit-slice `base[hi:lo]`, used to extract enum discriminant/payload fields.
    Slice {
        base: Box<IrExpr>,
        hi: u32,
        lo: u32,
    },
    /// Concatenation, used to build enum literals (`{discriminant, payload}`).
    Concat(Vec<IrExpr>),
    When {
        arms: Vec<(IrExpr, IrExpr)>,
        otherwise: Box<IrExpr>,
    },
}

/// Bit layout for an enum type: a leading discriminant field followed by a
/// payload region wide enough for the largest variant's data.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EnumLayout {
    pub name: String,
    pub discriminant_width: u32,
    pub payload_width: u32,
    pub total_width: u32,
    pub variants: Vec<EnumVariantLayout>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EnumVariantLayout {
    pub name: String,
    pub discriminant: u64,
    /// Field name (or index for tuple variants), type, and (hi, lo) bit offsets within the payload.
    pub fields: Vec<(String, IrType, u32, u32)>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Metadata {
    pub timing_ns: Option<f64>,
    pub power_mw: Option<f64>,
    pub area_um2: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IrModule {
    pub name: String,
    pub generics: Vec<String>,
    pub ports: Vec<IrPort>,
    pub signals: Vec<IrSignal>,
    pub instances: Vec<IrInstance>,
    pub processes: Vec<IrProcess>,
    pub assigns: Vec<IrAssign>,
    pub metadata: Metadata,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct IrProgram {
    pub modules: Vec<IrModule>,
    pub enums: std::collections::HashMap<String, EnumLayout>,
}
