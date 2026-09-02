# Tool reference

Every tool below is a standalone binary in the workspace (`cargo run -p <crate> -- <args>`, or
`cargo install --path <crate>` — see [Deployment](../deployment.md)). Run any of them with
`--help` for the full, current flag list; these pages cover purpose and basic usage only.

| Tool | Purpose |
|---|---|
| [`tpt-silica-cli`](tpt-silica-cli.md) | Silica frontend: parse, check, build, and scaffold projects |
| [`tpt-silicon-parse`](tpt-silicon-parse.md) | Verilog/SystemVerilog subset parser (debug/inspection tool) |
| [`tpt-silicon-lint`](tpt-silicon-lint.md) | Lint rule engine for Verilog/SystemVerilog |
| [`tpt-silicon-fmt`](tpt-silicon-fmt.md) | Verilog/SystemVerilog formatter |
| [`tpt-silicon-doc`](tpt-silicon-doc.md) | Markdown documentation generator |
| [`tpt-silicon-synth`](tpt-silicon-synth.md) | RTL → netlist synthesis |
| [`tpt-silicon-sim`](tpt-silicon-sim.md) | Event-driven cycle simulator |
| [`tpt-silicon-test`](tpt-silicon-test.md) | Testbench generation + toggle coverage |
| [`tpt-silicon-place`](tpt-silicon-place.md) | Placement & routing |
| [`tpt-silicon-drc`](tpt-silicon-drc.md) | Design rule checker |

For how these tools' inputs/outputs chain together, see [Architecture](../architecture.md).
