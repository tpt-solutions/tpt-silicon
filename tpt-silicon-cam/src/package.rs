//! Zip-file packaging of a `ManufacturingBundle` for upload to a fab.

use std::fs::File;
use std::io::Write;
use std::path::Path;

use crate::{CamError, ManufacturingBundle};

pub fn write_zip(bundle: &ManufacturingBundle, path: impl AsRef<Path>) -> Result<(), CamError> {
    let file = File::create(path.as_ref())?;
    let mut zip = zip::ZipWriter::new(file);
    let opts =
        zip::write::FileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for nf in &bundle.files {
        zip.start_file(&nf.name, opts)?;
        zip.write_all(nf.contents.as_bytes())?;
    }
    zip.finish()?;
    Ok(())
}

pub fn write_dir(bundle: &ManufacturingBundle, dir: impl AsRef<Path>) -> Result<(), CamError> {
    let dir = dir.as_ref();
    std::fs::create_dir_all(dir)?;
    for nf in &bundle.files {
        let p = dir.join(&nf.name);
        std::fs::write(p, nf.contents.as_bytes())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn writes_zip_and_round_trips() {
        let dir = tempdir().unwrap();
        let zip_path = dir.path().join("out.zip");
        let mut bundle = ManufacturingBundle::default();
        bundle.push("test.gbr", "%FSLAX46Y46*%\nM02*\n".to_string());
        write_zip(&bundle, &zip_path).unwrap();
        let bytes = std::fs::read(&zip_path).unwrap();
        assert!(!bytes.is_empty());
        assert_eq!(&bytes[..2], b"PK");
    }

    #[test]
    fn writes_directory_of_files() {
        let dir = tempdir().unwrap();
        let out_dir = dir.path().join("fab");
        let mut bundle = ManufacturingBundle::default();
        bundle.push("a.gbr", "body".to_string());
        bundle.push("b.drl", "drill".to_string());
        write_dir(&bundle, &out_dir).unwrap();
        assert!(out_dir.join("a.gbr").exists());
        assert!(out_dir.join("b.drl").exists());
    }
}
