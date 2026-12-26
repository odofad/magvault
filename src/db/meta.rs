//! The `meta` table: one text value per key. Only this module reads or writes it, and its
//! keys are spelled here only (rulebook §14, §15). Callers use the typed getters and setters.

use super::{Db, FromRow, NamedRow};
use crate::error::{Error, Result};

/// The keys of `meta`.
mod key {
    pub const SCHEMA_VERSION: &str = "schema_version";
    /// `yes` while the encoder queue is paused (survives a serve restart).
    pub const ENCODER_PAUSED: &str = "encoder_paused";
    /// The running serve's encoder backend line.
    pub const ENCODER_BACKEND: &str = "encoder_backend";
    /// `ok` or `missing`: whether the running serve finds ffmpeg.
    pub const ENCODER_FFMPEG: &str = "encoder_ffmpeg";
    /// The encoder settings the running serve read from magvault.conf at start.
    pub const ENCODER_SETTINGS: &str = "encoder_settings";
    /// Mags whose every hash a reconcile read and found right, one `<ISO time> <folder>` a
    /// line, until serve has taken note of them.
    pub const VERIFIED: &str = "verified";
    /// Mags with an integrity problem not put right yet, written as [`VERIFIED`].
    pub const DAMAGED: &str = "damaged";
}

/// One `meta` value.
struct MetaValue {
    value: String,
}

impl FromRow for MetaValue {
    fn from_row(row: &NamedRow) -> Result<Self> {
        Ok(MetaValue { value: row.text("value")? })
    }
}

/// `<ISO time> <folder>` lines read as folder and time.
fn folders_and_times(text: &str) -> Vec<(String, String)> {
    let one = |l: &str| l.split_once(' ').map(|(at, folder)| (folder.to_string(), at.to_string()));
    text.lines().filter_map(one).collect()
}

/// What the running serve recorded about its encoder (all `None` before a serve ran).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EncoderLive {
    pub backend: Option<String>,
    /// `Some(false)`: serve did not find ffmpeg.
    pub ffmpeg_found: Option<bool>,
    pub settings: Option<String>,
}

impl Db {
    fn meta(&self, key: &str) -> Result<Option<String>> {
        Ok(self.query_one_as::<MetaValue>("SELECT value FROM meta WHERE key = ?1", &[key.into()])?.map(|m| m.value))
    }

    fn set_meta(&self, key: &str, value: &str) -> Result<()> {
        self.execute(
            "INSERT INTO meta(key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            &[key.into(), value.into()],
        )
        .map(|_| ())
    }

    /// Write `value` only when it differs (serve's encoder loop records every second).
    fn set_meta_if_changed(&self, key: &str, value: &str) -> Result<()> {
        if self.meta(key)?.as_deref() == Some(value) {
            return Ok(());
        }
        self.set_meta(key, value)
    }

    /// Create the keys a new database starts with (kept when they exist).
    pub(super) fn init_meta(&self, schema_version: i64) -> Result<()> {
        // A database from before 2026-12-20 also has `catalog_seq`, a change counter only
        // ingest raised; the catalogue is a full copy instead (PLAN.md D46). Left, unread.
        let v = schema_version.to_string();
        self.execute("INSERT OR IGNORE INTO meta(key, value) VALUES (?1, ?2)", &[key::SCHEMA_VERSION.into(), v.into()])
            .map(drop)
    }

    /// The schema version (0 when it is not recorded).
    ///
    /// # Errors
    /// A database error, or a value that is not a number.
    pub fn schema_version(&self) -> Result<i64> {
        match self.meta(key::SCHEMA_VERSION)? {
            None => Ok(0),
            Some(v) => v.trim().parse().map_err(|_| Error::new(format!("meta.schema_version is not a number: {v:?}"))),
        }
    }

    /// Record the schema version (migrations).
    ///
    /// # Errors
    /// A database error.
    pub(super) fn set_schema_version(&self, v: i64) -> Result<()> {
        self.set_meta(key::SCHEMA_VERSION, &v.to_string())
    }

    /// A mag checked out whole at `at` (ISO time), for serve to take note of.
    ///
    /// # Errors
    /// A database error.
    pub fn record_verified(&self, folder: &str, at: &str) -> Result<()> {
        self.execute(
            "INSERT INTO meta(key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = value || excluded.value",
            &[key::VERIFIED.into(), format!("{at} {folder}\n").into()],
        )
        .map(drop)
    }

    /// The mags that checked out since the last call: folder and when, oldest first.
    ///
    /// # Errors
    /// A database error.
    pub fn take_verified(&self) -> Result<Vec<(String, String)>> {
        let Some(text) = self.meta(key::VERIFIED)? else { return Ok(Vec::new()) };
        // Only what was read: a mag recorded in between stays for the next call.
        self.execute("DELETE FROM meta WHERE key = ?1 AND value = ?2", &[key::VERIFIED.into(), text.as_str().into()])?;
        Ok(folders_and_times(&text))
    }

    /// The mags with an integrity problem not put right yet: folder and when it was seen.
    ///
    /// # Errors
    /// A database error.
    pub fn damaged(&self) -> Result<Vec<(String, String)>> {
        Ok(self.meta(key::DAMAGED)?.map(|t| folders_and_times(&t)).unwrap_or_default())
    }

    /// Replace the list [`Db::damaged`] gives.
    ///
    /// # Errors
    /// A database error.
    pub fn set_damaged(&self, mags: &[(String, String)]) -> Result<()> {
        self.set_meta(key::DAMAGED, &mags.iter().map(|(folder, at)| format!("{at} {folder}\n")).collect::<String>())
    }

    /// The encoder queue is paused.
    ///
    /// # Errors
    /// A database error.
    pub fn encoder_paused(&self) -> Result<bool> {
        Ok(self.meta(key::ENCODER_PAUSED)?.as_deref() == Some("yes"))
    }

    /// Pause the encoder queue (a running job finishes; no new job starts).
    ///
    /// # Errors
    /// A database error.
    pub fn pause_encoder(&self) -> Result<()> {
        self.set_meta(key::ENCODER_PAUSED, "yes")
    }

    /// Resume the encoder queue.
    ///
    /// # Errors
    /// A database error.
    pub fn resume_encoder(&self) -> Result<()> {
        self.set_meta(key::ENCODER_PAUSED, "no")
    }

    /// What the running serve recorded about its encoder.
    ///
    /// # Errors
    /// A database error.
    pub fn encoder_live(&self) -> Result<EncoderLive> {
        Ok(EncoderLive {
            backend: self.meta(key::ENCODER_BACKEND)?,
            ffmpeg_found: self.meta(key::ENCODER_FFMPEG)?.map(|v| v != "missing"),
            settings: self.meta(key::ENCODER_SETTINGS)?,
        })
    }

    /// Record serve's encoder backend line (written only when it changed).
    ///
    /// # Errors
    /// A database error.
    pub fn record_encoder_backend(&self, line: &str) -> Result<()> {
        self.set_meta_if_changed(key::ENCODER_BACKEND, line)
    }

    /// Record whether serve finds ffmpeg: its path, or `None` (written only when it changed).
    ///
    /// # Errors
    /// A database error.
    pub fn record_encoder_ffmpeg(&self, ffmpeg: Option<&std::path::Path>) -> Result<()> {
        self.set_meta_if_changed(key::ENCODER_FFMPEG, if ffmpeg.is_some() { "ok" } else { "missing" })
    }

    /// Record the encoder settings serve started with (written only when they changed).
    ///
    /// # Errors
    /// A database error.
    pub fn record_encoder_settings(&self, settings: &str) -> Result<()> {
        self.set_meta_if_changed(key::ENCODER_SETTINGS, settings)
    }
}

#[cfg(test)]
mod tests {
    use super::super::Db;
    use super::EncoderLive;

    fn db(name: &str) -> (Db, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("magvault-meta-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let db = Db::open(&dir.join("t.sqlite")).unwrap();
        crate::db::ensure_schema(&db).unwrap();
        (db, dir)
    }

    #[test]
    fn typed_values_round_trip_and_keep_their_stored_text() {
        let (db, dir) = db("typed");
        assert_eq!(db.schema_version().unwrap(), crate::db::SCHEMA_VERSION);
        assert!(!db.encoder_paused().unwrap());
        db.pause_encoder().unwrap();
        assert!(db.encoder_paused().unwrap());
        assert_eq!(db.encoder_live().unwrap(), EncoderLive::default());
        db.record_encoder_backend("GPU · default-320p-gpu · /dev/dri/renderD128").unwrap();
        db.record_encoder_ffmpeg(None).unwrap();
        db.record_encoder_settings("encoder: gpu").unwrap();
        let live = db.encoder_live().unwrap();
        assert_eq!(live.backend.as_deref(), Some("GPU · default-320p-gpu · /dev/dri/renderD128"));
        assert_eq!((live.ffmpeg_found, live.settings.as_deref()), (Some(false), Some("encoder: gpu")));
        // The stored text is what earlier builds wrote and read (a format: rulebook §8).
        assert_eq!(db.meta("encoder_paused").unwrap().as_deref(), Some("yes"));
        assert_eq!(db.meta("encoder_ffmpeg").unwrap().as_deref(), Some("missing"));
        db.resume_encoder().unwrap();
        db.record_encoder_ffmpeg(Some(std::path::Path::new("/usr/bin/ffmpeg"))).unwrap();
        assert_eq!(db.meta("encoder_paused").unwrap().as_deref(), Some("no"));
        assert_eq!(db.meta("encoder_ffmpeg").unwrap().as_deref(), Some("ok"));
        db.record_verified("20261201_a", "t1").unwrap();
        db.record_verified("20261201_a", "t2").unwrap();
        let both = ["t1", "t2"].map(|t| ("20261201_a".to_string(), t.to_string()));
        assert_eq!(db.take_verified().unwrap(), both);
        assert!(db.take_verified().unwrap().is_empty(), "once");
        assert_eq!(db.schema_version().unwrap(), crate::db::SCHEMA_VERSION);
        let _ = std::fs::remove_dir_all(dir);
    }
}
