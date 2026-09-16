# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this
project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-09-17

### Added

- Placeholder crate for the waveform viewer (spec.txt §4.4: Tauri + React + WebGPU desktop
  app with real-time streaming from `tpt-silicon-sim`, protocol decoders, and GPU-accelerated
  rendering of multi-GB waveforms).
- Design note in `src/lib.rs` documenting the planned `src-tauri/` backend + `ui/` frontend
  structure and its future consumers (`tpt-silicon-sim`'s VCD writer, `tpt-silicon-ir` as the
  shared netlist/signal-naming format).

[0.1.0]: https://github.com/tpt-solutions/tpt-silicon/releases/tag/tpt-silicon-wave-v0.1.0
