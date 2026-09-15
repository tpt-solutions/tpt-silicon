# `tpt-silicon-sim`

Event-driven 4-state (0/1/X/Z) simulator for TPT IR modules, with VCD waveform output.

## Usage

```sh
tpt-silicon-sim build/main.tptir -n 100 --vcd build/main.vcd
tpt-silicon-sim build/main.tptir --module Counter --clock clk -n 50
```

If the input still contains behavioral (`Assign`/`Always`) nodes rather than a synthesized
netlist, it's elaborated automatically before simulation — you can pass either
`tpt-silica build --backend tptir` output directly, or `tpt-silicon-synth` output.

`--module` selects which module to simulate (defaults to the program's first module). `--clock`
selects which port to toggle each cycle (defaults to `clk`). `-n`/`--cycles` sets how many clock
cycles to run (default 10).

An optional Cranelift JIT backend is available via `cargo build --features jit` on `tpt-silicon-sim`
itself — off by default, since it pulls in heavy dependencies; the interpreter works without it.
