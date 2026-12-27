//! The files of a mag as its manifest lists them: their hashes, and the clip or photo each
//! belongs to.

use super::{text, MagRef, Photo, FIRST_PROJECT};
use crate::db::{Db, FromRow, NamedRow, Value};
use crate::error::Result;
use crate::probe::Role;

/// A file of a mag, as its manifest lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct File {
    pub rel: String,
    pub size: u64,
    pub sha256: String,
    pub mtime: String,
    pub role: Role,
}

impl FromRow for File {
    fn from_row(r: &NamedRow) -> Result<Self> {
        Ok(File {
            rel: r.text("relative_path")?,
            size: r.opt_int("size")?.unwrap_or(0).max(0) as u64,
            sha256: text(r, "sha256")?,
            mtime: text(r, "mtime")?,
            role: r.parse("role")?,
        })
    }
}

/// A mag's files, by path.
///
/// # Errors
/// A database error.
pub fn files_of(db: &Db, mag: &str) -> Result<Vec<File>> {
    db.query_as(
        "SELECT relative_path, size, sha256, mtime, role FROM files WHERE mag_id = ?1 ORDER BY relative_path",
        &[mag.into()],
    )
}

/// A file to insert (ingest's commit).
pub struct NewFile<'a> {
    pub mag_id: &'a str,
    pub rel: &'a str,
    pub size: u64,
    pub mtime: &'a str,
    pub sha256: &'a str,
    pub role: Role,
    /// The clip the file is (media), if any.
    pub clip_id: Option<&'a str>,
}

/// # Errors
/// A database error.
pub fn insert_file(db: &Db, f: &NewFile) -> Result<()> {
    db.execute(
        "INSERT INTO files(mag_id, relative_path, size, mtime, sha256, role, clip_id) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        &[
            f.mag_id.into(),
            f.rel.into(),
            f.size.into(),
            f.mtime.into(),
            f.sha256.into(),
            f.role.as_str().into(),
            Value::from(f.clip_id),
        ],
    )
    .map(drop)
}

/// What a file and its clip have, when the record of it was wrong (PLAN.md D66).
///
/// # Errors
/// A database error; call it in a transaction.
pub fn set_file_hash(db: &Db, mag: &str, rel: &str, size: u64, sha256: &str) -> Result<()> {
    let to = [mag.into(), rel.into(), size.into(), sha256.into()];
    db.execute("UPDATE files SET size = ?3, sha256 = ?4 WHERE mag_id = ?1 AND relative_path = ?2", &to)?;
    db.execute("UPDATE clips SET size = ?3, checksum = ?4 WHERE mag_id = ?1 AND relative_path = ?2", &to).map(drop)
}

/// The mags with files that are neither a clip's nor its sidecar's, by folder.
///
/// # Errors
/// A database error.
pub fn with_loose_files(db: &Db) -> Result<Vec<MagRef>> {
    db.query_as(
        &format!(
            "SELECT m.id, m.folder, {FIRST_PROJECT} FROM mags m
              WHERE EXISTS (SELECT 1 FROM files f WHERE f.mag_id = m.id AND f.role = ?1) ORDER BY m.folder"
        ),
        &[Role::Other.as_str().into()],
    )
}

/// The mags with a photo of which nothing was read, by folder: neither its time nor its size.
///
/// # Errors
/// A database error.
pub fn with_unread_photos(db: &Db) -> Result<Vec<MagRef>> {
    db.query_as(
        &format!(
            "SELECT m.id, m.folder, {FIRST_PROJECT} FROM mags m
              WHERE EXISTS (SELECT 1 FROM clips c WHERE c.mag_id = m.id AND c.kind = 'photo' AND c.width IS NULL
                              AND c.taken_at = '')
              ORDER BY m.folder"
        ),
        &[],
    )
}

/// What a photo says of itself, read after it was kept.
///
/// # Errors
/// A database error; call it in a transaction.
pub fn set_photo(db: &Db, clip: &str, p: &Photo, size: (Option<i64>, Option<i64>), now: &str) -> Result<()> {
    db.execute(
        "UPDATE clips SET taken_at = ?2, burst = ?3, camera_settings = ?4, width = ?5, height = ?6, updated_at = ?7
          WHERE id = ?1",
        &[
            clip.into(),
            p.taken_at.as_str().into(),
            p.burst.into(),
            p.settings.as_str().into(),
            size.0.into(),
            size.1.into(),
            now.into(),
        ],
    )
    .map(drop)
}

/// The file belongs to this clip after all.
///
/// # Errors
/// A database error; call it in a transaction.
pub fn set_file_clip(db: &Db, mag: &str, rel: &str, role: Role, clip: &str) -> Result<()> {
    db.execute(
        "UPDATE files SET role = ?3, clip_id = ?4 WHERE mag_id = ?1 AND relative_path = ?2",
        &[mag.into(), rel.into(), role.as_str().into(), clip.into()],
    )
    .map(drop)
}

#[cfg(test)]
mod tests {
    use super::super::tests::*;
    use super::*;

    #[test]
    fn files_are_written_and_read_in_order() {
        let (db, dir) = db("files");
        mag(&db, "m1", "p1", "20261203_B");
        clip(&db, "c1", "m1", "CLIP/C0001.MP4", None);
        for (rel, clip) in [("XML/C0001M01.XML", None), ("CLIP/C0001.MP4", Some("c1"))] {
            let f = NewFile {
                mag_id: "m1",
                rel,
                size: 7,
                mtime: "2026-12-03T09:00:00Z",
                sha256: "ab",
                role: if clip.is_some() { crate::probe::Role::Media } else { crate::probe::Role::Sidecar },
                clip_id: clip,
            };
            insert_file(&db, &f).unwrap();
        }
        let files = files_of(&db, "m1").unwrap();
        assert_eq!(files.iter().map(|f| f.rel.as_str()).collect::<Vec<_>>(), ["CLIP/C0001.MP4", "XML/C0001M01.XML"]);
        assert_eq!((files[0].size, files[0].mtime.as_str()), (7, "2026-12-03T09:00:00Z"));
        let _ = std::fs::remove_dir_all(dir);
    }
}
