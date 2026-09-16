# tpt-silicon-drc

Design rule checker for tpt-silicon layouts: geometric rule checks (width, spacing,
enclosure, antenna, density) over an R-tree spatial index, plus LVS against the schematic
netlist and protocol-aware checks on routed fabric links. Part of
[`tpt-silicon`](https://github.com/tpt-solutions/tpt-silicon).

## What it implements

- **`check`** (`lib.rs`) — runs all geometric checks over a `Layout` + `Pdk` and returns a
  `DrcResult` (re-exported from `report` along with `Violation`, `DrcSummary`, `Severity`).
- **Spatial index** (`spatial` module) — `SpatialIndex` bulk-loads cell bounding boxes and
  wire segments into an `rstar` R-tree as `SpatialPolygon`s; `nearby(rect, layer)` /
  `nearby_any_layer(rect)` power the spacing check without O(n²) scans.
- **Rule checks** — one module each:
  - `width`: `check_min_width` — per-layer `MinWidth` rules from the PDK on every wire.
  - `spacing`: `check_spacing` — same-layer wire-to-wire distance via `Rect::distance_to_rect`
    against index-neighbour queries (pair de-duplicated).
  - `enclosure`: `check_enclosure` — every via must sit inside metal on its lower layer.
  - `antenna`: `check_antenna` — per-net/per-layer metal area vs gate area against PDK
    `AntennaRatio` limits (gate area approximated from `dfxtp` flop count, per the source).
  - `density`: `check_density` — metal density per 100 um × 100 um window on M1–M5,
    recommended 20–80%.
- **LVS** (`lvs` module) — `lvs`/`LvsResult` compares layout placements against the IR
  `Module` by instance name, reporting `cells_matched`/`cells_extra`/`cells_missing` with
  `LVS_MISSING_CELL`/`LVS_EXTRA_CELL` violations.
- **Protocol-aware DRC** (`protocol` module) — `check_protocol` verifies post-route
  `RoutedPair`s (P/N `Segment`s from `tpt-silicon-layout`'s PCB model) against each
  `FabricLink`'s `FabricConstraints` in the IR: length-mode skew (ps), max trace length,
  and differential pair pitch, with error/warning severities per the module doc comment.
- **Reporting** (`report` module) — `Violation` carries rule id, severity, location, message,
  and an optional `AutoFix` (`IncreaseWidth`, `AddSpacing`, `WidenEnclosure`);
  `DrcResult::fmt_text()` / `fmt_json()` render the report.

## Installation

This is a workspace-internal crate (library plus the `tpt-silicon-drc` binary). Within the
`tpt-silicon` workspace, depend on it by path:

```toml
[dependencies]
tpt-silicon-drc = { path = "../tpt-silicon-drc" }
```

## Usage

Library:

```rust
use tpt_silicon_drc::{check, check_lvs};
use tpt_silicon_layout::Layout;
use tpt_silicon_pdk::{Pdk, Sky130Hd};

let layout: Layout = /* e.g. the output of tpt-silicon-place */;
let pdk = Sky130Hd;

let result = check(&layout, &pdk);
println!("{}", result.fmt_text());

let netlist = &program.modules[0];
let lvs = check_lvs(&layout, netlist, &pdk);
assert_eq!(lvs.cells_missing, 0);
```

CLI (takes synthesized `.tptir`; it builds a minimal row layout from the netlist to check —
see `src/main.rs`):

```console
$ tpt-silicon-drc design.tptir
DRC: 0 violations (0 errors, 0 warnings, 0 info)

DRC PASSED

$ tpt-silicon-drc design.tptir --json   # violations as pretty-printed JSON
```

## Position in tpt-silicon

```text
tpt-silicon-pdk ──▶ tpt-silicon-layout ──▶ tpt-silicon-place ──▶ tpt-silicon-drc
                                          (layout in)           │ tpt-silicon-ir (netlist,
                                                                        fabric links, LVS)
```

It is the last stage of the physical chain: it consumes the `Layout` produced by
`tpt-silicon-place`, PDK rules from `tpt-silicon-pdk`, and netlist/fabric-link data from
`tpt-silicon-ir`. Per AGENTS.md, place and DRC are independent siblings over
`tpt-silicon-layout` — DRC also works on any hand-built layout.

## Scope and limitations

- Geometric checks cover the five rule classes above (the summary reports
  `rules_checked: 5`); PDK rule variants not checked yet (e.g. `MinArea`, `MinExtension`)
  exist in `tpt-silicon-pdk` but have no DRC module.
- The antenna check uses a simplified fixed gate area per DFF ("Simplified: assume fixed
  gate area per DFF", per the source comment) rather than per-pin gate areas.
- LVS matches instances by name only — it verifies cell presence/absence, not full
  connectivity or net topology.
- The CLI checks a minimal single-row layout synthesized on the fly from the netlist
  (per `src/main.rs`), not a placed/routed layout file.

## Testing

`cargo test -p tpt-silicon-drc` — 16 inline `#[test]` functions covering: R-tree build,
per-layer proximity queries and layer filtering, narrow/wire width violations and passes,
spacing violations vs properly spaced wires, enclosed vs unenclosed vias, antenna ratio
pass case, density window behaviour, LVS match/missing-cell detection, and protocol skew,
over-length, and matched-pair cases.

## License

Apache-2.0 — see `LICENSE` in the repository root.
