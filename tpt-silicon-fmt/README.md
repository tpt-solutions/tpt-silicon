# tpt-silicon-fmt

![CI](https://github.com/tpt-solutions/tpt-silicon/actions/workflows/ci.yml/badge.svg)

An opinionated Verilog/SystemVerilog formatter that parses with `tpt-silicon-parse` and
re-prints the AST in canonical style, with a rustfmt-like `--check`/`--write` CLI, a small
TOML-style config file, and a `install-git-hook` pre-commit installer.

## What it implements

- **`format_source()`** — parse, then re-print (`printer::format_source_file`) in canonical
  form: consistent indentation, parenthesized expressions, spaced operators. Unparseable
  source returns the parse `Diagnostic`s instead of output — formatting invalid Verilog isn't
  well-defined.
- **`is_formatted()`** — true when formatting is a no-op under the given `Config`; this is
  what `--check` mode uses.
- **`Config`** (`config`) — `indent_width` (default 4), `use_tabs` (default false), and
  `modernize_always`, which rewrites `always @*` → `always_comb` and clocked
  `always @(posedge ...)` → `always_ff` as SystemVerilog modernization. `Config::parse` loads
  a `tpt-silicon-fmt.toml`-style key/value file and ignores unknown keys so the format stays
  forward-compatible.
- **Printer** (`printer`) — walks the full `SourceFile` AST (modules, ports, nets, always
  blocks, instances, generates, expressions) and emits canonical text with a depth-based
  indent (spaces or tabs).
- **CLI** — `--check` (report drift, exit non-zero), `--write` (format in place), `--config
  <path>`, `--modernize-always`, and the `install-git-hook` subcommand that writes a
  `.git/hooks/pre-commit` script running `tpt-silicon-fmt --check` on staged `.v`/`.sv` files
  (chmod +x on unix).

## Installation

A workspace-internal crate of [`tpt-silicon`](https://github.com/tpt-solutions/tpt-silicon) —
not published standalone. Depend on it by path:

```toml
[dependencies]
tpt-silicon-fmt = { path = "../tpt-silicon-fmt" }
```

## Usage

```rust
use tpt_silicon_fmt::{format_source, is_formatted, Config};

let src = "module m(input a,output b);assign b=a;endmodule";
assert!(!is_formatted(src, &Config::default()).unwrap());

let formatted = format_source(src, &Config::default()).unwrap();
assert!(is_formatted(&formatted, &Config::default()).unwrap()); // idempotent
```

CLI (flags and subcommand from the clap definition):

```console
$ tpt-silicon-fmt counter.v                   # prints formatted source to stdout
$ tpt-silicon-fmt --write rtl/*.v             # rewrites files in place
$ tpt-silicon-fmt --check rtl/*.v             # "would reformat x.v" + non-zero exit
$ tpt-silicon-fmt --modernize-always rtl/*.v  # always @* -> always_comb, etc.
$ tpt-silicon-fmt install-git-hook            # installs the pre-commit checker
installed pre-commit hook at .git/hooks/pre-commit
```

## Position in tpt-silicon

Consumes the `tpt-silicon-parse` AST and is a leaf tool — nothing consumes its output
downstream. It targets the same Verilog artifacts the rest of the suite produces (e.g.
`tpt-silica build --backend verilog` output), sitting alongside `tpt-silicon-lint` and
`tpt-silicon-doc` as the AST-level utilities over the shared parser.

## Scope and limitations

- Formatting only well-defined for parseable source: by design `format_source` rejects input
  with parse diagnostics rather than best-effort reformatting it.
- Canonical output means normalization, not preservation: comments outside the constructs the
  parser keeps and original token spacing are not carried through verbatim.

## Testing

`cargo test -p tpt-silicon-fmt` runs 5 inline tests: canonical formatting of a simple module,
idempotency (format twice, compare), `is_formatted` round-trip detection, the
`modernize_always` keyword conversion, and rejection of unparseable source.

## License

Apache-2.0 — see `LICENSE` in the repository root.
