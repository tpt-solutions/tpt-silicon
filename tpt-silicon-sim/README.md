# tpt-silicon-sim

![CI](https://github.com/tpt-solutions/tpt-silicon/actions/workflows/ci.yml/badge.svg)

An event-driven, two-phase, four-state (0/1/X/Z) simulator over elaborated `tpt-silicon-ir`
netlists, with VCD trace output (see `spec.txt` §4.3).

## What it implements

- **`Simulator`** (`sim`) — phase 1 evaluates combinational primitives (`Gate`, `Arith`,
  `Compare`, `Mux`) to steady state; phase 2 updates all registers simultaneously from the
  values phase 1 computed, on a named clock edge (`tick("clk")`). Registers start at their
  `init` constant, everything else starts as X. Signals are driven/read by name
  (`set_bits`/`get`), and `time` advances per tick.
- **Four-state values** (`value`) — `Value` is a bit-vector up to 128 bits wide with separate
  `bits`/`unknown`/`hiz` masks, so X and Z propagate through operations instead of being
  coerced to 0.
- **Evaluation semantics** (`eval`) — four-state rules for every structural primitive:
  `eval_gate`, `eval_arith`, `eval_compare`, `eval_mux` (e.g. arithmetic over an unknown input
  yields unknown bits).
- **VCD output** (`vcd`) — `VcdWriter::new` emits the VCD header for a module's nets,
  `dump_initial`/`dump` write value changes for `Simulator` traces.
- **Optional `jit` feature** (`jit`) — Cranelift-compiled combinational blocks (`JitComb`).
  Off by default: the crate doc notes JIT compilation is deferred and this is a
  correctness-first interpreter that works without it.
- **CLI** — loads a `.tptir` bincode file (auto-elaborating with `tpt_silicon_synth::elaborate`
  if behavioral `Assign`/`Always` nodes remain), toggles a clock (default `clk`) for `-n`
  cycles, and writes a VCD.

## Installation

A workspace-internal crate of [`tpt-silicon`](https://github.com/tpt-solutions/tpt-silicon) —
not published standalone. Depend on it by path:

```toml
[dependencies]
tpt-silicon-sim = { path = "../tpt-silicon-sim" }
```

## Usage

```rust
use tpt_silicon_sim::Simulator;

// A module from tpt_silicon_synth::elaborate — flat, structural, no behavioral nodes.
let mut sim = Simulator::new(module);
sim.set_bits("rst", 1);
sim.tick("clk");               // synchronous reset
sim.set_bits("rst", 0);
sim.set_bits("enable", 1);
sim.tick("clk");
assert_eq!(sim.get("count").bits, 1);
```

CLI:

```console
$ tpt-silicon-sim design.synth.tptir --module Counter -n 100 --vcd counter.vcd
simulated 100 cycles, wrote counter.vcd
```

## Position in tpt-silicon

Downstream of `tpt-silicon-synth` (which elaborates — and can tech-map — the netlists it
simulates) and upstream of `tpt-silicon-test`, which drives the same `Simulator` from
generated testbenches, and `tpt-silicon-dft`, which uses it to compute good-machine capture
responses for scan patterns.

```text
tpt-silicon-synth (elaborate) ─▶ tpt-silicon-sim ─┬─▶ tpt-silicon-test (testbench execution)
                                                  └─▶ tpt-silicon-dft (expected responses)
```

## Scope and limitations

- `Instance` and `Memory` nodes are not yet simulated — a documented limitation in `sim.rs`:
  this phase covers flat, single-module designs, which is what the shipped `.silica` examples
  produce.
- The Cranelift JIT is deferred by design (crate-level doc); the interpreter is the default
  and only path unless you build with `--features jit`.
- `Z` is tracked in `Value` for four-state completeness, but nothing drives it yet — the
  primitive set has no tristate buffer node (noted in `value.rs`; reserved for later bus
  modeling).

## Testing

`cargo test -p tpt-silicon-sim` runs 13 inline tests covering the `Simulator` (counter
increment/reset/hold, X-initialization versus register inits, example smoke tests on
`examples/*.silica`), four-state evaluation semantics, the `Value` bit-vector invariants, and
VCD writing.

## License

Apache-2.0 — see `LICENSE` in the repository root.
