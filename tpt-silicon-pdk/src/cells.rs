use std::sync::LazyLock;

use serde::{Deserialize, Serialize};

/// A rectangle in nanometer coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Rect {
    pub x0: i64,
    pub y0: i64,
    pub x1: i64,
    pub y1: i64,
}

impl Rect {
    pub fn width(&self) -> i64 {
        self.x1 - self.x0
    }

    pub fn height(&self) -> i64 {
        self.y1 - self.y0
    }

    pub fn area(&self) -> i64 {
        self.width() * self.height()
    }
}

/// Direction of a signal pin.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PinDirection {
    Input,
    Output,
    InOut,
}

/// A shape on a specific layer that forms part of a pin's geometry.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PortShape {
    pub layer: u16,
    pub rects: Vec<Rect>,
}

/// Definition of a signal pin (A, B, X, Y, D, CLK, Q, S, etc.).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PinDef {
    pub name: String,
    pub direction: PinDirection,
    pub port_shapes: Vec<PortShape>,
}

/// Definition of a power pin (VDD, VSS, VPB, VNW).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PowerPinDef {
    pub name: String,
    pub layer: u16,
    pub rect: Rect,
}

/// Placement site type.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub enum CellSite {
    Core,
    Io,
}

/// Timing arc between two pins.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimingArc {
    pub from_pin: String,
    pub to_pin: String,
    pub rise_delay_ps: f64,
    pub fall_delay_ps: f64,
}

/// Full definition of a standard cell.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CellDef {
    pub name: String,
    pub width_nm: u32,
    pub height_nm: u32,
    pub pins: Vec<PinDef>,
    pub power_pins: Vec<PowerPinDef>,
    pub site: CellSite,
    pub timing: Vec<TimingArc>,
}

// ---------------------------------------------------------------------------
// SkyWater 130nm sky130_fd_sc_hd cell library
// ---------------------------------------------------------------------------

/// Site height shared by all cells (2720 nm = 2.72 um).
pub const SITE_HEIGHT_NM: u32 = 2720;

fn power_pins(width_nm: u32) -> Vec<PowerPinDef> {
    let h = SITE_HEIGHT_NM as i64;
    vec![
        PowerPinDef {
            name: "VPB".into(),
            layer: super::layers::LI1,
            rect: Rect { x0: 0, y0: 0, x1: width_nm as i64, y1: h },
        },
        PowerPinDef {
            name: "VNW".into(),
            layer: super::layers::NWELL,
            rect: Rect { x0: 0, y0: 0, x1: width_nm as i64, y1: h },
        },
        PowerPinDef {
            name: "VDD".into(),
            layer: super::layers::METAL1,
            rect: Rect { x0: 0, y0: h - 100, x1: width_nm as i64, y1: h },
        },
        PowerPinDef {
            name: "VSS".into(),
            layer: super::layers::METAL1,
            rect: Rect { x0: 0, y0: 0, x1: width_nm as i64, y1: 100 },
        },
    ]
}

fn m1_pin(name: &str, dir: PinDirection, x0: i64, y0: i64, x1: i64, y1: i64) -> PinDef {
    PinDef {
        name: name.into(),
        direction: dir,
        port_shapes: vec![PortShape {
            layer: super::layers::METAL1,
            rects: vec![Rect { x0, y0, x1, y1 }],
        }],
    }
}

/// All 10 cells mapped by `tpt-silicon-synth/src/tech_map.rs`.
pub static CELLS: LazyLock<Vec<CellDef>> = LazyLock::new(|| {
    vec![
        CellDef {
            name: "sky130_fd_sc_hd__inv_1".into(),
            width_nm: 480,
            height_nm: SITE_HEIGHT_NM,
            pins: vec![
                m1_pin("A", PinDirection::Input, 120, 400, 360, 2320),
                m1_pin("Y", PinDirection::Output, 120, 400, 360, 2320),
            ],
            power_pins: power_pins(480),
            site: CellSite::Core,
            timing: vec![],
        },
        CellDef {
            name: "sky130_fd_sc_hd__buf_1".into(),
            width_nm: 960,
            height_nm: SITE_HEIGHT_NM,
            pins: vec![
                m1_pin("A", PinDirection::Input, 240, 400, 480, 2320),
                m1_pin("X", PinDirection::Output, 480, 400, 720, 2320),
            ],
            power_pins: power_pins(960),
            site: CellSite::Core,
            timing: vec![],
        },
        CellDef {
            name: "sky130_fd_sc_hd__and2_1".into(),
            width_nm: 960,
            height_nm: SITE_HEIGHT_NM,
            pins: vec![
                m1_pin("A", PinDirection::Input, 240, 400, 480, 2320),
                m1_pin("B", PinDirection::Input, 240, 400, 480, 2320),
                m1_pin("X", PinDirection::Output, 480, 400, 720, 2320),
            ],
            power_pins: power_pins(960),
            site: CellSite::Core,
            timing: vec![],
        },
        CellDef {
            name: "sky130_fd_sc_hd__or2_1".into(),
            width_nm: 960,
            height_nm: SITE_HEIGHT_NM,
            pins: vec![
                m1_pin("A", PinDirection::Input, 240, 400, 480, 2320),
                m1_pin("B", PinDirection::Input, 240, 400, 480, 2320),
                m1_pin("X", PinDirection::Output, 480, 400, 720, 2320),
            ],
            power_pins: power_pins(960),
            site: CellSite::Core,
            timing: vec![],
        },
        CellDef {
            name: "sky130_fd_sc_hd__nand2_1".into(),
            width_nm: 960,
            height_nm: SITE_HEIGHT_NM,
            pins: vec![
                m1_pin("A", PinDirection::Input, 240, 400, 480, 2320),
                m1_pin("B", PinDirection::Input, 240, 400, 480, 2320),
                m1_pin("Y", PinDirection::Output, 480, 400, 720, 2320),
            ],
            power_pins: power_pins(960),
            site: CellSite::Core,
            timing: vec![],
        },
        CellDef {
            name: "sky130_fd_sc_hd__nor2_1".into(),
            width_nm: 960,
            height_nm: SITE_HEIGHT_NM,
            pins: vec![
                m1_pin("A", PinDirection::Input, 240, 400, 480, 2320),
                m1_pin("B", PinDirection::Input, 240, 400, 480, 2320),
                m1_pin("Y", PinDirection::Output, 480, 400, 720, 2320),
            ],
            power_pins: power_pins(960),
            site: CellSite::Core,
            timing: vec![],
        },
        CellDef {
            name: "sky130_fd_sc_hd__xor2_1".into(),
            width_nm: 1440,
            height_nm: SITE_HEIGHT_NM,
            pins: vec![
                m1_pin("A", PinDirection::Input, 360, 400, 600, 2320),
                m1_pin("B", PinDirection::Input, 360, 400, 600, 2320),
                m1_pin("X", PinDirection::Output, 840, 400, 1080, 2320),
            ],
            power_pins: power_pins(1440),
            site: CellSite::Core,
            timing: vec![],
        },
        CellDef {
            name: "sky130_fd_sc_hd__xnor2_1".into(),
            width_nm: 1440,
            height_nm: SITE_HEIGHT_NM,
            pins: vec![
                m1_pin("A", PinDirection::Input, 360, 400, 600, 2320),
                m1_pin("B", PinDirection::Input, 360, 400, 600, 2320),
                m1_pin("X", PinDirection::Output, 840, 400, 1080, 2320),
            ],
            power_pins: power_pins(1440),
            site: CellSite::Core,
            timing: vec![],
        },
        CellDef {
            name: "sky130_fd_sc_hd__mux2_1".into(),
            width_nm: 1440,
            height_nm: SITE_HEIGHT_NM,
            pins: vec![
                m1_pin("A0", PinDirection::Input, 360, 400, 600, 2320),
                m1_pin("A1", PinDirection::Input, 360, 400, 600, 2320),
                m1_pin("S", PinDirection::Input, 360, 400, 600, 2320),
                m1_pin("X", PinDirection::Output, 840, 400, 1080, 2320),
            ],
            power_pins: power_pins(1440),
            site: CellSite::Core,
            timing: vec![],
        },
        CellDef {
            name: "sky130_fd_sc_hd__dfxtp_1".into(),
            width_nm: 960,
            height_nm: SITE_HEIGHT_NM,
            pins: vec![
                m1_pin("D", PinDirection::Input, 240, 400, 480, 2320),
                m1_pin("CLK", PinDirection::Input, 240, 400, 480, 2320),
                m1_pin("Q", PinDirection::Output, 480, 400, 720, 2320),
            ],
            power_pins: power_pins(960),
            site: CellSite::Core,
            timing: vec![],
        },
    ]
});

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_cells_have_correct_height() {
        for cell in CELLS.iter() {
            assert_eq!(cell.height_nm, SITE_HEIGHT_NM, "{} has wrong height", cell.name);
        }
    }

    #[test]
    fn inv_has_two_signal_pins() {
        let inv = CELLS.iter().find(|c| c.name == "sky130_fd_sc_hd__inv_1").unwrap();
        assert_eq!(inv.pins.len(), 2);
        assert_eq!(inv.pins[0].name, "A");
        assert_eq!(inv.pins[1].name, "Y");
    }

    #[test]
    fn dff_has_three_signal_pins() {
        let dff = CELLS.iter().find(|c| c.name == "sky130_fd_sc_hd__dfxtp_1").unwrap();
        assert_eq!(dff.pins.len(), 3);
        assert!(dff.pins.iter().any(|p| p.name == "D"));
        assert!(dff.pins.iter().any(|p| p.name == "CLK"));
        assert!(dff.pins.iter().any(|p| p.name == "Q"));
    }

    #[test]
    fn mux2_has_four_signal_pins() {
        let mux = CELLS.iter().find(|c| c.name == "sky130_fd_sc_hd__mux2_1").unwrap();
        assert_eq!(mux.pins.len(), 4);
        assert!(mux.pins.iter().any(|p| p.name == "A0"));
        assert!(mux.pins.iter().any(|p| p.name == "A1"));
        assert!(mux.pins.iter().any(|p| p.name == "S"));
        assert!(mux.pins.iter().any(|p| p.name == "X"));
    }

    #[test]
    fn all_cells_have_four_power_pins() {
        for cell in CELLS.iter() {
            assert_eq!(cell.power_pins.len(), 4, "{} should have 4 power pins", cell.name);
            let names: Vec<_> = cell.power_pins.iter().map(|p| p.name.as_str()).collect();
            assert!(names.contains(&"VDD"), "{} missing VDD", cell.name);
            assert!(names.contains(&"VSS"), "{} missing VSS", cell.name);
        }
    }

    #[test]
    fn cell_widths_match_tech_map_expectations() {
        let by_name: std::collections::HashMap<_, _> =
            CELLS.iter().map(|c| (c.name.as_str(), c.width_nm)).collect();
        assert_eq!(by_name["sky130_fd_sc_hd__inv_1"], 480);
        assert_eq!(by_name["sky130_fd_sc_hd__buf_1"], 960);
        assert_eq!(by_name["sky130_fd_sc_hd__and2_1"], 960);
        assert_eq!(by_name["sky130_fd_sc_hd__or2_1"], 960);
        assert_eq!(by_name["sky130_fd_sc_hd__nand2_1"], 960);
        assert_eq!(by_name["sky130_fd_sc_hd__nor2_1"], 960);
        assert_eq!(by_name["sky130_fd_sc_hd__xor2_1"], 1440);
        assert_eq!(by_name["sky130_fd_sc_hd__xnor2_1"], 1440);
        assert_eq!(by_name["sky130_fd_sc_hd__mux2_1"], 1440);
        assert_eq!(by_name["sky130_fd_sc_hd__dfxtp_1"], 960);
    }
}
