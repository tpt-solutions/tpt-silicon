# `tpt-silicon-drc`

Design rule checker: width/spacing/enclosure/antenna/density rules and LVS (layout-vs-schematic),
using an R-tree spatial index against the SkyWater 130nm PDK's design rules.

## Usage

```sh
tpt-silicon-drc build/main.layout.tptir
tpt-silicon-drc --json build/main.layout.tptir   # machine-readable output, for CI
```

Input is a TPT IR file containing a physical layout, as written by `tpt-silicon-place`.
