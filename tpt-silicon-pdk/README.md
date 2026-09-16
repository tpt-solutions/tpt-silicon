# tpt-silicon-pdk

SkyWater 130nm PDK data as a pure-data Rust crate: the `sky130_fd_sc_hd` standard cell
library, GDSII layer map, simplified design rules, and technology parameters, all behind a
PDK-agnostic `Pdk` trait. Part of [`tpt-silicon`](https://github.com/tpt-solutions/tpt-silicon).

## What it implements

- **`Pdk` trait** (`lib.rs`) — PDK-agnostic lookup (`name`, `cells`, `cell_by_name`, `layers`,
  `rules`, `tech`); `tpt-silicon-place` and `tpt-silicon-drc` depend on this trait, not on
  concrete SkyWater types. `Sky130Hd` is the built-in implementation.
- **Cell library** (`cells` module) — all 10 `sky130_fd_sc_hd` cells mapped by
  `tpt-silicon-synth`'s tech mapper (`inv_1`, `buf_1`, `and2_1`, `or2_1`, `nand2_1`, `nor2_1`,
  `xor2_1`, `xnor2_1`, `mux2_1`, `dfxtp_1`), each as a `CellDef` with nanometer
  width/height, signal `PinDef`s with per-layer `PortShape` geometry, four `PowerPinDef`s
  (VPB/VNW/VDD/VSS), `CellSite`, and `TimingArc` slots. Data lives in a `LazyLock` static
  (`CELLS`) shared by all consumers; `SITE_HEIGHT_NM` (2720 nm) is uniform.
- **Layer map** (`layers` module) — real sky130 GDSII layer numbers as `LayerId` constants
  (`NWELL` 64, `DIFF` 65, `POLY`/`CONTACT` 66, `LI1` 67, `METAL1`–`METAL5` 68–72) plus a
  `LayerDef` table (`LAYERS`) with datatypes and `LayerPurpose`; vias share the metal-above
  layer number with datatype 44.
- **Design rules** (`rules` module) — `DesignRule` enum covering `MinWidth`, `MinSpacing`,
  `MinEnclosure`, `MinArea`, `MinExtension`, `ViaMinSize`, `ViaMinSpacing`, and
  `AntennaRatio`, with a simplified sky130 rule table (`RULES`): 140 nm metal widths/spacings,
  via sizes/spacings per via layer, 250:1 antenna ratios.
- **Technology parameters** (`tech` module) — `TechParams` for site dimensions (480 × 2720 nm),
  per-metal routing pitch and preferred direction (`MetalDir`: M1=V, M2=H, M3=V, M4=H, M5=V),
  via sizes/spacings, and database units (`SKY130_TECH`).

## Installation

This is a workspace-internal crate (pure data, no internal dependencies). Within the
`tpt-silicon` workspace, depend on it by path:

```toml
[dependencies]
tpt-silicon-pdk = { path = "../tpt-silicon-pdk" }
```

## Usage

```rust
use tpt_silicon_pdk::{Pdk, Sky130Hd};

let pdk = Sky130Hd;
assert_eq!(pdk.name(), "sky130_fd_sc_hd");
assert_eq!(pdk.cells().len(), 10);

let dff = pdk.cell_by_name("sky130_fd_sc_hd__dfxtp_1").unwrap();
assert!(dff.pins.iter().any(|p| p.name == "CLK"));

let m1_min_width = pdk.rules().iter().find_map(|r| match r {
    tpt_silicon_pdk::DesignRule::MinWidth { layer, width_nm }
        if *layer == tpt_silicon_pdk::METAL1 => Some(*width_nm),
    _ => None,
});

let pitch = pdk.tech().metal_pitch_nm; // [400, 480, 480, 800, 800]
```

Write your own `Pdk` impl to swap in a different process without touching the place/route
or DRC engines.

## Position in tpt-silicon

```text
tpt-silicon-pdk (pure data, no internal deps)
        ├──▶ tpt-silicon-layout ──▶ tpt-silicon-place ──▶ tpt-silicon-drc
        └──▶ tpt-silicon-plugin (built-in passes)
```

It is the first crate in the physical-design chain: `tpt-silicon-layout`, `tpt-silicon-place`,
`tpt-silicon-drc`, and `tpt-silicon-plugin` all consume it for cell geometry, layer numbers,
and rule values.

## Scope and limitations

- Deliberately a **pure-data** crate: no parsers, no Liberty/LEF readers, no I/O — the tables
  are hand-transcribed constants.
- The rule table is *simplified* from sky130's `design.rules` (only the rule classes DRC
  actually checks); `MinEnclosure`, `MinArea`, and `MinExtension` variants exist in
  `DesignRule` but are not populated in the shipped `RULES` table.
- Cell `TimingArc` lists are empty placeholders — the cells carry geometry and pin topology
  but no characterized delays.

## Testing

`cargo test -p tpt-silicon-pdk` — 19 inline `#[test]` functions covering: cell lookup by
name, the full 10-cell inventory, uniform site heights and per-cell pin/power-pin counts,
cell widths matching tech-map expectations, GDSII datatype conventions (20 for metal, 44 for
vias), positivity of all rule values, antenna-ratio sanity, and site/pitch/via parameter
sanity.

## License

Apache-2.0 — see `LICENSE` in the repository root.
