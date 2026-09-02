//! Declarative JSON / TOML round-trip for schematics.
//!
//! A schematic can be loaded from / saved to a single JSON file
//! (`.tpt-schematic.json`) so the design can live in git, be diffed
//! in pull requests, and trigger CI DRC on every push:
//!
//! ```text
//! $ tpt drc design.tpt-schematic.json
//! ```
//!
//! The format is the same as [`crate::Schematic`]'s serde
//! representation — no extra mapping, no version skew between the
//! library and the on-disk file. When we add a field to `Schematic`
//! the loader picks it up automatically.

use std::io;
use std::path::Path;

use crate::Schematic;

pub fn load_from_path(path: impl AsRef<Path>) -> Result<Schematic, io::Error> {
    let bytes = std::fs::read(path)?;
    serde_json::from_slice(&bytes).map_err(io::Error::other)
}

pub fn save_to_path(schem: &Schematic, path: impl AsRef<Path>) -> Result<(), io::Error> {
    let bytes = serde_json::to_vec_pretty(schem).map_err(io::Error::other)?;
    std::fs::write(path, bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_via_tempfile() {
        let dir = std::env::temp_dir().join("tpt-schematic-test");
        let _ = std::fs::create_dir_all(&dir);
        let p = dir.join("demo.tpt-schematic.json");
        let mut s = Schematic::new("demo");
        s.root_sheet_mut().add_net(crate::sheet::Net { name: "VCC".into(), waypoints: vec![] });
        save_to_path(&s, &p).unwrap();
        let back = load_from_path(&p).unwrap();
        assert_eq!(back.name, "demo");
        assert_eq!(back.nets().count(), 1);
    }
}
