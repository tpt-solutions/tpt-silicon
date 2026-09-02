use rstar::{RTree, RTreeObject, AABB};
use tpt_silicon_layout::geometry::Rect;
use tpt_silicon_layout::Layout;

/// A polygon entry in the R-tree spatial index.
#[derive(Clone)]
pub struct SpatialPolygon {
    pub rect: Rect,
    pub layer: u16,
    pub datatype: u16,
    pub net: Option<u32>,
}

impl RTreeObject for SpatialPolygon {
    type Envelope = AABB<[f64; 2]>;

    fn envelope(&self) -> Self::Envelope {
        AABB::from_corners(
            [self.rect.lo.x as f64, self.rect.lo.y as f64],
            [self.rect.hi.x as f64, self.rect.hi.y as f64],
        )
    }
}

/// R-tree spatial index for fast polygon proximity queries.
pub struct SpatialIndex {
    tree: RTree<SpatialPolygon>,
}

impl SpatialIndex {
    /// Build a spatial index from a layout's placements and wires.
    pub fn build(layout: &Layout) -> Self {
        let mut entries = Vec::new();

        // Index cell bounding boxes
        for cell in &layout.placements {
            entries.push(SpatialPolygon {
                rect: Rect::new(
                    cell.position.x,
                    cell.position.y,
                    cell.position.x + cell.width,
                    cell.position.y + 2720, // row height
                ),
                layer: 68, // M1
                datatype: 0,
                net: None,
            });
        }

        // Index wire segments
        for wire in &layout.routing.wires {
            entries.push(SpatialPolygon {
                rect: wire.rect,
                layer: wire.layer,
                datatype: 0,
                net: Some(wire.net),
            });
        }

        Self { tree: RTree::bulk_load(entries) }
    }

    /// Find all polygons whose bounding boxes intersect the query rectangle.
    pub fn nearby(&self, rect: &Rect, layer: u16) -> Vec<&SpatialPolygon> {
        let envelope = AABB::from_corners(
            [rect.lo.x as f64, rect.lo.y as f64],
            [rect.hi.x as f64, rect.hi.y as f64],
        );
        self.tree.locate_in_envelope_intersecting(envelope).filter(|p| p.layer == layer).collect()
    }

    /// Find all polygons on any layer that intersect the query rectangle.
    pub fn nearby_any_layer(&self, rect: &Rect) -> Vec<&SpatialPolygon> {
        let envelope = AABB::from_corners(
            [rect.lo.x as f64, rect.lo.y as f64],
            [rect.hi.x as f64, rect.hi.y as f64],
        );
        self.tree.locate_in_envelope_intersecting(envelope).collect()
    }

    /// Total number of indexed polygons.
    pub fn len(&self) -> usize {
        self.tree.size()
    }

    /// Whether the index is empty.
    pub fn is_empty(&self) -> bool {
        self.tree.size() == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tpt_silicon_layout::geometry::Point;
    use tpt_silicon_layout::placement::{CellPlacement, Orientation};
    use tpt_silicon_layout::routing::Wire;

    fn layout_with_two_wires() -> Layout {
        let mut layout = Layout::new("test", Rect::new(0, 0, 50000, 50000), 2720);
        layout.placements.push(CellPlacement {
            instance_name: "u0".into(),
            cell_name: "sky130_fd_sc_hd__inv_1".into(),
            position: Point::new(1000, 3000),
            width: 480,
            orientation: Orientation::R0,
        });
        layout.routing.wires.push(Wire {
            net: 0,
            layer: 68,
            rect: Rect::new(1000, 3000, 3000, 3140),
        });
        layout.routing.wires.push(Wire {
            net: 1,
            layer: 68,
            rect: Rect::new(4000, 3000, 6000, 3140),
        });
        layout
    }

    #[test]
    fn spatial_index_builds() {
        let layout = layout_with_two_wires();
        let index = SpatialIndex::build(&layout);
        assert!(!index.is_empty());
    }

    #[test]
    fn nearby_finds_overlapping() {
        let layout = layout_with_two_wires();
        let index = SpatialIndex::build(&layout);
        let query = Rect::new(0, 0, 5000, 5000);
        let results = index.nearby(&query, 68);
        assert!(results.len() >= 2);
    }

    #[test]
    fn nearby_excludes_non_matching_layer() {
        let layout = layout_with_two_wires();
        let index = SpatialIndex::build(&layout);
        let query = Rect::new(0, 0, 5000, 5000);
        let results = index.nearby(&query, 69); // M2
        assert!(results.is_empty());
    }
}
