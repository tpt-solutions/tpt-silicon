pub mod lock;
pub mod manifest;
pub mod resolve;

pub use lock::Lockfile;
pub use manifest::{DependencySpec, DetailedDep, Manifest, PackageSpec};
pub use resolve::{resolve_dependencies, ResolvedDeps};
