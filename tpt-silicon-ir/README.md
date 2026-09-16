# tpt-silicon-ir

![CI](https://github.com/tpt-solutions/tpt-silicon/actions/workflows/ci.yml/badge.svg)

TPT IR — the shared intermediate representation every `tpt-silicon` tool reads and writes:
`tpt-silicon-synth` lowers to it, `tpt-silicon-sim` evaluates it, `tpt-silicon-place` and
`tpt-silicon-drc` consume it, and `tpt-silicon-dft` transforms it. See `spec.txt` §3.

## What it implements

- **Two-layer module bodies** — a [`Module`] mixes behavioral nodes (`Assign`/`Always`
  over `Expr` trees, what the Silica frontend emits) with structural primitives
  (`Gate`/`Arith`/`Compare`/`Mux`/`Register`/`Memory` over `NetRef`s, what elaboration
  lowers to). Tools evaluate whichever layer is present.
- **Fabric links** (`fabric`) — `FabricLink` with `ProtocolType`/`LogicalType` and
  `FabricConstraints` (`max_skew_ps`, `target_impedance_ohms`, `min_bandwidth_gbps`) for
  protocol-aware routing and die-to-die co-design (RFC-001).
- **Versioned serialization** — `to_bytes`/`from_bytes` prefix bincode payloads with
  `IR_VERSION` so incompatible formats are detected before deserializing.
- **Incremental reprocessing** — `Module::content_hash()`: a deterministic FNV-1a hash of
  everything that affects meaning (ports, signals, body), excluding metadata, so synth
  and sim can skip unchanged modules.
- **Net arena** — signals live in a per-module arena indexed by `NetId`; `NetRef` covers
  nets, constants, slices, and concatenations.

## Installation

```toml
[dependencies]
tpt-silicon-ir = { path = "../tpt-silicon-ir" }
```

## Usage

```rust
use tpt_silicon_ir::{Edge, IrNode, Module, NetRef, Program, Register, Signal, SignalKind, Ty};

let mut m = Module::new("Dff");
// signals are an arena; ports reference nets by index
let q = m.signals.len() as u32;
m.signals.push(Signal { name: "q".into(), kind: SignalKind::Reg, ty: Ty::bit(), init: None });
m.body.push(IrNode::Register(Register {
    output: q,
    data: NetRef::Net(0),
    clock: 1,
    edge: Edge::Rising,
    enable: None,
    reset: None,
    init: None,
}));
let program = Program { modules: vec![m], top: Some("Dff".into()) };

// versioned round-trip through bincode
let bytes = tpt_silicon_ir::to_bytes(&program)?;
let back = tpt_silicon_ir::from_bytes(&bytes)?;
assert_eq!(program, back);
```

## Position in tpt-silicon

```text
tpt-silica-tptir ──▶ tpt-silicon-ir ──▶ tpt-silicon-synth ──▶ tpt-silicon-sim / -test
                          │
                          └────────▶ tpt-silicon-place / -drc / -dft
```

## Scope and limitations

- Word-level `Gate`/`Arith`/`Mux` nodes are bitwise, not bit-blasted — per-bit expansion
  happens in `tpt-silicon-synth`'s technology mapping.
- `Memory` models multi-port memories structurally; simulation of memory nodes is
  deferred in `tpt-silicon-sim`.

## Testing

`cargo test -p tpt-silicon-ir` — bincode round-trips with the version tag (and rejection
of mismatched versions), and content-hash stability (metadata changes ignored, body
changes detected).

## License

Apache-2.0 — see `LICENSE` in the repository root.

[`Module`]: https://docs.rs/tpt-silicon-ir/latest/tpt_silicon_ir/module/struct.Module.html
