# tpt-silica-ir

![CI](https://github.com/tpt-solutions/tpt-silicon/actions/workflows/ci.yml/badge.svg)

The typed, flattened IR for Silica: it lowers a type-checked program into a concrete
signals/instances/processes representation with bincode serialization, ready for the Verilog
backend and the TPT IR bridge.

Part of [`tpt-silicon`](https://github.com/tpt-solutions/tpt-silicon) — the middle stage of the
Silica frontend that both output paths consume.

## What it implements

- **Lowering** (`lower`) — converts a `tpt-silica-typecheck` `CheckedProgram` into an
  `IrProgram`: each module body becomes a list of signals, instances, processes, and
  continuous assigns.
- **IR types** (`types`) — `IrModule` (ports `IrPort`, `IrSignal` with kind `Reg`/`Wire` and
  init/driving expression, `IrInstance` with named port connections, `IrProcess` keyed by
  clock + `Edge`, `IrAssign`), typed expressions `IrExpr` (literals carry `IrType`; includes
  `Slice` and `Concat` for enum field extraction/assembly), and statements `IrStmt`
  (`Assign`, `If`, and `Case` — the lowering of `match` on enum discriminants).
- **Type model** (`IrType`) — `Bit`/`Clock`/`Reset`, `UInt`/`IInt`, `Fixed`, arrays, and
  `Named` enums; `IrType::width` resolves bit widths against the enum layouts, and
  `is_signed` distinguishes signedness.
- **Enum layouts** (`EnumLayout`, `EnumVariantLayout`) — a leading discriminant field plus a
  payload region sized to the largest variant, with per-field `(hi, lo)` bit offsets; `match`
  arms lower to numeric discriminant comparisons.
- **Serialization** (`to_bytes`/`from_bytes`) — bincode round-trip of `IrProgram` for fast
  on-disk caching between incremental builds.
- **Metadata** (`Metadata`) — optional timing/power/area slots on each module.

## Installation

This is a workspace-internal crate of the `tpt-silicon` repository; depend on it by path:

```toml
[dependencies]
tpt-silica-ir = { path = "../tpt-silica-ir" }
```

## Usage

The parse → check → lower pipeline, exactly as the crate's own tests build IR:

```rust
use tpt_silica_ir::{from_bytes, lower, to_bytes};

let source = r#"
    module M(clk: Clock, a: In<u8>, b: Out<u8>) {
        b.write(a.read());
    }
"#;
let (ast, _) = tpt_silica_parse::parse(source);
let (checked, _) = tpt_silica_typecheck::check(&ast);
let ir = lower(&checked);

let bytes = to_bytes(&ir)?;          // bincode for on-disk caching
let back = from_bytes(&bytes)?;      // round-trips
```

## Position in tpt-silicon

Third stage of the Silica frontend. It consumes the AST from `tpt-silica-parse` and the
`CheckedProgram` from `tpt-silica-typecheck`, and feeds both backends:

```text
tpt-silica-parse ─▶ tpt-silica-typecheck ─▶ tpt-silica-ir ─▶ tpt-silica-verilog  (Verilog-2005)
                                                          └▶ tpt-silica-tptir ─▶ tpt-silicon-ir
```

## Scope and limitations

- The lowering is intentionally straight-line, **not** SSA: as documented on `lower`, each
  module becomes a flat list of signals/instances/processes/assigns — which is what the Phase 1
  Verilog backend consumes. A true SSA form with dataflow optimization passes is deferred to
  Phase 3 (`tpt-silicon-synth`).
- Enum payload field widths use the primitive widths (`field_width`); only the variant layout
  needed by the backend is computed, not a general packing policy.

## Testing

`cargo test -p tpt-silica-ir` runs 3 inline tests: counter lowering (ports, the `Reg` signal,
one process, the output assign), the bincode round-trip, and enum layout construction
(3 variants → 2 discriminant bits, 48-bit payload) with `match` lowering to an `IrStmt::Case`.

## License

Apache-2.0 — see `LICENSE` in the repository root.
