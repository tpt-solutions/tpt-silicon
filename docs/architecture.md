# Architecture

This page summarizes how the workspace's crates depend on each other and hand off data.
[`AGENTS.md`](../AGENTS.md#key-dependency-chains) is the canonical, kept-up-to-date version of
this diagram — if the two ever disagree, trust `AGENTS.md`.

## Dependency chain

```
silica-parse → silica-typecheck → silica-ir → silica-verilog
                                                silica-tptir → tpt-ir → tpt-synth → tpt-sim → tpt-test
                                                                          ↓
                                                                tpt-pdk → tpt-layout → tpt-place → tpt-drc
                                                                          ↓
                                                                    tpt-plugin (Pass/PlacePass/LintRule traits, specialized optimizers)
```

- **Silica frontend** (`silica-parse` → `silica-typecheck` → `silica-ir` → `silica-verilog`)
  compiles `.silica` source to Verilog-2005. `silica-tptir` is a separate lowering path from
  `silica-ir` to the shared `tpt-ir` format.
- **`tpt-synth`** is the central hub of the Silicon side: it depends on `tpt-ir` and `tpt-plugin`,
  and feeds both `tpt-sim` (simulation) and `tpt-test` (testbench generation/coverage).
- **`tpt-pdk`** is a pure-data crate (no internal deps) consumed by `tpt-layout`, `tpt-place`,
  `tpt-drc`, and `tpt-plugin`.
- **`tpt-layout`** defines the physical layout model shared between `tpt-place`, `tpt-drc`, and
  `tpt-plugin`.
- **`tpt-place`** depends on `tpt-plugin` for extensible placement passes; **`tpt-plugin`** in
  turn depends on `tpt-ir`, `tpt-pdk`, and `tpt-layout` for its trait definitions and built-in
  passes (see [Plugin authoring](plugin-authoring.md)).
- **`tpt-ai`** is optional and feature-gated (see [AI integration](ai-integration.md)) — it sits
  outside this pipeline and isn't a dependency of any of the above.
- **`tpt-app`** (the desktop IDE) shells out to the tool binaries above rather than linking
  against them as libraries.

## Entry points

- `silica` (from `silica-cli`): `parse`, `check`, `build --backend verilog|tptir`,
  `new --template counter|fifo|uart|blank`.
- `silica build --backend tptir` produces `.tptir` bincode files consumed by `tpt-synth` /
  `tpt-sim` / `tpt-test`.
- `tpt-place` takes synthesized `.tptir` and produces a physical layout (`--layout-out` for
  GDSII).
- `tpt-drc` checks a layout against PDK design rules.

See the [tool reference](tool-reference/README.md) for each tool's own CLI.
