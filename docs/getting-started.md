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

This builds every crate in the workspace, including `tpt-silica-cli` (the `tpt-silica` binary) and every
`tpt-*` tool.

## Scaffold a new project

`tpt-silica new` creates a starter project — a `Silica.toml` manifest, a `src/main.silica` module, a
generated `README.md`, `.gitignore`, and an empty `tests/` directory:

```sh
cargo run -p tpt-silica-cli -- new my-project --template counter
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
cargo run -p tpt-silica-cli -- check src/main.silica
cargo run -p tpt-silica-cli -- build src/main.silica --backend verilog
```

`check` parses and type-checks the module, reporting diagnostics with source spans. `build`
compiles it to a backend:

- `--backend verilog` (default) emits Verilog-2005 (`.v`).
- `--backend tptir` emits a bincode-serialized TPT IR file (`.tptir`), consumed by `tpt-silicon-synth`,
  `tpt-silicon-sim`, and `tpt-silicon-test`. See the [tool reference](tool-reference/README.md) for what each of
  those tools does with it.

## Lint and format

Once you have Verilog output (or are working directly in Verilog/SystemVerilog), the Silicon
tools operate on it:

```sh
cargo run -p tpt-silicon-lint -- src/main.v
cargo run -p tpt-silicon-fmt -- --check src/main.v
```

See [`tool-reference/tpt-silicon-lint.md`](tool-reference/tpt-silicon-lint.md) and
[`tool-reference/tpt-silicon-fmt.md`](tool-reference/tpt-silicon-fmt.md) for details, or run either binary with
`--help`.

## Try the desktop IDE

Everything above also works from `tpt-app`, a Tauri desktop app that bundles the editor (with
live `.silica` diagnostics as you type), the full build pipeline, and a layout/DRC viewer into one
window, instead of running each tool from the CLI individually.

Prerequisites beyond the Rust toolchain: Node.js/npm (for the Vite frontend), and the Tauri CLI:

```sh
cargo install tauri-cli --version "^2"
```

Then, from the repo root:

```sh
cd tpt-silicon-app/src-tauri
cargo tauri dev
```

This launches a window titled "TPT Silicon IDE". Open a project folder (e.g. the `my-project`
directory scaffolded above) to get live diagnostics, run the full build pipeline, and view
synthesized layouts with DRC overlays. See [deployment.md](deployment.md) for building a
distributable installer instead of running in dev mode.

## Next steps

- [Language guide](language-guide.md) to learn Silica's syntax and semantics.
- [Tool reference](tool-reference/README.md) for every tool in the suite (synth, sim, test, place,
  drc, and more).
- [Deployment](deployment.md) once you're ready to install tools system-wide or build the desktop
  IDE.
