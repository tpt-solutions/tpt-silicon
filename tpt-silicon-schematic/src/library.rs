//! Symbol library — vector symbol definitions and reusable sub-sheet pages.
//!
//! A `Symbol` is the schematic-level definition for a part: a name, a list of
//! pins, and a vector shape. The symbol editor in `tpt-silicon-app` consumes
//! these, and the netlist exporter uses the pin list to wire components up
//! when flattening a schematic.

use serde::{Deserialize, Serialize};

use crate::sheet::Sheet;
use crate::SymbolId;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Library {
    symbols: Vec<Symbol>,
    sub_sheets: Vec<SubSheet>,
}

impl Library {
    pub fn insert(&mut self, sym: Symbol) -> SymbolId {
        let id = SymbolId(self.symbols.len() as u32);
        self.symbols.push(sym);
        id
    }

    pub fn insert_sub_sheet(&mut self, sheet: Sheet) -> SymbolId {
        let id = SymbolId(self.sub_sheets.len() as u32);
        self.sub_sheets.push(SubSheet { sheet });
        id
    }

    pub fn get(&self, id: SymbolId) -> Option<&Symbol> {
        self.symbols.get(id.0 as usize)
    }

    pub fn sub_sheet(&self, id: SymbolId) -> Option<&Sheet> {
        self.sub_sheets.get(id.0 as usize).map(|s| &s.sheet)
    }

    pub fn symbols(&self) -> &[Symbol] {
        &self.symbols
    }

    pub fn len(&self) -> usize {
        self.symbols.len()
    }

    pub fn is_empty(&self) -> bool {
        self.symbols.is_empty()
    }
}

/// A schematic symbol — name, pins, and a vector shape.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Symbol {
    pub name: String,
    pub pins: Vec<SymbolPin>,
    /// Vector shape (SVG-style path commands). The editor renders this; the
    /// netlist pass ignores it.
    pub shape: Vec<PathCommand>,
}

impl Symbol {
    pub fn new(name: impl Into<String>) -> Self {
        Self { name: name.into(), pins: Vec::new(), shape: Vec::new() }
    }

    pub fn add_pin(&mut self, name: impl Into<String>) -> &mut Self {
        self.pins.push(SymbolPin { name: name.into(), position: (0.0, 0.0) });
        self
    }

    pub fn with_shape(&mut self, cmds: Vec<PathCommand>) -> &mut Self {
        self.shape = cmds;
        self
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SymbolPin {
    pub name: String,
    /// Pin position relative to the symbol's local origin.
    pub position: (f64, f64),
}

/// Minimal vector shape — the editor renders this as `<path d="..." />`. We
/// use a flat enum rather than the full SVG path grammar so the type stays
/// self-contained and serialisable.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum PathCommand {
    MoveTo(f64, f64),
    LineTo(f64, f64),
    Rectangle { x: f64, y: f64, w: f64, h: f64 },
    Circle { cx: f64, cy: f64, r: f64 },
    Text { x: f64, y: f64, text: String },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct SubSheet {
    sheet: Sheet,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn library_insert_assigns_ids() {
        let mut lib = Library::default();
        let r = lib.insert(Symbol::new("R"));
        let c = lib.insert(Symbol::new("C"));
        assert_eq!(lib.get(r).unwrap().name, "R");
        assert_eq!(lib.get(c).unwrap().name, "C");
        assert_eq!(lib.len(), 2);
    }

    #[test]
    fn symbol_can_carry_pins_and_shape() {
        let mut sym = Symbol::new("R");
        sym.add_pin("1").add_pin("2");
        sym.with_shape(vec![
            PathCommand::Rectangle { x: 0.0, y: 0.0, w: 40.0, h: 20.0 },
            PathCommand::Text { x: 20.0, y: 10.0, text: "R".into() },
        ]);
        assert_eq!(sym.pins.len(), 2);
        assert_eq!(sym.shape.len(), 2);
    }
}
