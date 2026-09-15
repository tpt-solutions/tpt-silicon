# tpt-app: real toolchain wiring checklist

Tracks the work to make `tpt-app` (the Tauri desktop IDE) a genuinely functional
front end for the toolchain, instead of a shell around CLI subprocess calls.
See CLAUDE.md gotchas and the survey below for why this exists.

## Phase A — Library wiring (foundation)

- [x] Add path deps to `tpt-silicon-app/src-tauri/Cargo.toml`: `tpt-silicon-lint`, `tpt-silicon-parse`,
      `tpt-silica-lint`, `tpt-silica-parse`, `tpt-silica-verilog`, `tpt-silica-tptir`, `tpt-silicon-ir`,
      `tpt-silicon-sim`, `tpt-silicon-place`, `tpt-silicon-drc`, `tpt-silicon-pdk`, `tpt-silicon-layout`.
- [x] `run_lint`: dispatch by extension instead of shelling to `tpt-silicon-lint --json`.
      `.silica` → `tpt_silica_parse::parse` + `tpt_silica_lint::lint`; `.v`/`.sv` →
      `tpt_silicon_parse::parse` + `tpt_silicon_lint::lint`. Map `Finding` → existing frontend
      `LintFinding` shape.
- [x] `run_tpt_silica_parse` / `run_silica_check`: call `tpt_silica_parse::parse`
      in-process instead of spawning the `tpt-silica` binary.
- [x] `run_silica_build`: `--backend verilog` → call `tpt_silica_verilog` directly;
      `--backend tptir` → `tpt_silica_tptir::lower` + `tpt_silicon_ir::to_bytes`. Removes
      the `tpt-silica` binary dependency entirely.
- [x] `run_tpt_sim`: `tpt_silicon_ir::from_bytes` to load `Program`/`Module`, drive
      `tpt_silicon_sim::Simulator` directly, write results with `tpt_silicon_sim::VcdWriter`
      (same VCD format as today — existing VCD readers stay valid).
- [x] `run_tpt_drc`: build/load a `tpt_silicon_layout::Layout` and call
      `tpt_silicon_drc::check(&layout, &Sky130Hd)` directly; map `Violation` →
      frontend `DrcViolation`.
- [x] `run_full_build`: rewire each step to the in-process functions above;
      add an explicit Place step (`tpt_silicon_place::place_and_route`).
- [x] Add real build cancellation: `AppState { cancel: Arc<AtomicBool> }`
      registered via `.manage()` in `main.rs`, checked between steps;
      `cancel_build` sets the flag instead of being a no-op.

## Phase B — tptir + simulation correctness

- [x] `simulation.rs::load_tptir_info`: replace the stub (hardcoded
      `max_cycles: 1000`, `clock_signal: "clk"`) with real
      `tpt_silicon_ir::from_bytes(&bytes)` parsing. Derive module/top name from
      `Program.top`; derive clock signal via heuristic (port named
      `clk`/`clock`, else first 1-bit input port).
- [x] Leave existing VCD-text reading functions (`parse_vcd_signals`,
      `read_vcd_values`, `read_vcd_time_range`) as-is — format unaffected by
      moving simulation in-process.

## Phase C — Real layout/DRC format

- [x] In `tpt-silicon-layout`, add `Serialize`/`Deserialize` derives to `Layout` and
      its constituent types (`placements`, `routing`, etc.) and a
      `save`/`load` helper (bincode, mirroring `tpt-silicon-ir`'s `to_bytes`/
      `from_bytes`).
- [x] Rewrite `layout.rs::load_layout` to load a real `tpt_silicon_layout::Layout`
      (new bincode format) and map it to the frontend `LayoutInfo` struct —
      this also finally populates `net.points`, which is always empty today.
- [x] Rewrite `layout.rs::run_drc_check` to call `tpt_silicon_drc::check` directly on
      the loaded `Layout` instead of re-parsing `violation` lines out of a
      text file.
- [x] Fix `get_cell_library` to return `Sky130Hd.cells()` (real 10-cell list)
      instead of the hardcoded, incorrect 25-name vector.
- [x] Wire the Place step to write the new layout format so
      synth → place → layout viewer → DRC uses one consistent real data
      format end-to-end. Keep GDSII export (`tpt_silicon_place::gdsii_out::export_gdsii`)
      as a separate explicit "export" action, not the in-app working format.

## Phase D — Live LSP diagnostics for Silica files

- [x] New `tpt-silicon-app/src-tauri/src/lsp.rs`: spawn `tpt_silica_ls::Backend` via
      `tower_lsp::LspService::new(Backend::new)` served over a
      `tokio::io::duplex()` pair using `tauri::async_runtime::spawn`.
- [x] Background task reads LSP JSON-RPC frames off the server's output half
      and `app.emit("lsp-message", msg)`s them to the frontend.
- [x] New Tauri command `lsp_send(message: String)` writes client→server
      messages into the duplex's input half.
- [x] Add `tpt-silica-ls = { path = "../../tpt-silica-ls" }` to
      `tpt-silicon-app/src-tauri/Cargo.toml` (already usable as a library via Cargo's
      default target auto-discovery — no changes needed in `tpt-silica-ls`
      itself).
- [x] Frontend: add custom LSP client (`src/lsp/client.ts`) implementing
      JSON-RPC over Tauri events/commands — avoids heavy `monaco-languageclient`
      peer deps while providing the same transport layer.
- [x] Implement custom transport (e.g. `lspClient.ts`) whose reader is
      `listen("lsp-message", ...)` and whose writer is `invoke("lsp_send", ...)`.
- [x] Start LSP connection when a `.silica` file is opened; wire
      `didOpen`/`didChange` for live diagnostics instead of only on manual
      "Lint" click.
- [x] Remove the dead empty `onDidChangeModelContent` handler and stale
      "Ctrl+Shift+L" tooltip in `CodeEditor.tsx`.
- [x] Keep the manual "Lint" button for Verilog files (`.v`/`.sv`, no LSP
      exists for these) — now calling the Phase A in-process `tpt-silicon-lint` path.

## Explicitly out of scope

- `tpt-silicon-wave` stays a stub; `WaveformViewer.tsx`'s bespoke canvas VCD viewer
  is kept as-is (already functional against real VCD output).
- No new Verilog language server.

## Verification

- [x] `cargo build --workspace` and
      `cargo clippy --workspace --all-targets -- -D warnings` after each phase.
- [x] `cargo test --workspace` (existing tests for `tpt-silicon-ir`, `tpt-silicon-sim`,
      `tpt-silicon-place`, `tpt-silicon-drc`, `tpt-silicon-pdk` cover the library calls being newly
      consumed).
- [x] Manual run: `cargo tauri dev` inside `tpt-silicon-app/src-tauri`. Found and fixed
      two real bugs blocking startup:
      - `tauri.conf.json`'s `beforeDevCommand`/`beforeBuildCommand` were
        `"cd ../ui && npm run dev"`, assuming the hook's cwd is `src-tauri`.
        It isn't: `tauri-cli` only searches for `package.json` inside
        `src-tauri`'s own subtree, fails to find one (it's a sibling dir),
        and falls back to `src-tauri`'s *parent* (`tpt-app`) as the cwd —
        so `cd ../ui` from there pointed one directory too far up and failed
        with "The system cannot find the path specified." Fixed by using
        the object form with an explicit `cwd: "../ui"`, which resolves
        correctly regardless of the fallback.
      - `lsp.rs::LspManager::spawn` called raw `tokio::spawn` (4 call sites)
        from inside Tauri's synchronous `.setup()` closure, which has no
        ambient Tokio runtime — this panicked immediately on launch
        ("there is no reactor running"). Fixed by switching all 4 to
        `tauri::async_runtime::spawn`, which reaches Tauri's own managed
        runtime from a sync context.
      With both fixes, `cargo tauri dev` launches cleanly: Vite serves the
      frontend on `:5173`, the Rust backend builds and runs
      `tpt-silicon-app-tauri.exe` with no panic, and the process stays alive with a
      window titled "TPT Silicon IDE". Did not click through every panel
      (layout/DRC/full-build/cancellation) interactively in this pass — that
      still wants a human eyes-on session — but the app now actually starts,
      which it did not before this fix.
- [x] Update `TODO.md` Phase 5/6 entries to reflect what's actually now true.
