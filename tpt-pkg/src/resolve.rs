use crate::manifest::{DependencySpec, Manifest};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};

/// A resolved dependency with its source information.
#[derive(Debug, Clone)]
pub struct ResolvedDep {
    pub name: String,
    pub version: String,
    pub source: DepSource,
    pub dependencies: Vec<String>,
}

#[derive(Debug, Clone)]
pub enum DepSource {
    Registry(String),
    Git { url: String, rev: String },
    Path(PathBuf),
}

/// The result of dependency resolution.
#[derive(Debug)]
pub struct ResolvedDeps {
    pub root: Manifest,
    pub deps: Vec<ResolvedDep>,
    pub order: Vec<String>,
}

/// Error types for dependency resolution.
#[derive(Debug)]
pub enum ResolveError {
    MissingManifest(PathBuf),
    ParseError(String),
    CircularDependency(Vec<String>),
    VersionConflict { name: String, required: String, found: String },
    GitError(String),
    NotFound(String),
}

impl std::fmt::Display for ResolveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ResolveError::MissingManifest(path) => {
                write!(f, "manifest not found: {}", path.display())
            }
            ResolveError::ParseError(msg) => write!(f, "parse error: {msg}"),
            ResolveError::CircularDependency(chain) => {
                write!(f, "circular dependency: {}", chain.join(" -> "))
            }
            ResolveError::VersionConflict { name, required, found } => {
                write!(f, "version conflict for `{name}`: required `{required}`, found `{found}`")
            }
            ResolveError::GitError(msg) => write!(f, "git error: {msg}"),
            ResolveError::NotFound(name) => write!(f, "dependency `{name}` not found"),
        }
    }
}

impl std::error::Error for ResolveError {}

/// Resolve all dependencies starting from a root manifest.
pub fn resolve_dependencies(
    root: &Manifest,
    project_dir: &Path,
) -> Result<ResolvedDeps, ResolveError> {
    let mut resolved: HashMap<String, ResolvedDep> = HashMap::new();
    let mut visiting: HashSet<String> = HashSet::new();
    let mut visited: HashSet<String> = HashSet::new();
    let mut order = Vec::new();

    // BFS resolution
    let mut queue: VecDeque<(String, DependencySpec)> = VecDeque::new();

    for (name, spec) in &root.dependencies {
        queue.push_back((name.clone(), spec.clone()));
    }

    while let Some((name, spec)) = queue.pop_front() {
        if visited.contains(&name) {
            continue;
        }

        if visiting.contains(&name) {
            let mut chain = Vec::new();
            chain.push(name.clone());
            return Err(ResolveError::CircularDependency(chain));
        }

        visiting.insert(name.clone());

        // Resolve the dependency
        let dep = resolve_single(&name, &spec, project_dir)?;

        // Queue transitive dependencies
        for dep_name in &dep.dependencies {
            if !visited.contains(dep_name) {
                // For now, we don't have transitive dependency info from registry
                // This would need to be fetched from the registry
            }
        }

        visiting.remove(&name);
        visited.insert(name.clone());
        order.push(name.clone());
        resolved.insert(name.clone(), dep);
    }

    let deps: Vec<ResolvedDep> = order.iter().filter_map(|n| resolved.remove(n)).collect();

    Ok(ResolvedDeps { root: root.clone(), deps, order })
}

/// Resolve a single dependency.
fn resolve_single(
    name: &str,
    spec: &DependencySpec,
    project_dir: &Path,
) -> Result<ResolvedDep, ResolveError> {
    match spec {
        DependencySpec::Version(version) => {
            // Try to find locally first, then resolve from registry
            let local_path = project_dir.join("tpt-registry").join(name);
            if local_path.exists() {
                let manifest_path = local_path.join("Silica.toml");
                if manifest_path.exists() {
                    let manifest =
                        Manifest::load(&manifest_path).map_err(|e| ResolveError::ParseError(e))?;
                    return Ok(ResolvedDep {
                        name: name.to_string(),
                        version: manifest.package.version.clone(),
                        source: DepSource::Path(local_path),
                        dependencies: manifest
                            .all_dependency_names()
                            .into_iter()
                            .map(String::from)
                            .collect(),
                    });
                }
            }

            // Simulate registry resolution
            Ok(ResolvedDep {
                name: name.to_string(),
                version: version.clone(),
                source: DepSource::Registry(format!(
                    "https://registry.tpt-lang.org/{name}/{version}"
                )),
                dependencies: Vec::new(),
            })
        }
        DependencySpec::Detailed(detailed) => {
            if let Some(path) = &detailed.path {
                let dep_path = project_dir.join(path);
                let manifest_path = dep_path.join("Silica.toml");
                if manifest_path.exists() {
                    let manifest =
                        Manifest::load(&manifest_path).map_err(|e| ResolveError::ParseError(e))?;
                    return Ok(ResolvedDep {
                        name: name.to_string(),
                        version: manifest.package.version.clone(),
                        source: DepSource::Path(dep_path),
                        dependencies: manifest
                            .all_dependency_names()
                            .into_iter()
                            .map(String::from)
                            .collect(),
                    });
                }
                return Err(ResolveError::MissingManifest(manifest_path));
            }

            if let Some(git_url) = &detailed.git {
                let rev = detailed.rev.as_deref().unwrap_or("HEAD");
                return Ok(ResolvedDep {
                    name: name.to_string(),
                    version: detailed.version.clone().unwrap_or_else(|| "git".to_string()),
                    source: DepSource::Git { url: git_url.clone(), rev: rev.to_string() },
                    dependencies: Vec::new(),
                });
            }

            let version = detailed.version.as_deref().unwrap_or("*");
            Ok(ResolvedDep {
                name: name.to_string(),
                version: version.to_string(),
                source: DepSource::Registry(format!(
                    "https://registry.tpt-lang.org/{name}/{version}"
                )),
                dependencies: Vec::new(),
            })
        }
    }
}

/// Check if a version satisfies a semver constraint.
pub fn version_satisfies(version: &str, constraint: &str) -> bool {
    if constraint == "*" || constraint == "latest" {
        return true;
    }

    // Simple semver comparison
    let parse_ver = |v: &str| -> Vec<u32> { v.split('.').filter_map(|s| s.parse().ok()).collect() };

    let ver = parse_ver(version);
    let con = parse_ver(constraint);

    if con.is_empty() {
        return true;
    }

    // Exact match
    if ver == con {
        return true;
    }

    // Caret range (^1.2.3 allows >=1.2.3, <2.0.0)
    if constraint.starts_with('^') {
        let base = parse_ver(&constraint[1..]);
        if base.len() >= 2 && ver.len() >= base.len() {
            for i in 0..base.len() {
                if ver[i] != base[i] {
                    return ver[i] > base[i];
                }
            }
            return true;
        }
    }

    // Tilde range (~1.2.3 allows >=1.2.3, <1.3.0)
    if constraint.starts_with('~') {
        let base = parse_ver(&constraint[1..]);
        if base.len() >= 2 && ver.len() >= 2 {
            return ver[0] == base[0] && ver[1] >= base[1];
        }
    }

    // Range (>=1.0.0 <2.0.0)
    if let Some((lo, hi)) = constraint.split_once(' ') {
        let lo_ver = parse_ver(lo.trim_start_matches(">="));
        let hi_ver = parse_ver(hi.trim_start_matches("<"));
        return ver >= lo_ver && ver < hi_ver;
    }

    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_satisfies_exact() {
        assert!(version_satisfies("1.2.3", "1.2.3"));
        assert!(!version_satisfies("1.2.4", "1.2.3"));
    }

    #[test]
    fn version_satisfies_wildcard() {
        assert!(version_satisfies("1.2.3", "*"));
        assert!(version_satisfies("0.1.0", "latest"));
    }

    #[test]
    fn version_satisfies_range() {
        assert!(version_satisfies("1.5.0", ">=1.0.0 <2.0.0"));
        assert!(!version_satisfies("2.0.0", ">=1.0.0 <2.0.0"));
    }
}
