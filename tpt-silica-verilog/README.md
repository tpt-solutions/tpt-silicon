# tpt-silica-verilog

![CI](https://github.com/tpt-solutions/tpt-silicon/actions/workflows/ci.yml/badge.svg)

The Verilog-2005 backend for Silica: it lowers the typed IR from `tpt-silica-ir` into clean,
readable, synthesizable Verilog text.

Part of [`tpt-silicon`](https://github.com/tpt-solutions/tpt-silicon) — the "compiles to
Verilog-2005" half of the Silica frontend's two outputs.

## What it implements

- **Program emission** (`emit_program`) — emits every module of an `IrProgram` in order.
- **Module emission** (`emit_module`) — ANSI-style port headers with width ranges
  (`[7:0]`) resolved via `IrType::width` and the program's `EnumLayout`s; port directions
  are chosen correctly (`output reg` only when a clocked process drives the port and no
  continuous assign does, otherwise `output wire`); `reg`/`wire` signal declarations carry
  their init/driving expressions; submodule instances emit named port connections
  (`.clk(clk)`); processes become `always @(posedge clk)` / `negedge` blocks; assigns become
  continuous `assign` statements.
- **Statement emission** — procedural non-blocking `<=` inside processes vs blocking `=` for
  continuous assigns, `if`/`else` with `end else if` chaining, and `case` with numeric
  discriminant arms plus a `default` arm for wildcard matches.
- **Expression emission** — width-sized literals (`8'd0`, negative as `-8'd3`),
  `1'b1`/`1'b0` booleans, fully parenthesized operators, `$signed(...)` for signed casts,
  bit-select/part-select (`x[i]`, `x[hi:lo]`), concatenation (`{a, b}`), and `when`
  expressions lowered to chained ternaries.

## Installation

This is a workspace-internal crate of the `tpt-silicon` repository; depend on it by path:

```toml
[dependencies]
tpt-silica-verilog = { path = "../tpt-silica-verilog" }
```

## Usage

One call turns lowered IR into Verilog text (this is the exact pipeline the tests run):

```rust
let ir = tpt_silica_ir::lower(&checked);       // from parse + typecheck
let verilog = tpt_silica_verilog::emit_program(&ir);
std::fs::write("counter.v", verilog)?;
```

Output for the counter example (shape verified by the crate's tests):

```verilog
module Counter (
    input wire clk,
    output wire [7:0] count
);
    reg [7:0] counter = 8'd0;

    always @(posedge clk) begin
        if (rst) begin
            counter <= 8'd0;
        end else if (enable) begin
            counter <= (counter + 8'd1);
        end
    end

    assign count = counter;
endmodule
```

From the CLI, the same backend runs as `tpt-silica build --backend verilog`.

## Position in tpt-silicon

One of the two leaves of the Silica frontend. It consumes only `tpt-silica-ir`
(`IrProgram`, `EnumLayout`) and produces plain Verilog-2005 text — the artifact form users
synthesize with external tools. The other leaf, `tpt-silica-tptir`, converts the same IR into
the shared TPT IR consumed by the `tpt-silicon` tool suite.

```text
tpt-silica-ir ─▶ tpt-silica-verilog ─▶ .v text (Verilog-2005)
              └▶ tpt-silica-tptir  ─▶ tpt-silicon-ir ─▶ synth/sim/test tools
```

## Scope and limitations

- Verilog-2005 only, by design (crate doc: "Lowers Silica IR into clean, readable
  Verilog-2005") — no SystemVerilog constructs are emitted.
- The backend is a faithful text emitter over the flat IR: it performs no optimization or
  register promotion of its own; those belong to later stages (`tpt-silicon-synth`).

## Testing

`cargo test -p tpt-silica-verilog` runs 6 tests. The 3 inline tests compile Silica source
through parse → typecheck → lower and assert on the emitted text: the counter module
(directions, widths, reg init, always block, `end else if` chaining, continuous assign), a
two-module design's instance wiring, and enum `match` lowered to a `case`. The 3 integration
tests in `tests/examples.rs` compile the repo's example programs (`counter.silica`,
`uart_tx.silica`, `fifo.silica`) end-to-end.

## License

Apache-2.0 — see `LICENSE` in the repository root.
