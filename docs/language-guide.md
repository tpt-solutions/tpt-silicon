# Silica language guide

Silica is a hardware description language that compiles to Verilog-2005 and to a native IR
consumed by the Silicon tools. This page is a short orientation; [`verilog.txt`](../verilog.txt)
is the full, authoritative language spec — read it for anything this guide doesn't cover, and
check [`TODO.md`](../TODO.md) for which parts of the spec are implemented in the current build
phase (the language is still growing toward the full vision described in `verilog.txt`).

## Modules

A Silica program is a collection of typed modules. Ports are explicitly typed, registers are
explicit (no blocking/non-blocking confusion), and combinational logic is expressed with `Wire`:

```silica
module Counter(
    clk: Clock,
    rst: Reset,
    enable: In<Bit>,
    count: Out<u8>,
) {
    let counter = Reg<u8>(0);

    on clk.rising {
        when rst.read() {
            counter.write(0);
        } otherwise when enable.read() {
            counter.write(counter.read() + 1);
        }
    }

    count.write(counter.read());
}
```

See [`examples/counter.silica`](../examples/counter.silica) for this exact module, and
[`examples/fifo.silica`](../examples/fifo.silica) / [`examples/uart_tx.silica`](../examples/uart_tx.silica)
for larger examples using `Wire`, `enum`, and `match`.

## Core concepts

- **Ports**: `Clock`, `Reset`, `In<T>`, `Out<T>`, `InOut<T>` — always explicitly typed.
- **Registers**: `Reg<T>(initial_value)` — always require an explicit initial value, written to
  inside `on clk.rising { ... }` blocks.
- **Wires**: `Wire<T>(expr)` — combinational, no clock involved.
- **Conditionals**: `when cond { ... } otherwise when cond2 { ... } otherwise { ... }`.
- **Enums and pattern matching**: `enum State { Idle, Start, ... }` with `match state.read() { ... }`
  — see `examples/uart_tx.silica` for a state-machine example.
- **Primitive types**: `Bit`, unsigned/signed integers (`u8`, `u16`, `i16`, ...), fixed-point
  (`Fixed<N, F>`), and fixed-size arrays.

The type system is the main design goal: width mismatches, uninitialized registers, and
non-exhaustive `match` arms are compile errors rather than silent Verilog bugs. See
`verilog.txt` §4 ("Type System") for the full rationale and examples.

## From source to output

`tpt-silica-cli` compiles a `.silica` file through parsing, type-checking, and lowering to either
Verilog or the shared TPT IR:

```sh
silica check src/main.silica
silica build src/main.silica --backend verilog   # emits .v
silica build src/main.silica --backend tptir     # emits .tptir, for tpt-silicon-synth/tpt-silicon-sim/tpt-silicon-test
```

See [Getting started](getting-started.md) for a walkthrough and the
[tool reference](tool-reference/README.md) for what happens to that output next.
