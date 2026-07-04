# TPT Silicon + TPT Silica

An open-source EDA (Electronic Design Automation) tool suite, licensed under Apache 2.0.

This repository hosts two related projects, built together as a single Cargo workspace:

- **TPT Silica** — a new hardware description language (HDL) that compiles to Verilog and to a
  native intermediate representation (IR). See [`verilog.txt`](verilog.txt) for the language
  design.
- **TPT Silicon** — the EDA tool suite (linting, formatting, documentation, synthesis,
  simulation, physical design) that consumes Verilog and the shared IR. See
  [`spec.txt`](spec.txt) for the full design.

`spec.txt` and `verilog.txt` are the source-of-truth design docs. [`TODO.md`](TODO.md) tracks
build progress against them.

## Build order

Silica's frontend is built first, since it compiles to Verilog and native IR that feed directly
into the Silicon tools. Silicon's tools are then layered on top, consuming that output.

## Workspace layout

| Crate | Purpose |
|---|---|
| `silica-parse` | Silica lexer + parser -> AST |
| `silica-typecheck` | Silica type inference and checking |
| `silica-ir` | Silica typed SSA IR |
| `silica-verilog` | Silica IR -> Verilog/SystemVerilog codegen |
| `tpt-parse` | Verilog/SystemVerilog subset parser |
| `tpt-lint` | Verilog lint rule engine |
| `tpt-fmt` | Verilog formatter |
| `tpt-doc` | Verilog documentation generator |

## Development

```sh
cargo build --workspace
cargo test --workspace
cargo fmt --all
cargo clippy --workspace --all-targets
```
