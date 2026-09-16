# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this
project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-09-17

### Added

- `tpt-silica parse` subcommand: syntax checking with rendered diagnostics and AST dump.
- `tpt-silica check` subcommand: parse plus semantic type checking with `ok: <file>` output.
- `tpt-silica build` subcommand with `--backend verilog` (default, writes `.v`) and
  `--backend tptir` (writes bincode `.tptir` for `tpt-silicon-synth`/`sim`/`test`), with
  `-o/--output` override.
- `tpt-silica new` subcommand scaffolding a project (`Silica.toml`, `src/main.silica`,
  `README.md`, `.gitignore`, `tests/`) from `counter`, `fifo`, `uart`, or `blank` templates.
- `Silica.toml` manifest parsing: `[package]`, `[build]` with skywater-130nm/area defaults,
  and dependency tables (parsing only; resolution deferred to the future `tpt` manager).

[0.1.0]: https://github.com/tpt-solutions/tpt-silicon/releases/tag/tpt-silica-cli-v0.1.0
