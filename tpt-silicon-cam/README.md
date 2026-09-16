# tpt-silicon-cam

![CI](https://github.com/tpt-solutions/tpt-silicon/actions/workflows/ci.yml/badge.svg)

CAM / manufacturing export for TPT Silicon PCB layouts: a single `ManufacturingExporter` trait
turns a `PcbDesign` into the file set a fab expects — per-layer Gerber (RS-274X), Excellon NC
drill, BOM and pick-and-place (CPL) CSV — packaged into a single `.zip`. All exporters are pure
Rust, no shelling out to KiCad or gerbv.

## What it implements

- **`ManufacturingExporter` trait** (`exporter` module) — one `export(&PcbDesign, ExportTarget)`
  entry point returning a `ManufacturingBundle` of `NamedFile`s. `StandardCamExporter` runs every
  per-domain exporter and writes via `ExportTarget::Zip` or `ExportTarget::Dir`.
- **Gerber export** (`gerber` module, `export_layer` / `LayerKind`) — RS-274X vector output, one
  `.gbr` per copper layer plus `F.Mask` / `B.Mask` / `F.SilkS` / `B.SilkS` / `Edge.Cuts`, with an
  aperture dictionary (`Apertures`, `D01`/`D02`/`D03` draw commands), millimetre coordinates at
  6-decimal precision (the modern KiCad default). Traces, pads, vias, polygon pours and the board
  outline all render.
- **Excellon drill** (`drill` module) — collects every via and plated-pad hit
  (`collect_hits` → `DrillHit`), assigns tools in ascending diameter order (T1 = smallest), and
  renders an Excellon-2 file (`FMAT,2`, `INCH,LZ`).
- **BOM CSV** (`bom` module) — `design.BOM.csv` with one row per unique part (grouped by value +
  footprint + MPN), JLCPCB/PCBWay column convention, proper CSV quoting.
- **CPL / pick-and-place** (`cpl` module) — `design.CPL.csv` with designator, value, package,
  midpoint, rotation and side per placed part (`Placement`, `Side`).
- **Zip packaging** (`package` module) — `write_zip` (Deflated) and `write_dir` for a
  fab-ready drop.
- **`PcbDesign` model** — board outline + `Stackup` + primitives + `PartInfo` table, with
  `primitives_by_layer()` grouping primitives by Gerber layer index (one entry per copper layer,
  even unpopulated, so every layer gets a Gerber file).

## Installation

Workspace-internal crate — depend on it by path:

```toml
[dependencies]
tpt-silicon-cam = { path = "../tpt-silicon-cam" }
```

## Usage

```rust
use tpt_silicon_cam::{ExportTarget, ManufacturingExporter, PcbDesign, StandardCamExporter};

let design: PcbDesign = serde_json::from_str(&json)?; // a .pcb.json design file

let exporter = StandardCamExporter { kind: tpt_silicon_cam::ExportKind::GerberZip };
let bundle = exporter.export(&design, ExportTarget::Zip { output_path: "fab.zip".into() })?;
println!("wrote {} files", bundle.files.len());
```

CLI (the `tpt-cam` binary):

```console
$ tpt-cam --design board.pcb.json --out fab.zip
wrote 14 files to fab.zip
  board.F.Cu.gbr
  ...
```

## Position in tpt-silicon

```text
tpt-silicon-layout (Stackup, PcbPrimitive) ─┐
tpt-silicon-ir    (Program for the BOM)    ─┼─▶ tpt-silicon-cam ─▶ fab.zip ─▶ PCB fab
tpt-silicon-pcb   (footprints, stackups)   ─┘        │
                                                     └─▶ tpt-silicon-smp (fab API upload)
```

It is the RFC-001 Phase 1 "legacy manufacturing baseline": downstream, `tpt-silicon-smp` wraps the
same flow for fab-house API integration, and `tpt-app` boards export through this crate.

## Scope and limitations

- `ExportTarget::PcbWayExpress` / `JlcPcb` are declared but not implemented here — the live fab
  API integration is out of scope for Phase 8.1 (see `tpt-silicon-smp`'s `FabApiClient`).
- CPL rows are derived from a pad-name-prefix heuristic (`R1.`, `U3.`) rather than a full
  part-graph integration, as documented in `cpl.rs`.
- No Gerber X2 attribute commands yet — noted in `gerber.rs` as a polish item.
- Bottom mask/silk layers are enumerated by `LayerKind` but not yet populated from primitives.

## Testing

`cargo test -p tpt-silicon-cam` (14 `#[test]` functions) covers layer grouping in `PcbDesign`,
aperture construction/dedup and layer enumeration in the Gerber writer, Excellon hit collection
and tool grouping, BOM grouping + CSV quoting, CPL row emission, zip round-trip (`PK` magic) and
directory output, plus an end-to-end `StandardCamExporter` zip export on a temp dir.

## License

Apache-2.0 — see `LICENSE` in the repository root.
