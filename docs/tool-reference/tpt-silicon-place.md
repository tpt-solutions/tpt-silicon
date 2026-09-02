# `tpt-silicon-place`

Placement and routing: floorplanning, global/local placement, clock-tree synthesis, and power
grid generation, targeting the SkyWater 130nm PDK.

## Usage

```sh
tpt-silicon-place build/main.synth.tptir -o build/main.layout.tptir --layout-out build/main.gds
tpt-silicon-place build/main.synth.tptir --utilisation 0.8 --clock-period 5.0 -o build/main.layout.tptir
tpt-silicon-place build/main.synth.tptir --no-route -o build/main.placed.tptir   # placement only
```

Input is synthesized TPT IR (from `tpt-silicon-synth`). `--layout-out` additionally emits a GDSII file.
`--utilisation` (0.0-1.0, default 0.7) targets a placement density; `--clock-period` (in
nanoseconds) informs CTS and timing-driven placement.

Custom placement passes can be registered via the `tpt-silicon-plugin` crate — see
[Plugin authoring](../plugin-authoring.md).
