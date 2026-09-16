# tpt-silicon-test

![CI](https://github.com/tpt-solutions/tpt-silicon/actions/workflows/ci.yml/badge.svg)

Testbench generation and coverage tracking over `tpt-silicon-ir` (see `spec.txt` §4.8):
seeded, reproducible Verilog testbenches with constrained-random stimulus, plus toggle
coverage measured by driving `tpt-silicon-sim`.

## What it implements

- **`generate_verilog_testbench`** (`testbench`) — a self-contained Verilog testbench
  (`<module>_tb`) from a module's port interface: instantiates the DUT, drives a clock at
  `clock_period`, and applies seeded random stimulus to every non-clock input.
  `TestbenchOptions` holds `cycles`, `seed`, and `clock_period`.
- **`Rng`** (`rng`) — dependency-free xorshift64* PRNG; a given seed always produces the same
  stimulus, so a failing run is reproducible (`next_u64`, `next_bits(width)`).
- **Toggle coverage** (`coverage`) — `ToggleCoverage::new(&Module)` snapshots each net's
  (name, width); `sample(&state)` records, per signal bit, whether a known 0 and a known 1
  were ever observed; `report()` yields a `CoverageReport` with `percent()`, covered/total
  bit counts, and per-signal `SignalCoverage` breakdowns.
- **CLI** — two subcommands: `generate` (writes `<module>_tb.v`) and `coverage` (elaborates
  if needed, runs randomized `tpt-silicon-sim` cycles, prints the toggle report with
  below-100% signals called out).

## Installation

A workspace-internal crate of [`tpt-silicon`](https://github.com/tpt-solutions/tpt-silicon) —
not published standalone. Depend on it by path:

```toml
[dependencies]
tpt-silicon-test = { path = "../tpt-silicon-test" }
```

## Usage

```rust
use tpt_silicon_sim::Simulator;
use tpt_silicon_test::{Rng, ToggleCoverage, TestbenchOptions, generate_verilog_testbench};

// 1. Emit a reproducible Verilog testbench for external simulators.
let tb = generate_verilog_testbench(
    &module,
    &TestbenchOptions { cycles: 20, seed: 1, clock_period: 10 },
);

// 2. Or measure toggle coverage with the built-in simulator.
let mut sim = Simulator::new(module);
let mut cov = ToggleCoverage::new(&sim.module);
cov.sample(&sim.state);
let mut rng = Rng::new(1);
for _ in 0..50 {
    sim.set_bits("enable", rng.next_bits(1));
    sim.tick("clk");
    cov.sample(&sim.state);
}
let report = cov.report();
println!("toggle coverage: {:.1}%", report.percent());
```

CLI (subcommands from the clap definition):

```console
$ tpt-silicon-test generate design.synth.tptir --cycles 20 --seed 1
wrote Counter_tb.v

$ tpt-silicon-test coverage design.synth.tptir --cycles 50 --seed 1
toggle coverage: 87.5% (14/16 bits)
  count: 7/8 bits toggled
```

## Position in tpt-silicon

The last stop of the core RTL chain (`… → tpt-silicon-synth → tpt-silicon-sim →
tpt-silicon-test`): it consumes elaborated `tpt-silicon-ir` modules, drives them through
`tpt-silicon-sim`, and emits artifacts for humans or external Verilog simulators. It is a
leaf tool; the DFT pattern-generation counterpart lives in `tpt-silicon-dft`.

## Scope and limitations

- Coverage is toggle-only: the `coverage.rs` module doc states line/branch/FSM coverage are
  future work, since line/branch instrumentation would require carrying IR provenance back to
  Silica/Verilog source spans — out of scope here.
- Testbench stimulus is constrained-random only: assertion generation from specifications and
  functional coverage are documented as future work in `testbench.rs`.

## Testing

`cargo test -p tpt-silicon-test` runs 5 inline tests: `Rng` reproducibility for a fixed seed
and bounded `next_bits` output, toggle-coverage sampling and reporting (bits never toggled
stay uncovered), and the generated testbench's structure.

## License

Apache-2.0 — see `LICENSE` in the repository root.
