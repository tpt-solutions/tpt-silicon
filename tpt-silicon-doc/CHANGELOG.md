# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this
project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-09-17

### Added

- `generate_markdown` over `DocInput`s: a single Markdown document per design set.
- Module-hierarchy section: root-module detection, ASCII instantiation trees with
  generate-block descent, `(external)` labels, and a recursion guard.
- Per-module Markdown tables: parameters (name/default), ports (name/direction/width),
  instances (generate-flattened), and internal signals (name/kind/width).
- Expression rendering for parameter defaults and port ranges.
- `tpt-silicon-doc` CLI: multi-file input, stdout output or `-o/--output` file write.

[0.1.0]: https://github.com/tpt-solutions/tpt-silicon/releases/tag/tpt-silicon-doc-v0.1.0
