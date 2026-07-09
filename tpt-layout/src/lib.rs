pub mod gdsii;
pub mod geometry;
pub mod net;
pub mod placement;
pub mod routing;

use serde::{Deserialize, Serialize};

use geometry::Rect;
use net::NetConnectivity;
use placement::CellPlacement;
use routing::RoutingState;

/// Metadata about a completed layout.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LayoutMetadata {
    pub cell_count: u32,
    pub total_area_nm2: u128,
    /// Placed area / die area.
    pub utilisation: f64,
    pub routed_nets: u32,
    pub unrouted_nets: u32,
}

/// Complete physical layout for a design.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Layout {
    pub name: String,
    pub die_area: Rect,
    /// Standard cell row height in nanometers (from PDK site_height_nm).
    pub row_height: i64,
    pub placements: Vec<CellPlacement>,
    pub routing: RoutingState,
    pub connectivity: NetConnectivity,
    pub metadata: LayoutMetadata,
}

impl Layout {
    pub fn new(name: impl Into<String>, die_area: Rect, row_height: i64) -> Self {
        Self {
            name: name.into(),
            die_area,
            row_height,
            placements: Vec::new(),
            routing: RoutingState::new(),
            connectivity: NetConnectivity::new(0),
            metadata: LayoutMetadata::default(),
        }
    }

    /// Compute metadata from current state.
    pub fn update_metadata(&mut self) {
        self.metadata.cell_count = self.placements.len() as u32;
        let placed_area: i64 = self
            .placements
            .iter()
            .map(|c| c.width * self.row_height)
            .sum();
        self.metadata.total_area_nm2 = placed_area.max(0) as u128;
        self.metadata.utilisation = if self.die_area.area() > 0 {
            placed_area as f64 / self.die_area.area() as f64
        } else {
            0.0
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_creation() {
        let layout = Layout::new("test", Rect::new(0, 0, 10000, 10000), 2720);
        assert_eq!(layout.name, "test");
        assert!(layout.placements.is_empty());
    }
}
