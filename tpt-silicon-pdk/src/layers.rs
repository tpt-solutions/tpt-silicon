use serde::{Deserialize, Serialize};

/// GDSII layer number type.
pub type LayerId = u16;

// SkyWater 130nm GDSII layer numbers (from sky130 PDK tech files).
// Vias share the same layer number as the metal above them but use datatype 44.
pub const NWELL: u16 = 64;
pub const DIFF: u16 = 65;
pub const POLY: u16 = 66;
pub const LI1: u16 = 67;
pub const CONTACT: u16 = 66;
pub const METAL1: u16 = 68;
pub const VIA1: u16 = 68;
pub const METAL2: u16 = 69;
pub const VIA2: u16 = 69;
pub const METAL3: u16 = 70;
pub const VIA3: u16 = 70;
pub const METAL4: u16 = 71;
pub const VIA4: u16 = 71;
pub const METAL5: u16 = 72;

/// Purpose/role of a GDSII layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LayerPurpose {
    Active,
    Poly,
    Metal1,
    Metal2,
    Metal3,
    Metal4,
    Metal5,
    Contact,
    Via1,
    Via2,
    Via3,
    Via4,
    Nwell,
    Pwell,
    ViaCut,
    Boundary,
    Text,
}

/// Definition of a GDSII layer.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LayerDef {
    pub id: LayerId,
    pub datatype: u16,
    pub name: &'static str,
    pub purpose: LayerPurpose,
}

/// All GDSII layers for SkyWater 130nm.
/// Note: vias share layer numbers with metals but use datatype 44.
pub static LAYERS: &[LayerDef] = &[
    LayerDef { id: NWELL, datatype: 63, name: "nwell", purpose: LayerPurpose::Nwell },
    LayerDef { id: DIFF, datatype: 20, name: "diff", purpose: LayerPurpose::Active },
    LayerDef { id: POLY, datatype: 20, name: "poly", purpose: LayerPurpose::Poly },
    LayerDef { id: LI1, datatype: 20, name: "li1", purpose: LayerPurpose::Metal1 },
    LayerDef { id: CONTACT, datatype: 44, name: "contact", purpose: LayerPurpose::Contact },
    LayerDef { id: METAL1, datatype: 20, name: "metal1", purpose: LayerPurpose::Metal1 },
    LayerDef { id: VIA1, datatype: 44, name: "via1", purpose: LayerPurpose::Via1 },
    LayerDef { id: METAL2, datatype: 20, name: "metal2", purpose: LayerPurpose::Metal2 },
    LayerDef { id: VIA2, datatype: 44, name: "via2", purpose: LayerPurpose::Via2 },
    LayerDef { id: METAL3, datatype: 20, name: "metal3", purpose: LayerPurpose::Metal3 },
    LayerDef { id: VIA3, datatype: 44, name: "via3", purpose: LayerPurpose::Via3 },
    LayerDef { id: METAL4, datatype: 20, name: "metal4", purpose: LayerPurpose::Metal4 },
    LayerDef { id: VIA4, datatype: 44, name: "via4", purpose: LayerPurpose::Via4 },
    LayerDef { id: METAL5, datatype: 20, name: "metal5", purpose: LayerPurpose::Metal5 },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metal_layers_have_datatype_20() {
        for layer in LAYERS {
            if matches!(
                layer.purpose,
                LayerPurpose::Metal1
                    | LayerPurpose::Metal2
                    | LayerPurpose::Metal3
                    | LayerPurpose::Metal4
                    | LayerPurpose::Metal5
            ) {
                assert_eq!(layer.datatype, 20, "{} should have datatype 20", layer.name);
            }
        }
    }

    #[test]
    fn via_layers_have_datatype_44() {
        for layer in LAYERS {
            if matches!(
                layer.purpose,
                LayerPurpose::Contact
                    | LayerPurpose::Via1
                    | LayerPurpose::Via2
                    | LayerPurpose::Via3
                    | LayerPurpose::Via4
            ) {
                assert_eq!(layer.datatype, 44, "{} should have datatype 44", layer.name);
            }
        }
    }

    #[test]
    fn all_layers_have_positive_ids() {
        for layer in LAYERS {
            assert!(layer.id > 0, "{} has zero layer ID", layer.name);
        }
    }
}
