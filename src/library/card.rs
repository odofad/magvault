//! `exportcard.txt` (PLAN.md "exportcard.txt"): an export's header and its clips, in the
//! export's folder. Rewritten from the database on every change; the card it replaces is
//! kept as `exportcard.txt.backup` (one previous version only).

use crate::error::Result;
use crate::textfile::{atomic_write, check_card_field, version_line, versioned};
use std::path::Path;

pub const FILE_NAME: &str = "exportcard.txt";
pub const BACKUP_NAME: &str = "exportcard.txt.backup";
/// The version line (rulebook §17).
pub const FORMAT: &str = "magvault-exportcard/1";
pub const CLIP_COLUMNS: &str = "mag_folder | original_filename | source_path | optional_in | optional_out";
const SEP: &str = " | ";
/// Header keys, in the order written.
const HEADER: [&str; 8] =
    ["name", "project_uuid", "project_name", "created", "created_by", "updated", "started", "notes"];

/// One clip on the card.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CardClip {
    pub mag_folder: String,
    pub original_filename: String,
    pub source_path: String,
    pub in_point: String,
    pub out_point: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExportCard {
    pub name: String,
    pub project_uuid: String,
    pub project_name: String,
    pub created: String,
    pub created_by: String,
    pub updated: String,
    /// When `e` started the export (empty before).
    pub started: String,
    pub notes: String,
    pub clips: Vec<CardClip>,
}

impl ExportCard {
    fn header(&self) -> [&str; 8] {
        [
            &self.name,
            &self.project_uuid,
            &self.project_name,
            &self.created,
            &self.created_by,
            &self.updated,
            &self.started,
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
        out.push_str(&format!("\n# clips\n# {CLIP_COLUMNS}\n"));
        for c in &self.clips {
            let f = [&c.mag_folder, &c.original_filename, &c.source_path, &c.in_point, &c.out_point];
            for v in f {
                check_card_field("export card clip field", v)?;
            }
            out.push_str(&f.map(String::as_str).join(SEP));
            out.push('\n');
        }
        Ok(out)
    }

    /// A card as written, with or without its version line.
    pub fn parse(text: &str) -> std::result::Result<ExportCard, String> {
        let text = versioned(text, FORMAT)?;
        let mut card = ExportCard::default();
        let mut in_clips = false;
        for (n, line) in text.lines().enumerate() {
            let line = line.strip_suffix('\r').unwrap_or(line);
            if line.trim().is_empty() || (line.starts_with('#') && line.trim() != "# clips") {
                continue;
            }
            if line.trim() == "# clips" {
                in_clips = true;
            } else if in_clips {
                card.clips.push(clip_line(line).ok_or_else(|| format!("line {}: a clip line needs 5 fields", n + 1))?);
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
            "started" => &mut self.started,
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
            atomic_write(&dir.join(BACKUP_NAME), &old)?;
        }
        atomic_write(&path, text.as_bytes())
    }
}

fn clip_line(line: &str) -> Option<CardClip> {
    let f: Vec<&str> = line.split(SEP).collect();
    if f.len() != 5 || line.matches('|').count() != 4 {
        return None;
    }
    Some(CardClip {
        mag_folder: f[0].into(),
        original_filename: f[1].into(),
        source_path: f[2].into(),
        in_point: f[3].trim().into(),
        out_point: f[4].trim().into(),
    })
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
            clips: vec![
                CardClip {
                    mag_folder: "20261118_abc".into(),
                    original_filename: "clip001.MOV".into(),
                    source_path: "/srv/mags/20261118_abc/clip001.MOV".into(),
                    ..Default::default()
                },
                CardClip {
                    mag_folder: "20261118_abc".into(),
                    original_filename: "clip002.MOV".into(),
                    source_path: "/srv/mags/20261118_abc/A/clip002.MOV".into(),
                    in_point: "00:01:12".into(),
                    out_point: "00:01:45".into(),
                },
            ],
            ..Default::default()
        }
    }

    #[test]
    fn the_card_reads_back_with_or_without_its_version_line() {
        let text = card().render().unwrap();
        assert!(text.starts_with("format: magvault-exportcard/1\nname: Bamba-Cutaways\n"), "{text}");
        assert!(text.contains("# clips\n# mag_folder | original_filename | source_path | optional_in | optional_out\n"));
        assert!(text.contains("20261118_abc | clip001.MOV | /srv/mags/20261118_abc/clip001.MOV |  | \n"));
        assert_eq!(ExportCard::parse(&text), Ok(card()));
        let bare = text.strip_prefix("format: magvault-exportcard/1\n").unwrap();
        assert_eq!(ExportCard::parse(bare), Ok(card()));
        assert!(ExportCard::parse("format: magvault-exportcard/2\n").is_err());
        assert!(ExportCard::parse("name: x\n# clips\na | b\n").unwrap_err().contains("5 fields"));
        let bad = ExportCard { notes: "a | b".into(), ..card() };
        assert!(bad.render().is_err());
    }

    #[test]
    fn a_write_keeps_the_card_before_as_the_one_backup() {
        let dir = std::env::temp_dir().join(format!("mv-exportcard-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut c = ExportCard { clips: Vec::new(), ..card() };
        c.write(&dir).unwrap();
        assert!(!dir.join(BACKUP_NAME).exists(), "nothing to back up the first time");
        c.clips = card().clips;
        c.write(&dir).unwrap();
        assert_eq!(ExportCard::read(&dir).unwrap().clips.len(), 2);
        let backup = ExportCard::parse(&std::fs::read_to_string(dir.join(BACKUP_NAME)).unwrap()).unwrap();
        assert!(backup.clips.is_empty(), "the backup is the card before");
        c.started = "2026-12-08T21:00:00Z".into();
        c.write(&dir).unwrap();
        let backup = ExportCard::parse(&std::fs::read_to_string(dir.join(BACKUP_NAME)).unwrap()).unwrap();
        assert_eq!((backup.clips.len(), backup.started.as_str()), (2, ""), "one previous version only");
        // The version guard (PLAN.md D3): a newer card is never written over.
        let newer = "format: magvault-exportcard/2\nname: Cuts\nlater: kept\n";
        std::fs::write(dir.join(FILE_NAME), newer).unwrap();
        assert!(c.write(&dir).unwrap_err().msg().contains("magvault-exportcard/2, newer than this build"));
        assert_eq!(std::fs::read_to_string(dir.join(FILE_NAME)).unwrap(), newer);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
