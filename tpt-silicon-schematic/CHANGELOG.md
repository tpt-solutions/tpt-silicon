# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this
project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-09-17

### Added

- Graph-based `Schematic` model: hierarchical `Sheet`s with `Component`s, `Net`s,
  `SubSheetInstance`s, and `HierPort`s for cross-sheet connectivity.
- Vector symbol library (`Library`, `Symbol`, `SymbolPin`, serialisable `PathCommand` shapes)
  with reusable sub-sheet pages stored alongside symbols.
- Hierarchy flattening (`Schematic::flatten`) into a `Flattened` component/net/pin graph with
  `/`-separated instance paths.
- Netlist export into TPT IR (`Schematic::to_program` / `netlist::export_program`): nets become
  `Signal`s, components become `IrNode::Instance`s with pin connections.
- Declarative single-file JSON round-trip (`declarative::load_from_path` / `save_to_path`) so
  schematics live in git and can be diffed or DRC'd in CI.

[0.1.0]: https://github.com/tpt-solutions/tpt-silicon/releases/tag/tpt-silicon-schematic-v0.1.0
