pub mod lock;
pub mod manifest;
pub mod registry;
pub mod resolve;

pub use lock::Lockfile;
pub use manifest::{DependencySpec, DetailedDep, Manifest, PackageSpec};
pub use registry::{
    hash_tarball, RegistryEntry, RegistryError, RegistryIndex, RegistryResult, TrustStore,
};
pub use resolve::{resolve_dependencies, ResolvedDeps};
