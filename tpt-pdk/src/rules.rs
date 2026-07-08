use serde::{Deserialize, Serialize};

use super::layers::LayerId;

/// A single design rule.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum DesignRule {
    /// Minimum width of a shape on the given layer.
    MinWidth { layer: LayerId, width_nm: u32 },
    /// Minimum spacing between two shapes on the same layer.
    MinSpacing { layer: LayerId, spacing_nm: u32 },
    /// Minimum enclosure of an inner shape by an outer shape.
    MinEnclosure { inner: LayerId, outer: LayerId, enclosure_nm: u32 },
    /// Minimum area of a shape on the given layer (nm^2).
    MinArea { layer: LayerId, area_nm2: u64 },
    /// Minimum extension beyond an intersecting shape.
    MinExtension { layer: LayerId, extension_nm: u32 },
    /// Minimum via size.
    ViaMinSize { via: LayerId, size_nm: u32 },
    /// Minimum spacing between vias.
    ViaMinSpacing { via: LayerId, spacing_nm: u32 },
    /// Antenna rule: maximum metal area / gate area ratio.
    AntennaRatio { layer: LayerId, max_ratio: f64 },
}

/// SkyWater 130nm design rules (simplified from sky130 `design.rules`).
pub static RULES: &[DesignRule] = &[
    // Metal minimum widths
    DesignRule::MinWidth { layer: super::layers::METAL1, width_nm: 140 },
    DesignRule::MinWidth { layer: super::layers::METAL2, width_nm: 140 },
    DesignRule::MinWidth { layer: super::layers::METAL3, width_nm: 140 },
    DesignRule::MinWidth { layer: super::layers::METAL4, width_nm: 140 },
    DesignRule::MinWidth { layer: super::layers::METAL5, width_nm: 140 },
    // Metal minimum spacings
    DesignRule::MinSpacing { layer: super::layers::METAL1, spacing_nm: 140 },
    DesignRule::MinSpacing { layer: super::layers::METAL2, spacing_nm: 140 },
    DesignRule::MinSpacing { layer: super::layers::METAL3, spacing_nm: 140 },
    DesignRule::MinSpacing { layer: super::layers::METAL4, spacing_nm: 140 },
    DesignRule::MinSpacing { layer: super::layers::METAL5, spacing_nm: 140 },
    // Via minimum sizes
    DesignRule::ViaMinSize { via: super::layers::CONTACT, size_nm: 140 },
    DesignRule::ViaMinSize { via: super::layers::VIA1, size_nm: 140 },
    DesignRule::ViaMinSize { via: super::layers::VIA2, size_nm: 140 },
    DesignRule::ViaMinSize { via: super::layers::VIA3, size_nm: 140 },
    DesignRule::ViaMinSize { via: super::layers::VIA4, size_nm: 140 },
    // Via minimum spacings
    DesignRule::ViaMinSpacing { via: super::layers::CONTACT, spacing_nm: 170 },
    DesignRule::ViaMinSpacing { via: super::layers::VIA1, spacing_nm: 170 },
    DesignRule::ViaMinSpacing { via: super::layers::VIA2, spacing_nm: 190 },
    DesignRule::ViaMinSpacing { via: super::layers::VIA3, spacing_nm: 190 },
    DesignRule::ViaMinSpacing { via: super::layers::VIA4, spacing_nm: 190 },
    // Antenna ratios (sky130 recommends max 250:1 for metal layers)
    DesignRule::AntennaRatio { layer: super::layers::METAL1, max_ratio: 250.0 },
    DesignRule::AntennaRatio { layer: super::layers::METAL2, max_ratio: 250.0 },
    DesignRule::AntennaRatio { layer: super::layers::METAL3, max_ratio: 250.0 },
    DesignRule::AntennaRatio { layer: super::layers::METAL4, max_ratio: 250.0 },
    DesignRule::AntennaRatio { layer: super::layers::METAL5, max_ratio: 250.0 },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_min_widths_are_positive() {
        for rule in RULES {
            if let DesignRule::MinWidth { width_nm, .. } = rule {
                assert!(*width_nm > 0, "MinWidth must be positive");
            }
        }
    }

    #[test]
    fn all_min_spacings_are_positive() {
        for rule in RULES {
            if let DesignRule::MinSpacing { spacing_nm, .. } = rule {
                assert!(*spacing_nm > 0, "MinSpacing must be positive");
            }
        }
    }

    #[test]
    fn all_via_min_sizes_are_positive() {
        for rule in RULES {
            if let DesignRule::ViaMinSize { size_nm, .. } = rule {
                assert!(*size_nm > 0, "ViaMinSize must be positive");
            }
        }
    }

    #[test]
    fn antenna_ratios_are_reasonable() {
        for rule in RULES {
            if let DesignRule::AntennaRatio { max_ratio, .. } = rule {
                assert!(*max_ratio > 1.0, "AntennaRatio must be > 1.0");
                assert!(*max_ratio < 10000.0, "AntennaRatio must be reasonable");
            }
        }
    }
}
