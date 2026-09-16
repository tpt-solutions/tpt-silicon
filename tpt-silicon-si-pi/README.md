# tpt-silicon-si-pi

![CI](https://github.com/tpt-solutions/tpt-silicon/actions/workflows/ci.yml/badge.svg)

Signal-integrity and power-integrity solvers for TPT Silicon, all pure Rust (no C/C++ deps) and
parallelised with rayon where the workload benefits: DC IR-drop over a power-grid graph via
Modified Nodal Analysis, a finite-difference impedance solver for microstrip cross-sections, and
a 2D transient thermal-diffusion solver — each emitting the same row-major `Field` of `f32`s the
UI renders as a heatmap.

## What it implements

- **Shared field type** (`Field`) — a 2D scalar grid (`width`, `height`, row-major `Vec<f32>`)
  with `get`/`set`, `range()` for UI scaling, and `to_pgm()` for dependency-free visual checks.
  Every solver emits one, so the frontend renders them all through the same WebGPU heatmap
  pipeline. `SolverError` covers undersized grids, MNA divergence, and invalid input.
- **DC IR-drop** (`ir_drop` module, `solve_dc`) — the power network is a `PowerNet` of `Rail`s
  (position, load current, nominal voltage) and resistive `Strap`s; Gauss-Seidel MNA solves the
  node voltages against the first rail as supply reference and returns `IrDropResult`
  (per-rail `voltages`, `max_drop_v`, and a drop `heatmap`).
- **Microstrip impedance** (`impedance` module, `solve_microstrip`) — solves the Laplace problem
  ∇²Φ = 0 over a 2D cross-section (trace at 1 V between reference planes, Jacobi iterations) with
  `ImpedanceGeometry` (dielectric height, trace thickness/width, εr); returns `ImpedanceResult`
  with `Z₀` (analytical IPC-2141 form perturbed by the solved field's gradient energy) and the
  potential-gradient `field` for visualisation. Cheap enough to run interactively while routing.
- **Thermal diffusion** (`thermal` module, `solve`) — explicit forward-Euler heat equation on a
  regular grid with `ThermalConfig` (diffusivity, ambient, max steps, convergence tolerance) and
  `HeatSource` entries for dissipating components; each timestep is parallelised per row with
  rayon and the boundary is clamped to ambient. Returns the steady-state temperature `Field`.

## Installation

Workspace-internal crate — depend on it by path:

```toml
[dependencies]
tpt-silicon-si-pi = { path = "../tpt-silicon-si-pi" }
```

## Usage

```rust
use tpt_silicon_si_pi::ir_drop::{PowerNet, Rail, Strap, solve_dc};
use tpt_silicon_si_pi::thermal::{HeatSource, ThermalConfig, solve};

// IR-drop: a 1 V supply feeding a 0.1 A load through a 0.1 Ohm strap.
let net = PowerNet {
    rails: vec![
        Rail { name: "Vdd".into(), x: 0, y: 0, current_a: 0.0, v_nominal: 1.0 },
        Rail { name: "load".into(), x: 5, y: 5, current_a: 0.1, v_nominal: 1.0 },
    ],
    straps: vec![Strap { a: 0, b: 1, resistance_ohms: 0.1 }],
};
let r = solve_dc(&net, 10, 10)?;             // r.voltages[1] ≈ 0.99 V
println!("worst drop: {} V", r.max_drop_v);  // ≈ 0.01 V

// Thermal: one hot component on an 8x8 board.
let cfg = ThermalConfig { width: 8, height: 8, ..Default::default() };
let field = solve(&cfg, &[HeatSource { x: 4, y: 4, power_w: 1.0 }])?;
assert!(field.get(4, 4) > field.get(0, 0));
```

The same `Field`s flow to `tpt-silicon-app` over Tauri IPC (`solve_thermal` /
`solve_impedance` commands) and render as the WebGPU heatmap overlay.

## Position in tpt-silicon

```text
tpt-silicon-layout (grid/geometry conventions) ─▶ tpt-silicon-si-pi ─▶ Field (Vec<f32>)
                                                            │
tpt-silicon-ir ─────────────────────────────────────────────┘
                                                            ▼
                                            tpt-silicon-app heatmap overlay (Tauri IPC)
```

It is RFC-001 Phase 3 ("signal / power integrity & real-time heatmap", TODO Phase 8.4): the
numerical back end of the interactive heatmap, and the referenced field solver behind
`tpt-silicon-pcb`'s planner-level impedance estimates.

## Scope and limitations

- The MNA kernel is a dense Gauss-Seidel iteration — a sparse kernel from `faer` is deferred per
  the phase-8.4 RFC scoping note; "the public API here is what callers depend on, not the
  kernel" (`ir_drop.rs`).
- The impedance cross-section is simplified to a single trace between reference planes; full
  2.5D field solvers with arbitrary geometry are out of scope (`impedance.rs`), and the
  narrow-strip analytical case (w/h < 0.5) is not modelled.
- Thermal models planar copper as the heat source with ambient boundary conditions — a board-level
  approximation, not a package/die-level solver.

## Testing

`cargo test -p tpt-silicon-si-pi` (8 `#[test]` functions) covers `Field` get/set/range and PGM
export, an analytic IR-drop check (V = Vdd − I·R) plus the empty-network error path, impedance
plausibility for a known FR4 geometry and a nonzero potential field, and thermal behaviour
(single source creates a hot spot above ambient; no sources stays at ambient).

## License

Apache-2.0 — see `LICENSE` in the repository root.
