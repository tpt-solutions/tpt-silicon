use crate::types::{ConstValue, Edge, Expr, NetId, NetRef};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Instance {
    pub name: String,
    pub module: String,
    /// (port name, net driving/driven by that port) pairs.
    pub connections: Vec<(String, NetRef)>,
}

/// A behavioral continuous assignment: `assign target = value;`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Assign {
    pub target: NetId,
    pub value: Expr,
}

/// A behavioral clocked process, pre-elaboration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Always {
    pub clock: NetId,
    pub edge: Edge,
    pub body: Vec<Stmt>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Stmt {
    Assign { target: NetId, value: Expr },
    If { cond: Expr, then_branch: Vec<Stmt>, else_branch: Vec<Stmt> },
    Case { scrutinee: Expr, arms: Vec<CaseArm> },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CaseArm {
    /// `None` is the default/wildcard arm.
    pub value: Option<ConstValue>,
    pub body: Vec<Stmt>,
}

/// A primitive n-ary structural gate over already-elaborated nets. Operates
/// bitwise across the full width of `output` (word-level, not bit-blasted;
/// `tpt-silicon-synth`'s technology-mapping pass expands these to single-bit std
/// cells for `width > 1`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum GateOp {
    And,
    Or,
    Xor,
    Nand,
    Nor,
    Xnor,
    Not,
    Buf,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Gate {
    pub op: GateOp,
    pub output: NetId,
    pub inputs: Vec<NetRef>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ArithOp {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    Shl,
    Shr,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Arith {
    pub op: ArithOp,
    pub output: NetId,
    pub lhs: NetRef,
    pub rhs: NetRef,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CompareOp {
    Eq,
    Ne,
    Lt,
    Gt,
    Le,
    Ge,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Compare {
    pub op: CompareOp,
    pub output: NetId,
    pub lhs: NetRef,
    pub rhs: NetRef,
}

/// A structural n-way multiplexer: `output = inputs[sel]` (inputs indexed in
/// order; the last entry acts as the default if `sel` runs out of range).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Mux {
    pub output: NetId,
    pub sel: NetRef,
    pub inputs: Vec<NetRef>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResetSpec {
    pub signal: NetId,
    pub active_high: bool,
    pub synchronous: bool,
    pub value: ConstValue,
}

/// A single-bit-wide-or-vector edge-triggered flip-flop.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Register {
    pub output: NetId,
    pub data: NetRef,
    pub clock: NetId,
    pub edge: Edge,
    pub enable: Option<NetRef>,
    pub reset: Option<ResetSpec>,
    /// Power-on value; `None` means the register starts as `X` in simulation.
    pub init: Option<ConstValue>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MemWritePort {
    pub clock: NetId,
    pub edge: Edge,
    pub enable: Option<NetRef>,
    pub addr: NetRef,
    pub data: NetRef,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MemReadPort {
    pub output: NetId,
    pub addr: NetRef,
    /// `None` means an asynchronous (combinational) read.
    pub clock: Option<NetId>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Memory {
    pub name: String,
    pub word_width: u32,
    pub depth: u32,
    pub write_ports: Vec<MemWritePort>,
    pub read_ports: Vec<MemReadPort>,
}

/// A single node in a module's body. Combines the behavioral RTL forms
/// (`Assign`/`Always`) emitted by HDL frontends with the flat structural
/// primitives (`Gate`/`Arith`/`Compare`/`Mux`/`Register`/`Memory`) produced
/// by `tpt-silicon-synth`'s elaboration pass; both forms can coexist in the same
/// module body, and tools that only need one (e.g. `tpt-silicon-sim`) evaluate
/// whichever nodes are present.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum IrNode {
    // Structural
    Instance(Instance),

    // Behavioral (pre-elaboration RTL)
    Assign(Assign),
    Always(Always),

    // Primitives (post-elaboration netlist)
    Gate(Gate),
    Arith(Arith),
    Compare(Compare),
    Mux(Mux),
    Register(Register),
    Memory(Memory),
}
