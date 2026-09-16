# tpt-silica-typecheck

![CI](https://github.com/tpt-solutions/tpt-silicon/actions/workflows/ci.yml/badge.svg)

The Phase 1 type checker for Silica. A practical bidirectional checker over `tpt-silica-parse`'s
AST: expected types flow down from annotations, `Reg<T>`/`Wire<T>` instantiations, and write
targets; literals and inferred expressions flow their types back up.

Part of [`tpt-silicon`](https://github.com/tpt-solutions/tpt-silicon) — stage two of the Silica
frontend, between the parser and the IR.

## What it implements

- **Program checking** (`check`) — turns an `Ast` into a `CheckedProgram`: checked modules plus
  symbol tables of enums (`enums`) and structs (`structs`) for later stages.
- **Variable classification** (`VarKind`, `VarInfo`) — every name in a module is a `Port` (with
  direction), `Reg`, `Wire`, `Instance` (a module instantiation like `let uart = UartTx(...)`),
  or `GenericParam`; `CheckedModule.vars` carries the resolved map.
- **Bidirectional inference** — integer literals take the expected type from context (defaulting
  to `u32`), comparisons propagate the left operand's type rightward, arithmetic requires
  compatible operands, `.read()`/`.write()` are recognized as the only signal methods, indexing
  yields element types (bit-select on scalars yields `Bit`).
- **Semantic error checks** — undefined signals, non-`Bit` `when` conditions, writes to
  non-writable ports, width mismatches on writes and module instantiation ports (`expected u8,
  found u16`), registers written outside a clocked `on` block, and the spec's single-writer rule
  (`X written by multiple on processes`).
- **Match exhaustiveness** — variant coverage is checked against the enum definition, reporting
  exactly which variants are not covered; wildcard/identifier arms satisfy it.
- **Pattern binding** — tuple/struct variant sub-patterns bind identifiers with their field
  types for the duration of the arm's body.
- **`describe_type`** — human-readable type names (`u8`, `Fixed<16, 8>`, `Reg<Bit>`) used in
  diagnostics.

## Installation

This is a workspace-internal crate of the `tpt-silicon` repository; depend on it by path:

```toml
[dependencies]
tpt-silica-typecheck = { path = "../tpt-silica-typecheck" }
```

## Usage

The crate is a thin layer over the parser's AST, exactly as its tests exercise it:

```rust
use tpt_silica_typecheck::check;

let source = r#"
    module M(clk: Clock, a: In<u8>, b: Out<u16>) {
        b.write(a.read());
    }
"#;
let (ast, parse_diags) = tpt_silica_parse::parse(source);
let (program, diags) = check(&ast);

assert!(diags.iter().any(|d| d.message.contains("expected"))); // u8 vs u16
```

From the CLI, the same check runs as `tpt-silica check file.silica`.

## Position in tpt-silicon

Second stage of the Silica frontend. It consumes `tpt-silica-parse`'s `Ast` and `Diagnostic`
types and produces the `CheckedProgram` that `tpt-silica-ir` lowers into the typed flattened IR
(and `tpt-silica-cli` drives via its `check` subcommand).

```text
tpt-silica-parse ─▶ tpt-silica-typecheck ─▶ tpt-silica-ir ─▶ tpt-silica-verilog
                                                          └▶ tpt-silica-tptir ─▶ tpt-silicon-ir
```

## Scope and limitations

- Deliberately **not** a full Hindley-Milner/chalk-style trait resolver — that is the
  long-term target described in `verilog.txt`. The crate-level documentation states this is a
  practical bidirectional checker for the Phase 1 language subset (ports, registers, wires,
  enums/match, generics-as-substitution), leaving room for a real constraint solver later
  without changing the public shape.
- Generic parameters are handled as substitution placeholders, not solved constraints.
- `trait`/`impl` items are collected by the parser but currently carry no checking (the
  checker skips them).

## Testing

`cargo test -p tpt-silica-typecheck` runs 5 inline tests: a counter module checking cleanly,
the double-write race across two `on` blocks, width mismatch on a write, non-exhaustive match
reporting the missing variant, and register writes rejected outside clocked blocks.

## License

Apache-2.0 — see `LICENSE` in the repository root.
