# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this
project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-09-17

### Added

- Rule engine: `Rule` definitions with id/description/default severity, `lint()` over a
  `LintCtx`, and `Finding`s positioned by line/column via `tpt_silicon_parse::LineIndex`.
- 50 built-in rules (`all_rules`) covering naming conventions, always-block assignment
  hygiene, incomplete combinational if/case, sensitivity-list problems, multiple drivers,
  duplicate/undeclared/unused signals, width and x-comparison footguns, and text-level style
  checks (tabs, trailing whitespace, line length, TODO comments).
- Generate-aware AST walking (`flatten_items`) so rules fire inside generate-if/for blocks.
- Auto-fix suggestions: `Fix` byte-span replacements attached to findings via
  `finding_with_fix` and serialized to JSON.
- Optional `ai` feature with `lint_with_ai`, adding `tpt_silicon_ai::AIProvider` analysis
  issues alongside standard findings.
- `tpt-silicon-lint` CLI: multi-file linting, `--json` output for CI, `--fail-on
  error|warning|info` severity gating, and `--list-rules`.

[0.1.0]: https://github.com/tpt-solutions/tpt-silicon/releases/tag/tpt-silicon-lint-v0.1.0
