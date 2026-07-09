# Getting started

## Prerequisites

- A stable Rust toolchain (install via [rustup](https://rustup.rs/)).
- Git.

## Build the workspace

```sh
git clone https://github.com/tpt-solutions/tpt-silicon.git
cd tpt-silicon
cargo build --workspace
```

This builds every crate in the workspace, including `silica-cli` (the `silica` binary) and every
`tpt-*` tool.

## Scaffold a new project

`silica new` creates a starter project — a `Silica.toml` manifest, a `src/main.silica` module, a
generated `README.md`, `.gitignore`, and an empty `tests/` directory:

```sh
cargo run -p silica-cli -- new my-project --template counter
cd my-project
```

Four templates are available (`--template` defaults to `counter`):

| Template | What it scaffolds |
|---|---|
| `counter` | An up-counter with synchronous reset and enable |
| `fifo` | A 2-entry FIFO buffer |
| `uart` | A UART transmitter state machine |
| `blank` | An empty `module Main() { }` skeleton |

## Check and build your project

```sh
cargo run -p silica-cli -- check src/main.silica
cargo run -p silica-cli -- build src/main.silica --backend verilog
```

`check` parses and type-checks the module, reporting diagnostics with source spans. `build`
compiles it to a backend:

- `--backend verilog` (default) emits Verilog-2005 (`.v`).
- `--backend tptir` emits a bincode-serialized TPT IR file (`.tptir`), consumed by `tpt-synth`,
  `tpt-sim`, and `tpt-test`. See the [tool reference](tool-reference/README.md) for what each of
  those tools does with it.

## Lint and format

Once you have Verilog output (or are working directly in Verilog/SystemVerilog), the Silicon
tools operate on it:

```sh
cargo run -p tpt-lint -- src/main.v
cargo run -p tpt-fmt -- --check src/main.v
```

See [`tool-reference/tpt-lint.md`](tool-reference/tpt-lint.md) and
[`tool-reference/tpt-fmt.md`](tool-reference/tpt-fmt.md) for details, or run either binary with
`--help`.

## Next steps

- [Language guide](language-guide.md) to learn Silica's syntax and semantics.
- [Tool reference](tool-reference/README.md) for every tool in the suite (synth, sim, test, place,
  drc, and more).
- [Deployment](deployment.md) once you're ready to install tools system-wide or build the desktop
  IDE.
