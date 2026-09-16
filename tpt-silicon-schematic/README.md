# tpt-silicon-schematic

![CI](https://github.com/tpt-solutions/tpt-silicon/actions/workflows/ci.yml/badge.svg)

Schematic capture for TPT Silicon: a graph of `Component`s connected by `Net`s organised into
hierarchical `Sheet`s, a vector symbol library, git-friendly declarative JSON round-trip, and
netlist export into a TPT IR `Program` so a schematic composes with the rest of the toolchain.

## What it implements

- **Hierarchical schematic model** (`sheet` module) — `Sheet::root` / `Sheet::child` with
  `Component`s (placed symbol instances with reference designators and `PinBinding`s, where
  `None` means unconnected), named `Net`s with editor waypoints, `SubSheetInstance`s for
  reusable sub-schematic pages, and `HierPort`s mapping sheet-local nets to sub-sheet pins
  (`PortDirection`: input/output/bidirectional) for cross-sheet connectivity.
- **Symbol library** (`library` module) — `Library::insert` assigns `SymbolId`s; a `Symbol` is a
  name, a `SymbolPin` list, and a vector shape built from a small serialisable `PathCommand`
  enum (`MoveTo`, `LineTo`, `Rectangle`, `Circle`, `Text`). Reusable sub-sheets are stored in the
  library too (`insert_sub_sheet`). The `symbol` module re-exports these under stable names.
- **Flattening** (`Schematic::flatten`) — collapses the hierarchy into one `Flattened` graph of
  `FlatComponent` / `FlatNet` / `FlatPin`, preserving hierarchy in `/`-separated names so a
  sub-instance named `U1` on a child sheet stays unambiguous.
- **TPT IR export** (`netlist` module, `Schematic::to_program`) — each net becomes a `Signal`,
  each component an `IrNode::Instance` with `(port_name, NetRef::Net(..))` connections; the
  instance's module is the symbol name verbatim, left for synthesis to resolve to a
  `tpt-silicon-pdk` cell or a behavioural sub-module.
- **Declarative JSON round-trip** (`declarative` module) — `load_from_path` / `save_to_path`
  read and write a single `.tpt-schematic.json` whose format is exactly `Schematic`'s serde
  representation, so a design can live in git, be diffed in a PR, and feed `tpt drc` in CI.

## Installation

Workspace-internal crate — depend on it by path:

```toml
[dependencies]
tpt-silicon-schematic = { path = "../tpt-silicon-schematic" }
```

## Usage

```rust
use tpt_silicon_schematic::{Schematic, Symbol};
use tpt_silicon_schematic::sheet::{Component, Net};

let mut sch = Schematic::new("demo");

let mut res = Symbol::new("R");
res.add_pin("1").add_pin("2");
let sym_id = sch.library.insert(res);

sch.root_sheet_mut().add_component(Component {
    reference: "R1".into(),
    value: "10k".into(),
    symbol: sym_id,
    position: (0.0, 0.0),
    rotation_deg: 0.0,
    pins: vec![],
});
sch.root_sheet_mut().add_net(Net { name: "VCC".into(), waypoints: vec![] });

let power = sch.add_sheet("power");

let program = sch.to_program(); // TPT IR: nets -> Signals, components -> Instances
let _ = sch.sheet(power);       // hierarchical sheets travel with the document
```

## Position in tpt-silicon

```text
tpt-silicon-schematic ──Schematic::to_program()──▶ tpt-silicon-ir Program
                                                        │
                                                        ▼
                              tpt-silicon-synth → tpt-silicon-sim → tpt-silicon-drc …
```

It is RFC-001 crate A (Phase 8.2): the entry point into the silicon toolchain from the
board/schematic side. The editor UI and I/O live in `tpt-silicon-app`; this crate is the data
model only. The same declarative JSON file also feeds `tpt drc` directly (Phase 8.6
"git-native declarative PCBs").

## Scope and limitations

- Data model only, by design — "there's no I/O or editor UI here (those live in
  `tpt-silicon-app`)" (`lib.rs`). The vector shape grammar is intentionally a small `PathCommand`
  subset, not the full SVG path language.
- Netlist export names each instance's module after its symbol verbatim; resolving that name to
  a concrete PDK cell or behavioural sub-module is the synthesis pass's job (`netlist.rs`).

## Testing

`cargo test -p tpt-silicon-schematic` (9 `#[test]` functions) covers sheet root/child creation,
flattening of local components across the hierarchy, library id assignment and symbol
pins/shape construction, empty and single-component netlist export (instance module name and
pin connections), and the declarative JSON save/load round-trip.

## License

Apache-2.0 — see `LICENSE` in the repository root.
