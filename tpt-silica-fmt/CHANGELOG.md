# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this
project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-09-17

### Added

- `format_source` pretty-printer turning Silica source into canonical style via the
  `tpt-silica-parse` AST, returning diagnostics for unparseable input.
- `is_formatted` no-op check powering `--check` mode.
- Canonical printer for all AST items: modules (generics, `where` clauses, one port per
  line), enums, structs, traits, impls, and the full statement grammar.
- `Config` with `indent_width`, `use_tabs`, and `max_line_width`, loaded from a
  `tpt-silica-fmt.toml`-style file with unknown keys ignored for forward compatibility.
- `tpt-silica-fmt` CLI: stdout by default, `--write` in-place, `--check` with non-zero exit,
  `--config` override.

[0.1.0]: https://github.com/tpt-solutions/tpt-silicon/releases/tag/tpt-silica-fmt-v0.1.0
