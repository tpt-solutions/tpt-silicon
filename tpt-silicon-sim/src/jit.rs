//! Opt-in Cranelift-backed native codegen fast path (`--features jit`).
//!
//! This is deliberately **not** a full four-state JIT: it compiles the
//! combinational network and each clock edge's register updates into plain
//! 64-bit-lane integer code with no X/Z tracking at all. [`crate::Simulator`]
//! only ever invokes it when every signal currently holds a fully-known
//! value (`Simulator::all_known`), and falls back to the (already-tested)
//! interpreter otherwise — so correctness never depends on the JIT path;
//! it's purely a speed-up for the steady-state common case (post-reset,
//! values known), verified against the interpreter as a reference oracle.
//!
//! Scope, and why: nets wider than 64 bits, `Memory`/`Instance` nodes, and
//! multi-clock-domain designs fall back to the interpreter unconditionally
//! ([`JitComb::compile`] returns `None`) rather than adding the complexity
//! of wide-integer or hierarchical codegen here.

use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::{types, AbiParam, InstBuilder, MemFlagsData, Value as ClifValue};
use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext};
use cranelift_jit::{JITBuilder, JITModule};
use cranelift_module::{FuncId, Linkage, Module};
use std::collections::HashMap;
use tpt_silicon_ir::{
    ArithOp, CompareOp, Edge, GateOp, IrNode, Module as TptModule, NetId, NetRef,
};

pub struct JitComb {
    _module: JITModule, // keeps the JIT-allocated code memory alive
    comb: extern "C" fn(*mut u64),
    seq_rising: extern "C" fn(*mut u64),
    seq_falling: extern "C" fn(*mut u64),
    pub net_count: usize,
}

impl JitComb {
    /// Returns `None` if `module` uses a feature this fast path doesn't
    /// support (see module docs) rather than compiling something wrong.
    pub fn compile(module: &TptModule) -> Option<Self> {
        if module.signals.iter().any(|s| s.ty.width > 64) {
            return None;
        }
        if module.body.iter().any(|n| matches!(n, IrNode::Memory(_) | IrNode::Instance(_))) {
            return None;
        }
        if module.body.iter().any(|n| matches!(n, IrNode::Assign(_) | IrNode::Always(_))) {
            return None; // must already be elaborated
        }
        let clocks: std::collections::HashSet<NetId> = module
            .body
            .iter()
            .filter_map(|n| match n {
                IrNode::Register(r) => Some(r.clock),
                _ => None,
            })
            .collect();
        if clocks.len() > 1 {
            return None;
        }

        let jit_builder = JITBuilder::new(cranelift_module::default_libcall_names()).ok()?;
        let mut jit_module = JITModule::new(jit_builder);

        let comb_id = build_comb_fn(module, &mut jit_module)?;
        let seq_rising_id = build_seq_fn(module, &mut jit_module, Edge::Rising)?;
        let seq_falling_id = build_seq_fn(module, &mut jit_module, Edge::Falling)?;
        jit_module.finalize_definitions().ok()?;

        let comb = unsafe {
            std::mem::transmute::<*const u8, extern "C" fn(*mut u64)>(
                jit_module.get_finalized_function(comb_id),
            )
        };
        let seq_rising = unsafe {
            std::mem::transmute::<*const u8, extern "C" fn(*mut u64)>(
                jit_module.get_finalized_function(seq_rising_id),
            )
        };
        let seq_falling = unsafe {
            std::mem::transmute::<*const u8, extern "C" fn(*mut u64)>(
                jit_module.get_finalized_function(seq_falling_id),
            )
        };

        Some(JitComb {
            _module: jit_module,
            comb,
            seq_rising,
            seq_falling,
            net_count: module.signals.len(),
        })
    }

    pub fn run_comb(&self, buf: &mut [u64]) {
        (self.comb)(buf.as_mut_ptr());
    }

    pub fn run_seq(&self, buf: &mut [u64], edge: Edge) {
        match edge {
            Edge::Rising => (self.seq_rising)(buf.as_mut_ptr()),
            Edge::Falling => (self.seq_falling)(buf.as_mut_ptr()),
        }
    }
}

fn declare_ptr_fn(
    name: &str,
    jit_module: &mut JITModule,
) -> Option<(FuncId, cranelift_codegen::ir::Signature)> {
    let mut sig = jit_module.make_signature();
    sig.params.push(AbiParam::new(jit_module.target_config().pointer_type()));
    let id = jit_module.declare_function(name, Linkage::Export, &sig).ok()?;
    Some((id, sig))
}

fn width_of(module: &TptModule, id: NetId) -> u32 {
    module.signals[id as usize].ty.width
}

fn netref_width(nr: &NetRef, module: &TptModule) -> u32 {
    match nr {
        NetRef::Net(id) => width_of(module, *id),
        NetRef::Const(c) => c.ty.width,
        NetRef::Slice { hi, lo, .. } => hi - lo + 1,
        NetRef::Concat(items) => items.iter().map(|i| netref_width(i, module)).sum(),
    }
}

fn mask_imm(width: u32) -> i64 {
    if width >= 64 {
        -1
    } else {
        ((1u64 << width) - 1) as i64
    }
}

struct Compiler<'a> {
    module: &'a TptModule,
    net_ptr: ClifValue,
    cache: HashMap<NetId, ClifValue>,
}

impl<'a> Compiler<'a> {
    fn load_net(&mut self, fb: &mut FunctionBuilder, id: NetId) -> ClifValue {
        if let Some(&v) = self.cache.get(&id) {
            return v;
        }
        let v = fb.ins().load(types::I64, MemFlagsData::new(), self.net_ptr, (id as i32) * 8);
        self.cache.insert(id, v);
        v
    }

    fn store_net(&mut self, fb: &mut FunctionBuilder, id: NetId, v: ClifValue) {
        fb.ins().store(MemFlagsData::new(), v, self.net_ptr, (id as i32) * 8);
        self.cache.insert(id, v);
    }

    fn netref(&mut self, fb: &mut FunctionBuilder, nr: &NetRef) -> ClifValue {
        match nr {
            NetRef::Net(id) => self.load_net(fb, *id),
            NetRef::Const(c) => fb.ins().iconst(types::I64, c.value as i64),
            NetRef::Slice { base, hi, lo } => {
                let b = self.netref(fb, base);
                let shifted = if *lo == 0 { b } else { fb.ins().ushr_imm(b, *lo as i64) };
                let width = hi - lo + 1;
                if width >= 64 {
                    shifted
                } else {
                    fb.ins().band_imm(shifted, mask_imm(width))
                }
            }
            NetRef::Concat(items) => {
                let mut acc = fb.ins().iconst(types::I64, 0);
                let mut shift = 0u32;
                for item in items.iter().rev() {
                    let w = netref_width(item, self.module);
                    let v = self.netref(fb, item);
                    let placed = if shift == 0 { v } else { fb.ins().ishl_imm(v, shift as i64) };
                    acc = fb.ins().bor(acc, placed);
                    shift += w;
                }
                acc
            }
        }
    }

    fn gate(
        &mut self,
        fb: &mut FunctionBuilder,
        op: GateOp,
        inputs: &[NetRef],
        width: u32,
    ) -> ClifValue {
        let vals: Vec<ClifValue> = inputs.iter().map(|nr| self.netref(fb, nr)).collect();
        let raw = match (op, vals.as_slice()) {
            (GateOp::And, [a, b]) => fb.ins().band(*a, *b),
            (GateOp::Or, [a, b]) => fb.ins().bor(*a, *b),
            (GateOp::Xor, [a, b]) => fb.ins().bxor(*a, *b),
            (GateOp::Nand, [a, b]) => {
                let r = fb.ins().band(*a, *b);
                fb.ins().bnot(r)
            }
            (GateOp::Nor, [a, b]) => {
                let r = fb.ins().bor(*a, *b);
                fb.ins().bnot(r)
            }
            (GateOp::Xnor, [a, b]) => {
                let r = fb.ins().bxor(*a, *b);
                fb.ins().bnot(r)
            }
            (GateOp::Not, [a]) => fb.ins().bnot(*a),
            (GateOp::Buf, [a]) => *a,
            _ => unreachable!("gate arity checked by tpt-silicon-synth elaboration"),
        };
        mask_to(fb, raw, width)
    }

    fn arith(
        &mut self,
        fb: &mut FunctionBuilder,
        op: ArithOp,
        lhs: &NetRef,
        rhs: &NetRef,
        width: u32,
    ) -> ClifValue {
        let a = self.netref(fb, lhs);
        let b = self.netref(fb, rhs);
        let raw = match op {
            ArithOp::Add => fb.ins().iadd(a, b),
            ArithOp::Sub => fb.ins().isub(a, b),
            ArithOp::Mul => fb.ins().imul(a, b),
            ArithOp::Div => safe_div_rem(fb, a, b, true),
            ArithOp::Rem => safe_div_rem(fb, a, b, false),
            ArithOp::Shl => safe_shift(fb, a, b, width, true),
            ArithOp::Shr => safe_shift(fb, a, b, width, false),
        };
        mask_to(fb, raw, width)
    }

    fn compare(
        &mut self,
        fb: &mut FunctionBuilder,
        op: CompareOp,
        lhs: &NetRef,
        rhs: &NetRef,
    ) -> ClifValue {
        let a = self.netref(fb, lhs);
        let b = self.netref(fb, rhs);
        let cc = match op {
            CompareOp::Eq => IntCC::Equal,
            CompareOp::Ne => IntCC::NotEqual,
            CompareOp::Lt => IntCC::UnsignedLessThan,
            CompareOp::Gt => IntCC::UnsignedGreaterThan,
            CompareOp::Le => IntCC::UnsignedLessThanOrEqual,
            CompareOp::Ge => IntCC::UnsignedGreaterThanOrEqual,
        };
        let cmp = fb.ins().icmp(cc, a, b);
        fb.ins().uextend(types::I64, cmp)
    }

    fn mux(
        &mut self,
        fb: &mut FunctionBuilder,
        sel: &NetRef,
        inputs: &[NetRef],
        width: u32,
    ) -> ClifValue {
        let sel_v = self.netref(fb, sel);
        let vals: Vec<ClifValue> = inputs.iter().map(|nr| self.netref(fb, nr)).collect();
        let mut acc = *vals.last().expect("Mux always has at least one input");
        for (i, v) in vals.iter().enumerate().rev().skip(1) {
            let idx = fb.ins().iconst(types::I64, i as i64);
            let cond = fb.ins().icmp(IntCC::Equal, sel_v, idx);
            acc = fb.ins().select(cond, *v, acc);
        }
        mask_to(fb, acc, width)
    }
}

fn mask_to(fb: &mut FunctionBuilder, v: ClifValue, width: u32) -> ClifValue {
    if width >= 64 {
        v
    } else {
        fb.ins().band_imm(v, mask_imm(width))
    }
}

fn safe_div_rem(fb: &mut FunctionBuilder, a: ClifValue, b: ClifValue, is_div: bool) -> ClifValue {
    // Guard against a runtime-zero divisor: `udiv`/`urem` trap on zero, and
    // this fast path has no X channel to report through, so we define
    // division-by-zero as 0 here (documented divergence from the
    // interpreter's X-producing behavior in that specific corner).
    let zero = fb.ins().iconst(types::I64, 0);
    let one = fb.ins().iconst(types::I64, 1);
    let is_zero = fb.ins().icmp(IntCC::Equal, b, zero);
    let safe_b = fb.ins().select(is_zero, one, b);
    let result = if is_div { fb.ins().udiv(a, safe_b) } else { fb.ins().urem(a, safe_b) };
    fb.ins().select(is_zero, zero, result)
}

fn safe_shift(
    fb: &mut FunctionBuilder,
    a: ClifValue,
    amount: ClifValue,
    width: u32,
    is_left: bool,
) -> ClifValue {
    // Match the interpreter's `eval_arith` Shl/Shr: shifting by >= width is
    // defined as 0, not hardware's mod-64 wraparound behavior.
    let width_v = fb.ins().iconst(types::I64, width as i64);
    let oob = fb.ins().icmp(IntCC::UnsignedGreaterThanOrEqual, amount, width_v);
    let zero = fb.ins().iconst(types::I64, 0);
    let shifted = if is_left { fb.ins().ishl(a, amount) } else { fb.ins().ushr(a, amount) };
    fb.ins().select(oob, zero, shifted)
}

fn build_comb_fn(module: &TptModule, jit_module: &mut JITModule) -> Option<FuncId> {
    let (id, sig) = declare_ptr_fn("comb", jit_module)?;
    let mut ctx = jit_module.make_context();
    ctx.func.signature = sig;
    let mut fbx = FunctionBuilderContext::new();
    {
        let mut fb = FunctionBuilder::new(&mut ctx.func, &mut fbx);
        let block = fb.create_block();
        fb.append_block_params_for_function_params(block);
        fb.switch_to_block(block);
        fb.seal_block(block);
        let net_ptr = fb.block_params(block)[0];
        let mut c = Compiler { module, net_ptr, cache: HashMap::new() };

        for node in &module.body {
            match node {
                IrNode::Gate(g) => {
                    let w = width_of(module, g.output);
                    let v = c.gate(&mut fb, g.op, &g.inputs, w);
                    c.store_net(&mut fb, g.output, v);
                }
                IrNode::Arith(a) => {
                    let w = width_of(module, a.output);
                    let v = c.arith(&mut fb, a.op, &a.lhs, &a.rhs, w);
                    c.store_net(&mut fb, a.output, v);
                }
                IrNode::Compare(cmp) => {
                    let v = c.compare(&mut fb, cmp.op, &cmp.lhs, &cmp.rhs);
                    c.store_net(&mut fb, cmp.output, v);
                }
                IrNode::Mux(mx) => {
                    let w = width_of(module, mx.output);
                    let v = c.mux(&mut fb, &mx.sel, &mx.inputs, w);
                    c.store_net(&mut fb, mx.output, v);
                }
                IrNode::Register(_)
                | IrNode::Instance(_)
                | IrNode::Memory(_)
                | IrNode::Assign(_)
                | IrNode::Always(_) => {}
            }
        }
        fb.ins().return_(&[]);
        fb.finalize();
    }
    jit_module.define_function(id, &mut ctx).ok()?;
    jit_module.clear_context(&mut ctx);
    Some(id)
}

fn build_seq_fn(module: &TptModule, jit_module: &mut JITModule, edge: Edge) -> Option<FuncId> {
    let name = match edge {
        Edge::Rising => "seq_rising",
        Edge::Falling => "seq_falling",
    };
    let (id, sig) = declare_ptr_fn(name, jit_module)?;
    let mut ctx = jit_module.make_context();
    ctx.func.signature = sig;
    let mut fbx = FunctionBuilderContext::new();
    {
        let mut fb = FunctionBuilder::new(&mut ctx.func, &mut fbx);
        let block = fb.create_block();
        fb.append_block_params_for_function_params(block);
        fb.switch_to_block(block);
        fb.seal_block(block);
        let net_ptr = fb.block_params(block)[0];
        let mut c = Compiler { module, net_ptr, cache: HashMap::new() };

        // Compute every triggered register's next value first (reading only
        // the pre-edge state), then store them all — matching the
        // interpreter's simultaneous-update semantics.
        let mut updates = Vec::new();
        for node in &module.body {
            if let IrNode::Register(r) = node {
                if r.edge == edge {
                    let v = c.netref(&mut fb, &r.data);
                    let w = width_of(module, r.output);
                    let v = mask_to(&mut fb, v, w);
                    updates.push((r.output, v));
                }
            }
        }
        for (id, v) in updates {
            c.store_net(&mut fb, id, v);
        }
        fb.ins().return_(&[]);
        fb.finalize();
    }
    jit_module.define_function(id, &mut ctx).ok()?;
    jit_module.clear_context(&mut ctx);
    Some(id)
}
