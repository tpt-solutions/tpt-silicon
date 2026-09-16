# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this
project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-09-17

### Added

- `tpt-silica-ls` LSP binary over stdio, built on tower-lsp and tokio, with a `Backend`
  holding open documents (ropey) and parsed ASTs (dashmap).
- PublishDiagnostics on open/change: parse diagnostics plus the full `tpt-silica-lint` rule
  set, with severities mapped to LSP levels.
- Completion for Silica keywords and integer types, plus context-sensitive `read`/`write`
  member completions after a dot on known ports.
- Go-to-definition for modules, enums, structs, ports, and `let` bindings; hover showing
  port/`let` types; references via word-boundary search.
- Full-document formatting through `tpt-silica-fmt`, returned as a single text edit.
- Quick-fix code actions driven by lint rule names (e.g. remove trailing whitespace).

[0.1.0]: https://github.com/tpt-solutions/tpt-silicon/releases/tag/tpt-silica-ls-v0.1.0
