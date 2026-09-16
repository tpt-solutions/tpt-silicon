# tpt-silica-lint

![CI](https://github.com/tpt-solutions/tpt-silicon/actions/workflows/ci.yml/badge.svg)

A linter for Silica source files: 49 AST- and text-based rules over `tpt-silica-parse` with a
pluggable `Rule` engine, JSON output for CI, and a `--fail-on` severity threshold.

Part of [`tpt-silicon`](https://github.com/tpt-solutions/tpt-silicon) — the Silica-side linter
(its Verilog-side counterpart is `tpt-silicon-lint`).

## What it implements

- **Rule engine** (`engine`) — a `Rule` is an `id` + description + `default_severity` +
  check function over a `LintCtx` (AST, raw source, path, `LineIndex`); `lint` runs every
  rule and returns findings sorted by source position. Rules report `Severity::Info`,
  `Warning`, or `Error` with line/column and an optional suggestion
  (`finding_with_suggestion`).
- **Built-in rule set** (`rules::all_rules`) — 49 rules grouped in the registration list as
  naming/style (`module-naming`, `port-naming`, `constant-naming`, `short-signal-name`),
  clock/reset patterns (`clock-naming`, `reset-naming`, `mixed-clock-edges`), completeness
  (`match-not-exhaustive`, `incomplete-when`, `empty-module-body`), declarations
  (`duplicate-port-name`, `duplicate-variable`, `unused-variable`, `unused-input-port`,
  `undeclared-signal`), type correctness (`type-mismatch`, `width-truncation`,
  `signed-mismatch`, `redundant-cast`), style (`line-too-long`, `tab-character`,
  `trailing-whitespace`, `magic-number`, `deep-nesting`), enums/generics (`enum-single-variant`,
  `unused-generic`, `const-generic-not-positive`), instance patterns (`no-instances`,
  `too-many-ports`), text-based (`todo-comment`, `mixed-line-endings`, `no-trailing-newline`),
  module structure (`long-module`, `module-without-ports`), and expression patterns
  (`write-to-input`, `write-to-clock`, `write-to-reset`, `read-in-condition`,
  `chained-comparisons`).
- **AST walkers** (`walk`) — identifier collection, statement/block traversal, and line-based
  scans shared by the rule implementations.
- **CLI** (`tpt-silica-lint` binary) — human-readable `file:line:col: [Severity] message (rule)`
  output, `--json` for machine-readable CI reports, `--fail-on error|warning|info` severity
  threshold, and `--list-rules`.

## Installation

This is a workspace-internal crate of the `tpt-silicon` repository; depend on it by path:

```toml
[dependencies]
tpt-silica-lint = { path = "../tpt-silica-lint" }
```

## Usage

Library, exactly as the crate's tests drive it:

```rust
let (ast, _) = tpt_silica_parse::parse(source);
let ctx = tpt_silica_lint::LintCtx::new(&ast, source, "main.silica");
let findings = tpt_silica_lint::lint(&ctx, &tpt_silica_lint::all_rules());
for f in &findings {
    println!("{}:{:?}: {}", f.rule, f.severity, f.message);
}
```

CLI:

```console
$ tpt-silica-lint --list-rules
module-naming                   [Info] module names should be PascalCase
...

$ tpt-silica-lint --fail-on error --json src/*.silica
```

## Position in tpt-silicon

A leaf analysis utility on the Silica side: it consumes only `tpt-silica-parse` (AST, spans,
`LineIndex`) and its sole in-workspace consumer is `tpt-silica-ls`, which reuses the rule set
for diagnostics. Style-level findings complement — never gate — the type checker's errors in
`tpt-silica-typecheck`.

```text
tpt-silica-parse ─▶ tpt-silica-lint ─▶ tpt-silica-ls (diagnostics)
tpt-silica-parse ─▶ tpt-silica-typecheck (semantic errors, separate stage)
```

## Scope and limitations

- Rules are AST- and text-heuristic based; a couple of checks are annotated in-source as
  heuristics (`const-generic-not-positive`: "This is a heuristic check for now"), and style
  findings default to `Info`/`Warning`, not `Error`.
- Suggestions are part of the `Finding` model (`finding_with_suggestion`), but the CLI
  currently reports findings only — there is no `--fix` rewrite mode.
- Linting operates on single files via parse diagnostics; unparseable files fail the run
  rather than linting partially.

## Testing

`cargo test -p tpt-silica-lint` runs 9 inline tests: rule-id uniqueness and the rule-count
floor, specific flags for duplicate ports, empty module bodies, unused variables, writes to
inputs/clock, trailing whitespace, and TODO comments, plus a clean counter module producing
no error-level findings.

## License

Apache-2.0 — see `LICENSE` in the repository root.
