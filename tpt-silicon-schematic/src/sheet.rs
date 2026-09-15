//! Sheets — the hierarchical page of a schematic.
//!
//! A sheet contains a list of [`Component`]s (placed symbol instances) and
//! [`Net`]s (named wires). Each sheet can also contain sub-sheet instances
//! which contribute their own components to the flattened netlist.

use serde::{Deserialize, Serialize};

use crate::library::Library;
use crate::{ComponentId, FlatComponent, FlatNet, FlatPin, Flattened, NetId, SheetId, SymbolId};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Sheet {
    pub id: SheetId,
    pub name: String,
    pub components: Vec<Component>,
    pub nets: Vec<Net>,
    /// Sub-sheets instantiated from this sheet (hierarchical designs).
    pub sub_sheets: Vec<SubSheetInstance>,
    /// Sheet-local net → sub-sheet-pin port mapping for cross-sheet connectivity.
    pub ports: Vec<HierPort>,
}

impl Sheet {
    pub fn root() -> Self {
        Self {
            id: SheetId(0),
            name: "Root".into(),
            components: Vec::new(),
            nets: Vec::new(),
            sub_sheets: Vec::new(),
            ports: Vec::new(),
        }
    }

    pub fn child(name: impl Into<String>, id: SheetId) -> Self {
        Self {
            id,
            name: name.into(),
            components: Vec::new(),
            nets: Vec::new(),
            sub_sheets: Vec::new(),
            ports: Vec::new(),
        }
    }

    pub fn add_component(&mut self, comp: Component) -> ComponentId {
        let local = self.components.len() as u32;
        let id = ComponentId(local);
        self.components.push(comp);
        id
    }

    pub fn add_net(&mut self, net: Net) -> NetId {
        let local = self.nets.len() as u32;
        let id = NetId(local);
        self.nets.push(net);
        id
    }

    pub(crate) fn flatten_into(&self, lib: &Library, prefix: &str, out: &mut Flattened) {
        let path = join_path(prefix, &self.name);
        for c in &self.components {
            let sym = lib.get(c.symbol);
            let symbol_name = sym.map(|s| s.name.clone()).unwrap_or_default();
            out.add_component(FlatComponent {
                full_path: join_path(&path, &c.reference),
                symbol: symbol_name,
                value: c.value.clone(),
            });
        }
        for n in &self.nets {
            out.add_net(FlatNet { name: join_path(&path, &n.name) });
        }
        let local_to_flat_net: std::collections::HashMap<NetId, NetId> = self
            .nets
            .iter()
            .enumerate()
            .map(|(i, _)| {
                (NetId(i as u32), NetId(out.nets.len() as u32 - self.nets.len() as u32 + i as u32))
            })
            .collect();
        for c in &self.components {
            let comp_id = ComponentId(
                out.components.len() as u32 - self.components.len() as u32
                    + self.components.iter().position(|x| std::ptr::eq(x, c)).unwrap() as u32,
            );
            for pin in &c.pins {
                if let Some(net) = pin.net {
                    if let Some(&flat_net) = local_to_flat_net.get(&net) {
                        out.add_pin(FlatPin {
                            component: comp_id,
                            net: flat_net,
                            pin_name: pin.pin_name.clone(),
                        });
                    }
                }
            }
        }
        for sub in &self.sub_sheets {
            if let Some(child) = lib.sub_sheet(sub.symbol) {
                // Recurse: the sub-sheet's Sheet lives in the library, not the parent.
                child.flatten_into(lib, &path, out);
            }
        }
    }
}

fn join_path(prefix: &str, name: &str) -> String {
    if prefix.is_empty() {
        name.to_string()
    } else {
        format!("{prefix}/{name}")
    }
}

/// A placed symbol instance on a sheet.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Component {
    /// Reference designator (`R1`, `U7`, etc.).
    pub reference: String,
    pub value: String,
    pub symbol: SymbolId,
    pub position: (f64, f64),
    pub rotation_deg: f64,
    pub pins: Vec<PinBinding>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PinBinding {
    pub pin_name: String,
    /// `None` means the pin is unconnected (no-net).
    pub net: Option<NetId>,
}

/// A named wire / net on a sheet.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Net {
    pub name: String,
    /// Visual routing points (for the editor).
    pub waypoints: Vec<(f64, f64)>,
}

/// A sub-sheet instance — an instantiation of a reusable sub-schematic page.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SubSheetInstance {
    pub reference: String,
    pub symbol: SymbolId,
}

/// A hierarchical port — maps a sheet-local net to an external pin on the
/// sub-sheet's symbol. Lets a child sheet's internal nets show up as named
/// pins on the parent sheet.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HierPort {
    pub name: String,
    pub net: NetId,
    pub direction: PortDirection,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PortDirection {
    Input,
    Output,
    Bidirectional,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::symbol::Symbol;

    #[test]
    fn sheet_root_and_child() {
        let r = Sheet::root();
        assert_eq!(r.id, SheetId(0));
        let c = Sheet::child("power", SheetId(1));
        assert_eq!(c.name, "power");
    }

    #[test]
    fn flatten_includes_local_components() {
        let mut s = Sheet::root();
        let mut sym = Symbol::new("R");
        sym.add_pin("1");
        sym.add_pin("2");
        let sym_id = lib_id_of(&sym);
        let mut lib = Library::default();
        lib.insert(sym);
        let r1 = s.add_component(Component {
            reference: "R1".into(),
            value: "10k".into(),
            symbol: sym_id,
            position: (0.0, 0.0),
            rotation_deg: 0.0,
            pins: vec![],
        });
        s.add_net(Net { name: "VCC".into(), waypoints: vec![] });
        s.components[0].pins.push(PinBinding { pin_name: "1".into(), net: Some(NetId(0)) });
        assert_eq!(r1, ComponentId(0));

        let mut out = Flattened::default();
        s.flatten_into(&lib, "", &mut out);
        assert_eq!(out.components.len(), 1);
        assert_eq!(out.components[0].full_path, "Root/R1");
        assert_eq!(out.nets.len(), 1);
        assert_eq!(out.pins.len(), 1);
    }

    fn lib_id_of(_sym: &Symbol) -> SymbolId {
        SymbolId(0)
    }
}
