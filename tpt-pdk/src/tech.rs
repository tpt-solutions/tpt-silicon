use serde::{Deserialize, Serialize};

/// Preferred routing direction for a metal layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MetalDir {
    Horizontal,
    Vertical,
}

/// Technology parameters for a PDK.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TechParams {
    pub name: &'static str,
    /// Standard cell site width in nanometers (480 for sky130).
    pub site_width_nm: u32,
    /// Standard cell site height in nanometers (2720 for sky130).
    pub site_height_nm: u32,
    /// Routing pitch per metal layer [M1, M2, M3, M4, M5] in nanometers.
    pub metal_pitch_nm: [u32; 5],
    /// Preferred routing direction per metal layer.
    pub metal_direction: [MetalDir; 5],
    /// Via cut sizes [Via1, Via2, Via3, Via4] in nanometers.
    pub via_size_nm: [u32; 4],
    /// Via minimum spacing [Via1, Via2, Via3, Via4] in nanometers.
    pub via_spacing_nm: [u32; 4],
    /// Database units per nanometer (1 for sky130).
    pub dbu: u32,
}

/// SkyWater 130nm technology parameters.
pub static SKY130_TECH: TechParams = TechParams {
    name: "sky130_fd_sc_hd",
    site_width_nm: 480,
    site_height_nm: 2720,
    // Metal pitches from sky130 PDK tech files
    metal_pitch_nm: [400, 480, 480, 800, 800],
    // Sky130 preferred directions: M1=V, M2=H, M3=V, M4=H, M5=V
    metal_direction: [
        MetalDir::Vertical,
        MetalDir::Horizontal,
        MetalDir::Vertical,
        MetalDir::Horizontal,
        MetalDir::Vertical,
    ],
    via_size_nm: [140, 140, 140, 140],
    via_spacing_nm: [170, 170, 190, 190],
    dbu: 1,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn site_dimensions_are_positive() {
        assert!(SKY130_TECH.site_width_nm > 0);
        assert!(SKY130_TECH.site_height_nm > 0);
    }

    #[test]
    fn all_metal_pitches_are_positive() {
        for (i, pitch) in SKY130_TECH.metal_pitch_nm.iter().enumerate() {
            assert!(*pitch > 0, "M{} pitch must be positive", i + 1);
        }
    }

    #[test]
    fn all_via_sizes_are_positive() {
        for (i, size) in SKY130_TECH.via_size_nm.iter().enumerate() {
            assert!(*size > 0, "Via{} size must be positive", i + 1);
        }
    }
}
