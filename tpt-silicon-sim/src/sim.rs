//! Event-driven two-phase simulator over an elaborated (structural) `tpt-silicon-ir`
//! module: phase 1 evaluates combinational primitives to steady state, phase
//! 2 (on a clock edge) updates registers simultaneously from the values
//! phase 1 computed.
//!
//! Expects `Assign`/`Always` (behavioral) nodes to already be gone — run
//! [`tpt_silicon_synth::elaborate`] first. `Instance` and `Memory` nodes are not yet
//! simulated (a documented limitation: this phase covers flat, single-module
//! designs, which is what all of the shipped `.silica` examples produce).

use crate::eval::{eval_arith, eval_compare, eval_gate, eval_mux};
use crate::value::Value;
use std::collections::HashMap;
use tpt_silicon_ir::{Edge, IrNode, Module, NetId, NetRef};

pub struct Simulator {
    pub module: Module,
    pub state: HashMap<NetId, Value>,
    pub time: u64,
    #[cfg(feature = "jit")]
    jit: Option<crate::jit::JitComb>,
}

impl Simulator {
    pub fn new(module: Module) -> Self {
        let mut state = HashMap::new();
        for (id, sig) in module.signals.iter().enumerate() {
            state.insert(id as NetId, Value::x(sig.ty.width));
        }
        for node in &module.body {
            if let IrNode::Register(r) = node {
                if let Some(init) = &r.init {
                    state.insert(r.output, Value::from_const(init));
                }
            }
        }
        let mut sim = Simulator {
            module,
            state,
            time: 0,
            #[cfg(feature = "jit")]
            jit: None,
        };
        sim.eval_comb();
        sim
    }

    /// Compiles the Cranelift fast path for this module (`--features jit`).
    /// Returns `false` (and leaves the simulator running purely on the
    /// interpreter) if the module uses something the fast path doesn't
    /// support yet — see `jit.rs` module docs.
    #[cfg(feature = "jit")]
    pub fn enable_jit(&mut self) -> bool {
        match crate::jit::JitComb::compile(&self.module) {
            Some(j) => {
                self.jit = Some(j);
                true
            }
            None => false,
        }
    }

    /// Whether every signal currently holds a fully-known value — the
    /// precondition for using the JIT fast path, which has no X/Z channel.
    pub fn all_known(&self) -> bool {
        self.state.values().all(|v| !v.has_unknown())
    }

    #[cfg(feature = "jit")]
    fn to_jit_buffer(&self) -> Vec<u64> {
        (0..self.module.signals.len() as NetId)
            .map(|id| self.state.get(&id).map(|v| v.bits as u64).unwrap_or(0))
            .collect()
    }

    #[cfg(feature = "jit")]
    fn load_jit_buffer(&mut self, buf: &[u64]) {
        for (id, sig) in self.module.signals.iter().enumerate() {
            self.state.insert(id as NetId, Value::from_u128(buf[id] as u128, sig.ty.width));
        }
    }

    /// Runs one full clock period via the compiled fast path if
    /// [`Simulator::enable_jit`] succeeded and [`Simulator::all_known`]
    /// holds; otherwise transparently falls back to [`Simulator::tick`].
    /// Returns whether the JIT path actually ran.
    #[cfg(feature = "jit")]
    pub fn tick_jit(&mut self, clock_name: &str) -> bool {
        let Some(jit) = &self.jit else {
            self.tick(clock_name);
            return false;
        };
        if !self.all_known() {
            self.tick(clock_name);
            return false;
        }
        let clock_id = self.net_id(clock_name);
        let mut buf = self.to_jit_buffer();

        buf[clock_id as usize] = 1;
        jit.run_comb(&mut buf);
        jit.run_seq(&mut buf, Edge::Rising);
        jit.run_comb(&mut buf);
        buf[clock_id as usize] = 0;
        jit.run_comb(&mut buf);
        jit.run_seq(&mut buf, Edge::Falling);
        jit.run_comb(&mut buf);

        self.load_jit_buffer(&buf);
        self.time += 1;
        true
    }

    pub fn net_id(&self, name: &str) -> NetId {
        self.module
            .signals
            .iter()
            .position(|s| s.name == name)
            .unwrap_or_else(|| panic!("unknown signal `{name}` in module `{}`", self.module.name))
            as NetId
    }

    pub fn get(&self, name: &str) -> Value {
        self.state[&self.net_id(name)]
    }

    pub fn set(&mut self, name: &str, value: Value) {
        let id = self.net_id(name);
        self.state.insert(id, value);
        self.eval_comb();
    }

    pub fn set_bits(&mut self, name: &str, bits: u128) {
        let width = self.module.signals[self.net_id(name) as usize].ty.width;
        self.set(name, Value::from_u128(bits, width));
    }

    fn eval_netref(&self, nr: &NetRef) -> Value {
        match nr {
            NetRef::Net(id) => self
                .state
                .get(id)
                .copied()
                .unwrap_or(Value::x(self.module.signals[*id as usize].ty.width)),
            NetRef::Const(c) => Value::from_const(c),
            NetRef::Slice { base, hi, lo } => self.eval_netref(base).slice(*hi, *lo),
            NetRef::Concat(items) => {
                Value::concat(&items.iter().map(|i| self.eval_netref(i)).collect::<Vec<_>>())
            }
        }
    }

    /// Evaluates every combinational node in body order. Elaborated bodies
    /// are already dependency-ordered (each node's inputs were emitted
    /// before it), so a single forward pass reaches steady state.
    pub fn eval_comb(&mut self) {
        for i in 0..self.module.body.len() {
            let node = &self.module.body[i];
            let update = match node {
                IrNode::Gate(g) => {
                    let width = self.module.signals[g.output as usize].ty.width;
                    let vals: Vec<Value> = g.inputs.iter().map(|nr| self.eval_netref(nr)).collect();
                    Some((g.output, eval_gate(g.op, &vals, width)))
                }
                IrNode::Arith(a) => {
                    let width = self.module.signals[a.output as usize].ty.width;
                    let l = self.eval_netref(&a.lhs);
                    let r = self.eval_netref(&a.rhs);
                    Some((a.output, eval_arith(a.op, &l, &r, width)))
                }
                IrNode::Compare(c) => {
                    let l = self.eval_netref(&c.lhs);
                    let r = self.eval_netref(&c.rhs);
                    Some((c.output, eval_compare(c.op, &l, &r)))
                }
                IrNode::Mux(mx) => {
                    let width = self.module.signals[mx.output as usize].ty.width;
                    let sel = self.eval_netref(&mx.sel);
                    let vals: Vec<Value> =
                        mx.inputs.iter().map(|nr| self.eval_netref(nr)).collect();
                    Some((mx.output, eval_mux(&sel, &vals, width)))
                }
                _ => None,
            };
            if let Some((id, v)) = update {
                self.state.insert(id, v);
            }
        }
    }

    /// Applies all registers on `edge` simultaneously, using values already
    /// present in `state` (i.e. this cycle's settled combinational phase),
    /// then re-settles combinational logic that reads the new register
    /// outputs.
    pub fn clock_edge(&mut self, clock_name: &str, edge: Edge) {
        let clock_id = self.net_id(clock_name);
        let mut updates = Vec::new();
        for node in &self.module.body {
            if let IrNode::Register(r) = node {
                if r.clock == clock_id && r.edge == edge {
                    let data = self.eval_netref(&r.data);
                    updates.push((r.output, data));
                }
            }
        }
        for (id, v) in updates {
            self.state.insert(id, v);
        }
        self.eval_comb();
        self.time += 1;
    }

    /// One full clock period: rising edge then falling edge, driving
    /// `clock_name` itself so `$clock.rising`/`$clock.falling`-style reads
    /// of the clock net observe the toggle too.
    pub fn tick(&mut self, clock_name: &str) {
        self.set_bits(clock_name, 1);
        self.clock_edge(clock_name, Edge::Rising);
        self.set_bits(clock_name, 0);
        self.clock_edge(clock_name, Edge::Falling);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build(src: &str) -> Module {
        let (ast, parse_diags) = tpt_silica_parse::parse(src);
        assert_eq!(parse_diags, Vec::new());
        let (checked, check_diags) = tpt_silica_typecheck::check(&ast);
        assert_eq!(check_diags, Vec::new());
        let ir = tpt_silica_ir::lower(&checked);
        let tpt = tpt_silica_tptir::lower_program(&ir).expect("lower to TPT IR failed");
        let elaborated = tpt_silicon_synth::elaborate(&tpt);
        elaborated.modules.into_iter().next().unwrap()
    }

    #[test]
    fn counter_increments_each_cycle_and_resets() {
        let m = build(
            r#"
            module Counter(
                clk: Clock,
                rst: Reset,
                enable: In<Bit>,
                count: Out<u8>,
            ) {
                let counter = Reg<u8>(0);

                on clk.rising {
                    when rst.read() {
                        counter.write(0);
                    } otherwise when enable.read() {
                        counter.write(counter.read() + 1);
                    }
                }

                count.write(counter.read());
            }
        "#,
        );
        let mut sim = Simulator::new(m);
        sim.set_bits("rst", 1);
        sim.tick("clk");
        sim.set_bits("rst", 0);
        sim.set_bits("enable", 1);
        assert_eq!(sim.get("count").bits, 0);
        sim.tick("clk");
        assert_eq!(sim.get("count").bits, 1);
        sim.tick("clk");
        assert_eq!(sim.get("count").bits, 2);
        sim.set_bits("enable", 0);
        sim.tick("clk");
        assert_eq!(sim.get("count").bits, 2, "count should hold when enable is low");
    }

    #[test]
    fn register_without_init_starts_unknown() {
        let m = build(
            r#"
            module M(clk: Clock, d: In<u8>, q: Out<u8>) {
                let r = Reg<u8>(0);
                on clk.rising { r.write(d.read()); }
                q.write(r.read());
            }
        "#,
        );
        let sim = Simulator::new(m);
        // Explicit `Reg<u8>(0)` initializer means it's not X at t=0 in this
        // language (Silica always requires an initial value) -- verifies we
        // pick that up rather than defaulting to X.
        assert!(!sim.get("q").has_unknown());
        assert_eq!(sim.get("q").bits, 0);
    }
}

#[cfg(test)]
mod example_smoke_tests {
    use super::*;

    fn build_file(path: &str) -> Module {
        let src = std::fs::read_to_string(path).unwrap();
        let (ast, parse_diags) = tpt_silica_parse::parse(&src);
        assert_eq!(parse_diags, Vec::new());
        let (checked, check_diags) = tpt_silica_typecheck::check(&ast);
        assert_eq!(check_diags, Vec::new());
        let ir = tpt_silica_ir::lower(&checked);
        let tpt = tpt_silica_tptir::lower_program(&ir).expect("lower to TPT IR failed");
        let elaborated = tpt_silicon_synth::elaborate(&tpt);
        elaborated.modules.into_iter().next().unwrap()
    }

    #[test]
    fn fifo_push_then_pop_round_trips_a_byte() {
        let m = build_file("../examples/fifo.silica");
        let mut sim = Simulator::new(m);
        sim.set_bits("rst", 1);
        sim.tick("clk");
        sim.set_bits("rst", 0);

        sim.set_bits("push_data", 0x42);
        sim.set_bits("push", 1);
        sim.tick("clk");
        sim.set_bits("push", 0);
        assert_eq!(sim.get("empty").bits, 0);

        sim.set_bits("pop", 1);
        assert_eq!(sim.get("out").bits, 0x42);
        sim.tick("clk");
        sim.set_bits("pop", 0);
        assert_eq!(sim.get("empty").bits, 1);
    }
}

#[cfg(all(test, feature = "jit"))]
mod jit_tests {
    use super::*;

    fn build(src: &str) -> Module {
        let (ast, parse_diags) = tpt_silica_parse::parse(src);
        assert_eq!(parse_diags, Vec::new());
        let (checked, check_diags) = tpt_silica_typecheck::check(&ast);
        assert_eq!(check_diags, Vec::new());
        let ir = tpt_silica_ir::lower(&checked);
        let tpt = tpt_silica_tptir::lower_program(&ir).expect("lower to TPT IR failed");
        let elaborated = tpt_silicon_synth::elaborate(&tpt);
        elaborated.modules.into_iter().next().unwrap()
    }

    #[test]
    fn jit_matches_interpreter_on_counter() {
        let src = r#"
            module Counter(
                clk: Clock,
                rst: Reset,
                enable: In<Bit>,
                count: Out<u8>,
            ) {
                let counter = Reg<u8>(0);

                on clk.rising {
                    when rst.read() {
                        counter.write(0);
                    } otherwise when enable.read() {
                        counter.write(counter.read() + 1);
                    }
                }

                count.write(counter.read());
            }
        "#;

        let mut interp = Simulator::new(build(src));
        interp.set_bits("rst", 1);
        interp.tick("clk");
        interp.set_bits("rst", 0);
        interp.set_bits("enable", 1);

        let mut jit = Simulator::new(build(src));
        assert!(
            jit.enable_jit(),
            "counter should be JIT-applicable (all widths <= 64, single clock)"
        );
        jit.set_bits("enable", 0);
        jit.set_bits("rst", 1);
        // The very first tick still falls back to the interpreter: `clk`
        // itself hasn't been driven by anything yet (nothing sets it before
        // the first tick), so `all_known()` correctly refuses the JIT path
        // here. From the second tick on, `clk` has a known value and the
        // fast path can run.
        assert!(!jit.tick_jit("clk"), "first tick should fall back (clk starts unknown)");
        jit.set_bits("rst", 0);
        jit.set_bits("enable", 1);

        for _ in 0..40 {
            interp.tick("clk");
            let ran_jit = jit.tick_jit("clk");
            assert!(ran_jit, "state should stay fully known for this design from here on");
            assert_eq!(jit.get("count"), interp.get("count"));
            assert_eq!(jit.get("counter"), interp.get("counter"));
        }
    }

    #[test]
    fn jit_matches_interpreter_on_fifo() {
        let src = std::fs::read_to_string("../examples/fifo.silica").unwrap();
        let mut interp = Simulator::new(build(&src));
        let mut jit = Simulator::new(build(&src));
        assert!(jit.enable_jit());

        interp.set_bits("rst", 1);
        jit.set_bits("rst", 1);
        interp.tick("clk");
        jit.tick_jit("clk");
        interp.set_bits("rst", 0);
        jit.set_bits("rst", 0);

        let inputs = ["push", "push_data", "pop"];
        let pattern: [(u128, u128, u128); 8] = [
            (1, 10, 0),
            (1, 20, 0),
            (0, 0, 1),
            (1, 30, 0),
            (0, 0, 1),
            (0, 0, 1),
            (1, 40, 0),
            (1, 50, 0),
        ];
        for (push, data, pop) in pattern {
            interp.set_bits(inputs[0], push);
            interp.set_bits(inputs[1], data);
            interp.set_bits(inputs[2], pop);
            jit.set_bits(inputs[0], push);
            jit.set_bits(inputs[1], data);
            jit.set_bits(inputs[2], pop);
            interp.tick("clk");
            let ran = jit.tick_jit("clk");
            assert!(ran);
            assert_eq!(jit.get("out"), interp.get("out"));
            assert_eq!(jit.get("empty"), interp.get("empty"));
            assert_eq!(jit.get("full"), interp.get("full"));
        }
    }
}
