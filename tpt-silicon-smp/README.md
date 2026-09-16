# tpt-silicon-smp

![CI](https://github.com/tpt-solutions/tpt-silicon/actions/workflows/ci.yml/badge.svg)

Semantic Manufacturing Payload (RFC-001 §4 Track 1): a JSON document uploaded to a fab alongside
the Gerbers that describes *why* a board is built the way it is — which nets are high-speed and
their impedance/skew constraints, which polygons are thermal reliefs, which rules the design
must satisfy — plus fab API clients (PcbWay, JLCPCB) for live capability snapshots and upload.

## What it implements

- **SMP schema** (`schema` module) — `Smp` / `SmpPayload`: a deliberately flat JSON document
  with three sections (`semantic_netlist`, `parametric_rules`, optional `proofs`), kept
  JSON (no FlatBuffers/Protobuf IDL) so it stays human-diffable and version-tolerant.
  `SemanticNetlist` carries `ComponentIntent`s (placement, `ThermalIntent`), `NetIntent`s
  (`NetClass`: power/ground/signal/high-speed/differential/clock, with named rule references)
  and `FabricLinkEntry` — a flattened, fab-parseable re-export of the TPT IR `FabricLink` with
  its `FabricConstraintsEntry`, so a fab never needs the TPT IR crate.
- **Parametric rules** (`rules` module) — `ParametricRule` with a `RuleKind`
  (min trace width/clearance/annular ring, thermal relief, impedance target, differential pair,
  edge copper), `Severity`, and typed `RuleValue` params (`Float`/`Int`/`Str`/`Bool`). The same
  rules the designer wrote are what the fab's CAM tool reads, so locally-passing DRC is what the
  fab accepts.
- **`SmpExporter`** (`exporter` module) — extracts semantic intent from a
  `tpt_silicon_ir::Program`: every `FabricLink` becomes a `FabricLinkEntry`, auto-emits a
  `DifferentialPair` rule plus `Differential` net intents for the P/N nets;
  `SmpExporter::from_program` uses the top module's name as the design name.
- **Fab API clients** (`fab` module) — `FabApiClient` trait (`name`, `capabilities`,
  `upload`) with `PcbWayClient` and `JlcPcbClient` over `ureq` (synchronous, no async).
  `FabCapability` is the live snapshot (min trace width/drill/annular ring, impedance options,
  max layers) that the shift-left DRC pipeline polls so fab rules run locally while routing.

## Installation

Workspace-internal crate — depend on it by path:

```toml
[dependencies]
tpt-silicon-smp = { path = "../tpt-silicon-smp" }
```

## Usage

```rust
use tpt_silicon_ir::{FabricConstraints, FabricLink, LogicalType, Module, Program, ProtocolType};
use tpt_silicon_smp::{FabCapability, JlcPcbClient, SmpExporter};
use tpt_silicon_smp::fab::FabApiClient;

let mut m = Module::new("Top");
m.fabric.push(FabricLink {
    id: "L0".into(),
    source_pin: "U1.A".into(),
    target_pin: "U2.A".into(),
    protocol: ProtocolType::PcieGen5,
    logical: LogicalType::ZeroCopyDma,
    constraints: FabricConstraints::pcie_gen5(),
    diff_p_net: Some("P".into()),
});
let program = Program { modules: vec![m], top: Some("Top".into()) };

let smp = SmpExporter::from_program(&program);
println!("{}", serde_json::to_string_pretty(&smp)?); // upload next to the Gerber zip

let client = JlcPcbClient::new("dummy");
let caps: FabCapability = client.capabilities()?; // live fab CAM rules for shift-left DRC
```

## Position in tpt-silicon

```text
tpt-silicon-ir (FabricLink, IR v2) ─────▶ SmpExporter ─▶ Smp JSON ─▶ fab API / CAM pre-validation
tpt-silicon-cam (fab.zip of Gerbers) ────────┘              │
tpt-silicon-layout (PcbDesign) ──────────────┘              ▼
                                     FabCapability snapshot ─▶ shift-left DRC + tpt-app UI
```

It is RFC-001 Phase 4 (TODO Phase 8.5): the protocol-aware counterpart to `tpt-silicon-cam`'s
geometric export — Gerbers say *what*, the SMP says *why*.

## Scope and limitations

- The formal-proof manifest (RFC-001 §4 Track 2 / §7, `tpt-telos`) is intentionally omitted;
  the schema carries `proofs: Option<ProofsRef>` as a placeholder so a future version can drop
  it in without breaking the on-disk format (`lib.rs`, `schema.rs`).
- `upload` on both clients is stubbed — real order placement needs a fab account + API key to
  test end-to-end (`fab.rs`); `capabilities()` returns static snapshots.
- Thermal-relief polygon tracing (per-pad spoke count/width) is deferred to the fab-integration
  milestone per the comment in `exporter.rs`.

## Testing

`cargo test -p tpt-silicon-smp` (6 `#[test]` functions) covers the SMP and rule JSON
round-trips, empty-program export, a PCIe Gen5 `FabricLink` producing exactly one
`DifferentialPair` rule plus fabric-link entries, and the PcbWay/JLCPCB capability snapshots.

## License

Apache-2.0 — see `LICENSE` in the repository root.
