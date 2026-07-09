# `tpt-synth`

Synthesizes a TPT IR module into a netlist: elaboration, constant folding, boolean simplification,
and technology mapping (SkyWater 130nm).

## Usage

```sh
tpt-synth build/main.tptir -o build/main.synth.tptir
tpt-synth build/main.tptir --no-map -o build/main.opt.tptir   # tech-independent optimization only
```

Input is a bincode TPT IR file, as written by `silica build --backend tptir`. Output feeds
`tpt-place`/`tpt-drc` (physical design) or `tpt-sim`/`tpt-test` (simulation/testbenches).

Custom synthesis passes can be registered via the `tpt-plugin` crate — see
[Plugin authoring](../plugin-authoring.md).
