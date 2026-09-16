# tpt-silicon-pkg

Package manager for TPT Silicon/Silica projects: `Silica.toml` manifests, dependency
resolution across registry/git/path sources, a `Silica.lock` lockfile, a signed-registry
data model ("NPM for hardware"), and the `tpt` CLI. Part of
[`tpt-silicon`](https://github.com/tpt-solutions/tpt-silicon).

## What it implements

- **Manifests** (`manifest` module) — `Manifest`/`PackageSpec` parse and write `Silica.toml`
  (package name/version/authors/description/edition), with `DependencySpec` supporting both
  simple version strings and `DetailedDep` (`version`, `git`, `rev`, `branch`, `path`),
  `[dev-dependencies]`, and a `BuildConfig` defaulting to `target = "skywater-130nm"`,
  `optimization = "area"`. Helpers: `load`/`parse`/`save`/`new`, `add_dependency`,
  `remove_dependency`, and per-source accessors (`version`, `git_url`, `git_ref`, `path`).
- **Resolution** (`resolve` module) — `resolve_dependencies` walks a root manifest (local
  `tpt-registry/` dir first, then path deps, git deps at `rev`/`HEAD`, or a
  `registry.tpt-lang.org` URL), detecting circular dependencies and producing `ResolvedDeps`
  with a deterministic `order`; `version_satisfies` implements exact, wildcard/`latest`,
  caret (`^`), tilde (`~`), and range (`>=x <y`) semver constraints.
- **Lockfile** (`lock` module) — `Lockfile`/`LockedDep` pin exact versions with sources,
  checksums, and dependency lists (`from_resolved`, `load`/`save` TOML round-trip,
  `is_up_to_date` freshness check against a fresh resolve).
- **Signed registry model** (`registry` module) — `RegistryIndex`/`RegistryEntry`
  (name, version, sha256, base64 ed25519 signature, signer), a `TrustStore` of pinned
  signer/public-key pairs whose `verify` rejects unknown signers, malformed signatures, and
  hash mismatches (`RegistryError`), plus `hash_tarball` for package content hashing.
- **`tpt` CLI** (`main.rs`) — subcommands `init` (scaffolds `Silica.toml`, `src/`, `tests/`,
  and a starter `main.silica`), `add`/`remove` (updating the manifest and re-locking),
  `update`, `build`, `test`, `doc`, `list`, and `tree`, walking up from the current
  directory to find the manifest.

## Installation

This is a workspace-internal crate (library plus the `tpt` binary). Within the `tpt-silicon`
workspace, depend on it by path:

```toml
[dependencies]
tpt-silicon-pkg = { path = "../tpt-silicon-pkg" }
```

## Usage

Console (from the `tpt` clap definition):

```console
$ tpt init my-design
created project `my-design`

$ tpt add tpt-silica-parse "^0.1"
added `tpt-silica-parse` = "^0.1"
updated lockfile

$ tpt list
dependencies:
  tpt-silica-parse = "^0.1"
```

Library — the surface the tests exercise:

```rust
use tpt_silicon_pkg::{version_satisfies, Lockfile, Manifest, RegistryEntry, TrustStore};

let manifest = Manifest::parse(r#"
    [package]
    name = "my-project"
    version = "0.1.0"

    [dependencies]
    tpt-silica-parse = "0.1.0"
"#)?;

assert!(version_satisfies("1.5.0", ">=1.0.0 <2.0.0"));

let lockfile = Lockfile::default(); // TOML round-trips via save/load

let mut store = TrustStore::new();
store.trust("alice", "<base64 ed25519 public key>");
store.verify(&entry)?; // RegistryEntry: rejects unknown signers / bad signatures
```

## Position in tpt-silicon

`tpt-silicon-pkg` is standalone infrastructure: it has no dependencies on other workspace
crates and sits outside the synth/place/DRC chain. It operates one level *above* the tools —
managing Silica/HDL projects (their `Silica.toml`, sources, and locked dependencies) rather
than participating in compilation, which the `tpt-silica-*` frontend and `tpt-silicon-*`
tools perform.

## Scope and limitations

Documented in the code and AGENTS.md:

- Dependency resolution against a real registry is **deferred** — per AGENTS.md,
  "Silica.toml manifest support is parsed but dependency resolution is deferred (per
  TODO.md Backlog)"; the resolver notes "we don't have transitive dependency info from
  registry" and simulates registry resolution by constructing `registry.tpt-lang.org` URLs
  without fetching. Local path/git sources resolve structurally.
- The ed25519 verifier in the registry model is an explicit **stub**: it performs the
  structural checks (base64 decode, 32/64-byte lengths) but "accepts any well-formed
  signature" — the real cryptographic check belongs to an ed25519-dalek-backed CLI
  (per the source comments).
- `hash_tarball`'s docstring says SHA-256, but the implementation hashes with std's
  `DefaultHasher` (a stable 64-bit content hash, not SHA-256).
- The CLI's `build` and `test` subcommands only enumerate `.silica` files — "in a real
  implementation, this would invoke the Silica compiler / test runner" (per `main.rs`
  comments); `doc` writes a minimal Markdown summary.

## Testing

`cargo test -p tpt-silicon-pkg` — 11 inline `#[test]` functions covering: manifest parsing
(simple/mixed version+git deps, defaults, add/remove), version-constraint matching (exact,
wildcard, range), lockfile TOML round-trip, trust-store rejection of unknown signers and
malformed signatures plus acceptance of well-formed entries through the stub verifier, and
tarball hash stability.

## License

Apache-2.0 — see `LICENSE` in the repository root.
