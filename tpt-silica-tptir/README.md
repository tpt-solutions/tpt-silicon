# tpt-silica-tptir

![CI](https://github.com/tpt-solutions/tpt-silicon/actions/workflows/ci.yml/badge.svg)

The bridge from Silica's internal IR (`tpt-silica-ir`) to the shared TPT IR
(`tpt-silicon-ir`) — the interchange format consumed by `tpt-silicon-synth`/`tpt-silicon-sim`.
Unlike the Verilog backend, this produces a structured IR the rest of the suite can keep
transforming, not a text dump.

Part of [`tpt-silicon`](https://github.com/tpt-solutions/tpt-silicon) — the seam between the
Silica HDL world and the TPT Silicon tool world.

## What it implements

- **Program lowering** (`lower_program`) — converts a whole `IrProgram` into a
  `TptProgram`; `top` is left unset (`None`) and callers pick the top module themselves.
- **Module lowering** — ports and signals become net-indexed `TptSignal`s with `Ty { width,
  signed }` resolved from `IrType::width` and the enum layouts; `Reg` initializers are
  const-evaluated into `ConstValue`s; module bodies become ordered `IrNode` streams
  (`Assign`, `Instance`, `Always`).
- **Body ordering for simulation** — `Wire<T>(expr)` drivers are emitted as explicit
  continuous assigns placed *first* in body order, because `tpt-silicon-sim` evaluates
  combinational nodes in a single forward pass and a wire's driver must precede its readers
  (documented in the lowering code).
- **Statement and expression mapping** — `IrStmt::If`/`Case` become `TptStmt::If`/`Case`
  (discriminants as `ConstValue` arms), operators map 1:1 onto `TptBinOp`/`TptUnOp`,
  `When` expressions become `TptExpr::Cond`, and `Slice`/`Concat`/`Cast`/`Index` carry over.
- **Net-only connection subset** (`expr_to_netref`) — instance port connections accept only
  plain nets, literals, slices, and concatenations; anything richer raises
  `LowerError::InvalidNetRef` rather than being silently dropped.
- **Error type** (`LowerError`) — `UndeclaredSignal` and `InvalidNetRef`, via `thiserror`.
- **Metadata passthrough** — timing/power/area metadata maps onto the TPT IR's
  `TimingInfo`/`PowerInfo`/`AreaInfo` slots.

## Installation

This is a workspace-internal crate of the `tpt-silicon` repository; depend on it by path:

```toml
[dependencies]
tpt-silica-tptir = { path = "../tpt-silica-tptir" }
```

## Usage

The parse → check → lower → bridge pipeline, exactly as the crate's tests run it:

```rust
let tpt = tpt_silica_tptir::lower_program(&silica_ir)?;

// The result is ordinary tpt-silicon-ir data — serialize it the standard way:
let bytes = tpt_silicon_ir::to_bytes(&tpt)?;   // a .tptir file for synth/sim
```

From the CLI, the same bridge runs as `tpt-silica build --backend tptir`.

## Position in tpt-silicon

The linking stage between the two halves of the workspace. It consumes only
`tpt-silica-ir` (plus `tpt-silicon-ir` as the target vocabulary) and is consumed by
`tpt-silicon-synth`, `tpt-silicon-sim`, and `tpt-silicon-dft`, as well as `tpt-silica-cli`'s
`build --backend tptir` and the workspace benchmarks.

```text
tpt-silica-ir ─▶ tpt-silica-tptir ─▶ tpt-silicon-ir ─▶ tpt-silicon-synth ─▶ sim/test/dft
              └▶ tpt-silica-verilog ─▶ .v text
```

## Scope and limitations

- `Reg` initializers: only plain integer/bool literals are const-evaluated. As documented on
  `const_eval_literal`, richer initializers (e.g. enum-variant constructors) are left unset,
  meaning the register starts as `X` in simulation — a documented simplification, not a
  silent truncation.
- Instance port connections accept the net-only subset; `LowerError::InvalidNetRef` is
  returned for anything else (Silica's typechecker already restricts port arguments to
  signals or literals).
- Changes to either IR's format require updating this crate (noted in AGENTS.md) — it is the
  single translation point between the two formats.

## Testing

`cargo test -p tpt-silica-tptir` runs 3 inline tests: counter lowering (ports, the `Reg`
signal with its `u8` type, one `Always` node, one continuous assign), a serialization
round-trip through `tpt_silicon_ir::to_bytes`/`from_bytes`, and module instantiation
lowering to an `IrNode::Instance` with all port connections.

## License

Apache-2.0 — see `LICENSE` in the repository root.
