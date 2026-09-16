# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this
project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-09-17

### Added

- `Silica.toml` manifest model (`Manifest`, `PackageSpec`, `DependencySpec`, `DetailedDep`,
  `BuildConfig`) with parse/save round-tripping and version/git/path dependency specs.
- Dependency resolution (`resolve_dependencies`) over registry/git/path sources with
  circular-dependency detection, plus semver constraint matching (`version_satisfies`:
  exact, wildcard, caret, tilde, range).
- `Silica.lock` lockfile (`Lockfile`, `LockedDep`) pinning exact versions with freshness
  checking.
- Signed registry data model ("NPM for hardware"): `RegistryIndex`, `RegistryEntry`,
  `TrustStore` verification, `RegistryError`, and `hash_tarball`.
- `tpt` CLI: `init`, `add`, `remove`, `update`, `build`, `test`, `doc`, `list`, `tree`.

[0.1.0]: https://github.com/tpt-solutions/tpt-silicon/releases/tag/tpt-silicon-pkg-v0.1.0
