//! Toggle coverage: for each signal bit, did simulation ever observe it at
//! both a known 0 and a known 1? This is the simplest of the code-coverage
//! metrics `spec.txt` §4.8 lists (line/branch/toggle/FSM); toggle coverage
//! is the one that maps directly onto `tpt-silicon-sim`'s per-net `Value` state
//! without needing source-level line/branch instrumentation, which would
//! require carrying `tpt-silicon-ir` provenance back to Silica/Verilog source
//! spans — out of scope here. Line/branch/FSM coverage are tracked as
//! future work.

use std::collections::HashMap;
use tpt_silicon_ir::{Module, NetId};
use tpt_silicon_sim::Value;

#[derive(Debug, Clone, Copy, Default)]
struct BitCoverage {
    saw_0: bool,
    saw_1: bool,
}

pub struct ToggleCoverage {
    /// (name, width) per net, snapshotted at construction so the tracker
    /// doesn't need to keep borrowing the `Module` while its owning
    /// `Simulator` is mutated between samples.
    signals: Vec<(String, u32)>,
    bits: HashMap<(NetId, u32), BitCoverage>,
}

impl ToggleCoverage {
    pub fn new(module: &Module) -> Self {
        let signals = module.signals.iter().map(|s| (s.name.clone(), s.ty.width)).collect();
        ToggleCoverage { signals, bits: HashMap::new() }
    }

    pub fn sample(&mut self, state: &HashMap<NetId, Value>) {
        for (&net, value) in state {
            for bit in 0..value.width {
                let (v, unknown, hiz) = value.bit(bit);
                if unknown || hiz {
                    continue;
                }
                let entry = self.bits.entry((net, bit)).or_default();
                if v {
                    entry.saw_1 = true;
                } else {
                    entry.saw_0 = true;
                }
            }
        }
    }

    pub fn report(&self) -> CoverageReport {
        let mut total_bits = 0u32;
        let mut covered_bits = 0u32;
        let mut per_signal = Vec::new();
        for (net, (name, width)) in self.signals.iter().enumerate() {
            let net = net as NetId;
            let mut sig_total = 0u32;
            let mut sig_covered = 0u32;
            for bit in 0..*width {
                sig_total += 1;
                total_bits += 1;
                if let Some(c) = self.bits.get(&(net, bit)) {
                    if c.saw_0 && c.saw_1 {
                        sig_covered += 1;
                        covered_bits += 1;
                    }
                }
            }
            per_signal.push(SignalCoverage {
                name: name.clone(),
                total_bits: sig_total,
                covered_bits: sig_covered,
            });
        }
        CoverageReport { total_bits, covered_bits, per_signal }
    }
}

pub struct SignalCoverage {
    pub name: String,
    pub total_bits: u32,
    pub covered_bits: u32,
}

pub struct CoverageReport {
    pub total_bits: u32,
    pub covered_bits: u32,
    pub per_signal: Vec<SignalCoverage>,
}

impl CoverageReport {
    pub fn percent(&self) -> f64 {
        if self.total_bits == 0 {
            100.0
        } else {
            100.0 * self.covered_bits as f64 / self.total_bits as f64
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tpt_silicon_ir::{Signal, SignalKind, Ty};

    #[test]
    fn reports_full_coverage_after_seeing_both_values() {
        let mut m = Module::new("M");
        m.signals.push(Signal {
            name: "a".into(),
            kind: SignalKind::Wire,
            ty: Ty::bit(),
            init: None,
        });
        let mut cov = ToggleCoverage::new(&m);

        let mut s0 = HashMap::new();
        s0.insert(0u32, Value::from_u128(0, 1));
        cov.sample(&s0);
        let report = cov.report();
        assert_eq!(report.covered_bits, 0);

        let mut s1 = HashMap::new();
        s1.insert(0u32, Value::from_u128(1, 1));
        cov.sample(&s1);
        let report = cov.report();
        assert_eq!(report.covered_bits, 1);
        assert_eq!(report.percent(), 100.0);
    }

    #[test]
    fn unknown_bits_do_not_count_as_toggled() {
        let mut m = Module::new("M");
        m.signals.push(Signal {
            name: "a".into(),
            kind: SignalKind::Wire,
            ty: Ty::bit(),
            init: None,
        });
        let mut cov = ToggleCoverage::new(&m);
        let mut s = HashMap::new();
        s.insert(0u32, Value::x(1));
        cov.sample(&s);
        assert_eq!(cov.report().covered_bits, 0);
    }
}
