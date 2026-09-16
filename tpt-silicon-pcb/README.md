# tpt-silicon-pcb

![CI](https://github.com/tpt-solutions/tpt-silicon/actions/workflows/ci.yml/badge.svg)

PCB-domain building blocks shared between `tpt-silicon-cam` and `tpt-silicon-place`: an IPC-7351
footprint library (parametric 2-pin chip passives + SOT-23) and a protocol-aware router that
plans matched-length differential pairs from `FabricLink` constraints in the TPT IR.

## What it implements

- **IPC-7351 footprint library** (`footprint` module) — parametric `Footprint` keyed by
  `PackageCode` (`R0402`, `R0603`, `R0805`, `SOT23`). `Footprint::chip_passive` instantiates a
  footprint at a centre point + rotation; `primitives()` emits the SMD `Pad` stacks
  (micrometre pad geometry converted to the workspace's nanometre layout unit, nets named
  `<ref_des>.<pin>`) plus a silkscreen body outline, ready for downstream CAM indexing.
- **Protocol-aware router** (`router` module) — `ProtocolRouter::plan_link` reads a
  `tpt_silicon_ir::FabricLink` (protocol, `FabricConstraints`: `max_skew_ps`,
  `target_impedance_ohms`, `max_length_mm`, …) plus `PinLocation` endpoints and produces a
  `RoutedLink`: P/N `Segment`s at the constraint's trace width, Manhattan lengths with
  serpentine length-matching added to the shorter trace, estimated skew (ps/mm propagation model
  scaled by target impedance), and a `RouteStatus` verdict (`Routed`, `TooLong`,
  `SkewViolation`, `UnresolvedPins`).

## Installation

Workspace-internal crate — depend on it by path:

```toml
[dependencies]
tpt-silicon-pcb = { path = "../tpt-silicon-pcb" }
```

## Usage

```rust
use tpt_silicon_ir::{FabricLink, ProtocolType, LogicalType, FabricConstraints};
use tpt_silicon_pcb::{PinLocation, ProtocolRouter};
use tpt_silicon_layout::geometry::Point;
use tpt_silicon_layout::pcb::CopperLayer;

let pin = |x: i64, y: i64| PinLocation {
    ref_des: "U1".into(), pin: "A".into(),
    position: Point::new(x, y), layer: CopperLayer::Top,
};
let (a, b) = (pin(0, 0), pin(10_000, 0)); // 10 mm apart

let link = FabricLink {
    id: "L0".into(),
    source_pin: "U1.A".into(),
    target_pin: "U2.A".into(),
    protocol: ProtocolType::PcieGen5,
    logical: LogicalType::ZeroCopyDma,
    constraints: FabricConstraints {
        max_skew_ps: 5.0,
        target_impedance_ohms: 85.0,
        min_bandwidth_gbps: 32.0,
        max_stub_mm: 0.5,
        max_length_mm: 200.0,
        diff_pair_pitch_um: 200,
        trace_width_um: 100,
    },
    diff_p_net: Some("P".into()),
};

let routed = ProtocolRouter::plan_link(&link, (&a, &b), Some((&a, &b)));
assert_eq!(routed.status, tpt_silicon_pcb::RouteStatus::Routed);
println!("P={}um N={}um skew={}ps", routed.p_length_um, routed.n_length_um, routed.skew_ps);
```

## Position in tpt-silicon

```text
tpt-silicon-ir (FabricLink + FabricConstraints, IR v2)
        │
        ▼
tpt-silicon-layout (Stackup, PadStack, Segment, PcbPrimitive)
        │
        ▼
tpt-silicon-pcb ──▶ tpt-silicon-cam   (footprint primitives → Gerber/drill/BOM)
        └──────▶ tpt-silicon-place    (target lengths/widths for real wire geometry)
        └──────▶ tpt-silicon-chiplet  (breakout planning on the carrier PCB)
```

It is RFC-001 Phase 2 ("protocol-aware routing"): the router is a length-matching /
impedance-targeting *planner* — `tpt-silicon-place` produces the actual wire geometry and
`tpt-silicon-drc`'s protocol checks catch violations.

## Scope and limitations

- Deliberate scope boundary (documented in `router.rs`): this is a planner, not a detailed
  router. It tells the placer what lengths and widths the final geometry must achieve; it does
  not draw around obstacles.
- The serpentine algorithm handles point-to-point serial links; very long backplanes and
  multi-drop buses "need a real global router and are out of scope" (`router.rs`).
- Skew uses a rough ~6 ps/mm stripline propagation model on FR4, not a field solver — real
  impedance tracking belongs to `tpt-silicon-si-pi`.
- The footprint set is the minimum viable one (0402/0603/0805 2-pin passives + SOT-23); SMD
  parts are top-copper only.

## Testing

`cargo test -p tpt-silicon-pcb` (5 `#[test]` functions) covers footprint pad/outline emission
and package-code naming, and the router's verdicts: a balanced pair routing clean, an
unbalanced pair getting serpentine length-matching, and an over-length link failing with
`TooLong`.

## License

Apache-2.0 — see `LICENSE` in the repository root.
