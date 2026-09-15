use serde::{Deserialize, Serialize};
use tpt_silicon_ir::NetId;

use crate::geometry::{Point, Rect};

/// A horizontal or vertical wire segment on a specific metal layer.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Wire {
    pub net: NetId,
    /// GDSII layer number (M1=68, M2=69, etc.).
    pub layer: u16,
    /// Bounding box of the wire segment.
    pub rect: Rect,
}

/// A via connecting two adjacent metal layers at a point.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Via {
    pub net: NetId,
    /// Center of the via cut.
    pub position: Point,
    /// Which layer pair this via connects.
    pub via_type: ViaType,
}

/// Types of vias in SkyWater 130nm.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ViaType {
    /// LI1 to diffusion/poly.
    Contact,
    /// M1 to M2.
    Via1,
    /// M2 to M3.
    Via2,
    /// M3 to M4.
    Via3,
    /// M4 to M5.
    Via4,
}

/// Complete routing state for a design.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoutingState {
    pub wires: Vec<Wire>,
    pub vias: Vec<Via>,
    pub grid: RoutingGrid,
}

impl Default for RoutingState {
    fn default() -> Self {
        Self::new()
    }
}

impl RoutingState {
    pub fn new() -> Self {
        Self { wires: Vec::new(), vias: Vec::new(), grid: RoutingGrid::new() }
    }
}

/// Routing track definitions (pre-computed from PDK metal pitches).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoutingGrid {
    pub h_tracks: Vec<Track>,
    pub v_tracks: Vec<Track>,
    pub pitch: [i64; 5],
}

impl Default for RoutingGrid {
    fn default() -> Self {
        Self::new()
    }
}

impl RoutingGrid {
    pub fn new() -> Self {
        Self { h_tracks: Vec::new(), v_tracks: Vec::new(), pitch: [400, 480, 480, 800, 800] }
    }
}

/// A single routing track.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Track {
    /// Net assigned to this track, or None if unassigned.
    pub net: Option<NetId>,
    /// GDSII layer number.
    pub layer: u16,
    /// Fixed coordinate (y for horizontal track, x for vertical track).
    pub pos: i64,
    /// Extent along the track axis.
    pub range: std::ops::Range<i64>,
}
