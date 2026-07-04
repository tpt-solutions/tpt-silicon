//! `Silica.toml` package manifest parsing.
//!
//! Dependency *resolution* (fetching git/registry sources, building a lock
//! file) is out of scope for Phase 1 — see the Backlog in `TODO.md` for the
//! real `tpt` package manager. This module only parses the manifest shape so
//! `silica build` can read `[package]`/`[build]` settings today, and so the
//! on-disk format is already stable once dependency resolution lands.

use serde::Deserialize;
use std::collections::HashMap;
use std::path::Path;

// Dependency resolution isn't implemented yet (see module docs above), so
// several fields below are only ever read via `{:?}`/tests for now.
#[allow(dead_code)]
#[derive(Debug, Clone, Deserialize)]
pub struct Manifest {
    pub package: PackageMeta,
    #[serde(default)]
    pub dependencies: HashMap<String, DependencySpec>,
    #[serde(rename = "dev-dependencies", default)]
    pub dev_dependencies: HashMap<String, DependencySpec>,
    #[serde(default)]
    pub build: BuildConfig,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Deserialize)]
pub struct PackageMeta {
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub authors: Vec<String>,
    #[serde(default)]
    pub description: Option<String>,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum DependencySpec {
    Version(String),
    Detailed {
        #[serde(default)]
        version: Option<String>,
        #[serde(default)]
        git: Option<String>,
        #[serde(default)]
        rev: Option<String>,
    },
}

#[derive(Debug, Clone, Deserialize)]
pub struct BuildConfig {
    #[serde(default = "default_target")]
    pub target: String,
    #[serde(default = "default_optimization")]
    pub optimization: String,
}

impl Default for BuildConfig {
    fn default() -> Self {
        BuildConfig {
            target: default_target(),
            optimization: default_optimization(),
        }
    }
}

fn default_target() -> String {
    "skywater-130nm".to_string()
}

fn default_optimization() -> String {
    "area".to_string()
}

pub fn load(path: &Path) -> Result<Manifest, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("failed to read {}: {e}", path.display()))?;
    toml::from_str(&text).map_err(|e| format!("failed to parse {}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_manifest_from_spec() {
        let toml = r#"
            [package]
            name = "my-chip"
            version = "0.1.0"
            authors = ["Your Name <you@example.com>"]
            description = "My first Silica chip"

            [dependencies]
            tpt-uart = "1.2.0"
            tpt-spi = { git = "https://github.com/tpt/silica-spi", rev = "abc123" }
            riscv-core = "0.5.0"

            [dev-dependencies]
            tpt-testbench = "0.3.0"

            [build]
            target = "skywater-130nm"
            optimization = "area"
        "#;
        let manifest: Manifest = toml::from_str(toml).unwrap();
        assert_eq!(manifest.package.name, "my-chip");
        assert_eq!(manifest.dependencies.len(), 3);
        assert_eq!(manifest.build.target, "skywater-130nm");
    }

    #[test]
    fn defaults_build_config_when_absent() {
        let toml = r#"
            [package]
            name = "bare"
            version = "0.1.0"
        "#;
        let manifest: Manifest = toml::from_str(toml).unwrap();
        assert_eq!(manifest.build.target, "skywater-130nm");
        assert_eq!(manifest.build.optimization, "area");
    }
}
