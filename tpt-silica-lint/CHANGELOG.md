# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this
project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-09-17

### Added

- Pluggable rule engine: `Rule` definitions with stable ids, default severities, and check
  functions over a `LintCtx`; `lint` returns findings sorted by source position.
- 49 built-in rules covering naming/style, clock/reset patterns, completeness, declarations,
  type correctness, enums/generics, instance patterns, text hygiene, module structure, and
  expression patterns.
- `Finding` model with `Severity` (info/warning/error), line/column from `LineIndex`, and
  optional rewrite suggestions via `finding_with_suggestion`.
- AST walker utilities (`walk`) for identifier collection and statement traversal shared by
  rule implementations.
- `tpt-silica-lint` CLI: human-readable output, `--json` CI reports, `--fail-on`
  error|warning|info threshold, and `--list-rules`.

[0.1.0]: https://github.com/tpt-solutions/tpt-silicon/releases/tag/tpt-silica-lint-v0.1.0
