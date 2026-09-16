# tpt-silicon-layout

The physical layout model shared by tpt-silicon's silicon and PCB tools: nanometer geometry,
standard-cell placement and routing state, net connectivity, a minimal GDSII writer, and the
PCB primitive set (stackup, traces, vias, pads, pours). Part of
[`tpt-silicon`](https://github.com/tpt-solutions/tpt-silicon).

## What it implements

- **`Layout`** (`lib.rs`) — the complete physical design container: `die_area`, row height,
  `CellPlacement`s, `RoutingState`, `NetConnectivity`, and computed `LayoutMetadata`
  (cell count, placed area, utilisation, routed/unrouted nets) via `update_metadata()`.
  Fully `serde`-serializable (bincode-ready for the place → DRC handoff).
- **Geometry** (`geometry` module) — `Point`, `Rect` (`overlaps`, `contains`, `center`,
  `distance_to`, `distance_to_rect` — Manhattan/Chebyshev), and axis-aligned `Polygon`
  carrying GDSII layer/datatype.
- **Placement** (`placement` module) — `CellPlacement` (instance/cell name, position,
  width, `Orientation` R0/MX/MY/R180), row-based `PlacementGrid`/`PlacementRow` for
  standard-cell rows (flip alternation for power-rail abutment), with `bounds()` and
  `cell_count()`.
- **Routing** (`routing` module) — `Wire` segments and `Via`s (`ViaType`: Contact, Via1–Via4)
  keyed by `tpt_silicon_ir::NetId`, plus a `RoutingGrid` of horizontal/vertical `Track`s
  pre-computed from the sky130 metal pitches.
- **Net connectivity** (`net` module) — `NetConnectivity` maps each `NetId` to its
  `PinLocation`s (cell pin access points); used by routing (source/destination) and by DRC
  (connectivity verification).
- **GDSII output** (`gdsii` module) — `GdsiiWriter`, a minimal binary GDSII writer emitting
  HEADER/BGNLIB/UNITS, the die boundary, placed cells as SREFs, and wires as BOUNDARY
  polygons; fails with `GdsiiError::EmptyLayout` on an empty design.
- **PCB primitives** (`pcb` module) — PCB-shaped vocabulary on the same nanometer
  coordinates: `CopperLayer`, `StackupLayer`/`Stackup` (with an FR4 4-layer baseline and
  thickness computation), `ViaStack`, `PadStack` (SMD/THT), `Segment` traces, and
  `PolygonPour`s, all iterable through one `PcbPrimitive` enum with `gerber_layer()` and
  `net()` accessors for downstream CAM exporters.

## Installation

This is a workspace-internal crate. Within the `tpt-silicon` workspace, depend on it by path:

```toml
[dependencies]
tpt-silicon-layout = { path = "../tpt-silicon-layout" }
```

## Usage

```rust
use tpt_silicon_layout::gdsii::GdsiiWriter;
use tpt_silicon_layout::geometry::Rect;
use tpt_silicon_layout::net::{NetConnectivity, PinLocation};
use tpt_silicon_layout::placement::{CellPlacement, Orientation, PlacementGrid, PlacementRow};
use tpt_silicon_layout::Layout;
use tpt_silicon_layout::geometry::Point;

let mut layout = Layout::new("top", Rect::new(0, 0, 10_000, 10_000), 2720);

let mut grid = PlacementGrid::new(2720, 480);
grid.rows.push(PlacementRow {
    y: 0,
    flipped: false,
    cells: vec![CellPlacement {
        instance_name: "c0".into(),
        cell_name: "sky130_fd_sc_hd__inv_1".into(),
        position: Point::new(0, 0),
        width: 480,
        orientation: Orientation::R0,
    }],
});

let mut connectivity = NetConnectivity::new(1);
connectivity.add_pin(PinLocation {
    net: 0,
    instance_name: "c0".into(),
    pin_name: "A".into(),
    access_point: Point::new(100, 200),
    layer: 68, // METAL1
});
let pins_on_net0 = connectivity.pins_for_net(0);

layout.update_metadata();
GdsiiWriter.write(&layout, &mut Vec::new())?; // minimal GDSII stream
```

## Position in tpt-silicon

```text
tpt-silicon-pdk ──▶ tpt-silicon-layout ──▶ tpt-silicon-place ──▶ tpt-silicon-drc
       tpt-silicon-ir ─┘        └──────▶ tpt-silicon-plugin (built-in passes)
```

It defines the physical model that `tpt-silicon-place` fills in (floorplan, placement,
routing, CTS, power grid), `tpt-silicon-drc` checks against the PDK, and
`tpt-silicon-plugin` manipulates in its built-in passes; `NetId` comes from `tpt-silicon-ir`.

## Scope and limitations

- `GdsiiWriter` is explicitly a *minimal* writer — "the subset needed by `tpt-silicon-place`
  output" (per its doc comment): no GDSII reader, no hierarchy beyond flat SREFs, no text
  or via records.
- `Polygon` vertices are guaranteed axis-aligned (rectilinear) only — no arbitrary-angle
  geometry.
- `RoutingGrid::new()` hard-codes the sky130 pitch array `[400, 480, 480, 800, 800]`; the
  grid is a data container — track assignment is the placer/router's job.

## Testing

`cargo test -p tpt-silicon-layout` — 18 inline `#[test]` functions covering: rectangle
dimension/center/overlap/containment/distance math, empty vs populated placement-grid
bounds, net-connectivity indexing by net, GDSII header bytes and the empty-layout error
path, the FR4 4-layer stackup (copper count, board thickness window), copper-layer indexing,
via annular-ring arithmetic, SMD/THT pad kinds, and primitive-to-Gerber-layer mapping.

## License

Apache-2.0 — see `LICENSE` in the repository root.
