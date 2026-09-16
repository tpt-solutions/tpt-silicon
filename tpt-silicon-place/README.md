# tpt-silicon-place

Place-and-route engine for tpt-silicon: turns a synthesized TPT IR netlist into a physical
`Layout` through floorplan → global place → legalize → plugin passes → CTS → power grid →
routing. Part of [`tpt-silicon`](https://github.com/tpt-solutions/tpt-silicon).

## What it implements

- **Pipeline** (`place_and_route` / `place_and_route_with_plugins` in `lib.rs`) — the full
  flow over any `Pdk` impl, driven by `PlaceOptions` (target `utilisation`, optional
  `clock_period` enabling CTS, `no_route` for placement-only). The `*_with_plugins` variant
  injects `PluginRegistry` `PlacePass`es after legalization and before routing. Errors are
  `PlaceError` (`NoCells`, `Io`, `Routing`).
- **Floorplan** (`floorplan` module) — `compute_die_area` sizes the die from summed PDK cell
  widths and target utilisation, snapped to the site grid with power-ring margins.
- **Global placement** (`global_place` module) — row-based initial placement followed by a
  force-directed refinement (attractive pull toward connected cells, repulsive spread),
  snapped to the site/row grid and clamped to the die.
- **Legalization** (`legalize` module) — sorts cells into rows, abuts them left-to-right on
  site-width multiples, and alternates `Orientation::MY`/`R0` per row for power-rail
  abutment.
- **Clock tree synthesis** (`cts` module) — `synthesize_clock_tree` finds clock nets from
  `Register` nodes, counts `dfxtp_1` sinks, and inserts `buf_1` instances (`__cts_buf_N`)
  as a first-cut buffer tree.
- **Power grid** (`power_grid` module) — `generate_power_grid` adds VDD/VSS perimeter rings
  on METAL5, crossing power straps (VDD M5 vertical, VSS M4 horizontal) at a 5 um pitch,
  dedicated power tracks, and per-cell M5→M1 vias.
- **Routing** (`global_route` + `detailed_route` modules) — `global_route` builds M1
  vertical / M2 horizontal track grids from PDK pitches and emits Manhattan wire segments
  at cell pins; `detailed_route` inserts Via1 connections down to M1 at non-M1 wire
  endpoints.
- **GDSII export** (`gdsii_out` module) — `export_gdsii` writes the finished `Layout` to a
  `.gds` file via `tpt-silicon-layout`'s `GdsiiWriter`.

## Installation

This is a workspace-internal crate (library plus the `tpt-silicon-place` binary). Within the
`tpt-silicon` workspace, depend on it by path:

```toml
[dependencies]
tpt-silicon-place = { path = "../tpt-silicon-place" }
```

## Usage

Library — the pipeline the tests exercise:

```rust
use tpt_silicon_place::{place_and_route, PlaceOptions};
use tpt_silicon_pdk::Sky130Hd;

let program = tpt_silicon_ir::from_bytes(&std::fs::read("design.tptir")?)?;
let layout = place_and_route(&program, &Sky130Hd, &PlaceOptions {
    utilisation: 0.7,
    clock_period: Some(10.0), // enables CTS
    no_route: false,
})?;
println!("placed {} cells, utilisation {:.2}",
         layout.metadata.cell_count, layout.metadata.utilisation);
```

CLI:

```console
$ tpt-silicon-place design.tptir --utilisation 0.7 --clock-period 10 --layout-out design.gds
placed 12 cells, die area 14400x13600 nm
layout: design.place.tptir
wrote design.gds
```

## Position in tpt-silicon

```text
tpt-silicon-synth (.tptir netlist) ──▶ tpt-silicon-place ──▶ tpt-silicon-drc
tpt-silicon-pdk ──▶ tpt-silicon-layout ─┘       │
                                                └── uses tpt-silicon-plugin (PlacePass)
```

It sits in the middle of the physical chain: it consumes `tpt-silicon-layout`'s model,
`tpt-silicon-pdk`'s cell/tech data, `tpt-silicon-ir`'s netlist, and `tpt-silicon-plugin`'s
extensible placement passes; the layout it produces is what `tpt-silicon-drc` checks.

## Scope and limitations

Documented in the code itself:

- Detailed routing is a **no-op pass-through** — `detailed_route.rs` states global routing
  already produces concrete wire segments; guide-to-track expansion, pin access, via
  insertion at transitions, and spacing verification are listed as what a real
  implementation would add (it currently only drops Via1s at non-M1 wire endpoints).
- CTS inserts a flat buffer count (`dff_count / 4`) rather than a balanced H-tree ("a real
  CTS would build an H-tree", per the source comment).
- The CLI computes the `*.place.tptir` output path but "just report[s] success — layout
  serialization can be added later" (per `main.rs`); GDSII via `--layout-out` is the
  written artifact.

## Testing

`cargo test -p tpt-silicon-place` — 10 inline `#[test]` functions covering: die-area sizing
and the empty-module error, global placement of all cells inside die bounds, legalization
onto the 480 nm site grid, CTS buffer insertion for clocked designs, power-ring/strap
generation, global-route wire and track production, detailed-route via insertion, and
GDSII file export to disk.

## License

Apache-2.0 — see `LICENSE` in the repository root.
