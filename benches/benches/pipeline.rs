//! Benchmarks for `tpt-silicon-synth` and `tpt-silicon-sim` on the shared `.silica` example
//! designs (`spec.txt`'s "Benchmark suite vs. Yosys/Verilator" deliverable).
//!
//! This crate benchmarks TPT Silicon's own pipeline stages in isolation; it
//! does *not* invoke Yosys/Verilator directly (neither is a guaranteed-
//! available dependency of this repo/sandbox). To compare against them,
//! run the equivalent flow externally on the same `examples/*.v` files
//! (Verilog output from `silica build --backend verilog`) and compare wall
//! time — `hyperfine 'yosys -p "synth; stat" examples/fifo.v'` and
//! `hyperfine 'verilator --lint-only examples/fifo.v'` are the natural
//! external comparators. See `TODO.md` Phase 3 for tracking that follow-up.

use criterion::{criterion_group, criterion_main, Criterion};

fn build_tptir(src: &str) -> tpt_silicon_ir::Program {
    let (ast, parse_diags) = tpt_silica_parse::parse(src);
    assert_eq!(parse_diags, Vec::new());
    let (checked, check_diags) = tpt_silica_typecheck::check(&ast);
    assert_eq!(check_diags, Vec::new());
    let ir = tpt_silica_ir::lower(&checked);
    tpt_silica_tptir::lower_program(&ir).expect("lower to TPT IR failed")
}

const COUNTER: &str = include_str!("../../examples/counter.silica");
const FIFO: &str = include_str!("../../examples/fifo.silica");
const UART_TX: &str = include_str!("../../examples/uart_tx.silica");

fn bench_synth(c: &mut Criterion) {
    let mut group = c.benchmark_group("tpt-silicon-synth");
    for (name, src) in [("counter", COUNTER), ("fifo", FIFO), ("uart_tx", UART_TX)] {
        let program = build_tptir(src);
        group.bench_function(name, |b| {
            b.iter(|| tpt_silicon_synth::synthesize(std::hint::black_box(&program)));
        });
    }
    group.finish();
}

fn bench_sim(c: &mut Criterion) {
    let mut group = c.benchmark_group("tpt-silicon-sim/1000-cycles");
    for (name, src) in [("counter", COUNTER), ("fifo", FIFO), ("uart_tx", UART_TX)] {
        let program = build_tptir(src);
        let elaborated = tpt_silicon_synth::elaborate(&program);
        let module = elaborated.modules.into_iter().next().unwrap();
        group.bench_function(name, |b| {
            b.iter(|| {
                let mut sim = tpt_silicon_sim::Simulator::new(module.clone());
                for _ in 0..1000 {
                    sim.tick("clk");
                }
                std::hint::black_box(sim.time);
            });
        });
    }
    group.finish();
}

#[cfg(feature = "jit")]
fn bench_sim_jit(c: &mut Criterion) {
    let mut group = c.benchmark_group("tpt-silicon-sim-jit/1000-cycles");
    for (name, src) in [("counter", COUNTER), ("fifo", FIFO), ("uart_tx", UART_TX)] {
        let program = build_tptir(src);
        let elaborated = tpt_silicon_synth::elaborate(&program);
        let module = elaborated.modules.into_iter().next().unwrap();
        group.bench_function(name, |b| {
            b.iter(|| {
                let mut sim = tpt_silicon_sim::Simulator::new(module.clone());
                if !sim.enable_jit() {
                    panic!("{name} should be JIT-applicable");
                }
                for _ in 0..1000 {
                    sim.tick_jit("clk");
                }
                std::hint::black_box(sim.time);
            });
        });
    }
    group.finish();
}

#[cfg(feature = "jit")]
criterion_group!(benches, bench_synth, bench_sim, bench_sim_jit);
#[cfg(not(feature = "jit"))]
criterion_group!(benches, bench_synth, bench_sim);
criterion_main!(benches);
