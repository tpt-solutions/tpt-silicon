# tpt-silicon-app-tauri

![CI](https://github.com/tpt-solutions/tpt-silicon/actions/workflows/ci.yml/badge.svg)

The Tauri 2 backend of the TPT Silicon desktop IDE: a native window shell whose commands run the
Silica frontend and the Silicon toolchain **in process** — no CLI subprocesses — plus an embedded
language server and a React/Monaco front end in [`../../ui`](../ui).

Part of [`tpt-silicon`](https://github.com/tpt-solutions/tpt-silicon). Where the other
`tpt-*` crates expose the pipeline as headless binaries, this crate is the GUI entry point over
the same library APIs.

## What it implements

- **Tauri 2 desktop shell** — `TPT Silicon` app (`com.tpt.silicon`), a 1400×900 resizable
  "TPT Silicon IDE" window; bundles for Windows (NSIS), Linux (deb, AppImage), and macOS
  (10.15+); `fs`, `dialog`, and `shell` plugins wired through `capabilities/default.json`.
- **In-process toolchain commands** (`src/commands/build.rs`) — lint (`run_lint`: `tpt-silica-lint`
  on `.silica`, `tpt-silicon-parse` + `tpt-silicon-lint` on `.v`/`.sv` with parse-error mapping),
  `run_tpt_silica_parse`, `run_silica_check` (parse + typecheck), `run_silica_build` (both
  backends: `verilog` via `tpt-silica-verilog`, `tptir` via `tpt-silica-tptir` + bincode
  `tpt-silicon-ir` serialization), `run_tpt_sim` (elaborates behavioral modules, writes VCD),
  `run_tpt_drc` (bincode layout against the sky130 PDK via `tpt-silicon-drc`), and
  `run_full_build` — a Parse → TypeCheck → Lint → Synth → Simulate → Test → Drc pipeline emitting
  per-step `BuildProgress` events with `cancel_build` support via a shared `AtomicBool`.
- **Waveform commands** (`commands/simulation.rs`) — `parse_vcd_signals`, `read_vcd_values`,
  `read_vcd_time_range` for driving the waveform viewer, plus `load_tptir_info`.
- **Layout commands** (`commands/layout.rs`) — `load_layout`, `run_drc_check`, and
  `get_cell_library` (sky130 PDK cells), serializing cells/nets/DRC violations for the layout editor.
- **SI/PI solving** (`commands/sipi.rs`) — `solve_thermal` and `solve_impedance` return
  `tpt-silicon-si-pi` `Field` grids (with min/max) that the UI renders as a heatmap overlay
  (WebGPU with a canvas fallback in `ui/src/components/Heatmap.tsx`).
- **Fab/SMP integration** (`commands/smp.rs`) — `get_fab_capabilities` (PCBWay/JLCPCB clients from
  `tpt-silicon-smp`), `export_smp`, and `predict_yield_heatmap` via `tpt-silicon-ai`'s yield model.
- **Embedded language server** (`src/lsp.rs`) — an in-process `tower-lsp` `LanguageServer`
  bridged to the front end over Tauri events (`lsp-message`) and an `lsp_send` command, with
  tokio duplex transport and an `LspManager` (spawn/shutdown): diagnostics from
  `tpt-silica-parse`/`tpt-silica-typecheck`, keyword/symbol completion, hover,
  and document formatting through `tpt-silica-fmt`.
- **File and project management** — `read_file`/`write_file`/`get_file_language`
  (`.silica`, `.v`/`.sv`, `.toml`, `.md`)/`list_directory`; `open_folder` recursively indexing
  Silica and Verilog files with manifest detection, plus recent-projects persistence under the
  OS config dir (`dirs`).
- **Environment check** (`commands/tools.rs`) — `check_tools` reports whether the `silica`,
  `tpt-silicon-lint`, `tpt-silicon-sim`, … binaries are on `PATH` (`where` / `command -v`).
- **Front end** (`ui/`, consumed via `tauri.conf.json`) — React 18 + Vite + Tailwind with a
  Monaco editor (`CodeEditor`), project tree, build dashboard, VCD waveform viewer, layout
  editor, thermal/impedance heatmap overlay, and status bar; `beforeDevCommand` starts the Vite
  dev server on `localhost:5173`.

## Installation

Workspace-internal — not published to crates.io. Building the desktop app requires the Tauri 2
prerequisites (Rust, plus WebKit/GTK or WebView2 per platform) and `npm` for the UI:

```sh
# from the repository root: UI dependencies
cd tpt-silicon-app/ui && npm install
```

## Usage

Development (hot-reloading UI + Rust):

```sh
cd tpt-silicon-app/ui
npx tauri dev        # Tauri CLI from ui/ devDependencies; runs `npm run dev` (Vite) automatically
```

Production bundle (`frontendDist: ../ui/dist`, targets "all" per `tauri.conf.json`):

```sh
cd tpt-silicon-app/ui
npx tauri build
```

The Rust crate can also be built on its own with `cargo build -p tpt-silicon-app-tauri`.

## Position in tpt-silicon

This crate is the desktop front end of the suite: it links the Silica frontend
(`tpt-silica-parse/typecheck/ir/verilog/tptir/lint/fmt`) and the Silicon tools
(`tpt-silicon-parse/lint/ir/synth/sim/place/drc/pdk/layout/si-pi/smp/ai`) as path dependencies
and exposes them as Tauri commands, instead of the CLI binaries AGENTS.md lists as entry points.

## Scope and limitations

- The IDE is a shell over library APIs: there is no plugin mechanism, settings UI, or debugger;
  panels not yet backed by a command render as placeholders in the UI.
- `get_fab_capabilities` constructs the SMP clients with an empty API token, so it only covers
  publicly available capability data.
- The LSP server runs in process (one instance per app), not as the standalone `tpt-silica-ls`
  binary.

## Testing

No Rust unit tests in this crate; it is covered by the workspace CI gates
(fmt → clippy → build → test) and compiles all command modules against the real toolchain
crates. `npx tauri dev` is the smoke test: the window must come up with the tools check and the
editor/LSP bridge live.

## License

Apache-2.0 — see `LICENSE` in the repository root.
