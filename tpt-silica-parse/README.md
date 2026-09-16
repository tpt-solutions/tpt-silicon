# tpt-silica-parse

![CI](https://github.com/tpt-solutions/tpt-silicon/actions/workflows/ci.yml/badge.svg)

The lexer and parser for Silica, the HDL half of `tpt-silicon`. It turns Silica source into a
spanned AST (`ast::Ast`) plus a list of recoverable syntax diagnostics, and nothing more.

Part of [`tpt-silicon`](https://github.com/tpt-solutions/tpt-silicon) — the first stage of the
Silica frontend that every later stage consumes.

## What it implements

- **Lexer** (`token::Token`, `lexer::lex`) — a logos-generated tokenizer for Silica keywords,
  identifiers, integer/hex/float literals (with `_` digit separators), and the full punctuation
  set; line (`//`) and block (`/* */`) comments are skipped.
- **Recursive-descent parser** (`parser::parse`) — builds the AST with panic-mode error
  recovery, synchronizing at item and statement boundaries so multiple independent syntax
  errors in one file are reported in a single pass.
- **AST** (`ast`) — top-level `Item`s (`ModuleDef`, `EnumDef`, `StructDef`, `TraitDef`,
  `ImplBlock`), generic parameters with `Trait` / `WidthRange` / `Const` bounds, statements
  (`let`, `on clk.rising/falling`, `when`/`otherwise`, `match` with tuple and struct variant
  patterns), and a full expression grammar (binary/unary operators, method calls, casts,
  indexing, array literals and repeats, `when` expressions as values, struct literals,
  generic callees like `Reg<u8>`).
- **Type syntax** (`ast::TypeExpr`) — `Bit`, `Clock`, `Reset`, `UInt(n)`, `IInt(n)`,
  `Fixed(i, f)`, arrays, tuples, direction wrappers (`In`/`Out`/`InOut`/`Reg`/`Wire`), and
  named types with generic arguments; `TypeExpr::direction`/`inner` unwrap the wrappers.
- **Diagnostics** (`diagnostics::Diagnostic`) — message + `Span` + optional help note, with
  `render` producing human-readable `file:line:col` output via `span::LineIndex`.

## Installation

This is a workspace-internal crate of the `tpt-silicon` repository; depend on it by path:

```toml
[dependencies]
tpt-silica-parse = { path = "../tpt-silica-parse" }
```

## Usage

The whole public API is one function plus the AST/diagnostic types:

```rust
use tpt_silica_parse::parse;

let source = r#"
    module Counter(clk: Clock, rst: Reset, count: Out<u8>) {
        let counter = Reg<u8>(0);
        on clk.rising {
            when rst.read() { counter.write(0); }
            otherwise { counter.write(counter.read() + 1); }
        }
        count.write(counter.read());
    }
"#;

let (ast, diags) = parse(source);
for d in &diags {
    eprintln!("{}", d.render(source, "counter.silica"));
}
assert!(diags.is_empty());
```

## Position in tpt-silicon

First link of the Silica frontend chain — everything downstream consumes its AST or the IR
built from it:

```text
tpt-silica-parse ─▶ tpt-silica-typecheck ─▶ tpt-silica-ir ─▶ tpt-silica-verilog
                                                         └▶ tpt-silica-tptir ─▶ tpt-silicon-ir
```

`tpt-silica-typecheck` is its only direct consumer (see that crate's `Cargo.toml`); the
`tpt-silica-cli` binary drives the whole chain from source text.

## Scope and limitations

- Syntax only: the AST is untyped and unresolved — name resolution and type checking are
  `tpt-silica-typecheck`'s job by design.
- `clk.rising` and similar accesses are parsed generically as field expressions and refined
  later (documented on `ast::ExprKind::Field`); the parser does not interpret them.
- Error recovery is best-effort: the parser resynchronizes at item/statement boundaries
  (documented on `parser::parse`), so diagnostics may cascade for badly broken input.

## Testing

`cargo test -p tpt-silica-parse` runs 4 inline tests covering: a full counter module (ports,
type shapes, body statements), enums and `match` exhaustiveness shape with unit/tuple/struct
variant patterns, error recovery that still finds both modules in broken source, and generic
module parameters with trait and const bounds.

## License

Apache-2.0 — see `LICENSE` in the repository root.
