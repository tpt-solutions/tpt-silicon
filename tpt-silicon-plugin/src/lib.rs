//! Plugin system for TPT Silicon: extensible passes, lint rules, and codegen backends.

pub mod accel_riscv;
pub mod accel_systolic;
pub mod low_power;

use tpt_silicon_ir::Module;
use tpt_silicon_layout::Layout;
use tpt_silicon_pdk::Pdk;

/// Error type for plugin pass failures.
#[derive(Debug, thiserror::Error)]
pub enum PluginError {
    #[error("pass `{0}` failed: {1}")]
    PassFailed(String, String),
    #[error("incompatible IR: {0}")]
    IncompatibleIr(String),
}

// ---------------------------------------------------------------------------
// Synthesis pass trait
// ---------------------------------------------------------------------------

/// A single transformation on a module during `tpt-silicon-synth`.
pub trait Pass: Send + Sync {
    fn name(&self) -> &str;
    fn run(&self, module: &mut Module) -> Result<bool, PluginError>;
}

/// Wrapper that turns a named closure into a [`Pass`].
pub struct FnPass {
    pass_name: String,
    func: Box<dyn Fn(&mut Module) -> bool + Send + Sync>,
}

impl FnPass {
    pub fn new(
        name: impl Into<String>,
        func: impl Fn(&mut Module) -> bool + Send + Sync + 'static,
    ) -> Self {
        Self { pass_name: name.into(), func: Box::new(func) }
    }
}

impl Pass for FnPass {
    fn name(&self) -> &str {
        &self.pass_name
    }
    fn run(&self, module: &mut Module) -> Result<bool, PluginError> {
        Ok((self.func)(module))
    }
}

// ---------------------------------------------------------------------------
// Placement pass trait
// ---------------------------------------------------------------------------

/// A transformation step in the `tpt-silicon-place` pipeline.
///
/// Uses `&dyn Pdk` (not generics) so it remains object-safe and can be
/// stored in `Box<dyn PlacePass>`.
pub trait PlacePass: Send + Sync {
    fn name(&self) -> &str;
    fn run(&self, module: &Module, layout: &mut Layout, pdk: &dyn Pdk)
        -> Result<bool, PluginError>;
}

// ---------------------------------------------------------------------------
// Lint rule trait
// ---------------------------------------------------------------------------

/// Severity of a lint finding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Severity {
    Info,
    Warning,
    Error,
}

/// A single lint finding produced by a rule.
#[derive(Debug, Clone)]
pub struct Finding {
    pub rule: &'static str,
    pub severity: Severity,
    pub line: u32,
    pub column: u32,
    pub message: String,
}

/// A custom lint rule that can be registered with the lint tools.
pub trait LintRule: Send + Sync {
    fn name(&self) -> &'static str;
    fn phase(&self) -> &'static str;
    fn run(&self, source: &str) -> Vec<Finding>;
}

// ---------------------------------------------------------------------------
// Plugin trait
// ---------------------------------------------------------------------------

/// Top-level plugin interface. A plugin bundles one or more passes, lint rules,
/// and metadata into a single registrable unit.
pub trait Plugin: Send + Sync {
    fn id(&self) -> &str;
    fn display_name(&self) -> &str;
    fn version(&self) -> &str;

    fn synth_passes(&self) -> Vec<Box<dyn Pass>> {
        Vec::new()
    }
    fn place_passes(&self) -> Vec<Box<dyn PlacePass>> {
        Vec::new()
    }
    fn lint_rules(&self) -> Vec<Box<dyn LintRule>> {
        Vec::new()
    }
}

// ---------------------------------------------------------------------------
// Plugin registry
// ---------------------------------------------------------------------------

/// Central registry that holds loaded plugins and provides access to their passes.
pub struct PluginRegistry {
    plugins: Vec<Box<dyn Plugin>>,
}

impl Default for PluginRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl PluginRegistry {
    pub fn new() -> Self {
        Self { plugins: Vec::new() }
    }

    pub fn register(&mut self, plugin: Box<dyn Plugin>) {
        self.plugins.push(plugin);
    }

    /// Collect all synthesis passes from all registered plugins.
    pub fn synth_passes(&self) -> Vec<Box<dyn Pass>> {
        self.plugins.iter().flat_map(|p| p.synth_passes()).collect()
    }

    /// Collect all placement passes from all registered plugins.
    pub fn place_passes(&self) -> Vec<Box<dyn PlacePass>> {
        self.plugins.iter().flat_map(|p| p.place_passes()).collect()
    }

    /// Collect all lint rules from all registered plugins.
    pub fn lint_rules(&self) -> Vec<Box<dyn LintRule>> {
        self.plugins.iter().flat_map(|p| p.lint_rules()).collect()
    }

    pub fn len(&self) -> usize {
        self.plugins.len()
    }

    pub fn is_empty(&self) -> bool {
        self.plugins.is_empty()
    }

    pub fn find(&self, id: &str) -> Option<&dyn Plugin> {
        self.plugins.iter().find(|p| p.id() == id).map(|b| b.as_ref())
    }
}

// ---------------------------------------------------------------------------
// Built-in plugin: specialized optimizers
// ---------------------------------------------------------------------------

/// Built-in plugin that bundles all specialized optimizer passes.
pub struct SpecializedPlugin;

impl Plugin for SpecializedPlugin {
    fn id(&self) -> &'static str {
        "specialized-optimizers"
    }

    fn display_name(&self) -> &'static str {
        "Specialized Optimizers (AI-accelerator, RISC-V, low-power)"
    }

    fn version(&self) -> &'static str {
        env!("CARGO_PKG_VERSION")
    }

    fn synth_passes(&self) -> Vec<Box<dyn Pass>> {
        vec![
            Box::new(accel_systolic::SystolicArrayPass),
            Box::new(accel_riscv::RiscvDecodePass),
            Box::new(low_power::ClockGatingPass),
            Box::new(low_power::PowerDomainPass),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_len_and_find() {
        let mut reg = PluginRegistry::new();
        assert!(reg.is_empty());
        reg.register(Box::new(SpecializedPlugin));
        assert_eq!(reg.len(), 1);
        assert!(reg.find("specialized-optimizers").is_some());
        assert!(reg.find("nonexistent").is_none());
    }

    #[test]
    fn specialized_plugin_provides_passes() {
        let p = SpecializedPlugin;
        assert_eq!(p.synth_passes().len(), 4);
        assert!(p.place_passes().is_empty());
        assert!(p.lint_rules().is_empty());
    }

    #[test]
    fn fn_pass_wraps_closure() {
        let pass = FnPass::new("test-pass", |m| {
            m.body.clear();
            true
        });
        assert_eq!(pass.name(), "test-pass");
    }
}
