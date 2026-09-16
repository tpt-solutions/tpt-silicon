# tpt-silicon-wave

![CI](https://github.com/tpt-solutions/tpt-silicon/actions/workflows/ci.yml/badge.svg)

The waveform viewer crate — a deliberate placeholder. Per `spec.txt` §4.4 it is planned as a
Tauri + React + WebGPU desktop app, but no implementation exists yet; `src/lib.rs` carries the
design note.

## What it implements

Nothing yet — the crate is empty by design. The `lib.rs` doc comment records the plan:

- **Target shape**: a Tauri + React + WebGPU desktop app with real-time streaming from
  `tpt-silicon-sim`, protocol decoders, and GPU-accelerated rendering of multi-GB waveforms.
- **Planned structure once scaffolded**: a `src-tauri/` Rust backend (a thin wrapper streaming
  `tpt-silicon-sim` output over IPC) plus a `ui/` React+WebGPU frontend, with this crate
  becoming the backend's library crate.
- **What exists for it to consume already**: `tpt_silicon_sim`'s `VcdWriter` (whose VCD files
  the viewer can load directly) and `tpt-silicon-ir` as the shared netlist/signal-naming
  format.

## Installation

A workspace-internal crate of [`tpt-silicon`](https://github.com/tpt-solutions/tpt-silicon) —
not published standalone, and currently not useful as a dependency. For reference:

```toml
[dependencies]
tpt-silicon-wave = { path = "../tpt-silicon-wave" }
```

## Usage

There is no API or binary to use. If you need waveforms today, produce a trace with the
simulator CLI and open it in any VCD-capable viewer:

```console
$ tpt-silicon-sim design.synth.tptir -n 100 --vcd design.vcd
simulated 100 cycles, wrote design.vcd
```

## Position in tpt-silicon

A future consumer at the end of the simulation chain: it will stream from `tpt-silicon-sim`
(read its VCD output) and use `tpt-silicon-ir` for netlist/signal naming. Nothing in the
workspace depends on it.

```text
tpt-silicon-synth ─▶ tpt-silicon-sim ─▶ VCD traces ─▶ tpt-silicon-wave (planned)
```

## Scope and limitations

- The entire viewer is deferred: the crate doc states the Tauri/WebGPU frontend is a separate
  toolchain (Node/Tauri/WebGPU) from the Rust CLI crates, deliberately scoped out of the
  Phase 3 CLI/engine work and left as a placeholder for a dedicated follow-up session.

## Testing

`cargo test -p tpt-silicon-wave` compiles the (comment-only) crate and runs no tests — there
is no code to test.

## License

Apache-2.0 — see `LICENSE` in the repository root.
