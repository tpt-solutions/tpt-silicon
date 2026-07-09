# Tool reference

Every tool below is a standalone binary in the workspace (`cargo run -p <crate> -- <args>`, or
`cargo install --path <crate>` — see [Deployment](../deployment.md)). Run any of them with
`--help` for the full, current flag list; these pages cover purpose and basic usage only.

| Tool | Purpose |
|---|---|
| [`silica-cli`](silica-cli.md) | Silica frontend: parse, check, build, and scaffold projects |
| [`tpt-parse`](tpt-parse.md) | Verilog/SystemVerilog subset parser (debug/inspection tool) |
| [`tpt-lint`](tpt-lint.md) | Lint rule engine for Verilog/SystemVerilog |
| [`tpt-fmt`](tpt-fmt.md) | Verilog/SystemVerilog formatter |
| [`tpt-doc`](tpt-doc.md) | Markdown documentation generator |
| [`tpt-synth`](tpt-synth.md) | RTL → netlist synthesis |
| [`tpt-sim`](tpt-sim.md) | Event-driven cycle simulator |
| [`tpt-test`](tpt-test.md) | Testbench generation + toggle coverage |
| [`tpt-place`](tpt-place.md) | Placement & routing |
| [`tpt-drc`](tpt-drc.md) | Design rule checker |

For how these tools' inputs/outputs chain together, see [Architecture](../architecture.md).
