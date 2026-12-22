//! `exportcard.txt` (PLAN.md "exportcard.txt", D35): an export's header and its mags, each
//! with where its copy stands, in the export's folder. Rewritten from the database on every
//! change; the card it replaces is kept as `exportcard.txt.backup` (one previous version
//! only). `/1` listed clips; those exports went with schema 11.

use crate::error::Result;
use crate::textfile::{atomic_write_mode, check_card_field, version_line, versioned};
use std::path::Path;

pub const FILE_NAME: &str = "exportcard.txt";
pub const BACKUP_NAME: &str = "exportcard.txt.backup";
/// The version line (rulebook §17).
pub const FORMAT: &str = "magvault-exportcard/2";
pub const MAG_COLUMNS: &str = "mag_folder | state";
const SEP: &str = " | ";
/// Header keys, in the order written.
const HEADER: [&str; 7] = ["name", "project_uuid", "project_name", "created", "created_by", "updated", "notes"];

/// One mag on the card: its folder (as ingested, the folder's name in the export) and its
/// copy state (`queued`, `pulling`, `copying`, `done`, `failed`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CardMag {
    pub folder: String,
    pub state: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExportCard {
    pub name: String,
    pub project_uuid: String,
    pub project_name: String,
    pub created: String,
    pub created_by: String,
    pub updated: String,
    pub notes: String,
    pub mags: Vec<CardMag>,
}

impl ExportCard {
    fn header(&self) -> [&str; 7] {
        [
            &self.name,
            &self.project_uuid,
            &self.project_name,
            &self.created,
            &self.created_by,
            &self.updated,
            &self.notes,
        ]
    }

    /// # Errors
    /// A value that cannot go on a card line (`|` or a control character).
    pub fn render(&self) -> Result<String> {
        let mut out = version_line(FORMAT);
        for (k, v) in HEADER.iter().zip(self.header()) {
            check_card_field(&format!("export card {k}"), v)?;
            out.push_str(&format!("{k}: {v}\n"));
        }
        out.push_str(&format!("\n# mags\n# {MAG_COLUMNS}\n"));
        for m in &self.mags {
            check_card_field("export card mag folder", &m.folder)?;
            check_card_field("export card mag state", &m.state)?;
            out.push_str(&format!("{}{SEP}{}\n", m.folder, m.state));
        }
        Ok(out)
    }

    /// A card as written, with or without its version line.
    pub fn parse(text: &str) -> std::result::Result<ExportCard, String> {
        let text = versioned(text, FORMAT)?;
        let mut card = ExportCard::default();
        let mut in_mags = false;
        for (n, line) in text.lines().enumerate() {
            let line = line.strip_suffix('\r').unwrap_or(line);
            if line.trim().is_empty() || (line.starts_with('#') && line.trim() != "# mags") {
                continue;
            }
            if line.trim() == "# mags" {
                in_mags = true;
            } else if in_mags {
                let (folder, state) =
                    line.split_once(SEP).ok_or_else(|| format!("line {}: a mag line needs 2 fields", n + 1))?;
                card.mags.push(CardMag { folder: folder.trim().into(), state: state.trim().into() });
            } else if let Some((k, v)) = line.split_once(':') {
                card.set(k.trim(), v.trim());
            } else {
                return Err(format!("line {}: expected `key: value`", n + 1));
            }
        }
        Ok(card)
    }

    fn set(&mut self, key: &str, v: &str) {
        let slot = match key {
            "name" => &mut self.name,
            "project_uuid" => &mut self.project_uuid,
            "project_name" => &mut self.project_name,
            "created" => &mut self.created,
            "created_by" => &mut self.created_by,
            "updated" => &mut self.updated,
            "notes" => &mut self.notes,
            // A key a later version adds: not read by this one.
            _ => return,
        };
        *slot = v.to_string();
    }

    /// The card in the export folder `dir`, if it can be read.
    pub fn read(dir: &Path) -> Option<ExportCard> {
        ExportCard::load(dir).ok().flatten()
    }

    /// The card in `dir`: `None` when there is no card or it does not parse.
    ///
    /// # Errors
    /// The card is there but cannot be read (a permission, a folder in its place).
    pub fn load(dir: &Path) -> std::io::Result<Option<ExportCard>> {
        match std::fs::read_to_string(dir.join(FILE_NAME)) {
            Ok(text) => Ok(ExportCard::parse(&text).ok()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// Write the card into `dir`; the card there before is kept as the backup.
    ///
    /// # Errors
    /// A field that cannot go on the card, a card there of a newer version, or the files
    /// cannot be written.
    pub fn write(&self, dir: &Path) -> Result<()> {
        let text = self.render()?;
        let path = dir.join(FILE_NAME);
        if path.is_file() {
            let old = std::fs::read(&path).map_err(|e| {
                crate::error::Error::with(crate::error::ErrorKind::Io, format!("cannot read {}: {e}", path.display()))
            })?;
            // The version guard (PLAN.md D3): a newer card is never written over.
            if let Some(named) = crate::textfile::newer_version(&String::from_utf8_lossy(&old), FORMAT) {
                crate::bail!("{}", crate::textfile::newer_refusal(&path.display().to_string(), &named, FORMAT));
            }
            // 0640, as every file of an export (D38): the bins group reads it, others do not.
            atomic_write_mode(&dir.join(BACKUP_NAME), &old, 0o640)?;
        }
        atomic_write_mode(&path, text.as_bytes(), 0o640)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card() -> ExportCard {
        ExportCard {
            name: "Bamba-Cutaways".into(),
            project_uuid: "cce28b9f-0000-4000-8000-000000000001".into(),
            project_name: "Bamba".into(),
            created: "2026-12-08T20:00:00Z".into(),
            created_by: "odofad".into(),
            updated: "2026-12-08T20:05:00Z".into(),
            mags: vec![
                CardMag { folder: "20261118_Serengeti_FX6_video_abc".into(), state: "done".into() },
                CardMag { folder: "20261119_abc".into(), state: "pulling".into() },
            ],
            ..Default::default()
        }
    }

    #[test]
    fn the_card_reads_back_with_or_without_its_version_line() {
        let text = card().render().unwrap();
        assert!(text.starts_with("format: magvault-exportcard/2\nname: Bamba-Cutaways\n"), "{text}");
        assert!(text.contains("# mags\n# mag_folder | state\n20261118_Serengeti_FX6_video_abc | done\n"), "{text}");
        assert_eq!(ExportCard::parse(&text), Ok(card()));
        let bare = text.strip_prefix("format: magvault-exportcard/2\n").unwrap();
        assert_eq!(ExportCard::parse(bare), Ok(card()));
        assert!(ExportCard::parse("format: magvault-exportcard/1\n").is_err(), "a clip-list card is not read");
        assert!(ExportCard::parse("name: x\n# mags\njust-a-folder\n").unwrap_err().contains("2 fields"));
        let bad = ExportCard { notes: "a | b".into(), ..card() };
        assert!(bad.render().is_err());
    }

    #[test]
    fn a_write_keeps_the_card_before_as_the_one_backup() {
        let dir = std::env::temp_dir().join(format!("mv-exportcard-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut c = ExportCard { mags: Vec::new(), ..card() };
        c.write(&dir).unwrap();
        assert!(!dir.join(BACKUP_NAME).exists(), "nothing to back up the first time");
        c.mags = card().mags;
        c.write(&dir).unwrap();
        assert_eq!(ExportCard::read(&dir).unwrap().mags.len(), 2);
        use std::os::unix::fs::PermissionsExt;
        let mode = |n: &str| std::fs::metadata(dir.join(n)).unwrap().permissions().mode() & 0o777;
        assert_eq!((mode(FILE_NAME), mode(BACKUP_NAME)), (0o640, 0o640), "as every file of an export");
        let backup = ExportCard::parse(&std::fs::read_to_string(dir.join(BACKUP_NAME)).unwrap()).unwrap();
        assert!(backup.mags.is_empty(), "the backup is the card before");
        c.notes = "for the edit".into();
        c.write(&dir).unwrap();
        let backup = ExportCard::parse(&std::fs::read_to_string(dir.join(BACKUP_NAME)).unwrap()).unwrap();
        assert_eq!((backup.mags.len(), backup.notes.as_str()), (2, ""), "one previous version only");
        // The version guard (PLAN.md D3): a newer card is never written over.
        let newer = "format: magvault-exportcard/3\nname: Cuts\nlater: kept\n";
        std::fs::write(dir.join(FILE_NAME), newer).unwrap();
        assert!(c.write(&dir).unwrap_err().msg().contains("magvault-exportcard/3, newer than this build"));
        assert_eq!(std::fs::read_to_string(dir.join(FILE_NAME)).unwrap(), newer);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
