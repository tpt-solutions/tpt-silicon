use crate::fabric::FabricLink;
use crate::node::IrNode;
use crate::types::{Port, Signal};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SourceLocation {
    pub file: String,
    pub line: u32,
    pub column: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TimingInfo {
    pub critical_path_ns: Option<f64>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PowerInfo {
    pub dynamic_mw: Option<f64>,
    pub static_mw: Option<f64>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AreaInfo {
    pub cell_count: Option<u32>,
    pub area_um2: Option<f64>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Metadata {
    pub source_location: Option<SourceLocation>,
    pub timing: Option<TimingInfo>,
    pub power: Option<PowerInfo>,
    pub area: Option<AreaInfo>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Module {
    pub name: String,
    pub generics: Vec<String>,
    pub ports: Vec<Port>,
    /// Net arena; `NetId` values throughout this module's nodes index here.
    pub signals: Vec<Signal>,
    pub body: Vec<IrNode>,
    /// Protocol-aware fabric links — read by `tpt-silicon-pcb`'s router
    /// and `tpt-silicon-drc`'s protocol checker. Empty for purely
    /// combinational / standard-cell designs.
    pub fabric: Vec<FabricLink>,
    pub metadata: Metadata,
}

impl Module {
    pub fn new(name: impl Into<String>) -> Self {
        Module {
            name: name.into(),
            generics: Vec::new(),
            ports: Vec::new(),
            signals: Vec::new(),
            body: Vec::new(),
            fabric: Vec::new(),
            metadata: Metadata::default(),
        }
    }

    /// Deterministic hash of everything that affects this module's meaning
    /// (ports, signals, body, fabric links) but *not* its `metadata` (timing/power/area
    /// annotations, which are derived data, not identity). Callers such as
    /// `tpt-silicon-synth` and `tpt-silicon-sim` use this to skip reprocessing modules that
    /// haven't structurally changed between incremental runs.
    pub fn content_hash(&self) -> u64 {
        let bytes = bincode::serialize(&(
            &self.name,
            &self.generics,
            &self.ports,
            &self.signals,
            &self.body,
            &self.fabric,
        ))
        .expect("Module fields are always serializable");
        crate::hash::fnv1a(&bytes)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Program {
    pub modules: Vec<Module>,
    pub top: Option<String>,
}

impl Program {
    pub fn module(&self, name: &str) -> Option<&Module> {
        self.modules.iter().find(|m| m.name == name)
    }

    pub fn module_mut(&mut self, name: &str) -> Option<&mut Module> {
        self.modules.iter_mut().find(|m| m.name == name)
    }
}
