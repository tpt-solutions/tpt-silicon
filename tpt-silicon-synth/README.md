# tpt-silicon-synth

![CI](https://github.com/tpt-solutions/tpt-silicon/actions/workflows/ci.yml/badge.svg)

The synthesis pipeline over `tpt-silicon-ir`: elaborates behavioral RTL into a flat structural
netlist, runs technology-independent optimization to a fixpoint, merges equivalent registers,
and maps onto the SkyWater 130nm `sky130_fd_sc_hd` standard cell library (see `spec.txt` §4.2).

## What it implements

- **`elaborate`** (`elaborate`) — lowers behavioral RTL nodes (`Assign`/`Always` over `Expr`
  trees) into a flat, net-only structural netlist of `Gate`/`Arith`/`Compare`/`Mux`/`Register`.
  Clocked processes are elaborated per assigned register into a next-state mux-tree with
  procedural-override semantics (later assignments win; unassigned control paths hold).
- **`const_fold`** (`const_fold`) — constant folding and propagation: any `Gate`/`Arith`/
  `Compare`/`Mux` with all-constant inputs is rewritten to `Buf(Const)`, then constant nets are
  propagated into use sites and dead producers deleted, in a loop.
- **`bool_simplify`** (`bool_simplify`) — local algebraic identities on `Gate` nodes
  (double-negation, `x op x`, identity/annihilator constants) by inspecting producer nets.
- **`dedupe_registers`** (`seq_opt`) — merges `Register` nodes with identical
  (data, clock, edge, enable, reset, init), rewriting uses to the survivor.
- **`optimize` / `optimize_with_plugins`** — runs const-fold → bool-simplify → register-dedupe
  to a `content_hash` fixpoint, then (with plugins) runs `PluginRegistry` synth passes in
  registration order.
- **`tech_map`** (`tech_map`) — bit-blasts word-level primitives into per-bit
  `sky130_fd_sc_hd` cell `Instance`s (`and2_1`, `or2_1`, `xor2_1`, `nand2_1`, `nor2_1`,
  `xnor2_1`, `inv_1`, `buf_1`, `mux2_1`, `dfxtp_1`), reusing `IrNode::Instance` — a mapped
  design is just a netlist of cell instances.
- **`synthesize` / `synthesize_with_plugins`** — the full pipeline: elaborate, optimize,
  tech-map; updates cell/area metadata per module.
- **Optional `ai` feature** — `ai_suggest_strategy` asks a `tpt_silicon_ai::AIProvider` for a
  natural-language optimization-strategy recommendation for a module.
- **CLI** — reads a `.tptir` bincode file, runs `synthesize` (or optimization-only with
  `--no-map`), prints per-module node/cell counts, writes `<input>.synth.tptir`.

## Installation

A workspace-internal crate of [`tpt-silicon`](https://github.com/tpt-solutions/tpt-silicon) —
not published standalone. Depend on it by path:

```toml
[dependencies]
tpt-silicon-synth = { path = "../tpt-silicon-synth" }
```

## Usage

```rust
use tpt_silicon_synth::{elaborate, optimize, synthesize};

// .tptir as written by `tpt-silica build --backend tptir`
let program = tpt_silicon_ir::from_bytes(&bytes)?;

// Full pipeline: flat netlist, optimized, mapped to sky130 cells.
let synthesized = synthesize(&program);

// Or just elaborate + optimize (no tech map) — what simulators prefer.
let mut elaborated = elaborate(&program);
for module in &mut elaborated.modules {
    optimize(module);
}
```

CLI:

```console
$ tpt-silicon-synth design.tptir
module Counter: 42 body nodes, 24 mapped cells
wrote design.synth.tptir

$ tpt-silicon-synth design.tptir --no-map -o design.opt.tptir   # skip tech mapping
```

## Position in tpt-silicon

The central hub of the Silicon toolchain: it consumes `tpt-silicon-ir` (produced by
`tpt-silica build --backend tptir`) plus `tpt-silicon-plugin` for extensible passes, and feeds
`tpt-silicon-sim`, `tpt-silicon-test`, and `tpt-silicon-dft` (which inserts scan on its
elaborated netlists and then optionally tech-maps through `tech_map`).

```text
tpt-silicon-ir (.tptir) ─▶ tpt-silicon-synth ─┬─▶ tpt-silicon-sim ──▶ tpt-silicon-test
                                              ├─▶ tpt-silicon-dft ──▶ tpt-ate handoff
                                              └─▶ (plugin passes via tpt-silicon-plugin)
```

## Scope and limitations

- `tech_map` covers 2-input `And`/`Or`/`Xor`/`Nand`/`Nor`/`Xnor`, 1-input `Not`/`Buf`, 2-input
  `Mux`, and plain `Register`s (no enable/reset). Word-level `Arith`/`Compare`, wider `Mux`es,
  `Memory` nodes, and registers with enable/reset are deliberately left as-is — the module doc
  notes real flows generate those from dedicated adder/comparator/register-file generators,
  which is out of scope here.
- Sequential optimization is register merging only: full retiming is documented in `seq_opt`
  as future work, since it needs a timing model this phase doesn't build.

## Testing

`cargo test -p tpt-silicon-synth` runs 14 inline tests across the passes: end-to-end counter
synthesis to per-bit sky130 `dfxtp_1` DFFs with area metadata, fifo/uart_tx example smoke
tests (including dynamic bit-select lowering to `Mux`), elaboration of clocked processes,
const folding/propagation, boolean identities, register dedup, and tech-map bit-blasting.

## License

Apache-2.0 — see `LICENSE` in the repository root.
