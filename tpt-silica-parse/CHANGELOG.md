# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this
project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-09-17

### Added

- Logos-based lexer for the Silica HDL: keywords, identifiers, integer/hex/float literals
  with digit separators, full punctuation set, line and block comment skipping.
- Recursive-descent parser producing an `Ast` of modules, enums, structs, traits, and impl
  blocks, with generic parameters (`Trait`, `WidthRange`, `Const` bounds) and typed ports.
- Statement grammar: `let`, `on clk.rising/falling` clocked blocks, `when`/`otherwise`
  conditionals, and `match` with unit/tuple/struct variant patterns.
- Expression grammar: binary/unary operators, method calls, casts, indexing, array literals
  and repeats, `when` expressions as values, struct literals, and generic callees.
- Panic-mode error recovery synchronizing at item and statement boundaries so multiple
  syntax errors are reported in one pass.
- `Diagnostic` type with spans and optional help notes, rendered as `file:line:col` output
  via `LineIndex`.

[0.1.0]: https://github.com/tpt-solutions/tpt-silicon/releases/tag/tpt-silica-parse-v0.1.0
