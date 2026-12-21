//! `magcard.txt`: `key: value` header, `# projects` section (the mag's projects, its number
//! and name in each; PLAN.md D1–D3), `# manifest` section (fixed at ingest) and `# logging`
//! section (rewritten from the database). Format per tech spec §8.3 and PLAN.md "Mag card
//! format", "Logging on the mag card", "Implementation defaults".
//!
//! `magvault-magcard/2` (PLAN.md D3). A `/1` card is still read: its `project_uuid:` and
//! `project_name:` lines become its one project, with no number; `project_status:` and
//! `project_kind:` are dropped (the database has them). Every card written is `/2`.
//!
//! List sections use ` | ` (space, pipe, space) between fields. Fields are not trimmed,
//! so names with leading/trailing spaces survive. A field may not contain `|` or control
//! characters; such names are refused at probe time.

use crate::error::Result;
use crate::textfile::check_card_field;

pub const FORMAT: &str = "magvault-magcard/2";
/// The version before (one project, no number); still read.
pub const FORMAT_1: &str = "magvault-magcard/1";
pub const FILE_NAME: &str = "magcard.txt";
pub const SEP: &str = " | ";

/// Header keys in the order they are written. Keys found in an existing card but not
/// listed here are kept (after these) when the card is rewritten.
pub const HEADER_KEYS: &[&str] = &[
    "format",
    "mag_uuid",
    "mag_folder",
    "shoot_date",
    "camera_profile_id",
    "camera_model",
    "file_format",
    "gamma",
    "gamut",
    "location",
    "kind",
    "camera_operator",
    "primary_project",
    "source_label",
    "ingested_by",
    "ingested_at",
    "updated_at",
    "notes",
];

/// The `/1` header keys a `/1` card's project is read from; dropped from every card read.
pub const RETIRED_KEYS: &[&str] = &["project_uuid", "project_name", "project_status", "project_kind"];

/// The card's format when it is newer than this build's ([`FORMAT`]).
pub fn newer(text: &str) -> Option<String> {
    crate::textfile::newer_version(text, FORMAT)
}

pub const PROJECTS_COLUMNS: &str = "project_uuid | project_name | mag_number | display_name";
pub const MANIFEST_COLUMNS: &str = "relative_path | size | sha256 | mtime";
pub const LOGGING_COLUMNS: &str =
    "relative_path | rating | slow_motion | shot_type | tags | camera_operator | director_producer | description | technical_note";

/// One of the mag's projects (PLAN.md D3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardProject {
    pub uuid: String,
    pub name: String,
    /// The mag's number there; `None` until serve has committed the mag (and on a `/1` card).
    pub number: Option<i64>,
    /// The mag's name there (D2), as it was when the card was written; empty on a `/1` card.
    pub display_name: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ManifestRow {
    pub rel: String,
    pub size: u64,
    pub sha256: String,
    pub mtime: String,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct LoggingRow {
    pub rel: String,
    pub rating: String,
    pub slow_motion: String,
    pub shot_type: String,
    pub tags: String,
    pub camera_operator: String,
    pub director_producer: String,
    pub description: String,
    pub technical_note: String,
}

impl LoggingRow {
    fn fields(&self) -> [&str; 9] {
        [
            &self.rel,
            &self.rating,
            &self.slow_motion,
            &self.shot_type,
            &self.tags,
            &self.camera_operator,
            &self.director_producer,
            &self.description,
            &self.technical_note,
        ]
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct MagCard {
    /// Header in file order (known keys first when written).
    pub header: Vec<(String, String)>,
    /// The mag's projects, in the order it joined them (the first is the one it is named in
    /// when none is in context, D1).
    pub projects: Vec<CardProject>,
    pub manifest: Vec<ManifestRow>,
    pub logging: Vec<LoggingRow>,
}

impl MagCard {
    pub fn get(&self, key: &str) -> Option<&str> {
        self.header.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
    }

    pub fn set(&mut self, key: &str, value: impl Into<String>) {
        let value = value.into();
        match self.header.iter_mut().find(|(k, _)| k == key) {
            Some(slot) => slot.1 = value,
            None => self.header.push((key.to_string(), value)),
        }
    }

    /// The mag's first project (D1).
    pub fn first_project(&self) -> Option<&CardProject> {
        self.projects.first()
    }

    /// The card as text, always in this build's [`FORMAT`].
    pub fn render(&self) -> Result<String> {
        let mut out = String::new();
        let mut written = Vec::new();
        for key in HEADER_KEYS {
            let v = if *key == "format" { FORMAT } else { self.get(key).unwrap_or("") };
            check_card_field(&format!("magcard {key}"), v)?;
            out.push_str(&format!("{key}: {v}\n"));
            written.push(*key);
        }
        for (k, v) in &self.header {
            if !written.contains(&k.as_str()) {
                check_card_field(&format!("magcard {k}"), v)?;
                out.push_str(&format!("{k}: {v}\n"));
            }
        }
        out.push_str("\n# projects\n# ");
        out.push_str(PROJECTS_COLUMNS);
        out.push('\n');
        for p in &self.projects {
            let number = p.number.map(|n| n.to_string()).unwrap_or_default();
            for f in [&p.uuid, &p.name, &p.display_name] {
                check_card_field("projects field", f)?;
            }
            out.push_str(&[p.uuid.as_str(), &p.name, &number, &p.display_name].join(SEP));
            out.push('\n');
        }
        out.push_str("\n# manifest\n# ");
        out.push_str(MANIFEST_COLUMNS);
        out.push('\n');
        for r in &self.manifest {
            for f in [&r.rel, &r.sha256, &r.mtime] {
                check_card_field("manifest field", f)?;
            }
            out.push_str(&format!("{}{SEP}{}{SEP}{}{SEP}{}\n", r.rel, r.size, r.sha256, r.mtime));
        }
        out.push_str("\n# logging\n# ");
        out.push_str(LOGGING_COLUMNS);
        out.push('\n');
        for r in &self.logging {
            let f = r.fields();
            for v in f {
                check_card_field("logging field", v)?;
            }
            out.push_str(&f.join(SEP));
            out.push('\n');
        }
        Ok(out)
    }

    /// The card in `text`. A card of a newer version is refused, so no program of this build
    /// rewrites it and drops what that version added (PLAN.md D3, the version guard); see
    /// [`newer`].
    pub fn parse(text: &str) -> std::result::Result<MagCard, String> {
        if let Some(named) = newer(text) {
            return Err(crate::textfile::newer_refusal("the card", &named, FORMAT));
        }
        #[derive(PartialEq)]
        enum Sec {
            Header,
            Projects,
            Manifest,
            Logging,
            Unknown,
        }
        let mut card = MagCard::default();
        let mut sec = Sec::Header;
        for (n, raw) in text.lines().enumerate() {
            let line = raw.strip_suffix('\r').unwrap_or(raw);
            let lineno = n + 1;
            if line.trim().is_empty() {
                continue;
            }
            if line.starts_with('#') {
                match line.trim() {
                    "# projects" => sec = Sec::Projects,
                    "# manifest" => sec = Sec::Manifest,
                    "# logging" => sec = Sec::Logging,
                    t if t.starts_with("# ") && t.contains('|') => {} // column comment
                    t if sec == Sec::Header || t.len() < 3 => {}      // comment
                    _ => sec = Sec::Unknown,                          // future section: ignored
                }
                continue;
            }
            match sec {
                Sec::Header => {
                    let Some((k, v)) = line.split_once(':') else {
                        return Err(format!("line {lineno}: expected `key: value`"));
                    };
                    card.header.push((k.trim().to_string(), v.trim().to_string()));
                }
                Sec::Projects => card.projects.push(project_line(line, lineno)?),
                Sec::Manifest => {
                    let f: Vec<&str> = line.split(SEP).collect();
                    if f.len() != 4 || line.matches('|').count() != 3 {
                        return Err(format!("line {lineno}: manifest line needs 4 fields separated by ' | '"));
                    }
                    let size =
                        f[1].parse::<u64>().map_err(|_| format!("line {lineno}: size {:?} is not a number", f[1]))?;
                    card.manifest.push(ManifestRow { rel: f[0].into(), size, sha256: f[2].into(), mtime: f[3].into() });
                }
                Sec::Logging => {
                    let f: Vec<&str> = line.split(SEP).collect();
                    if f.len() != 9 || line.matches('|').count() != 8 {
                        return Err(format!("line {lineno}: logging line needs 9 fields separated by ' | '"));
                    }
                    card.logging.push(LoggingRow {
                        rel: f[0].into(),
                        rating: f[1].into(),
                        slow_motion: f[2].into(),
                        shot_type: f[3].into(),
                        tags: f[4].into(),
                        camera_operator: f[5].into(),
                        director_producer: f[6].into(),
                        description: f[7].into(),
                        technical_note: f[8].into(),
                    });
                }
                Sec::Unknown => {}
            }
        }
        card.read_retired_keys();
        Ok(card)
    }

    /// A `/1` card's project from its header; the retired keys leave the header either way.
    fn read_retired_keys(&mut self) {
        if self.projects.is_empty() {
            if let Some(uuid) = self.get("project_uuid").filter(|u| !u.is_empty()) {
                let name = self.get("project_name").unwrap_or("").to_string();
                let uuid = uuid.to_string();
                self.projects.push(CardProject { uuid, name, number: None, display_name: String::new() });
            }
        }
        self.header.retain(|(k, _)| !RETIRED_KEYS.contains(&k.as_str()));
    }
}

/// A `# projects` line.
fn project_line(line: &str, lineno: usize) -> std::result::Result<CardProject, String> {
    let f: Vec<&str> = line.split(SEP).collect();
    if f.len() != 4 || line.matches('|').count() != 3 {
        return Err(format!("line {lineno}: projects line needs 4 fields separated by ' | '"));
    }
    let number = match f[2] {
        "" => None,
        n => Some(n.parse::<i64>().map_err(|_| format!("line {lineno}: mag_number {n:?} is not a number"))?),
    };
    Ok(CardProject { uuid: f[0].into(), name: f[1].into(), number, display_name: f[3].into() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_newer_card_is_refused_and_an_older_unversioned_one_read() {
        let e = MagCard::parse("format: magvault-magcard/3\nmag_uuid: x\n\n# projects\na | b | 1 | c\n").unwrap_err();
        assert!(e.starts_with("the card is magvault-magcard/3, newer than this build writes"), "{e}");
        assert!(MagCard::parse("format: magvault-magcard/2\nmag_uuid: x\n").is_ok());
        assert!(MagCard::parse("mag_uuid: x\n").is_ok(), "a card without the line");
    }

    #[test]
    fn a_version_1_card_reads_as_its_one_project_and_is_written_as_version_2() {
        let v1 = "format: magvault-magcard/1\nmag_uuid: x\nproject_uuid: p1\nproject_name: Lions At Home\n\
                  project_status: open\nproject_kind: real\nnotes: n\n";
        let c = MagCard::parse(v1).unwrap();
        let one =
            CardProject { uuid: "p1".into(), name: "Lions At Home".into(), number: None, display_name: "".into() };
        assert_eq!(c.projects, std::slice::from_ref(&one));
        assert!(RETIRED_KEYS.iter().all(|k| c.get(k).is_none()), "{:?}", c.header);
        let text = c.render().unwrap();
        assert!(text.starts_with("format: magvault-magcard/2\n"), "{text}");
        assert!(text.contains(
            "\n# projects\n# project_uuid | project_name | mag_number | display_name\np1 | Lions At Home |  | \n"
        ));
        assert_eq!(MagCard::parse(&text).unwrap().projects, [one]);
        assert!(MagCard::parse("mag_uuid: x\n").unwrap().projects.is_empty(), "no project: none read");
    }

    #[test]
    fn roundtrip() {
        let mut c = MagCard::default();
        c.set("format", FORMAT);
        c.set("mag_uuid", "3f6c2a1e-9b0d-4c55-8e21-a3f9c2d41b77");
        c.set("notes", "Second unit, stage left");
        c.set("future_key", "kept");
        c.projects = vec![
            CardProject {
                uuid: "p1".into(),
                name: "Lions".into(),
                number: Some(3),
                display_name: "2025_05_20_Lions_FX6_Mag03".into(),
            },
            CardProject { uuid: "p2".into(), name: "Night".into(), number: None, display_name: "x_MagNew".into() },
        ];
        c.manifest.push(ManifestRow {
            rel: "DCIM/ clip with spaces .MOV".into(),
            size: 42,
            sha256: "ab".repeat(32),
            mtime: "2025-05-20T14:02:11Z".into(),
        });
        c.logging.push(LoggingRow {
            rel: "DCIM/x.MOV".into(),
            rating: "4".into(),
            tags: "a; b".into(),
            ..Default::default()
        });
        let text = c.render().unwrap();
        let back = MagCard::parse(&text).unwrap();
        assert_eq!(back.projects, c.projects);
        assert_eq!(back.manifest, c.manifest);
        assert_eq!(back.logging, c.logging);
        assert_eq!(back.get("future_key"), Some("kept"));
        assert_eq!(back.get("notes"), Some("Second unit, stage left"));
        assert_eq!(back.get("gamma"), Some(""));
    }

    #[test]
    fn rejects_pipes() {
        let mut c = MagCard::default();
        c.set("notes", "a | b");
        assert!(c.render().is_err());
        assert!(MagCard::parse("format: x\n\n# manifest\na | b | 1 | c | d\n").is_err());
        assert!(MagCard::parse("format: x\n\n# projects\na | b | one | c\n").is_err(), "a number");
        assert!(MagCard::parse("format: x\n\n# projects\na | b | 1\n").is_err(), "4 fields");
        c.header.clear();
        c.projects.push(CardProject { uuid: "p".into(), name: "a | b".into(), number: None, display_name: "".into() });
        assert!(c.render().is_err());
    }
}
