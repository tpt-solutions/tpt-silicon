//! Protocol-aware DRC: checks fabric-link constraints against routed traces.
//!
//! This is a *post-route* check: it assumes a placer/router has already
//! laid down `Segment`s and now we verify each link's `FabricConstraints`
//! are met. The check is purely geometric — it walks the segments per
//! `diff_p_net` and measures the routed P/N lengths, the skew between
//! them, and the spacing. Anything outside the constraints becomes a
//! `Severity::Error` violation (skew / impedance) or `Severity::Warning`
//! (close-to-the-edge).

use tpt_silicon_ir::Module;
use tpt_silicon_layout::geometry::{Point, Rect};
use tpt_silicon_layout::pcb::Segment;

use crate::report::{Severity, Violation};

#[cfg(test)]
use tpt_silicon_ir::FabricLink;

#[derive(Debug, Clone)]
pub struct RoutedPair {
    pub p_segments: Vec<Segment>,
    pub n_segments: Vec<Segment>,
}

/// Run protocol-aware DRC on every `FabricLink` in `module`. `pairs` maps
/// `link.id` to its routed pair (empty if the router never produced one).
pub fn check_protocol(module: &Module, pairs: &[(String, RoutedPair)]) -> Vec<Violation> {
    let mut out = Vec::new();
    for link in &module.fabric {
        let routed = pairs.iter().find(|(id, _)| id == &link.id).map(|(_, p)| p);
        let Some(routed) = routed else {
            continue;
        };
        let p_len = routed.p_segments.iter().map(seg_len_um).sum::<u64>();
        let n_len = routed.n_segments.iter().map(seg_len_um).sum::<u64>();
        let skew_ps = (p_len as f64 - n_len as f64).abs()
            * 0.006
            * (50.0 / link.constraints.target_impedance_ohms).sqrt();
        if skew_ps > link.constraints.max_skew_ps {
            out.push(Violation {
                rule: format!("PROTOCOL_SKEW_{}", link.id),
                severity: Severity::Error,
                location: Rect::new(0, 0, 1, 1),
                message: format!(
                    "{} skew {:.2}ps > {:.2}ps (P={}um N={}um)",
                    link.id, skew_ps, link.constraints.max_skew_ps, p_len, n_len
                ),
                auto_fix: None,
            });
        }
        if p_len > (link.constraints.max_length_mm * 1000.0) as u64 {
            out.push(Violation {
                rule: format!("PROTOCOL_LENGTH_P_{}", link.id),
                severity: Severity::Error,
                location: Rect::new(0, 0, 1, 1),
                message: format!(
                    "{} P trace {}um exceeds max {}mm",
                    link.id, p_len, link.constraints.max_length_mm
                ),
                auto_fix: None,
            });
        }
        if n_len > (link.constraints.max_length_mm * 1000.0) as u64 {
            out.push(Violation {
                rule: format!("PROTOCOL_LENGTH_N_{}", link.id),
                severity: Severity::Error,
                location: Rect::new(0, 0, 1, 1),
                message: format!(
                    "{} N trace {}um exceeds max {}mm",
                    link.id, n_len, link.constraints.max_length_mm
                ),
                auto_fix: None,
            });
        }
        // Differential pair spacing — average spacing between parallel P and N segments.
        if link.constraints.diff_pair_pitch_um > 0 {
            let min_pitch =
                min_pair_pitch_um(&routed.p_segments, &routed.n_segments).unwrap_or(u64::MAX);
            if min_pitch == u64::MAX {
                continue;
            }
            if min_pitch < link.constraints.diff_pair_pitch_um as u64 {
                out.push(Violation {
                    rule: format!("PROTOCOL_PAIR_PITCH_{}", link.id),
                    severity: Severity::Error,
                    location: Rect::new(0, 0, 1, 1),
                    message: format!(
                        "{} pair pitch {}um < target {}um",
                        link.id, min_pitch, link.constraints.diff_pair_pitch_um
                    ),
                    auto_fix: None,
                });
            } else if min_pitch < (link.constraints.diff_pair_pitch_um as u64 * 110 / 100) {
                out.push(Violation {
                    rule: format!("PROTOCOL_PAIR_PITCH_WARN_{}", link.id),
                    severity: Severity::Warning,
                    location: Rect::new(0, 0, 1, 1),
                    message: format!(
                        "{} pair pitch {}um is within 10% of target {}um",
                        link.id, min_pitch, link.constraints.diff_pair_pitch_um
                    ),
                    auto_fix: None,
                });
            }
        }
    }
    out
}

fn seg_len_um(s: &Segment) -> u64 {
    let dx = (s.start.x - s.end.x).unsigned_abs();
    let dy = (s.start.y - s.end.y).unsigned_abs();
    dx + dy
}

fn min_pair_pitch_um(p: &[Segment], n: &[Segment]) -> Option<u64> {
    let mut best: Option<u64> = None;
    for ps in p {
        for ns in n {
            if ps.layer != ns.layer {
                continue;
            }
            let d = point_seg_distance(ps.start, ps.end, ns.start)
                .min(point_seg_distance(ps.start, ps.end, ns.end));
            best = Some(best.map_or(d, |b| b.min(d)));
        }
    }
    best
}

fn point_seg_distance(a: Point, b: Point, p: Point) -> u64 {
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let len2 = (dx * dx + dy * dy) as f64;
    if len2 == 0.0 {
        return (p.x - a.x).unsigned_abs() + (p.y - a.y).unsigned_abs();
    }
    let t = (((p.x - a.x) * dx + (p.y - a.y) * dy) as f64 / len2).clamp(0.0, 1.0);
    let cx = a.x as f64 + t * dx as f64;
    let cy = a.y as f64 + t * dy as f64;
    ((p.x as f64 - cx).hypot(p.y as f64 - cy)) as u64
}

#[cfg(test)]
mod tests {
    use super::*;
    use tpt_silicon_ir::{FabricConstraints, LogicalType, ProtocolType};
    use tpt_silicon_layout::pcb::CopperLayer;

    fn link(max_skew: f64) -> FabricLink {
        FabricLink {
            id: "L".into(),
            source_pin: "U1.A".into(),
            target_pin: "U2.A".into(),
            protocol: ProtocolType::PcieGen5,
            logical: LogicalType::ZeroCopyDma,
            constraints: FabricConstraints {
                max_skew_ps: max_skew,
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

    fn seg(x0: i64, y0: i64, x1: i64, y1: i64) -> Segment {
        Segment {
            layer: CopperLayer::Top,
            width_um: 100,
            start: Point::new(x0, y0),
            end: Point::new(x1, y1),
            net: "P".into(),
        }
    }

    #[test]
    fn matched_pair_has_no_violations() {
        let mut m = Module::new("top");
        m.fabric.push(link(5.0));
        let pair = RoutedPair {
            p_segments: vec![seg(0, 0, 10_000, 0)],
            n_segments: vec![seg(0, 1_000, 10_000, 1_000)],
        };
        let v = check_protocol(&m, &[("L".into(), pair)]);
        assert!(v.is_empty(), "got {v:?}");
    }

    #[test]
    fn skew_violation_is_reported() {
        let mut m = Module::new("top");
        m.fabric.push(link(1.0));
        // P = 10000um, N = 20000um → 10000um skew → ~60ps > 1ps.
        let pair = RoutedPair {
            p_segments: vec![seg(0, 0, 10_000, 0)],
            n_segments: vec![seg(0, 0, 20_000, 0)],
        };
        let v = check_protocol(&m, &[("L".into(), pair)]);
        assert!(
            v.iter().any(|x| x.rule.starts_with("PROTOCOL_SKEW_")),
            "expected skew violation, got {v:?}"
        );
    }

    #[test]
    fn too_long_trace_reported() {
        let mut m = Module::new("top");
        m.fabric.push(link(5.0));
        let pair = RoutedPair {
            p_segments: vec![seg(0, 0, 0, 250_000_000)],
            n_segments: vec![seg(0, 1_000, 0, 250_001_000)],
        };
        let v = check_protocol(&m, &[("L".into(), pair)]);
        assert!(v.iter().any(|x| x.rule.starts_with("PROTOCOL_LENGTH")));
    }
}
