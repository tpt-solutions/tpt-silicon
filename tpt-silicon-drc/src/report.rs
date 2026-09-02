use serde::{Deserialize, Serialize};

use tpt_silicon_layout::geometry::Rect;

/// Severity of a DRC violation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Severity {
    Error,
    Warning,
    Info,
}

/// Suggested auto-fix for a violation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum AutoFix {
    /// Increase width to minimum.
    IncreaseWidth { target_nm: u32 },
    /// Add spacing between two shapes.
    AddSpacing { gap_nm: u32 },
    /// Widen via enclosure.
    WidenEnclosure { layer: u16, target_nm: u32 },
}

/// A single DRC violation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Violation {
    /// Rule identifier (e.g., "MIN_WIDTH_M1", "MIN_SPACING_M2").
    pub rule: String,
    pub severity: Severity,
    /// Bounding box of the violation location.
    pub location: Rect,
    /// Human-readable description.
    pub message: String,
    /// Suggested fix, if available.
    pub auto_fix: Option<AutoFix>,
}

/// Summary of DRC check results.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DrcSummary {
    pub total_violations: usize,
    pub errors: usize,
    pub warnings: usize,
    pub info: usize,
    pub rules_checked: usize,
    pub polygons_checked: usize,
}

/// Complete DRC check result.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DrcResult {
    pub violations: Vec<Violation>,
    pub summary: DrcSummary,
}

impl DrcResult {
    /// Format violations as human-readable text.
    pub fn fmt_text(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!(
            "DRC: {} violations ({} errors, {} warnings, {} info)\n",
            self.summary.total_violations,
            self.summary.errors,
            self.summary.warnings,
            self.summary.info
        ));
        for v in &self.violations {
            out.push_str(&format!("  [{:?}] {}: {}\n", v.severity, v.rule, v.message));
        }
        out
    }

    /// Serialize violations as JSON.
    pub fn fmt_json(&self) -> String {
        serde_json::to_string_pretty(&self.violations).unwrap_or_default()
    }
}
