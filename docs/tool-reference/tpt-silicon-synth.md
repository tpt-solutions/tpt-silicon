# `tpt-silicon-synth`

Synthesizes a TPT IR module into a netlist: elaboration, constant folding, boolean simplification,
and technology mapping (SkyWater 130nm).

## Usage

```sh
tpt-silicon-synth build/main.tptir -o build/main.synth.tptir
tpt-silicon-synth build/main.tptir --no-map -o build/main.opt.tptir   # tech-independent optimization only
```

Input is a bincode TPT IR file, as written by `tpt-silica build --backend tptir`. Output feeds
`tpt-silicon-place`/`tpt-silicon-drc` (physical design) or `tpt-silicon-sim`/`tpt-silicon-test` (simulation/testbenches).

Custom synthesis passes can be registered via the `tpt-silicon-plugin` crate — see
[Plugin authoring](../plugin-authoring.md).
