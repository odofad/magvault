//! Mags and their clips in the database. [`store`] owns the `mags` and `clips` tables;
//! the catalog (magcards, reconcile), ingest, serve, the encoder, the Project manager and
//! the TUI read and write them through it.

pub mod names;
pub mod rerate;
pub mod shown;
pub mod store;

use std::path::Path;

/// Is the folder of a mag still in the mags root (a cold mag that is "warm & cold")?
///
/// # Errors
/// The folder cannot be looked at (not a missing one): "no" would hide a missing
/// permission.
pub fn on_server(mags: &Path, folder: &str) -> crate::error::Result<bool> {
    match std::fs::metadata(mags.join(folder)) {
        Ok(meta) => Ok(meta.is_dir()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => crate::bail!("cannot read the mag folder {folder} in mags: {e}"),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_mag_folder_is_there_missing_or_unreadable() {
        let d = crate::testkit::scratch("mag-on-server");
        std::fs::create_dir(d.join("20261201_a")).unwrap();
        std::fs::write(d.join("20261201_f"), b"x").unwrap();
        assert!(super::on_server(&d, "20261201_a").unwrap());
        assert!(!super::on_server(&d, "20261201_b").unwrap(), "missing: no");
        assert!(!super::on_server(&d, "20261201_f").unwrap(), "a file: no");
        // Below a file stands in for a missing permission: not "not found".
        let e = super::on_server(&d.join("20261201_f"), "x").unwrap_err().to_string();
        assert!(e.starts_with("cannot read the mag folder x in mags: "), "{e}");
        let _ = std::fs::remove_dir_all(&d);
    }
}
