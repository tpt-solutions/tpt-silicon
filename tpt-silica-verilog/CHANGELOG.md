# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this
project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-09-17

### Added

- `emit_program`/`emit_module` producing Verilog-2005 text from the Silica IR.
- ANSI-style module headers with width ranges from `IrType::width` and enum layouts, and
  correct port directions (`output reg` for process-driven ports, `output wire` otherwise).
- `reg`/`wire` signal declarations with init/driving expressions, submodule instances with
  named port connections, and continuous `assign` statements.
- Clocked `always @(posedge/negedge)` process emission with non-blocking assignments,
  `if`/`else if`/`else` chaining, and `case` with default arms for enum `match`.
- Expression emission: width-sized literals, `$signed` casts, bit/part selects,
  concatenation, and `when` expressions as chained ternaries.
- Integration test compiling the repo's example programs (Counter, UartTx, Fifo)
  end-to-end to Verilog.

[0.1.0]: https://github.com/tpt-solutions/tpt-silicon/releases/tag/tpt-silica-verilog-v0.1.0
