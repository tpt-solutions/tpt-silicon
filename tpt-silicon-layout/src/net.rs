use serde::{Deserialize, Serialize};
use tpt_silicon_ir::NetId;

use crate::geometry::Point;

/// Maps each net to its pin locations (cell pin access points).
/// Used by both routing (as source/destination) and DRC (to verify connectivity).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetConnectivity {
    /// All pin locations across all cells.
    pub pins: Vec<PinLocation>,
    /// net_id -> indices into `pins`.
    pub net_index: Vec<Vec<usize>>,
}

impl NetConnectivity {
    pub fn new(net_count: usize) -> Self {
        Self { pins: Vec::new(), net_index: vec![Vec::new(); net_count] }
    }

    /// Add a pin location and index it by net.
    pub fn add_pin(&mut self, pin: PinLocation) {
        let idx = self.pins.len();
        if (pin.net as usize) < self.net_index.len() {
            self.net_index[pin.net as usize].push(idx);
        }
        self.pins.push(pin);
    }

    /// Get all pin locations for a given net.
    pub fn pins_for_net(&self, net: NetId) -> Vec<&PinLocation> {
        self.net_index
            .get(net as usize)
            .map(|indices| indices.iter().map(|&i| &self.pins[i]).collect())
            .unwrap_or_default()
    }
}

/// A single pin's physical location.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PinLocation {
    pub net: NetId,
    pub instance_name: String,
    pub pin_name: String,
    /// Where the pin is accessible on metal.
    pub access_point: Point,
    /// Metal layer of the access point.
    pub layer: u16,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn net_connectivity_indexing() {
        let mut nc = NetConnectivity::new(3);
        nc.add_pin(PinLocation {
            net: 0,
            instance_name: "c0".into(),
            pin_name: "A".into(),
            access_point: Point::new(100, 200),
            layer: 68,
        });
        nc.add_pin(PinLocation {
            net: 0,
            instance_name: "c0".into(),
            pin_name: "Y".into(),
            access_point: Point::new(300, 200),
            layer: 68,
        });
        nc.add_pin(PinLocation {
            net: 1,
            instance_name: "c1".into(),
            pin_name: "A".into(),
            access_point: Point::new(500, 200),
            layer: 68,
        });

        let net0_pins = nc.pins_for_net(0);
        assert_eq!(net0_pins.len(), 2);
        let net1_pins = nc.pins_for_net(1);
        assert_eq!(net1_pins.len(), 1);
        let net2_pins = nc.pins_for_net(2);
        assert_eq!(net2_pins.len(), 0);
    }
}
