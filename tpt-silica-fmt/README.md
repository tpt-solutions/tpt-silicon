# tpt-silica-fmt

![CI](https://github.com/tpt-solutions/tpt-silicon/actions/workflows/ci.yml/badge.svg)

A pretty-printer for Silica source files: it parses source with `tpt-silica-parse` and
re-prints it in canonical style, with a `--check`/`--write` CLI for CI and editor workflows.

Part of [`tpt-silicon`](https://github.com/tpt-solutions/tpt-silicon) — the Silica-side
formatter (its Verilog counterpart is `tpt-silicon-fmt`).

## What it implements

- **`format_source`** — parses `source` and re-prints it canonically; if the input doesn't
  parse, the parse diagnostics are returned instead (formatting invalid Silica isn't
  well-defined, per the doc comment).
- **`is_formatted`** — true when formatting is a no-op under the given config; the primitive
  behind `--check` mode.
- **Printer** (`printer::format_ast`) — canonical layout for every AST item: modules with
  generic parameters and `where` clauses, one-port-per-line headers, `enum`/`struct`/`trait`/
  `impl` items, and the full statement grammar (`let`, `on clk.rising { ... }`,
  `when`/`otherwise when`/`otherwise`, `match` with variant patterns).
- **`Config`** — `indent_width` (default 4), `use_tabs` (default false), `max_line_width`
  (default 100), loaded from a `tpt-silica-fmt.toml`-style key/value file; unknown keys are
  ignored for forward compatibility.
- **CLI** (`tpt-silica-fmt` binary) — formats files to stdout by default, `--write` rewrites
  files in place, `--check` exits non-zero listing `would reformat <file>`, `--config` points
  at a config file.

## Installation

This is a workspace-internal crate of the `tpt-silicon` repository; depend on it by path:

```toml
[dependencies]
tpt-silica-fmt = { path = "../tpt-silica-fmt" }
```

## Usage

Library, as exercised by the crate's tests:

```rust
use tpt_silica_fmt::{format_source, is_formatted, Config};

let src = "module M(clk: Clock){let x=Reg<u8>(0);}";
let formatted = format_source(src, &Config::default())?; // canonical, 4-space indent
assert!(!is_formatted(src, &Config::default())?);
assert!(is_formatted(&formatted, &Config::default())?);
```

CLI:

```console
$ tpt-silica-fmt --check src/
would reformat src/main.silica        # exit code 1 — CI fails

$ tpt-silica-fmt --write src/main.silica
formatted src/main.silica
```

## Position in tpt-silicon

A leaf utility on the Silica side: it consumes only `tpt-silica-parse` (AST + diagnostics)
and serves two consumers — the standalone `tpt-silica-fmt` binary and `tpt-silica-ls`,
which uses the same canonical printer for its formatting support.

```text
tpt-silica-parse ─▶ tpt-silica-fmt ─▶ tpt-silica-ls (format support)
                 └▶ tpt-silica-typecheck ─▶ ... (the compile pipeline is separate)
```

## Scope and limitations

- Reformatting operates on the parse AST, so only source that parses cleanly can be
  formatted — unparseable input yields diagnostics instead of output (documented on
  `format_source`).
- The lexer skips comments (`token::Token`'s skip rules), so the canonical reprint is
  comment-free; canonicalization is defined over the AST, not the raw text.
- Configuration is deliberately minimal (indentation, tabs, line width); there is no
  per-construct style tuning.

## Testing

`cargo test -p tpt-silica-fmt` runs 9 inline tests: canonical output for the counter module,
enums with tuple/struct variants, and generic modules; idempotency (format of format is
stable) at both the library and printer level; `is_formatted` distinguishing unformatted from
canonical source; rejection of unparseable input; and `Config::parse` overrides.

## License

Apache-2.0 — see `LICENSE` in the repository root.
