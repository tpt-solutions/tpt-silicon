# tpt-silicon-benches

![CI](https://github.com/tpt-solutions/tpt-silicon/actions/workflows/ci.yml/badge.svg)

Criterion benchmarks for the `tpt-silicon-synth` and `tpt-silicon-sim` pipeline stages on the
shared `.silica` example designs — `spec.txt`'s "Benchmark suite vs. Yosys/Verilator"
deliverable, in the `benches/` directory.

## What it implements

- **`pipeline` benchmark target** (`benches/pipeline.rs`, criterion, `harness = false`) with two
  groups:
  - `tpt-silicon-synth` — times `tpt_silicon_synth::synthesize` on each example design
    (`counter`, `fifo`, `uart_tx`), with parse → typecheck → Silica IR → TPT IR done once
    outside the timed loop.
  - `tpt-silicon-sim/1000-cycles` — elaborates each design, builds a `tpt_silicon_sim::Simulator`,
    and times 1000 `clk` ticks.
- **Optional `jit` feature** — adds a `tpt-silicon-sim-jit/1000-cycles` group that enables the
  simulator's Cranelift JIT (`enable_jit()` + `tick_jit`) for the same three designs; off by
  default, matching the `tpt-silicon-sim` feature.
- **External comparison protocol** — the module docs document how to compare against Yosys and
  Verilator externally (they are deliberately not repo dependencies): run the equivalent flow on
  the `examples/*.v` Verilog output with `hyperfine` and compare wall time.

## Installation

Workspace-internal benchmark crate — not published to crates.io and not a dependency of any
other crate. Run from the repository root:

```sh
cargo bench -p tpt-silicon-benches                     # all groups
cargo bench -p tpt-silicon-benches -- synth            # one group (name filter)
cargo bench -p tpt-silicon-benches --features jit      # include the Cranelift JIT group
```

## Usage

The example sources (`examples/counter.silica`, `examples/fifo.silica`, `examples/uart_tx.silica`)
are compiled into the benchmark binary with `include_str!`, so each iteration measures the
pipeline stage alone with no I/O. Criterion reports per-design statistics under `target/criterion/`;
open `target/criterion/report/index.html` after a run for the HTML report. For the external
baseline, the module docs suggest:

```console
$ hyperfine 'yosys -p "synth; stat" examples/fifo.v'
$ hyperfine 'verilator --lint-only examples/fifo.v'
```

## Position in tpt-silicon

`benches` sits at the end of the `tpt-silicon-synth → tpt-silicon-sim` chain and guards the
performance of the workspace's central hub: per AGENTS.md, it provides "Criterion benchmarks for
synth/sim on example designs". It consumes the same example programs the CI test-suite and the
`tpt-silica-verilog` integration test compile.

## Scope and limitations

- It benchmarks TPT Silicon's own pipeline stages in isolation and does **not** invoke Yosys or
  Verilator (neither is a guaranteed-available dependency of the repo) — cross-tool comparison is
  a manual, external `hyperfine` exercise tracked in `TODO.md` Phase 3.
- The benchmarks reference `examples/*.silica` via `include_str!` — moving those files breaks
  bench compilation (AGENTS.md gotcha).

## Testing

No unit tests — the crate's deliverable *is* the benchmark run. `cargo bench -p
tpt-silicon-benches` compiles the target and executes both groups; the assertions in
`build_tptir` (clean parse and typecheck for every example) double as a smoke test of the
frontend pipeline.

## License

Apache-2.0 — see `LICENSE` in the repository root.
