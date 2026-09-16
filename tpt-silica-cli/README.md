# tpt-silica-cli

![CI](https://github.com/tpt-solutions/tpt-silicon/actions/workflows/ci.yml/badge.svg)

The unified command-line front end for the Silica HDL, shipping the `tpt-silica` binary
(presented by clap as "The TPT Silica compiler"). It drives the whole frontend — parse,
check, build to Verilog-2005 or TPT IR — plus project scaffolding.

Part of [`tpt-silicon`](https://github.com/tpt-solutions/tpt-silicon); per AGENTS.md this is
the main entry point of the Silica frontend.

## What it implements

- **`parse`** — parses a `.silica` file and reports syntax errors via rendered diagnostics;
  on success dumps the AST.
- **`check`** — parse plus `tpt-silica-typecheck`'s semantic checks (widths, single-writer,
  match exhaustiveness), printing every diagnostic with source context, `ok: <file>` on
  success.
- **`build`** — the full pipeline (parse → typecheck → `tpt_silica_ir::lower`) with two
  backends selected by `--backend`: `verilog` (default; writes `<file>.v` via
  `tpt_silica_verilog::emit_program`) and `tptir` (bridges via `tpt_silica_tptir`, serializes
  with `tpt_silicon_ir::to_bytes`, writes `<file>.tptir` — the input format of
  `tpt-silicon-synth`/`sim`/`test`). `-o/--output` overrides the output path.
- **`new`** — scaffolds a project directory from a `--template` (`counter`, `fifo`, `uart`,
  or `blank` — the first three are the repo's `examples/*.silica` files embedded via
  `include_str!`): a `Silica.toml` manifest, `src/main.silica`, `README.md`, `.gitignore`,
  and a `tests/` stub.
- **`Silica.toml` manifest** (`manifest`) — parses `[package]`, `[build]` (defaults:
  target `skywater-130nm`, optimization `area`), `[dependencies]`/`[dev-dependencies]`;
  `build` announces name/version/target/optimization when a manifest sits next to the source.

## Installation

This is a workspace-internal crate of the `tpt-silicon` repository; depend on it by path
(it is a binary crate, so typically you just build the workspace):

```toml
[dependencies]
tpt-silica-cli = { path = "../tpt-silica-cli" }
```

## Usage

Console usage derived from the clap definitions:

```console
$ tpt-silica check src/main.silica
ok: src/main.silica

$ tpt-silica build src/main.silica --backend verilog
wrote src/main.v

$ tpt-silica build src/main.silica --backend tptir -o out/design.tptir
wrote out/design.tptir

$ tpt-silica new my_chip --template fifo
Created project `my_chip`
  my_chip/Silica.toml
  ...
```

## Position in tpt-silicon

The driver of the Silica frontend: it is the only crate that wires all five stages together
and the way humans produce both artifact formats consumed downstream.

```text
tpt-silica parse ─▶ tpt-silica-typecheck ─▶ tpt-silica-ir ─┬▶ tpt-silica-verilog ─▶ .v
                  (tpt-silica-cli check/build)             └▶ tpt-silica-tptir ─▶ .tptir
                                                                └▶ tpt-silicon-synth/sim/test
```

## Scope and limitations

- `Silica.toml` dependency **resolution** (fetching git/registry sources, lock files) is out
  of scope — documented in `manifest`'s module docs as deferred to the future `tpt` package
  manager (see the Backlog in `TODO.md`); today the manifest is only parsed so `build` can
  read `[package]`/`[build]` settings and the on-disk format is stable.
- `build` accepts a single source file per invocation; the workspace multi-file project
  model belongs to the planned package manager.

## Testing

`cargo test -p tpt-silica-cli` runs 4 inline tests: every scaffold template produces Silica
source that parses cleanly, unknown templates are rejected, manifests from the spec parse
(including git/rev dependency specs), and `[build]` defaults apply when the section is
absent.

## License

Apache-2.0 — see `LICENSE` in the repository root.
