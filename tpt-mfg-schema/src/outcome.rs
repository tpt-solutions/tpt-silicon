//! `TestOutcome` — RFC-003's extension of the outcome schema for the test &
//! assembly stage: per-die bin results keyed to the wafer map, the bin
//! distribution under RFC-002 §4.4's minimum-cohort rule, and post-assembly
//! package measurements reusing the [`ElectricalMeasurement`] shape.

use crate::report::ElectricalMeasurement;
use crate::wafer::WaferDieMap;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Bin/yield summary for the test & assembly stage.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BinDistribution {
    pub total_tested: u32,
    pub total_passed: u32,
    pub yield_fraction: f64,
    /// Dies per hardware bin.
    pub hard_bins: BTreeMap<u16, BinCount>,
    /// Dies per software bin.
    pub soft_bins: BTreeMap<u16, BinCount>,
}

/// One bucket of the bin distribution, with its privacy state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct BinCount {
    pub count: u32,
    /// True once [`BinDistribution::redact_below_cohort`] suppressed the
    /// exact count (bucket too small to publish under the cohort rule).
    pub withheld: bool,
}

impl BinDistribution {
    /// The empty distribution.
    pub fn empty() -> BinDistribution {
        BinDistribution {
            total_tested: 0,
            total_passed: 0,
            yield_fraction: 0.0,
            hard_bins: BTreeMap::new(),
            soft_bins: BTreeMap::new(),
        }
    }

    /// RFC-002 §4.4 minimum-cohort rule, applied at the source: any bin
    /// bucket with fewer than `min_cohort` dies gets its exact count
    /// withheld before the report leaves the OSAT, so "an aggregate of one
    /// data point" never ships. spec3's placeholder for the shared pipeline
    /// is N ≥ 5; purely-local consumers can pass 1.
    pub fn redact_below_cohort(&mut self, min_cohort: u32) {
        for bucket in self.hard_bins.values_mut().chain(self.soft_bins.values_mut()) {
            if bucket.count < min_cohort {
                bucket.withheld = true;
            }
        }
    }

    /// The publishable count of a bucket: exact when not withheld, otherwise
    /// the cohort lower bound ("at least this many, no more detail").
    pub fn publishable_count(bucket: &BinCount, min_cohort: u32) -> u32 {
        if bucket.withheld {
            min_cohort
        } else {
            bucket.count
        }
    }
}

/// The RFC-003 §2C test & assembly outcome, carried inside
/// [`ManufacturingTrack::TestAssembly`](crate::report::ManufacturingTrack::TestAssembly)
/// — not a parallel file format.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TestOutcome {
    /// Per-die bin result keyed by physical wafer location, carried through
    /// unmodified from the design-side layout output (RFC-003 §5 decision).
    pub wafer_map: WaferDieMap,
    /// Yield by bin category, aggregated per spec3 §4.4's minimum-cohort
    /// rule.
    pub bin_summary: BinDistribution,
    /// Post-assembly package test, same measurement shape as the fab
    /// stage's `electrical_test`.
    pub package_test: Vec<ElectricalMeasurement>,
}

impl TestOutcome {
    /// An empty outcome (schema round-trips, placeholder reports).
    pub fn empty() -> TestOutcome {
        TestOutcome {
            wafer_map: WaferDieMap::rectangular("EMPTY", 1, 1, 1.0, 1.0),
            bin_summary: BinDistribution::empty(),
            package_test: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cohort_redaction_withholds_small_buckets() {
        let fresh = || BinDistribution {
            total_tested: 25,
            total_passed: 23,
            yield_fraction: 0.92,
            hard_bins: [
                (1u16, BinCount { count: 23, withheld: false }),
                (10u16, BinCount { count: 1, withheld: false }),
                (11u16, BinCount { count: 1, withheld: false }),
            ]
            .into_iter()
            .collect(),
            soft_bins: [
                (1u16, BinCount { count: 23, withheld: false }),
                (10u16, BinCount { count: 1, withheld: false }),
            ]
            .into_iter()
            .collect(),
        };
        let mut distribution = fresh();
        distribution.redact_below_cohort(5);
        assert_eq!(BinDistribution::publishable_count(&distribution.hard_bins[&1], 5), 23);
        assert_eq!(BinDistribution::publishable_count(&distribution.hard_bins[&10], 5), 5);
        assert!(distribution.hard_bins[&10].withheld);
        assert!(!distribution.hard_bins[&1].withheld);

        // N=1 means nothing is ever withheld.
        let mut full = fresh();
        full.redact_below_cohort(1);
        assert!(!full.hard_bins.values().any(|b| b.withheld));
    }
}
