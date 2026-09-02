//! Parametric rules — DRY-style rule definitions referenced by name from
//! `NetIntent.rule_ref` and `ComponentIntent`. Rules can encode either
//! *fab constraints* (e.g. "minimum 0.2mm trace-to-pad spacing") or
//! *intent* (e.g. "this polygon is a thermal-relief spoke, not a solid
//! pour"). The fab's CAM tool reads the same rules the designer wrote,
//! so what the DRC passes locally is what the fab will accept.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ParametricRule {
    pub name: String,
    pub kind: RuleKind,
    pub severity: Severity,
    /// Free-form parameters — `min_width_mm`, `target_impedance_ohms`,
    /// etc. Each `RuleKind` documents which keys it reads.
    pub params: std::collections::BTreeMap<String, RuleValue>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Severity {
    Error,
    Warning,
    Info,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value")]
pub enum RuleValue {
    Float(f64),
    Int(i64),
    Str(String),
    Bool(bool),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RuleKind {
    MinTraceWidth,
    MinClearance,
    MinAnnularRing,
    ThermalRelief,
    ImpedanceTarget,
    DifferentialPair,
    EdgeCopper,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rule_round_trip() {
        let mut p = std::collections::BTreeMap::new();
        p.insert("min_width_mm".into(), RuleValue::Float(0.2));
        let r = ParametricRule {
            name: "trace".into(),
            kind: RuleKind::MinTraceWidth,
            severity: Severity::Error,
            params: p,
        };
        let s = serde_json::to_string(&r).unwrap();
        let back: ParametricRule = serde_json::from_str(&s).unwrap();
        assert_eq!(r, back);
    }
}
