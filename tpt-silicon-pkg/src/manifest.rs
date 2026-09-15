use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Manifest {
    pub package: PackageSpec,
    #[serde(default)]
    pub dependencies: HashMap<String, DependencySpec>,
    #[serde(default)]
    pub dev_dependencies: HashMap<String, DependencySpec>,
    #[serde(default)]
    pub build: BuildConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PackageSpec {
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub authors: Vec<String>,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub edition: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(untagged)]
pub enum DependencySpec {
    /// Simple version string: `"1.2.0"`
    Version(String),
    /// Detailed specification with optional fields
    Detailed(DetailedDep),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DetailedDep {
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default)]
    pub git: Option<String>,
    #[serde(default)]
    pub rev: Option<String>,
    #[serde(default)]
    pub branch: Option<String>,
    #[serde(default)]
    pub path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BuildConfig {
    #[serde(default = "default_target")]
    pub target: String,
    #[serde(default = "default_optimization")]
    pub optimization: String,
}

impl Default for BuildConfig {
    fn default() -> Self {
        BuildConfig { target: default_target(), optimization: default_optimization() }
    }
}

fn default_target() -> String {
    "skywater-130nm".to_string()
}

fn default_optimization() -> String {
    "area".to_string()
}

impl Manifest {
    /// Load a manifest from a file path.
    pub fn load(path: &Path) -> Result<Self, String> {
        let content = std::fs::read_to_string(path)
            .map_err(|e| format!("failed to read {}: {e}", path.display()))?;
        Self::parse(&content)
    }

    /// Parse a manifest from a string.
    pub fn parse(content: &str) -> Result<Self, String> {
        toml::from_str(content).map_err(|e| format!("failed to parse manifest: {e}"))
    }

    /// Save the manifest to a file.
    pub fn save(&self, path: &Path) -> Result<(), String> {
        let content = toml::to_string_pretty(self)
            .map_err(|e| format!("failed to serialize manifest: {e}"))?;
        std::fs::write(path, content)
            .map_err(|e| format!("failed to write {}: {e}", path.display()))
    }

    /// Create a new manifest with default values.
    pub fn new(name: &str) -> Self {
        Manifest {
            package: PackageSpec {
                name: name.to_string(),
                version: "0.1.0".to_string(),
                authors: Vec::new(),
                description: String::new(),
                edition: "2021".to_string(),
            },
            dependencies: HashMap::new(),
            dev_dependencies: HashMap::new(),
            build: BuildConfig::default(),
        }
    }

    /// Add a dependency.
    pub fn add_dependency(&mut self, name: &str, spec: DependencySpec) {
        self.dependencies.insert(name.to_string(), spec);
    }

    /// Remove a dependency.
    pub fn remove_dependency(&mut self, name: &str) -> bool {
        self.dependencies.remove(name).is_some()
    }

    /// Add a dev dependency.
    pub fn add_dev_dependency(&mut self, name: &str, spec: DependencySpec) {
        self.dev_dependencies.insert(name.to_string(), spec);
    }

    /// Get all dependency names.
    pub fn all_dependency_names(&self) -> Vec<&str> {
        self.dependencies.keys().chain(self.dev_dependencies.keys()).map(|s| s.as_str()).collect()
    }
}

impl DependencySpec {
    /// Get the version constraint, if any.
    pub fn version(&self) -> Option<&str> {
        match self {
            DependencySpec::Version(v) => Some(v),
            DependencySpec::Detailed(d) => d.version.as_deref(),
        }
    }

    /// Get the git URL, if any.
    pub fn git_url(&self) -> Option<&str> {
        match self {
            DependencySpec::Version(_) => None,
            DependencySpec::Detailed(d) => d.git.as_deref(),
        }
    }

    /// Get the git revision or branch, if any.
    pub fn git_ref(&self) -> Option<&str> {
        match self {
            DependencySpec::Version(_) => None,
            DependencySpec::Detailed(d) => d.rev.as_deref().or(d.branch.as_deref()),
        }
    }

    /// Get the local path, if any.
    pub fn path(&self) -> Option<&str> {
        match self {
            DependencySpec::Version(_) => None,
            DependencySpec::Detailed(d) => d.path.as_deref(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_simple_manifest() {
        let content = r#"
[package]
name = "my-project"
version = "0.1.0"
description = "A test project"

[dependencies]
tpt-silica-parse = "0.1.0"
tpt-silicon-synth = { version = "0.2.0", git = "https://github.com/example/tpt-silicon-synth" }

[dev-dependencies]
assert_cmd = "2.0"
"#;
        let manifest = Manifest::parse(content).unwrap();
        assert_eq!(manifest.package.name, "my-project");
        assert_eq!(manifest.package.version, "0.1.0");
        assert_eq!(manifest.dependencies.len(), 2);
        assert_eq!(
            manifest.dependencies["tpt-silica-parse"],
            DependencySpec::Version("0.1.0".to_string())
        );
        assert_eq!(
            manifest.dependencies["tpt-silicon-synth"],
            DependencySpec::Detailed(DetailedDep {
                version: Some("0.2.0".to_string()),
                git: Some("https://github.com/example/tpt-silicon-synth".to_string()),
                rev: None,
                branch: None,
                path: None,
            })
        );
    }

    #[test]
    fn new_manifest() {
        let manifest = Manifest::new("test-project");
        assert_eq!(manifest.package.name, "test-project");
        assert_eq!(manifest.package.version, "0.1.0");
        assert!(manifest.dependencies.is_empty());
        assert_eq!(manifest.build.target, "skywater-130nm");
        assert_eq!(manifest.build.optimization, "area");
    }

    #[test]
    fn add_remove_dependencies() {
        let mut manifest = Manifest::new("test");
        manifest.add_dependency("foo", DependencySpec::Version("1.0.0".to_string()));
        assert!(manifest.dependencies.contains_key("foo"));
        assert!(manifest.remove_dependency("foo"));
        assert!(!manifest.dependencies.contains_key("foo"));
    }
}
