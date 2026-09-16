# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this
project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-09-17

### Added

- `format_source`: parse-then-reprint canonical Verilog/SystemVerilog formatting over the
  `tpt-silicon-parse` AST, returning parse diagnostics for unparseable input.
- `is_formatted` no-op detection backing `--check` mode.
- `Config` with `indent_width`, `use_tabs`, and `modernize_always` (SystemVerilog
  `always_comb`/`always_ff` modernization), loadable from a `tpt-silicon-fmt.toml`-style
  key/value file with forward-compatible unknown-key handling.
- AST printer (`printer`) covering modules, ports, nets, always blocks, instances, generates,
  and expressions with configurable indentation.
- `tpt-silicon-fmt` CLI: default stdout formatting, `--write` in-place mode, `--check`
  CI mode, `--config`, and `--modernize-always`.
- `install-git-hook` subcommand installing a pre-commit hook that runs
  `tpt-silicon-fmt --check` on staged `.v`/`.sv` files.

[0.1.0]: https://github.com/tpt-solutions/tpt-silicon/releases/tag/tpt-silicon-fmt-v0.1.0
