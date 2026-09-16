# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this
project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-09-17

### Added

- `parse()` entry point: Verilog/SystemVerilog-subset source → `SourceFile` AST plus a
  `Vec<Diagnostic>`, with error recovery so multiple independent syntax errors are reported
  in one pass.
- Logos-based lexer (`lex`, `Token`) that records invalid-character spans without aborting.
- AST covering modules (ANSI and non-ANSI ports), interfaces with modports, classes with
  `extends` and methods, always blocks with edge sensitivity, instances with named/positional
  connections and parameter overrides, generate-if/for, functions, tasks, assertions,
  typedefs, and a full expression tree with sized number literals (binary/hex/dec, x/z bits).
- `Diagnostic` rendering: plain-text `render`/`render_all` and colored miette reports via
  `into_report`.
- `IncrementalParser` with per-file content-hash caching for editor/watch-loop reparse speedup.
- `Span` byte ranges and `LineIndex` offset → line/column mapping.
- `tpt-silicon-parse` binary that parses a file, pretty-prints the AST, or renders diagnostics
  with a non-zero exit code.

[0.1.0]: https://github.com/tpt-solutions/tpt-silicon/releases/tag/tpt-silicon-parse-v0.1.0
