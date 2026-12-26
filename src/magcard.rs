//! `magcard.txt`: `key: value` header, `# projects` section (the mag's projects, its number
//! and name in each; PLAN.md D1–D3), `# manifest` section (fixed at ingest) and `# logging`
//! section (rewritten from the database). Format per tech spec §8.3 and PLAN.md "Mag card
//! format", "Logging on the mag card", "Implementation defaults".
//!
//! `magvault-magcard/3` (PLAN.md D39: Logging's fields and the `# notes` section). A `/2`
//! card is still read: its `# logging` lines had other fields and are left out (the database
//! has the logging). So is a `/1` card (D3): its `project_uuid:` and `project_name:` lines
//! become its one project, with no number; `project_status:` and `project_kind:` are dropped.
//! Every card written is `/3`.
//!
//! List sections use ` | ` (space, pipe, space) between fields. Fields are not trimmed,
//! so names with leading/trailing spaces survive. A field may not contain `|` or control
//! characters; such names are refused at probe time.

use crate::error::Result;
use crate::textfile::check_card_field;

pub const FORMAT: &str = "magvault-magcard/3";
/// The versions before, still read: `/2` (other logging fields, no notes) and `/1` (one
/// project, no number).
pub const OLDER_FORMATS: [&str; 2] = ["magvault-magcard/2", "magvault-magcard/1"];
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
    "relative_path | name | type | size | movements | people | animals | location | rating | slow_motion | description";
/// `relative_path` is empty for a note on the whole mag.
pub const NOTES_COLUMNS: &str = "at | by | relative_path | text";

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

/// A clip's logging as the card shows it: a snapshot, written by `cliplog::Lists::card_row`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LoggingRow {
    pub rel: String,
    /// The clip's readable name (`Clip_005` until it is logged).
    pub name: String,
    pub kind: String,
    pub size: String,
    pub movements: String,
    /// `John Smith (<id>); …`; the animals too.
    pub people: String,
    pub animals: String,
    pub location: String,
    pub rating: String,
    pub slow_motion: String,
    pub description: String,
}

impl LoggingRow {
    fn fields(&self) -> [&str; 11] {
        [
            &self.rel,
            &self.name,
            &self.kind,
            &self.size,
            &self.movements,
            &self.people,
            &self.animals,
            &self.location,
            &self.rating,
            &self.slow_motion,
            &self.description,
        ]
    }
}

/// A note on a clip, or on the mag (`rel` empty).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct NoteRow {
    pub at: String,
    pub by: String,
    pub rel: String,
    pub text: String,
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
    pub notes: Vec<NoteRow>,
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
        out.push_str("\n# notes\n# ");
        out.push_str(NOTES_COLUMNS);
        out.push('\n');
        for n in &self.notes {
            let f = [n.at.as_str(), &n.by, &n.rel, &n.text];
            for v in f {
                check_card_field("notes field", v)?;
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
            Notes,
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
                    // An older card's lines are other fields.
                    "# logging" => sec = if card.get("format") == Some(FORMAT) { Sec::Logging } else { Sec::Unknown },
                    "# notes" => sec = Sec::Notes,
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
                Sec::Manifest => card.manifest.push(manifest_line(line, lineno)?),
                Sec::Logging => card.logging.push(logging_line(line, lineno)?),
                Sec::Notes => card.notes.push(note_line(line, lineno)?),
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

/// A `# manifest` line.
fn manifest_line(line: &str, lineno: usize) -> std::result::Result<ManifestRow, String> {
    let f: Vec<&str> = line.split(SEP).collect();
    if f.len() != 4 || line.matches('|').count() != 3 {
        return Err(format!("line {lineno}: manifest line needs 4 fields separated by ' | '"));
    }
    let size = f[1].parse::<u64>().map_err(|_| format!("line {lineno}: size {:?} is not a number", f[1]))?;
    Ok(ManifestRow { rel: f[0].into(), size, sha256: f[2].into(), mtime: f[3].into() })
}

/// A `# notes` line.
fn note_line(line: &str, lineno: usize) -> std::result::Result<NoteRow, String> {
    let f: Vec<&str> = line.split(SEP).collect();
    let [at, by, rel, text] = f.as_slice() else {
        return Err(format!("line {lineno}: notes line needs 4 fields separated by ' | '"));
    };
    Ok(NoteRow { at: at.to_string(), by: by.to_string(), rel: rel.to_string(), text: text.to_string() })
}

/// A `# logging` line.
fn logging_line(line: &str, lineno: usize) -> std::result::Result<LoggingRow, String> {
    let f: Vec<String> = line.split(SEP).map(String::from).collect();
    let n = f.len();
    let [rel, name, kind, size, movements, people, animals, location, rating, slow_motion, description] =
        <[String; 11]>::try_from(f)
            .map_err(|_| format!("line {lineno}: logging line needs 11 fields separated by ' | ', not {n}"))?;
    Ok(LoggingRow { rel, name, kind, size, movements, people, animals, location, rating, slow_motion, description })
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
        let e = MagCard::parse("format: magvault-magcard/4\nmag_uuid: x\n\n# projects\na | b | 1 | c\n").unwrap_err();
        assert!(e.starts_with("the card is magvault-magcard/4, newer than this build writes"), "{e}");
        assert!(MagCard::parse("format: magvault-magcard/3\nmag_uuid: x\n").is_ok());
        assert!(MagCard::parse("mag_uuid: x\n").is_ok(), "a card without the line");
    }

    #[test]
    fn a_version_1_card_reads_as_its_one_project_and_is_written_as_this_one() {
        let v1 = "format: magvault-magcard/1\nmag_uuid: x\nproject_uuid: p1\nproject_name: Lions At Home\n\
                  project_status: open\nproject_kind: real\nnotes: n\n";
        let c = MagCard::parse(v1).unwrap();
        let one =
            CardProject { uuid: "p1".into(), name: "Lions At Home".into(), number: None, display_name: "".into() };
        assert_eq!(c.projects, std::slice::from_ref(&one));
        assert!(RETIRED_KEYS.iter().all(|k| c.get(k).is_none()), "{:?}", c.header);
        let text = c.render().unwrap();
        assert!(text.starts_with("format: magvault-magcard/3\n"), "{text}");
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
            movements: "zoom; pan".into(),
            ..Default::default()
        });
        let note = |rel: &str| NoteRow { at: "t".into(), by: "op".into(), rel: rel.into(), text: "wind; noise".into() };
        c.notes = vec![note(""), note("DCIM/x.MOV")];
        let text = c.render().unwrap();
        let back = MagCard::parse(&text).unwrap();
        assert_eq!(back.projects, c.projects);
        assert_eq!(back.manifest, c.manifest);
        assert_eq!((&back.logging, &back.notes), (&c.logging, &c.notes));
        assert_eq!(back.get("future_key"), Some("kept"));
        assert_eq!(back.get("notes"), Some("Second unit, stage left"));
        assert_eq!(back.get("gamma"), Some(""));
    }

    #[test]
    fn a_version_2_cards_logging_is_left_out_and_the_rest_read() {
        let v2 = "format: magvault-magcard/2\nmag_uuid: x\n\n# projects\np1 | Lions | 3 | x_Mag03\n\n# logging\n\
                  # relative_path | rating | slow_motion | shot_type | tags | camera_operator | director_producer | description | technical_note\n\
                  A/C1.MP4 | 4 | 0 | wide | sunset |  |  | Sun | \n";
        let c = MagCard::parse(v2).unwrap();
        assert_eq!((c.projects.len(), c.logging.len(), c.notes.len()), (1, 0, 0));
        assert!(MagCard::parse(&v2.replace("card/2", "card/3")).unwrap_err().contains("needs 11 fields"));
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
