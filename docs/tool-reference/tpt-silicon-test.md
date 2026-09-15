# `tpt-silicon-test`

Generates self-contained Verilog testbenches with constrained-random stimulus, and reports
toggle-coverage from randomized simulation.

## Usage

```sh
tpt-silicon-test generate build/main.tptir --cycles 20 --seed 1 -o build/main_tb.v
tpt-silicon-test coverage build/main.tptir --cycles 50 --seed 1 --clock clk
```

Both subcommands take a TPT IR input file and an optional `--module` to select which module to
target (defaults to the program's first module).
