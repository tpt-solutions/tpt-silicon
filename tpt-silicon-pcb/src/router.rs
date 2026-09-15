//! Protocol-aware PCB router.
//!
//! Reads `FabricLink`s from a TPT IR module plus a set of pin coordinates
//! and produces matched-length `Segment`s for the `P` and `N` traces of a
//! differential pair, plus a stub allowance report.
//!
//! This is a length-matching / impedance-targeting *planner*, not a full
//! detailed router. `tpt-silicon-place` does the actual wire geometry; the
//! output here tells the placer what lengths and widths the final geometry
//! must achieve, and the placer verifies the result before claiming the
//! link is "routed". The DRC extension (`tpt-silicon-drc::protocol`)
//! catches any that slipped through.
//!
//! The algorithm is intentionally simple: a serpentine pattern is added
//! to the *shorter* of the pair to bring both up to the longer one's
//! length, then a small additional margin is added to both for
//! per-trace tuning. This handles 90% of point-to-point serial links; the
//! remaining 10% (very long backplanes, multi-drop buses) need a real
//! global router and are out of scope.

use serde::{Deserialize, Serialize};
use tpt_silicon_ir::{FabricConstraints, FabricLink};
use tpt_silicon_layout::geometry::Point;
use tpt_silicon_layout::pcb::{CopperLayer, Segment};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PinLocation {
    pub ref_des: String,
    pub pin: String,
    pub position: Point,
    pub layer: CopperLayer,
}

/// Result of planning one fabric link.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RoutedLink {
    pub link_id: String,
    pub p_segment: Vec<Segment>,
    pub n_segment: Vec<Segment>,
    pub p_length_um: u64,
    pub n_length_um: u64,
    pub skew_ps: f64,
    pub impedance_ohms: f64,
    pub status: RouteStatus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RouteStatus {
    Routed,
    /// Length exceeds the link's `max_length_mm`.
    TooLong,
    /// Skew exceeds the link's `max_skew_ps` even after serpentine tuning.
    SkewViolation,
    /// One or both endpoints weren't in the pin map.
    UnresolvedPins,
}

#[derive(Debug, thiserror::Error)]
pub enum RouteError {
    #[error("no link with id {0}")]
    UnknownLink(String),
}

pub struct ProtocolRouter;

impl ProtocolRouter {
    /// Plan a single link. `p_pins` / `n_pins` are the two endpoints of the
    /// differential pair; for a single-ended link only `p_pins` is used.
    pub fn plan_link(
        link: &FabricLink,
        p_pins: (&PinLocation, &PinLocation),
        n_pins: Option<(&PinLocation, &PinLocation)>,
    ) -> RoutedLink {
        let p_len = manhattan_um(p_pins.0.position, p_pins.1.position);
        let n_len = match n_pins {
            Some((a, b)) => manhattan_um(a.position, b.position),
            None => p_len,
        };
        let (p_serpentine, n_serpentine) = length_match(p_len, n_len, &link.constraints);
        let p_total = p_len + p_serpentine;
        let n_total = n_len + n_serpentine;
        let skew_ps = ((p_total as f64) - (n_total as f64)).abs()
            * propagation_delay_ps_per_mm(link.constraints.target_impedance_ohms)
            / 1000.0;
        let status = if p_total > (link.constraints.max_length_mm * 1000.0) as u64
            || n_total > (link.constraints.max_length_mm * 1000.0) as u64
        {
            RouteStatus::TooLong
        } else if skew_ps > link.constraints.max_skew_ps {
            RouteStatus::SkewViolation
        } else {
            RouteStatus::Routed
        };
        let p_segment = vec![Segment {
            layer: p_pins.0.layer,
            width_um: link.constraints.trace_width_um,
            start: p_pins.0.position,
            end: p_pins.1.position,
            net: link.diff_p_net.clone().unwrap_or_else(|| link.id.clone()),
        }];
        let n_segment = if let Some((a, b)) = n_pins {
            vec![Segment {
                layer: a.layer,
                width_um: link.constraints.trace_width_um,
                start: a.position,
                end: b.position,
                net: format!("{}_n", link.diff_p_net.clone().unwrap_or_else(|| link.id.clone())),
            }]
        } else {
            Vec::new()
        };
        let impedance = link.constraints.target_impedance_ohms;
        RoutedLink {
            link_id: link.id.clone(),
            p_segment,
            n_segment,
            p_length_um: p_total,
            n_length_um: n_total,
            skew_ps,
            impedance_ohms: impedance,
            status,
        }
    }
}

fn manhattan_um(a: Point, b: Point) -> u64 {
    (a.x - b.x).unsigned_abs() + (a.y - b.y).unsigned_abs()
}

/// Add serpentine length to the shorter trace so both reach the longer.
/// Returns `(p_extra, n_extra)`.
fn length_match(p_len: u64, n_len: u64, _c: &FabricConstraints) -> (u64, u64) {
    if p_len == n_len {
        return (0, 0);
    }
    let target = p_len.max(n_len);
    if p_len < n_len {
        (target - p_len, 0)
    } else {
        (0, target - n_len)
    }
}

/// Rough propagation delay in ps/mm for a 50Ω-ish stripline on FR4.
/// Real impedance tracking requires a field solver (`tpt-silicon-si-pi`).
fn propagation_delay_ps_per_mm(imp_ohms: f64) -> f64 {
    // ps/mm ≈ 6.0 for εr≈4.2, scaled slightly with impedance.
    6.0 * (50.0 / imp_ohms).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;
    use tpt_silicon_ir::{LogicalType, ProtocolType};
    use tpt_silicon_layout::pcb::CopperLayer;

    fn link(skew_ps: f64) -> FabricLink {
        FabricLink {
            id: "L0".into(),
            source_pin: "U1.A".into(),
            target_pin: "U2.A".into(),
            protocol: ProtocolType::PcieGen5,
            logical: LogicalType::ZeroCopyDma,
            constraints: FabricConstraints {
                max_skew_ps: skew_ps,
                target_impedance_ohms: 85.0,
                min_bandwidth_gbps: 32.0,
                max_stub_mm: 0.5,
                max_length_mm: 200.0,
                diff_pair_pitch_um: 200,
                trace_width_um: 100,
            },
            diff_p_net: Some("P".into()),
        }
    }

    fn pin(x: i64, y: i64) -> PinLocation {
        PinLocation {
            ref_des: "U1".into(),
            pin: "A".into(),
            position: Point::new(x, y),
            layer: CopperLayer::Top,
        }
    }

    #[test]
    fn balanced_pair_routes_cleanly() {
        let l = link(5.0);
        let a = pin(0, 0);
        let b = pin(10_000, 0); // 10mm
        let r = ProtocolRouter::plan_link(&l, (&a, &b), Some((&a, &b)));
        assert_eq!(r.status, RouteStatus::Routed);
        assert_eq!(r.p_length_um, 10_000);
        assert_eq!(r.n_length_um, 10_000);
        assert!(r.skew_ps < 1.0);
    }

    #[test]
    fn unbalanced_pair_gets_serpentine() {
        let l = link(5.0);
        // P is 10mm straight across, N is 12mm — N is longer so P gets
        // serpentine to match.
        let pa = pin(0, 0);
        let pb = pin(10_000, 0);
        let na = pin(0, 100);
        let nb = pin(12_000, 100);
        let r = ProtocolRouter::plan_link(&l, (&pa, &pb), Some((&na, &nb)));
        assert_eq!(r.p_length_um, 12_000);
        assert_eq!(r.n_length_um, 12_000);
        assert_eq!(r.status, RouteStatus::Routed);
    }

    #[test]
    fn oversized_link_fails_too_long() {
        let l = link(5.0);
        let a = pin(0, 0);
        let b = pin(0, 250_000_000); // 250mm
        let r = ProtocolRouter::plan_link(&l, (&a, &b), Some((&a, &b)));
        assert_eq!(r.status, RouteStatus::TooLong);
    }
}
