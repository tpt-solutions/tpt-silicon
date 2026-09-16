# tpt-silicon-chiplet

![CI](https://github.com/tpt-solutions/tpt-silicon/actions/workflows/ci.yml/badge.svg)

Chiplet-first co-design (UCIe): one serialisable data structure that models the whole
advanced-package stack — dies on a silicon interposer, their micro-bump grids, die-to-die
`FabricLink`s, and the carrier-PCB breakout traces — so a single routing/DRC pass can reason
about silicon and PCB together.

## What it implements

- **Unified package model** — `Package` combining the silicon side (`Interposer` size/metal
  layers, `Die`s with `Bump` grids at a `bump_pitch_um`) and the carrier side (`Breakout`s from
  interposer-edge bumps to BGA pad positions, with optional `Segment` traces). `Bump`s carry
  `diff_partner` links for differential pairs and a `BumpLayer` (`Bump`, `RdL`,
  `InterposerMetal(n)`).
- **Die-to-die links** — `Package::fabric_links` re-uses the TPT IR `FabricLink` type so the
  same protocol constraints and DRC rules that govern board-level links apply on the interposer.
- **`to_pcb_primitives()`** — flattens all breakout traces into `PcbPrimitive::Trace`s, the
  integration point with the existing `PcbDesign` model: the `tpt-silicon-pcb` protocol router
  and `tpt-silicon-drc` treat them as pre-routed segments and just run the protocol DRC.
- **Co-design queries** — `diff_pair_bump_count()` (how many length-matched pairs the router
  must plan) and `un_routed_breakouts()` (breakouts with no segments yet, which downstream DRC
  flags as `UNROUTED_BREAKOUT`).
- **Git-native serialisation** — everything derives `Serialize`/`Deserialize`, so a chiplet
  layout stores in the same declarative JSON style as the carrier PCB (RFC §7, TODO Phase 8.6).

## Installation

Workspace-internal crate — depend on it by path:

```toml
[dependencies]
tpt-silicon-chiplet = { path = "../tpt-silicon-chiplet" }
```

## Usage

```rust
use tpt_silicon_chiplet::{Breakout, Bump, BumpLayer, Die, Interposer, Package};
use tpt_silicon_layout::geometry::Point;
use tpt_silicon_layout::pcb::CopperLayer;

let pkg = Package {
    name: "demo".into(),
    interposer: Interposer { size_um: (10_000_000, 10_000_000), metal_layers: 4 },
    dies: vec![Die {
        name: "D1".into(),
        position_um: (0, 0),
        size_um: (5_000_000, 5_000_000),
        bump_pitch_um: 50,
        bumps: vec![Bump {
            name: "a".into(),
            position: Point::new(0, 0),
            diff_partner: None,
            layer: BumpLayer::Bump,
        }],
    }],
    fabric_links: vec![],
    breakouts: vec![Breakout {
        bump_name: "a".into(),
        bga_position: Point::new(0, 0),
        layer: CopperLayer::Top,
        segments: vec![], // empty -> DRC flags UNROUTED_BREAKOUT
    }],
};

assert_eq!(pkg.un_routed_breakouts().len(), 1);
let _primitives = pkg.to_pcb_primitives(); // feed into PcbDesign / protocol DRC
```

## Position in tpt-silicon

```text
tpt-silicon-ir (FabricLink) ────────────┐
tpt-silicon-layout (Point, Segment) ────┼─▶ tpt-silicon-chiplet ──to_pcb_primitives()──┐
tpt-silicon-pcb (breakout routing) ─────┘                                             ▼
                                                            tpt-silicon-pcb router / tpt-silicon-drc
```

It is RFC-001 §7 (TODO Phase 8.6 "chiplet-first co-design"): the interposer model sits upstream
of the PCB flow — breakout traces flatten into the same `PcbDesign` primitive set the existing
protocol router and DRC checker already handle. The separate `tpt-silicon-interposer` crate
carries the placement-oriented interposer layout for `tpt-ate-assembly`; this crate is the
co-design model shared with the PCB toolchain.

## Scope and limitations

- Deliberate scope boundary (documented in `lib.rs`): the model is deliberately simple — dies,
  bumps, interposer, breakouts — and the carrier-side breakout routing is *provided by the
  caller*, typically the result of `tpt-silicon-pcb`'s protocol router. This crate stores and
  flattens it; it does not route.
- A `Breakout` with empty `segments` is legal input meaning "not routed yet", surfaced through
  `un_routed_breakouts()` for DRC rather than rejected here.

## Testing

`cargo test -p tpt-silicon-chiplet` (3 `#[test]` functions) covers detection of un-routed
breakouts, differential-pair bump counting (only the P bump counts its partner), and emission of
carrier-PCB primitives for routed breakout segments.

## License

Apache-2.0 — see `LICENSE` in the repository root.
