# tpt-silicon-interposer

![CI](https://github.com/tpt-solutions/tpt-silicon/actions/workflows/ci.yml/badge.svg)

The RFC-001 ("spec2.txt" §7) chiplet-first co-design model: the silicon interposer /
chiplet placement layout that downstream assembly tooling consumes as its placement
reference.

Part of [`tpt-silicon`](https://github.com/tpt-solutions/tpt-silicon). spec2 §7: *"Co-design
the silicon interposer (tpt-silicon native strength) and the carrier PCB
(tpt-silicon-pcb) in the same unified data model."* This crate is the interposer half of
that data model — the piece RFC-003 names as the cross-repo handoff to `tpt-ate-assembly`.

## What it implements

- **Layout model** — `InterposerLayout`: chiplet footprints (`DieSpec`), intended
  placement sites (`SiteSpec`), extent, and die-to-die `ChipletLink`s carrying spec2 §2's
  `FabricConstraints` (`max_skew_ps`, `target_impedance_ohms`, `min_bandwidth_gbps`) for
  UCIe-style SI/PI co-design.
- **Conventions that carry through unmodified** — nanometer `i64` coordinates reusing
  `tpt-silicon-layout`'s `Point` (bottom-left corners, top/right edges exclusive) and
  `Orientation` (`R0`/`MX`/`MY`/`R180`). The serde shapes are byte-compatible with
  `tpt-ate-assembly`'s `InterposerLayout`, so a layout file exported here deserializes
  directly into the assembly verifier; the newer `links` field defaults to empty so older
  readers interoperate.
- **Validation** — the checks assembly tooling runs before trusting a layout: unknown
  chiplet references, duplicate site/chiplet ids, negative positions, footprints outside
  the interposer, and pairwise footprint overlap.
- **Deterministic default** — `InterposerLayout::inline_row` places chiplets left to
  right with a uniform gap and sizes the extent to fit: the canonical example layout and
  a sane starting point for a real placer's output.
- **JSON I/O** — pretty JSON in/out (`to_json_pretty`, `from_json_file`), the same
  file-based exchange convention as `tpt-drc`'s reports.

## Installation

```toml
[dependencies]
tpt-silicon-interposer = "0.1"
```

## Usage

```rust
use tpt_interposer::{validate, InterposerLayout};

// Two chiplets side by side with a 500nm gap.
let mut layout = InterposerLayout::inline_row("pkg-a1", &[("core", 2500, 2500), ("io", 1500, 3000)], 500);

assert_eq!(layout.site("s_io").unwrap().position.x, 3000);
assert_eq!(layout.extent_nm, (4500, 3000));

let issues = validate(&layout);
assert!(issues.is_empty(), "{issues:?}");

let json = tpt_interposer::to_json_pretty(&layout)?;
// ... the file that moves to tpt-ate-assembly as the placement reference ...
let back: InterposerLayout = serde_json::from_str(&json)?;
assert_eq!(back, layout);
```

CLI:

```console
$ tpt-silicon-interposer example pkg.json --chiplet core:2500x2500 --chiplet io:1500x3000
wrote pkg.json
$ tpt-silicon-interposer validate pkg.json
pkg.json: valid (2 chiplets, 2 sites, extent (4500, 3000) nm)
```

`validate` exits non-zero and prints each `LayoutIssue` (overlap, out-of-bounds,
duplicate ids, unknown chiplet/link references) when a layout is unsound.

## Position in tpt-silicon

```text
tpt-silicon-layout (geometry, orientation conventions) ─▶ tpt-silicon-interposer ─▶ JSON file
                                                                       │
 tpt-silicon design flow (silica → tpt-silicon-ir → tpt-silicon-synth → tpt-silicon-dft)       ▼
                                                    tpt-ate-assembly placement verification
```

## Scope and limitations

- Placement model only: no bump maps, no micro-bump routing, no thermal models — spec2's
  "route micro-bumps and breakout traces in one canvas" canvas is `tpt-silicon-layout`'s and the
  future PCB crates' job.
- `inline_row` is a builder, not a placer; real placement optimization would extend this
  crate behind the same layout type.
- Links are carried and validated for referential integrity, not routed.

## Testing

`cargo test -p tpt-silicon-interposer` — inline-row geometry, rect computation, validation per
issue class, JSON round-trips including forward compatibility (older files without
`links` load cleanly).

## License

Apache-2.0 — see `LICENSE` in the repository root.
