# tpt-silicon-parse

![CI](https://github.com/tpt-solutions/tpt-silicon/actions/workflows/ci.yml/badge.svg)

The Verilog/SystemVerilog-subset front end for the tpt-silicon tools: a logos-based lexer and
recursive-descent parser that produce an AST with spans, plus miette-rendered diagnostics and
error recovery so one file can report several independent syntax errors at once.

## What it implements

- **`parse()`** — the one-call entry point: source text in, a `SourceFile` plus a
  `Vec<Diagnostic>` out. The parser recovers from errors so multiple independent errors in
  one file are reported together.
- **Lexer** (`lexer`, `token`) — `lex()` tokenizes with [logos](https://crates.io/crates/logos)
  into a `Vec<(Token, Span)>`; unrecognized characters never abort the run, they are recorded
  as lexical error spans and the stream continues.
- **AST** (`ast`) — `Item::Module` (ANSI and non-ANSI port lists), `Item::Interface` with
  `Modport`s, `Item::Class` with `extends` and methods, `ModuleItem` variants for net/variable
  declarations, `Assign`, `AlwaysBlock` with `Sensitivity` (incl. `Edge` items), `Instance`
  (positional and named connections, parameter overrides), `GenerateIf`/`GenerateFor`,
  `Function`, `Task`, `Assertion`, `Typedef`, and a full `Expr`/`ExprKind` expression tree
  with `UnOp`/`BinOp` and `NumberLit` (sized binary/hex/dec with x/z bits).
- **Diagnostics** (`diagnostics`) — `Diagnostic` with optional help text; `render()`/
  `render_all()` for plain text and `into_report()` for colored [miette](https://crates.io/crates/miette)
  reports pointing at source spans.
- **Incremental parsing** (`incremental`) — `IncrementalParser` caches parse results per file
  path keyed by a content hash, so reparsing an unchanged file is a cache hit (the
  editor/`tpt-silicon-lint` watch-loop case).
- **Spans** (`span`) — `Span` (byte range with `to()`/`len()`) and `LineIndex` for
  offset → line/column mapping.

## Installation

A workspace-internal crate of [`tpt-silicon`](https://github.com/tpt-solutions/tpt-silicon) —
not published standalone. Depend on it by path:

```toml
[dependencies]
tpt-silicon-parse = { path = "../tpt-silicon-parse" }
```

## Usage

```rust
use tpt_silicon_parse::parse;

let src = r#"
    module counter (
        input wire clk,
        input wire rst,
        output reg [7:0] count
    );
        always @(posedge clk or posedge rst) begin
            if (rst) count <= 8'd0;
            else count <= count + 1;
        end
    endmodule
"#;
let (file, diags) = parse(src);
assert!(diags.is_empty());
assert_eq!(file.items.len(), 1); // Item::Module named "counter", 3 ports
```

Or from the shell — on success it pretty-prints the AST, on failure it renders the
diagnostics and exits non-zero:

```console
$ tpt-silicon-parse design.v
```

## Position in tpt-silicon

The Silicon-side front end: it consumes Verilog/SystemVerilog text (e.g. what
`tpt-silica build --backend verilog` emits) and feeds the AST to `tpt-silicon-lint`,
`tpt-silicon-fmt`, and `tpt-silicon-doc`. The synthesis/simulation path uses the shared
`tpt-silicon-ir` instead.

```text
Verilog source ─▶ tpt-silicon-parse ─┬─▶ tpt-silicon-lint
                                     ├─▶ tpt-silicon-fmt
                                     └─▶ tpt-silicon-doc
```

## Scope and limitations

- This is a deliberate **subset** parser (the crate doc says "Verilog/SystemVerilog-subset"),
  covering the constructs the Silicon tools need — not full SystemVerilog.
- Some SV operators are outside the lexed operator set; e.g. the `|->` property implication
  is not lexed, so assertion-heavy property syntax only round-trips as far as the recovery
  logic takes it (see the `parses_assertions` recovery test).

## Testing

`cargo test -p tpt-silicon-parse` runs 9 inline tests: simple and non-ANSI-port module
parsing, instances with parameter overrides plus generate-for blocks, interfaces with
modports, classes with `extends`, number-literal decoding (`8'hFF`, `4'b1010`, x/z bits),
multi-error recovery, and the incremental parser's cache hit/reparse behavior.

## License

Apache-2.0 — see `LICENSE` in the repository root.
