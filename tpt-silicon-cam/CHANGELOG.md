# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this
project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-09-17

### Added

- `ManufacturingExporter` trait with a single `export(&PcbDesign, ExportTarget)` entry point
  returning a `ManufacturingBundle` of named files.
- `StandardCamExporter` running all per-domain exporters, with zip (`ExportTarget::Zip`) and
  directory (`ExportTarget::Dir`) output.
- Gerber (RS-274X) exporter: one `.gbr` per copper layer plus mask, silkscreen and outline
  layers, aperture dictionary and `D01`/`D02`/`D03` draw commands in mm with 6-decimal precision.
- Excellon NC drill exporter: via and plated-pad hit collection, tool table in ascending
  diameter order, Excellon-2 rendering.
- BOM CSV export grouped by value + footprint + MPN (JLCPCB/PCBWay column convention).
- CPL pick-and-place CSV export with designator, midpoint, rotation and board side.
- Zip packaging (`write_zip`, Deflate) and directory packaging (`write_dir`).
- `PcbDesign` model with stackup, outline, primitives, `PartInfo` table and
  `primitives_by_layer()` Gerber-layer grouping.
- `tpt-cam` CLI binary reading a `.pcb.json` design and writing a fab zip.

[0.1.0]: https://github.com/tpt-solutions/tpt-silicon/releases/tag/tpt-silicon-cam-v0.1.0
