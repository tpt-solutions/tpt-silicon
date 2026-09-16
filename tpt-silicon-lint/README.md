# tpt-silicon-lint

![CI](https://github.com/tpt-solutions/tpt-silicon/actions/workflows/ci.yml/badge.svg)

A Verilog/SystemVerilog lint engine with 50 built-in rules (naming, coding style, synthesis
hazards) over `tpt-silicon-parse`'s AST, shipped as a library plus a CLI with human-readable,
JSON, and severity-thresholded CI modes.

## What it implements

- **Rule engine** (`engine`) — `Rule` (id, description, default severity, check function) and
  `lint(&LintCtx, &[Rule])` which runs every rule and collects `Finding`s with line/column
  positions computed via `tpt_silicon_parse::LineIndex`. `Severity` orders `Info < Warning <
  Error` so callers can threshold.
- **`LintCtx`** — everything a rule needs: the parsed `SourceFile`, the raw source text (for
  text-based style checks like trailing whitespace), the file path, and a `LineIndex`. Rules
  emit via `finding()` or `finding_with_fix()` for auto-fixable issues; a `Fix` is a
  source-level byte-span replacement carried on the `Finding` and serialized as JSON.
- **50 rules** (`rules::all_rules`) — naming conventions (`module-naming`, `port-naming`,
  `parameter-uppercase`, `instance-naming`, `clock-naming`, `reset-naming`,
  `short-signal-name`), combinational/sequential hygiene (`blocking-in-always-ff`,
  `nonblocking-in-comb`, `incomplete-if-in-comb`, `incomplete-case-in-comb`,
  `empty-sensitivity-list`, `sensitivity-mixes-edge-and-level`, `prefer-always-comb/-ff`),
  structural checks (`multiple-drivers`, `duplicate-port-name`, `undeclared-signal`,
  `unused-input-port`, `unused-parameter`, `assign-to-input-port`, `reg-driven-by-assign`),
  style/lint-of-source (`line-too-long`, `tab-character`, `trailing-whitespace`,
  `mixed-line-endings`, `no-trailing-newline`, `todo-comment`, `synthesis-pragma`), and RTL
  footguns (`casex-discouraged`, `unsafe-x-comparison`, `case-equality-used`, `magic-number`,
  `positional-port-connections`, `contradictory-edges`, `initial-block-present`).
- **AST walker** (`walk`) — `flatten_items` descends into generate-if/for blocks so rules see
  instances, nets, and always blocks regardless of generate nesting.
- **Optional AI second opinion** (`ai` feature) — `lint_with_ai` runs the standard rules and
  additionally queries a `tpt_silicon_ai::AIProvider` for extra `AnalysisIssue`s.
- **CLI** — multi-file linting, `--json` (serde-serialized findings for CI), `--fail-on
  error|warning|info` exit-code gating, `--list-rules`.

## Installation

A workspace-internal crate of [`tpt-silicon`](https://github.com/tpt-solutions/tpt-silicon) —
not published standalone. Depend on it by path:

```toml
[dependencies]
tpt-silicon-lint = { path = "../tpt-silicon-lint" }
```

## Usage

```rust
use tpt_silicon_lint::{all_rules, lint, LintCtx};

let src = r#"
    module m(input clk, input a, output reg b);
        always_ff @(posedge clk) begin
            b = a; // blocking assignment in always_ff
        end
    endmodule
"#;
let (file, diags) = tpt_silicon_parse::parse(src);
let ctx = LintCtx::new(&file, src, "test.v");
let findings = lint(&ctx, &all_rules());
assert!(findings.iter().any(|f| f.rule == "blocking-in-always-ff"));
```

CLI (all flags from the clap definition):

```console
$ tpt-silicon-lint --list-rules
blocking-in-always-ff            [Warning] blocking assignment inside always_ff
...

$ tpt-silicon-lint --fail-on error rtl/*.v
rtl/counter.v:7:12: [Warning] blocking assignment in always_ff (blocking-in-always-ff)

$ tpt-silicon-lint --json rtl/*.v        # machine-readable findings for CI
```

## Position in tpt-silicon

The first consumer of the shared parser: `Verilog source → tpt-silicon-parse → tpt-silicon-lint`.
It is a leaf in the toolchain — nothing downstream consumes its findings — and sits alongside
`tpt-silicon-fmt` and `tpt-silicon-doc` as an AST-level utility over the same parse tree.
The optional `ai` feature pulls in `tpt-silicon-ai`.

## Scope and limitations

- Findings are per-file, single-module analyses over the parse AST; there is no cross-module
  or hierarchical elaboration — rules see one `SourceFile` at a time through `LintCtx`.
- `Fix` is data only: findings can carry a suggested source-level replacement (see
  `finding_with_fix`), but the CLI does not yet expose a fix-apply mode.
- The `ai` feature is opt-in and off by default; all rules work without it.

## Testing

`cargo test -p tpt-silicon-lint` runs 6 inline tests: rule-id uniqueness and that the
registered set stays at roughly 50 rules, representative rule firings (`blocking-in-always-ff`,
`missing-default-case`, `duplicate-port-name`/`unused-input-port`, `multiple-drivers`), and a
clean-module case asserting no error-level findings on well-formed RTL.

## License

Apache-2.0 — see `LICENSE` in the repository root.
