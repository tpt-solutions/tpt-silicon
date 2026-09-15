//! Schematic capture for TPT Silicon.
//!
//! A schematic is a graph of [`Component`]s connected by [`Net`]s, organised
//! into hierarchical [`Sheet`]s. This module is the data model — there's no
//! I/O or editor UI here (those live in `tpt-silicon-app`).
//!
//! The two main entry points for downstream tools are:
//! - [`Schematic::components`] / [`Schematic::nets`] — graph traversal
//! - [`Schematic::to_program`] — flatten the schematic into a TPT IR `Program`
//!   so it composes with the rest of the silicon-side toolchain
//!   (`tpt-silicon-synth` → `tpt-silicon-sim`, `tpt-silicon-pdk`, etc.).

pub mod declarative;
pub mod library;
pub mod netlist;
pub mod sheet;
pub mod symbol;

use serde::{Deserialize, Serialize};

use crate::library::Library;

/// A handle for a symbol in the library.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SymbolId(pub u32);

/// A handle for a hierarchical sheet in the schematic.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SheetId(pub u32);

/// A unique handle for a component instance across the schematic.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ComponentId(pub u32);

/// A unique handle for a net across the schematic.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct NetId(pub u32);

/// Root schematic document — a set of hierarchical sheets, a symbol library,
/// and top-level metadata.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Schematic {
    pub name: String,
    pub library: Library,
    pub sheets: Vec<sheet::Sheet>,
    pub root: SheetId,
}

impl Schematic {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            library: Library::default(),
            sheets: vec![sheet::Sheet::root()],
            root: SheetId(0),
        }
    }

    pub fn root_sheet(&self) -> &sheet::Sheet {
        &self.sheets[self.root.0 as usize]
    }

    pub fn root_sheet_mut(&mut self) -> &mut sheet::Sheet {
        &mut self.sheets[self.root.0 as usize]
    }

    pub fn add_sheet(&mut self, name: impl Into<String>) -> SheetId {
        let id = SheetId(self.sheets.len() as u32);
        self.sheets.push(sheet::Sheet::child(name.into(), id));
        id
    }

    pub fn sheet(&self, id: SheetId) -> &sheet::Sheet {
        &self.sheets[id.0 as usize]
    }

    pub fn sheet_mut(&mut self, id: SheetId) -> &mut sheet::Sheet {
        &mut self.sheets[id.0 as usize]
    }

    /// Flatten every component and net across all sheets into one flat list.
    /// Hierarchy is preserved in component names with `/` separators so netlist
    /// readers can disambiguate a sub-instance named `U1` on a child sheet.
    pub fn flatten(&self) -> Flattened {
        let mut out = Flattened::default();
        for s in &self.sheets {
            s.flatten_into(&self.library, "", &mut out);
        }
        out
    }

    /// Export to a TPT IR `Program`. Each component becomes an `Instance`,
    /// each net becomes a `Signal`, and pins are the port connections.
    pub fn to_program(&self) -> tpt_silicon_ir::Program {
        netlist::export_program(&self.flatten())
    }

    /// Resolve a symbol by id; used by the symbol editor.
    pub fn symbol(&self, id: SymbolId) -> Option<&symbol::Symbol> {
        self.library.get(id)
    }

    /// All components in the root sheet (convenience for the editor).
    pub fn components(&self) -> impl Iterator<Item = &sheet::Component> {
        self.root_sheet().components.iter()
    }

    /// All nets in the root sheet.
    pub fn nets(&self) -> impl Iterator<Item = &sheet::Net> {
        self.root_sheet().nets.iter()
    }
}

/// Result of flattening a hierarchical schematic into one big graph.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Flattened {
    pub components: Vec<FlatComponent>,
    pub nets: Vec<FlatNet>,
    pub pins: Vec<FlatPin>,
}

impl Flattened {
    pub fn add_component(&mut self, comp: FlatComponent) -> ComponentId {
        let id = ComponentId(self.components.len() as u32);
        self.components.push(comp);
        id
    }

    pub fn add_net(&mut self, net: FlatNet) -> NetId {
        let id = NetId(self.nets.len() as u32);
        self.nets.push(net);
        id
    }

    pub fn add_pin(&mut self, pin: FlatPin) {
        self.pins.push(pin);
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FlatComponent {
    pub full_path: String,
    pub symbol: String,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FlatNet {
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FlatPin {
    pub component: ComponentId,
    pub net: NetId,
    pub pin_name: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_schematic_flattens_to_nothing() {
        let s = Schematic::new("empty");
        let f = s.flatten();
        assert!(f.components.is_empty());
        assert!(f.nets.is_empty());
        assert!(f.pins.is_empty());
    }

    #[test]
    fn adding_sheets_grows_hierarchy() {
        let mut s = Schematic::new("hier");
        let child = s.add_sheet("power");
        assert_eq!(s.sheets.len(), 2);
        assert_eq!(s.root_sheet().id, SheetId(0));
        assert_eq!(s.sheet(child).id, child);
        assert_eq!(s.sheet(child).name, "power");
    }
}
