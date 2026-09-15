# `tpt-silica-cli` (`tpt-silica`)

The main Silica frontend. Parses, type-checks, and compiles `.silica` files, and scaffolds new
projects.

## Subcommands

- `tpt-silica parse <file>` — parse a `.silica` file and print the AST (or diagnostics on failure).
- `tpt-silica check <file>` — parse and type-check, reporting diagnostics with source spans.
- `tpt-silica build <file> --backend verilog|tptir [--output <path>]` — compile to Verilog-2005
  (`.v`) or the shared TPT IR (`.tptir`, bincode). Defaults to `verilog`, and to
  `<file>.v`/`<file>.tptir` when `--output` is omitted.
- `tpt-silica new <name> --template counter|fifo|uart|blank` — scaffold a new project (see
  [Getting started](../getting-started.md)). `--template` defaults to `counter`.

## Example

```sh
silica check src/main.silica
silica build src/main.silica --backend tptir --output build/main.tptir
```

The `.tptir` output feeds `tpt-silicon-synth`, `tpt-silicon-sim`, and `tpt-silicon-test`.
