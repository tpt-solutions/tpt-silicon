use crate::resolve::{DepSource, ResolvedDep};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;

/// A lockfile that pins exact dependency versions for reproducible builds.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Lockfile {
    pub version: u32,
    pub dependencies: HashMap<String, LockedDep>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LockedDep {
    pub version: String,
    #[serde(default)]
    pub source: Option<String>,
    #[serde(default)]
    pub checksum: Option<String>,
    #[serde(default)]
    pub dependencies: Vec<String>,
}

impl Default for Lockfile {
    fn default() -> Self {
        Lockfile { version: 1, dependencies: HashMap::new() }
    }
}

impl Lockfile {
    /// Load a lockfile from a path.
    pub fn load(path: &Path) -> Option<Self> {
        let content = std::fs::read_to_string(path).ok()?;
        toml::from_str(&content).ok()
    }

    /// Save the lockfile to a path.
    pub fn save(&self, path: &Path) -> Result<(), String> {
        let content = toml::to_string_pretty(self)
            .map_err(|e| format!("failed to serialize lockfile: {e}"))?;
        std::fs::write(path, content)
            .map_err(|e| format!("failed to write {}: {e}", path.display()))
    }

    /// Create a lockfile from resolved dependencies.
    pub fn from_resolved(deps: &[ResolvedDep]) -> Self {
        let mut dependencies = HashMap::new();
        for dep in deps {
            let source_str = match &dep.source {
                DepSource::Registry(url) => Some(url.clone()),
                DepSource::Git { url, rev } => Some(format!("{url}@{rev}")),
                DepSource::Path(path) => Some(format!("path:{}", path.display())),
            };
            dependencies.insert(
                dep.name.clone(),
                LockedDep {
                    version: dep.version.clone(),
                    source: source_str,
                    checksum: None,
                    dependencies: dep.dependencies.clone(),
                },
            );
        }
        Lockfile { version: 1, dependencies }
    }

    /// Check if the lockfile is up-to-date with resolved dependencies.
    pub fn is_up_to_date(&self, deps: &[ResolvedDep]) -> bool {
        for dep in deps {
            if let Some(locked) = self.dependencies.get(&dep.name) {
                if locked.version != dep.version {
                    return false;
                }
            } else {
                return false;
            }
        }
        self.dependencies.len() == deps.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lockfile_roundtrip() {
        let mut lockfile = Lockfile::default();
        lockfile.dependencies.insert(
            "foo".to_string(),
            LockedDep {
                version: "1.2.3".to_string(),
                source: Some("https://registry.tpt-lang.org/foo/1.2.3".to_string()),
                checksum: None,
                dependencies: Vec::new(),
            },
        );

        let content = toml::to_string_pretty(&lockfile).unwrap();
        let parsed: Lockfile = toml::from_str(&content).unwrap();
        assert_eq!(lockfile, parsed);
    }
}
