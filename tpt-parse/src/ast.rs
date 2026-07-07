use crate::span::Span;

#[derive(Debug, Clone, PartialEq)]
pub struct SourceFile {
    pub items: Vec<Item>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Item {
    Module(Module),
    Interface(Interface),
    Class(Class),
}

// ---- Modules ----

#[derive(Debug, Clone, PartialEq)]
pub struct Module {
    pub name: String,
    pub params: Vec<ParamDecl>,
    pub ports: Vec<PortDecl>,
    pub items: Vec<ModuleItem>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParamDecl {
    pub name: String,
    pub default: Option<Expr>,
    pub is_local: bool,
    pub span: Span,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Input,
    Output,
    Inout,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NetKind {
    Wire,
    Reg,
    Logic,
    Integer,
    Bit,
    Implicit,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DataType {
    pub kind: NetKind,
    pub signed: bool,
    /// Packed range `[msb:lsb]`, e.g. `[7:0]`.
    pub range: Option<(Expr, Expr)>,
}

impl DataType {
    pub fn implicit() -> Self {
        DataType { kind: NetKind::Implicit, signed: false, range: None }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PortDecl {
    pub name: String,
    pub direction: Direction,
    pub ty: DataType,
    pub unpacked_dims: Vec<(Expr, Expr)>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ModuleItem {
    NetDecl(NetDecl),
    Param(ParamDecl),
    ContinuousAssign(Assign),
    AlwaysBlock(AlwaysBlock),
    InitialBlock(Statement),
    FinalBlock(Statement),
    Instance(Instance),
    GenerateBlock(Vec<ModuleItem>),
    GenerateIf(GenerateIf),
    GenerateFor(GenerateFor),
    Function(Function),
    Task(Task),
    Assertion(Assertion),
    Genvar(Vec<String>),
    Typedef(Typedef),
}

/// A single declared name within a `NetDecl`: its identifier, any unpacked
/// array dimensions, and an optional initializer expression.
pub type NetDeclName = (String, Vec<(Expr, Expr)>, Option<Expr>);

#[derive(Debug, Clone, PartialEq)]
pub struct NetDecl {
    pub kind: NetKind,
    pub ty: DataType,
    pub names: Vec<NetDeclName>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Typedef {
    pub name: String,
    pub ty: DataType,
    pub span: Span,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssignOp {
    Blocking,
    NonBlocking,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Assign {
    pub lhs: Expr,
    pub rhs: Expr,
    pub span: Span,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlwaysKind {
    Always,
    AlwaysComb,
    AlwaysFF,
    AlwaysLatch,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AlwaysBlock {
    pub kind: AlwaysKind,
    pub sensitivity: Sensitivity,
    pub body: Statement,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Sensitivity {
    /// No `@(...)` clause at all (only legal for `always_comb`/`always_latch`).
    None,
    /// `@*` or `@(*)`.
    Star,
    /// `@(posedge clk, negedge rst)` / `@(a or b)`.
    List(Vec<SensItem>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct SensItem {
    pub edge: Option<Edge>,
    pub expr: Expr,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    Posedge,
    Negedge,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Instance {
    pub module_name: String,
    pub param_overrides: Vec<(Option<String>, Expr)>,
    pub instances: Vec<InstanceItem>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct InstanceItem {
    pub instance_name: String,
    /// `.name(expr)` connections; `None` name means positional.
    pub connections: Vec<(Option<String>, Option<Expr>)>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GenerateIf {
    pub cond: Expr,
    pub then_branch: Vec<ModuleItem>,
    pub else_branch: Option<Vec<ModuleItem>>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GenerateFor {
    pub var: String,
    pub init: Expr,
    pub cond: Expr,
    pub step: Statement,
    pub block_name: Option<String>,
    pub body: Vec<ModuleItem>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Function {
    pub name: String,
    pub return_ty: DataType,
    pub ports: Vec<PortDecl>,
    pub body: Statement,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Task {
    pub name: String,
    pub ports: Vec<PortDecl>,
    pub body: Statement,
    pub span: Span,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssertKind {
    Assert,
    Assume,
    Cover,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Assertion {
    pub kind: AssertKind,
    pub is_concurrent: bool,
    pub cond: Expr,
    pub label: Option<String>,
    pub span: Span,
}

// ---- Interfaces / classes (SV subset) ----

#[derive(Debug, Clone, PartialEq)]
pub struct Interface {
    pub name: String,
    pub ports: Vec<PortDecl>,
    pub items: Vec<ModuleItem>,
    pub modports: Vec<Modport>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Modport {
    pub name: String,
    pub signals: Vec<(Direction, String)>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Class {
    pub name: String,
    pub extends: Option<String>,
    pub fields: Vec<ClassField>,
    pub methods: Vec<Function>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClassField {
    pub name: String,
    pub ty: DataType,
    pub span: Span,
}

// ---- Statements ----

#[derive(Debug, Clone, PartialEq)]
pub enum Statement {
    Block(Vec<Statement>, Span),
    Assign {
        op: AssignOp,
        lhs: Expr,
        rhs: Expr,
        span: Span,
    },
    If {
        cond: Expr,
        then_branch: Box<Statement>,
        else_branch: Option<Box<Statement>>,
        span: Span,
    },
    Case {
        kind: CaseKind,
        scrutinee: Expr,
        arms: Vec<CaseArm>,
        span: Span,
    },
    For {
        init: Box<Statement>,
        cond: Expr,
        step: Box<Statement>,
        body: Box<Statement>,
        span: Span,
    },
    While {
        cond: Expr,
        body: Box<Statement>,
        span: Span,
    },
    Repeat {
        count: Expr,
        body: Box<Statement>,
        span: Span,
    },
    Forever {
        body: Box<Statement>,
        span: Span,
    },
    VarDecl {
        decl: NetDecl,
        span: Span,
    },
    Call {
        name: String,
        args: Vec<Expr>,
        span: Span,
    },
    Disable {
        target: String,
        span: Span,
    },
    Return {
        value: Option<Expr>,
        span: Span,
    },
    Timing {
        delay: Option<Expr>,
        sensitivity: Option<Sensitivity>,
        body: Box<Statement>,
        span: Span,
    },
    Assertion(Assertion),
    Empty(Span),
}

impl Statement {
    pub fn span(&self) -> Span {
        match self {
            Statement::Block(_, s)
            | Statement::Assign { span: s, .. }
            | Statement::If { span: s, .. }
            | Statement::Case { span: s, .. }
            | Statement::For { span: s, .. }
            | Statement::While { span: s, .. }
            | Statement::Repeat { span: s, .. }
            | Statement::Forever { span: s, .. }
            | Statement::VarDecl { span: s, .. }
            | Statement::Call { span: s, .. }
            | Statement::Disable { span: s, .. }
            | Statement::Return { span: s, .. }
            | Statement::Timing { span: s, .. }
            | Statement::Empty(s) => *s,
            Statement::Assertion(a) => a.span,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaseKind {
    Case,
    CaseX,
    CaseZ,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CaseArm {
    pub labels: Vec<Expr>,
    pub is_default: bool,
    pub body: Statement,
    pub span: Span,
}

// ---- Expressions ----

#[derive(Debug, Clone, PartialEq)]
pub struct Expr {
    pub kind: ExprKind,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ExprKind {
    Number(NumberLit),
    Ident(String),
    SysCall {
        name: String,
        args: Vec<Expr>,
    },
    Concat(Vec<Expr>),
    /// `{count{expr}}`
    Replicate {
        count: Box<Expr>,
        value: Box<Expr>,
    },
    Index {
        base: Box<Expr>,
        index: Box<Expr>,
    },
    /// `base[msb:lsb]`
    PartSelect {
        base: Box<Expr>,
        msb: Box<Expr>,
        lsb: Box<Expr>,
    },
    /// `base[start +: width]` / `base[start -: width]`
    IndexedPartSelect {
        base: Box<Expr>,
        start: Box<Expr>,
        width: Box<Expr>,
        plus: bool,
    },
    Field {
        base: Box<Expr>,
        field: String,
    },
    Call {
        name: String,
        args: Vec<Expr>,
    },
    Unary {
        op: UnOp,
        expr: Box<Expr>,
    },
    Binary {
        op: BinOp,
        lhs: Box<Expr>,
        rhs: Box<Expr>,
    },
    Ternary {
        cond: Box<Expr>,
        then_branch: Box<Expr>,
        else_branch: Box<Expr>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct NumberLit {
    /// The raw source text, e.g. `"8'hFF"`, `"10"`, `"4'b10x1"`.
    pub raw: String,
    pub width: Option<u32>,
    pub signed: bool,
    /// Parsed value, when it contains no `x`/`z`/`?` bits.
    pub value: Option<i128>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnOp {
    Not,
    BitNot,
    Neg,
    Plus,
    AndReduce,
    NandReduce,
    OrReduce,
    NorReduce,
    XorReduce,
    XnorReduce,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Pow,
    LogAnd,
    LogOr,
    BitAnd,
    BitOr,
    BitXor,
    BitXnor,
    Eq,
    Ne,
    CaseEq,
    CaseNe,
    Lt,
    Gt,
    Le,
    Ge,
    Shl,
    Shr,
    ShlArith,
    ShrArith,
}
