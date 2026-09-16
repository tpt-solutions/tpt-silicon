# tpt-silicon-dft

![CI](https://github.com/tpt-solutions/tpt-silicon/actions/workflows/ci.yml/badge.svg)

Design-for-test insertion and scan pattern generation over `tpt-silicon-ir`: mux-D scan chains on
an elaborated netlist, good-machine expected responses computed by `tpt-silicon-sim`, and a JSON
handoff file that `tpt-ate-test` consumes as its test-program input.

Part of [`tpt-silicon`](https://github.com/tpt-solutions/tpt-silicon). This is the
design-time half of test insertion — RFC-003 Phase 2's cross-repo blocker, the
counterpart to `tpt-ate-test`'s operational execution: `tpt-silicon` decides what to test
and produces the patterns; `tpt-ate` runs them against real equipment.

## What it implements

- **Scan insertion** (`insert_scan`) — every `Register` in the top module's elaborated
  netlist becomes a mux-D scan cell: a 2:1 mux (`scan_enable`) in front of each flop,
  chained `scan_in → … → scan_out`, one chain per (clock, edge) domain. Registers with
  enables get a hold mux preserving bitwise enable semantics; resets are carried per bit.
  Vector registers are bit-blasted into single-bit scan flops with a `Buf` gate
  re-combining them into the original wide net, so downstream full-width and sliced
  references keep working unchanged. After `tpt-silicon-synth::tech_map`, the scan muxes map to
  sky130 `mux2` cells in front of each `dfxtp_1` — a standard mux-D scan topology.
- **Pattern generation** (`generate_patterns`) — good-machine scan patterns: shift a
  stimulus through the chain, capture one functional cycle with primary inputs applied,
  and record the captured response (computed by running `tpt-silicon-sim` on the scan netlist).
  Deterministic vectors (all zeros, all ones, walking ones/zeros through the chain with
  the PI pattern following the same walk) plus seeded pseudo-random fills, rounded out by
  a shift-only chain-flush pattern for on-tester chain integrity checks. X bits in
  responses are reported explicitly rather than silently coerced.
- **Handoff export** (`generate_handoff`) — a `ScanHandoff` JSON envelope: chain summary
  (clock, ports, cell order), the `AteTestProgram` mirroring `tpt-ate-test`'s input type
  **field-for-field**, and the full replayable vectors (stimulus, PI, expected response).
  A milestone test pins the contract by deserializing through a verbatim copy of the
  consumer's type.

## Installation

```toml
[dependencies]
tpt-silicon-dft = "0.1"
```

## Usage

```rust
use tpt_dft::{generate_handoff, generate_patterns, insert_scan, GenerateOptions};

// An elaborated program: run tpt_silicon_synth::elaborate (and optimize) first —
// scan insertion expects the flat structural netlist.
let elaborated = tpt_silicon_synth::elaborate(&program);

let insertion = tpt_dft::insert_scan(&elaborated)?;
for chain in &insertion.chains {
    println!("{} -> {} ({} cells on {})", chain.scan_in, chain.scan_out,
             chain.cells.len(), chain.clock);
}

let patterns = generate_patterns(&insertion, GenerateOptions { seed: 0x5EED, random_vectors: 32 })?;
let handoff = generate_handoff(&insertion, &patterns, "LOT-2026-091", "CHIPLET-A1", "W01");
let json = tpt_dft::to_json_pretty(&handoff)?; // the file that moves to tpt-ate

// The DFT-inserted netlist itself (bincode, consumable by tpt-silicon-synth/tpt-silicon-sim):
let bytes = tpt_silicon_ir::to_bytes(&insertion.program)?;
```

CLI:

```console
$ tpt-silicon-dft insert design.tptir                    # writes design.dft.tptir
chain scan_in -> scan_out (clock clk, 8 cells)

$ tpt-silicon-dft generate design.tptir --lot-id LOT-2026-091 --part-type CHIPLET-A1
generated 50 capture vectors + flush (24 cycles) for 8 cells
wrote design.scan.json
```

End-to-end from Silica source, the same pipeline the tests run:
`tpt_silica_parse → tpt_silica_typecheck → tpt_silica_ir → tpt_silica_tptir → tpt_silicon_synth::elaborate →
tpt_dft::insert_scan → generate_patterns → (optionally tpt_silicon_synth::tech_map for the
sky130-mapped netlist)`.

## Position in tpt-silicon

```text
silica source ─▶ tpt-silicon-ir ─▶ tpt-silicon-synth (elaborate, optimize)
                               │
                               ▼
                            tpt-silicon-dft ──▶ DFT netlist (.tptir)          ─▶ tpt-silicon-synth::tech_map (sky130)
                               └────▶ ScanHandoff JSON (patterns +    ─▶ tpt-ate-test execution
                                        test program, cross-repo)
```

## Scope and limitations

- Pattern generation requires a single rising-edge clock domain and a flat netlist — the
  same scope as `tpt-silicon-sim` (no `Instance` black boxes). Insertion itself handles multiple
  domains (one chain each); generation refuses with `MultipleClockDomains`.
- Good-machine responses only: fault dropping, ATPG for targeted stuck-at faults
  (PODEM/D-algorithm), and on-chip compression are future work. The vector set
  (walking + seeded random with known responses) is a legitimate scan first cut, not
  coverage-closed ATPG.
- Insert scan *before* `tech_map`; the mapper turns the scan muxes into `mux2` cells and
  (enable/reset-free) scan flops into `dfxtp_1`.

## Testing

`cargo test -p tpt-silicon-dft` — chain construction and port wiring, no-register and
multi-domain error paths, golden capture responses on `examples/counter.silica`
(all-zeros holds, reset-dominant capture), functional transparency (the scan mux doesn't
disturb counting) and shift-order verification through `tpt-silicon-sim`, fifo vector-register
bit-blasting with Buf recombination, the sky130 tech-map milestone, and the cross-repo
handoff contract through the consumer-side mirror type.

## License

Apache-2.0 — see `LICENSE` in the repository root.
