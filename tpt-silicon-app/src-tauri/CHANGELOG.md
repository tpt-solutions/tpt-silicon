# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this
project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-09-17

### Added

- Tauri 2 desktop shell (`TPT Silicon`, identifier `com.tpt.silicon`) with `fs`, `dialog`, and
  `shell` plugins, capability-scoped permissions, and bundle targets for Windows (NSIS), Linux
  (deb/AppImage), and macOS.
- In-process build commands: `run_lint` (Silica + Verilog lint with parse-error mapping),
  `run_tpt_silica_parse`, `run_silica_check`, `run_silica_build` (`verilog` and `tptir`
  backends), `run_tpt_sim` (elaboration + VCD output), `run_tpt_drc` (sky130 rules), and
  `run_full_build` with per-step progress events and `cancel_build`.
- Waveform commands (`parse_vcd_signals`, `read_vcd_values`, `read_vcd_time_range`,
  `load_tptir_info`) and layout commands (`load_layout`, `run_drc_check`, `get_cell_library`).
- SI/PI solving commands (`solve_thermal`, `solve_impedance`) returning field grids for the UI
  heatmap overlay, and SMP commands (`get_fab_capabilities`, `export_smp`,
  `predict_yield_heatmap` via `tpt-silicon-ai`).
- Embedded `tower-lsp` language server bridged over Tauri events with diagnostics, completion,
  hover, and `tpt-silica-fmt`-based formatting, managed by an `LspManager`.
- File/project commands: read/write/list with language detection, recursive folder indexing with
  manifest detection, and recent-projects persistence.
- `check_tools` command reporting availability of the suite's CLI binaries on `PATH`.
- React 18 + Vite + Tailwind front end in `ui/` with Monaco editor, project tree, build
  dashboard, VCD waveform viewer, layout editor, and WebGPU/canvas heatmap overlay, wired to the
  backend through `tauri.conf.json` (`beforeDevCommand`/`frontendDist`).

[0.1.0]: https://github.com/tpt-solutions/tpt-silicon/releases/tag/tpt-silicon-app-tauri-v0.1.0
