# tpt-silicon-doc

![CI](https://github.com/tpt-solutions/tpt-silicon/actions/workflows/ci.yml/badge.svg)

A Markdown documentation generator for Verilog/SystemVerilog sources: parses with
`tpt-silicon-parse` and emits a module-hierarchy tree plus per-module parameter, port,
instance, and internal-signal tables.

## What it implements

- **`generate_markdown(&[DocInput])`** — one Markdown document across all inputs:
  - **Module hierarchy** — computes root modules (those never instantiated by another module
    in the input set) and renders each root as an ASCII tree of instantiated children,
    descending through generate blocks. Children outside the input set are labeled
    `(external)`, and a recursion guard keeps (illegal) recursive instantiation from looping.
  - **Per-module sections** (`## \`module\``) with Markdown tables:
    - **Parameters** — name and rendered default expression.
    - **Ports** — name, direction (`input`/`output`/`inout`), and width (`[msb:lsb]` or `1`).
    - **Instances** — instance name → module, flattened out of generate-if/for bodies.
    - **Internal Signals** — name, kind (`wire`/`reg`/`logic`/`integer`/`bit`), width, also
      generate-flattened.
- **`DocInput`** — a named source file's parsed `SourceFile`, the unit the generator consumes.
- **CLI** — takes any number of Verilog files, prints the Markdown to stdout or writes it
  with `-o/--output`.

## Installation

A workspace-internal crate of [`tpt-silicon`](https://github.com/tpt-solutions/tpt-silicon) —
not published standalone. Depend on it by path:

```toml
[dependencies]
tpt-silicon-doc = { path = "../tpt-silicon-doc" }
```

## Usage

```rust
use tpt_silicon_doc::{generate_markdown, DocInput};

let (top, _) = tpt_silicon_parse::parse("module top(input clk, output [7:0] o); ... endmodule");
let (sub, _) = tpt_silicon_parse::parse("module sub(input clk, output reg [7:0] out); ... endmodule");
let inputs = vec![
    DocInput { name: "top.v".into(), file: &top },
    DocInput { name: "sub.v".into(), file: &sub },
];
let md = generate_markdown(&inputs);
assert!(md.contains("# Module Hierarchy"));
assert!(md.contains("| `clk` | input | 1 |"));
assert!(md.contains("| `u_sub` | `sub` |"));
```

CLI (flags from the clap definition):

```console
$ tpt-silicon-doc rtl/top.v rtl/sub.v -o docs/rtl.md
wrote docs/rtl.md
```

## Position in tpt-silicon

Consumes the `tpt-silicon-parse` AST and is a leaf tool — its Markdown goes to humans, not to
another crate. It sits alongside `tpt-silicon-lint` and `tpt-silicon-fmt` as the AST-level
utilities over the shared parser, documenting the same Verilog the Silica frontend emits.

## Scope and limitations

- Documentation is structural only — what the AST records: hierarchy, ports, parameters,
  instances, signals. Behavior (always blocks, assign statements) is not described, and there
  is no comment/doc-comment extraction.
- Only `Item::Module` is documented; interfaces and classes are skipped by the generator.

## Testing

`cargo test -p tpt-silicon-doc` runs 1 inline test: a two-file top/sub design checks the
hierarchy header and tree, the per-module section, the port table row (`clk | input | 1`), and
the instance table row (`u_sub` → `sub`).

## License

Apache-2.0 — see `LICENSE` in the repository root.
