use crate::span::Span;

#[derive(Debug, Clone, PartialEq)]
pub struct Ast {
    pub items: Vec<Item>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Item {
    Module(ModuleDef),
    Enum(EnumDef),
    Struct(StructDef),
    Trait(TraitDef),
    Impl(ImplBlock),
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModuleDef {
    pub name: String,
    pub generics: Vec<GenericParam>,
    pub ports: Vec<Port>,
    pub where_clause: Vec<Expr>,
    pub body: Vec<Stmt>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GenericParam {
    pub name: String,
    pub bound: GenericBound,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub enum GenericBound {
    /// `T: Sized`, `T: Numeric` — a type parameter constrained by a named trait.
    Trait(String),
    /// `T: u32..u64` — a type parameter constrained to a bit-width range.
    WidthRange(TypeExpr, TypeExpr),
    /// `depth: u32` — a compile-time constant parameter of the given primitive type.
    Const(TypeExpr),
    /// No bound given.
    None,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Port {
    pub name: String,
    pub ty: TypeExpr,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Copy)]
pub enum PortDirection {
    In,
    Out,
    InOut,
    Clock,
    Reset,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TypeExpr {
    Bit,
    Clock,
    Reset,
    UInt(u32),
    IInt(u32),
    Fixed(u32, u32),
    Array(Box<TypeExpr>, Box<Expr>),
    In(Box<TypeExpr>),
    Out(Box<TypeExpr>),
    InOut(Box<TypeExpr>),
    Reg(Box<TypeExpr>),
    Wire(Box<TypeExpr>),
    Tuple(Vec<TypeExpr>),
    /// A named type, possibly with generic arguments: `Fifo<u8, 16>`, `T`, `State`.
    Named(String, Vec<TypeArg>),
}

#[derive(Debug, Clone, PartialEq)]
pub enum TypeArg {
    Type(TypeExpr),
    Const(Expr),
}

impl TypeExpr {
    pub fn direction(&self) -> Option<PortDirection> {
        match self {
            TypeExpr::In(_) => Some(PortDirection::In),
            TypeExpr::Out(_) => Some(PortDirection::Out),
            TypeExpr::InOut(_) => Some(PortDirection::InOut),
            TypeExpr::Clock => Some(PortDirection::Clock),
            TypeExpr::Reset => Some(PortDirection::Reset),
            _ => None,
        }
    }

    /// Bit width if statically known for this shape of type (ignoring direction wrappers).
    pub fn inner(&self) -> &TypeExpr {
        match self {
            TypeExpr::In(t) | TypeExpr::Out(t) | TypeExpr::InOut(t) => t,
            other => other,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EnumDef {
    pub name: String,
    pub generics: Vec<GenericParam>,
    pub variants: Vec<EnumVariant>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EnumVariant {
    pub name: String,
    pub kind: VariantKind,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub enum VariantKind {
    Unit,
    Tuple(Vec<TypeExpr>),
    Struct(Vec<(String, TypeExpr)>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct StructDef {
    pub name: String,
    pub generics: Vec<GenericParam>,
    pub fields: Vec<(String, TypeExpr)>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TraitDef {
    pub name: String,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ImplBlock {
    pub trait_name: Option<String>,
    pub type_name: String,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Stmt {
    /// `let name: Type? = expr;`
    Let {
        name: String,
        ty: Option<TypeExpr>,
        value: Expr,
        span: Span,
    },
    /// `on clk.rising { ... }` / `on clk.falling { ... }`
    On {
        clock: Expr,
        edge: Edge,
        body: Vec<Stmt>,
        span: Span,
    },
    /// `when cond { body } otherwise when cond2 { .. } otherwise { .. }`
    When {
        arms: Vec<(Expr, Vec<Stmt>)>,
        otherwise: Option<Vec<Stmt>>,
        span: Span,
    },
    Match {
        scrutinee: Expr,
        arms: Vec<MatchArm>,
        span: Span,
    },
    /// A bare expression statement, e.g. `count.write(counter.read());`
    Expr {
        expr: Expr,
        span: Span,
    },
}

#[derive(Debug, Clone, PartialEq, Copy)]
pub enum Edge {
    Rising,
    Falling,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MatchArm {
    pub pattern: Pattern,
    pub body: Vec<Stmt>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Pattern {
    Wildcard,
    Ident(String),
    IntLit(i128),
    BoolLit(bool),
    /// `Idle`, `Read(addr)`, `Write { addr, data }`
    Variant {
        path: String,
        fields: VariantPatternFields,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub enum VariantPatternFields {
    Unit,
    Tuple(Vec<Pattern>),
    Struct(Vec<(String, Pattern)>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Expr {
    pub kind: ExprKind,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ExprKind {
    IntLit(i128),
    FloatLit(f64),
    BoolLit(bool),
    Ident(String),
    /// `receiver.method(args)`, e.g. `counter.read()`
    MethodCall {
        receiver: Box<Expr>,
        method: String,
        args: Vec<Expr>,
    },
    /// `receiver.field`, e.g. `clk.rising` (parsed generically, refined later)
    Field {
        receiver: Box<Expr>,
        field: String,
    },
    /// `Name(args...)` — module instantiation, `Reg<T>(init)`, `Wire<T>(expr)`, or a function-style call.
    Call {
        callee: Box<Expr>,
        args: Vec<CallArg>,
    },
    /// `Name<generic_args>` used as a callee, e.g. `Reg<u8>`, `Fifo<u8, 16>`.
    Generic {
        base: Box<Expr>,
        args: Vec<TypeArg>,
    },
    Binary {
        op: BinOp,
        lhs: Box<Expr>,
        rhs: Box<Expr>,
    },
    Unary {
        op: UnOp,
        expr: Box<Expr>,
    },
    Cast {
        expr: Box<Expr>,
        ty: TypeExpr,
    },
    Index {
        base: Box<Expr>,
        index: Box<Expr>,
    },
    Array(Vec<Expr>),
    /// `[expr; count]`
    ArrayRepeat {
        value: Box<Expr>,
        count: Box<Expr>,
    },
    /// `when cond { expr } otherwise { expr }` used as a value.
    WhenExpr {
        arms: Vec<(Expr, Expr)>,
        otherwise: Box<Expr>,
    },
    StructLit {
        path: String,
        fields: Vec<(String, Expr)>,
    },
    Path(Vec<String>),
}

#[derive(Debug, Clone, PartialEq)]
pub enum CallArg {
    Positional(Expr),
    Named(String, Expr),
}

#[derive(Debug, Clone, Copy, PartialEq)]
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

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum UnOp {
    Not,
    Neg,
}
