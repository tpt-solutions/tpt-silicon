# Architecture

This page summarizes how the workspace's crates depend on each other and hand off data.
[`AGENTS.md`](../AGENTS.md#key-dependency-chains) is the canonical, kept-up-to-date version of
this diagram — if the two ever disagree, trust `AGENTS.md`.

## Dependency chain

```
tpt-silica-parse → tpt-silica-typecheck → tpt-silica-ir → tpt-silica-verilog
                                                tpt-silica-tptir → tpt-silicon-ir → tpt-silicon-synth → tpt-silicon-sim → tpt-silicon-test
                                                                          ↓
                                                                tpt-silicon-pdk → tpt-silicon-layout → tpt-silicon-place → tpt-silicon-drc
                                                                          ↓
                                                                    tpt-silicon-plugin (Pass/PlacePass/LintRule traits, specialized optimizers)
```

- **Silica frontend** (`tpt-silica-parse` → `tpt-silica-typecheck` → `tpt-silica-ir` → `tpt-silica-verilog`)
  compiles `.silica` source to Verilog-2005. `tpt-silica-tptir` is a separate lowering path from
  `tpt-silica-ir` to the shared `tpt-silicon-ir` format.
- **`tpt-silicon-synth`** is the central hub of the Silicon side: it depends on `tpt-silicon-ir` and `tpt-silicon-plugin`,
  and feeds both `tpt-silicon-sim` (simulation) and `tpt-silicon-test` (testbench generation/coverage).
- **`tpt-silicon-pdk`** is a pure-data crate (no internal deps) consumed by `tpt-silicon-layout`, `tpt-silicon-place`,
  `tpt-silicon-drc`, and `tpt-silicon-plugin`.
- **`tpt-silicon-layout`** defines the physical layout model shared between `tpt-silicon-place`, `tpt-silicon-drc`, and
  `tpt-silicon-plugin`.
- **`tpt-silicon-place`** depends on `tpt-silicon-plugin` for extensible placement passes; **`tpt-silicon-plugin`** in
  turn depends on `tpt-silicon-ir`, `tpt-silicon-pdk`, and `tpt-silicon-layout` for its trait definitions and built-in
  passes (see [Plugin authoring](plugin-authoring.md)).
- **`tpt-silicon-ai`** is optional and feature-gated (see [AI integration](ai-integration.md)) — it sits
  outside this pipeline and isn't a dependency of any of the above.
- **`tpt-app`** (the desktop IDE) shells out to the tool binaries above rather than linking
  against them as libraries.

## Entry points

- `tpt-silica` (from `tpt-silica-cli`): `parse`, `check`, `build --backend verilog|tptir`,
  `new --template counter|fifo|uart|blank`.
- `tpt-silica build --backend tptir` produces `.tptir` bincode files consumed by `tpt-silicon-synth` /
  `tpt-silicon-sim` / `tpt-silicon-test`.
- `tpt-silicon-place` takes synthesized `.tptir` and produces a physical layout (`--layout-out` for
  GDSII).
- `tpt-silicon-drc` checks a layout against PDK design rules.

See the [tool reference](tool-reference/README.md) for each tool's own CLI.
