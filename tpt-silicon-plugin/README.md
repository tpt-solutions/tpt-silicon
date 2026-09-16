# tpt-silicon-plugin

Plugin system for tpt-silicon: object-safe traits for synthesis passes, placement passes,
and lint rules, a central `PluginRegistry`, and a built-in bundle of specialized optimizers
(AI-accelerator, RISC-V, low-power). Part of
[`tpt-silicon`](https://github.com/tpt-solutions/tpt-silicon).

## What it implements

- **Pass traits** (`lib.rs`) — `Pass` (`run(&mut Module) -> Result<bool, PluginError>`:
  transformation on a module during `tpt-silicon-synth`, returning whether it changed
  anything) and `PlacePass` (a step in the `tpt-silicon-place` pipeline over
  `&Module`/`&mut Layout`/`&dyn Pdk`, object-safe by design). `FnPass` wraps a named
  closure into a `Pass`. `PluginError` covers `PassFailed` and `IncompatibleIr`.
- **Lint rule trait** — `LintRule::run(&str) -> Vec<Finding>` with `Severity`
  (Info/Warning/Error) and line/column-positioned findings, registrable with the lint tools.
- **`Plugin` trait and `PluginRegistry`** — a plugin bundles `synth_passes()`,
  `place_passes()`, and `lint_rules()` (defaulting to empty) behind an
  id/display_name/version identity; the registry collects passes across all registered
  plugins and supports `find(id)` lookup.
- **Built-in `SpecializedPlugin`** (`id: "specialized-optimizers"`) bundling four passes:
  - `SystolicArrayPass` (`accel_systolic` module) — detects systolic/MAC-array modules by
    name and instance signatures, infers grid dimensions, balances register chains by
    padding shorter chains with pipeline stages, and annotates dataflow/activation-gating
    metadata.
  - `RiscvDecodePass` (`accel_riscv` module) — heuristic RISC-V detection (name signatures
    like `rv32`/`ibex`/`rocket`, XLEN from port widths, ISA extensions from instance
    names); annotates large decode-compare groups for ROM extraction and regfile instances
    for banking.
  - `ClockGatingPass` / `PowerDomainPass` (`low_power` module) — clock-enable scaffolding
    on registers and power-domain annotation in module metadata.

## Installation

This is a workspace-internal crate. Within the `tpt-silicon` workspace, depend on it by path:

```toml
[dependencies]
tpt-silicon-plugin = { path = "../tpt-silicon-plugin" }
```

## Usage

Exactly what the crate's tests exercise:

```rust
use tpt_silicon_plugin::{FnPass, Pass, Plugin, PluginRegistry, SpecializedPlugin};

let mut registry = PluginRegistry::new();
registry.register(Box::new(SpecializedPlugin));
assert_eq!(registry.len(), 1);
assert!(registry.find("specialized-optimizers").is_some());

// Collect passes for a synth/place run (as tpt-silicon-synth and
// tpt-silicon-place do):
let passes = registry.synth_passes(); // SystolicArray, RiscvDecode, ClockGating, PowerDomain
let place_passes = registry.place_passes();

// Ad-hoc pass from a closure:
let pass = FnPass::new("test-pass", |m: &mut tpt_silicon_ir::Module| {
    // return `true` if the module was modified
    false
});
assert_eq!(Pass::name(&pass), "test-pass");
```

## Position in tpt-silicon

```text
tpt-silicon-ir + tpt-silicon-pdk + tpt-silicon-layout ──▶ tpt-silicon-plugin
                                                             │
                       tpt-silicon-synth (Pass) ◀────────────┤
                       tpt-silicon-place (PlacePass) ◀───────┘
```

It depends on `tpt-silicon-ir`, `tpt-silicon-pdk`, and `tpt-silicon-layout` for the trait
signatures; `tpt-silicon-synth` (the central hub) and `tpt-silicon-place` depend on it for
extensible passes. Plugins are in-process Rust trait impls — there is no dynamic loading.

## Scope and limitations

Documented in the source:

- The built-in optimizers are largely **annotation-stage**: `RiscvDecodePass` marks decode
  groups "via metadata (ROM extraction itself is a downstream concern)", and its
  branch-target-cache step annotates without reporting a change. `ClockGatingPass` inserts
  a constant-enable gate as a "placeholder for activity detection", and its
  self-referencing-register heuristic currently matches no `NetRef` shape, so the pass
  reports no change on real modules (see the `low_power` tests).
- `Plugin` exposes in-process traits only — no dynamic-library or IPC plugin loading.

## Testing

`cargo test -p tpt-silicon-plugin` — 16 inline `#[test]` functions covering: registry
register/len/find semantics, the `SpecializedPlugin` pass inventory (4 synth passes, no
place/lint), `FnPass` wrapping, systolic detection by name and by PE-instance counts with
grid-dimension inference (3×3 from 9, 2×4 from 8) and no-false-positives on a counter,
RISC-V detection by name and 64-bit port width, pass no-op behaviour on unrelated/empty
modules, and the clock-gating/power-domain skip conditions.

## License

Apache-2.0 — see `LICENSE` in the repository root.
