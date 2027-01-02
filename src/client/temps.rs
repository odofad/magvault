//! Client projects: the server's open projects (real and temp) plus the temp projects this
//! client created itself and the server does not have yet (PLAN.md "Offline temp project",
//! "Temp project names", "Producer key").
//!
//! Rules (Phase 2):
//! - Ingest `n` creates a temp project only: name required; frame rate, resolution, GOP and
//!   notes optional. There is no real-project create on the client.
//! - A name already in use by any project this client knows (real or temp; compared
//!   without case) is refused for a new temp. No auto-merge by name, ever.
//! - Edit and delete only while the temp is local and no mag is assigned to it. Once a mag
//!   is assigned the temp is locked: it goes to the server with that mag, and from then on
//!   it is server-owned (the producer renames or merges it in Projects; owner
//!   decision 2026-12-02, docs/phase2.md).
//! - A local temp disappears from this file once the server lists its UUID.
//!
//! File `<config>/temp-projects.txt`, one temp per line:
//! `uuid | name | requirements | created_at | mags | notes`
//! (`mags`: comma-separated mag folders assigned here; notes last, no `|`).

use crate::cardinfo::Requirements;
use crate::config::ClientConfig;
use crate::error::{Error, ErrorKind, Result};
use crate::projects::Kind;
use crate::published::ProjectRow;
use crate::textfile::{atomic_write, check_card_field};
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq)]
pub struct Temp {
    pub id: String,
    pub name: String,
    pub req: Requirements,
    pub created_at: String,
    /// Mag folders assigned to this temp on this client (any → locked).
    pub mags: Vec<String>,
    pub notes: String,
}

/// Why a project can or cannot be edited / deleted on this client.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Lock {
    /// A local temp with no mag: edit and delete allowed.
    Free,
    /// A local temp with mags not yet on the server (count).
    Pending(usize),
    /// A temp the server lists: server-owned.
    OnServer,
    /// A real project (Project manager only).
    Real,
}

impl Lock {
    pub fn editable(&self) -> bool {
        *self == Lock::Free
    }
    /// Why edit / delete is not offered (None when it is).
    pub fn why(&self) -> Option<String> {
        match self {
            Lock::Free => None,
            Lock::Pending(n) => Some(format!(
                "locked: {mags} in it; it goes to the server with {them}, and a producer edits it there",
                mags = if *n == 1 { "1 mag is".into() } else { format!("{n} mags are") },
                them = if *n == 1 { "it" } else { "them" }
            )),
            Lock::OnServer => Some("on the server: the producer renames or merges it in Projects".into()),
            Lock::Real => Some("changed only in Projects on the server".into()),
        }
    }
}

/// A project as the client knows it.
#[derive(Debug, Clone, PartialEq)]
pub struct Known {
    pub id: String,
    pub name: String,
    pub kind: Kind,
    pub lock: Lock,
}

impl Known {
    /// The project in a list, under `name`: one made on this client says so until the server
    /// has it, then it is from the field.
    pub fn listed_as(&self, name: &str) -> String {
        match self.local() {
            true => format!("{name} · made here"),
            false => self.kind.listed(name),
        }
    }
    pub fn local(&self) -> bool {
        matches!(self.lock, Lock::Free | Lock::Pending(_))
    }
}

fn path(cc: &ClientConfig) -> PathBuf {
    super::state::TEMPS.at(cc)
}

/// The version line (rulebook §17) of `temp-projects.txt`, its first line, above the `#`
/// header line. The reader also accepts the file without it (written by an older build).
pub const FORMAT: &str = "magvault-temp-projects/1";

/// The temps in `temp-projects.txt`. A file in another format version reads as empty.
pub fn parse(text: &str) -> Vec<Temp> {
    let Ok(text) = crate::textfile::versioned(text, FORMAT) else { return Vec::new() };
    text.lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| {
            let p: Vec<&str> = l.splitn(6, " | ").collect();
            let [id, name, req, created, mags, notes] = p.as_slice() else { return None };
            (crate::util::uuid_ok(id) && !name.is_empty()).then(|| Temp {
                id: id.to_string(),
                name: name.to_string(),
                req: Requirements::parse(req),
                created_at: created.to_string(),
                mags: mags.split(',').map(str::trim).filter(|m| !m.is_empty()).map(str::to_string).collect(),
                notes: notes.to_string(),
            })
        })
        .collect()
}

pub fn render(temps: &[Temp]) -> String {
    let mut s = crate::textfile::version_line(FORMAT);
    s.push_str(
        "# magvault temp projects created on this client: uuid | name | requirements | created_at | mags | notes\n",
    );
    for t in temps {
        s.push_str(&format!(
            "{} | {} | {} | {} | {} | {}\n",
            t.id,
            t.name,
            t.req.render(),
            t.created_at,
            t.mags.join(","),
            t.notes
        ));
    }
    s
}

/// The local temps, for showing. Phase 1 kept client-created projects in `projects.local`
/// (+ `requirements.local`); those are read once into this file as temps with a mag (they
/// were only written at ingest), so they stay locked. A file that cannot be read shows no
/// temps; every change goes through [`change`], which refuses to write over it.
pub fn load(cc: &ClientConfig) -> Vec<Temp> {
    match std::fs::read_to_string(path(cc)) {
        Ok(text) => return parse(&text),
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Vec::new(),
        Err(_) => {}
    }
    let old = cc.dir.join("projects.local");
    let Ok(text) = std::fs::read_to_string(&old) else { return Vec::new() };
    let reqs = crate::published::parse_requirements(
        &std::fs::read_to_string(cc.dir.join("requirements.local")).unwrap_or_default(),
    );
    let temps: Vec<Temp> = crate::published::parse_projects(&text)
        .into_iter()
        .map(|p| Temp {
            req: reqs.get(&p.id).copied().unwrap_or_default(),
            id: p.id,
            name: p.name,
            created_at: String::new(),
            mags: vec!["(phase 1)".into()],
            notes: String::new(),
        })
        .collect();
    if save(cc, &temps).is_ok() {
        // The old file was migrated into the new one; a leftover is ignored when read.
        let _ = std::fs::remove_file(old);
        // Migrated with the old file; a leftover is ignored when read.
        let _ = std::fs::remove_file(cc.dir.join("requirements.local"));
    }
    temps
}

pub fn save(cc: &ClientConfig, temps: &[Temp]) -> Result<()> {
    atomic_write(&path(cc), render(temps).as_bytes())
}

/// Read, change and write back the temps, locked, and only when the file can be read in
/// this version (textfile::rewrite).
fn change<T>(cc: &ClientConfig, f: impl FnOnce(&mut Vec<Temp>) -> Result<Option<T>>) -> Result<Option<T>> {
    crate::textfile::rewrite(&path(cc), FORMAT, |text| {
        // No file yet: load() also brings in the Phase 1 files once.
        let mut all = text.map_or_else(|| load(cc), parse);
        let out = f(&mut all)?;
        if out.is_some() {
            save(cc, &all)?;
        }
        Ok(out)
    })
}

/// At sync, the server answering: a local temp's mag that is on this client no more (not in
/// staging, not on a mounted field set; `here` says) never reaches the server with it, so
/// the temp lets it go, and is free again when none is left. Returns (temp, mag) let go.
///
/// # Errors
/// The temps file cannot be read in this version or written.
pub fn forget_gone(cc: &ClientConfig, here: &dyn Fn(&str) -> bool) -> Result<Vec<(String, String)>> {
    let gone = change(cc, |all| {
        let mut gone = Vec::new();
        for t in all.iter_mut() {
            t.mags.retain(|m| {
                here(m) || {
                    gone.push((t.name.clone(), m.clone()));
                    false
                }
            });
        }
        Ok((!gone.is_empty()).then_some(gone))
    })?;
    Ok(gone.unwrap_or_default())
}

/// Where the server's project list came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListFrom {
    /// The gate, just now: local temps it lists are dropped from the file.
    Server,
    /// The cache: the file is left as it is.
    Cache,
}

/// Server projects plus local temps the server does not list.
pub fn merge(cc: &ClientConfig, server: Vec<ProjectRow>, from: ListFrom) -> Vec<Known> {
    let mut local = load(cc);
    let before = local.len();
    local.retain(|t| !server.iter().any(|p| p.id == t.id));
    if from == ListFrom::Server && local.len() != before {
        // Pruning only; the server list wins on the next read anyway, so a file that
        // cannot be changed now is pruned another time.
        let _ = change(cc, |all| {
            all.retain(|t| !server.iter().any(|p| p.id == t.id));
            Ok(Some(()))
        });
    }
    let mut all: Vec<Known> = server
        .into_iter()
        .map(|p| Known {
            lock: if p.kind == Kind::Real { Lock::Real } else { Lock::OnServer },
            id: p.id,
            name: p.name,
            kind: p.kind,
        })
        .collect();
    all.extend(local.into_iter().map(|t| Known {
        id: t.id,
        name: t.name,
        kind: Kind::Temp,
        lock: if t.mags.is_empty() { Lock::Free } else { Lock::Pending(t.mags.len()) },
    }));
    all
}

/// The frame rate a form asks for when the card's clips have several. Otherwise the card
/// gives it, or the first card with video sets it.
pub fn need_rate(req: &Requirements) -> Result<()> {
    if req.fps.is_some() {
        return Ok(());
    }
    let why = format!("A project made here needs a frame rate ({}).", crate::cardinfo::fps_choices());
    Err(Error::with(ErrorKind::Missing, why))
}

/// Name and notes of a new or edited temp. `except`: the temp being edited.
pub fn check(known: &[Known], name: &str, notes: &str, except: Option<&str>) -> Result<String> {
    let name = name.trim();
    if name.is_empty() {
        crate::bail!("A project made here needs a name.");
    }
    check_card_field("project name", name)?;
    check_card_field("project notes", notes)?;
    if let Some(k) = known.iter().find(|k| Some(k.id.as_str()) != except && crate::projects::same_name(&k.name, name)) {
        crate::bail!(
            "the name {:?} is already used by {} on this client; pick another name (no merge by name: the producer merges projects on the server)",
            name,
            k.name
        );
    }
    Ok(name.to_string())
}

/// `n`: a new local temp (nothing on the server until a mag is uploaded).
pub fn create(cc: &ClientConfig, known: &[Known], name: &str, req: Requirements, notes: &str) -> Result<Temp> {
    let name = check(known, name, notes, None)?;
    let t = Temp {
        id: crate::util::uuid_v4()?,
        name,
        req,
        created_at: crate::time::iso_utc(crate::time::now_secs()),
        mags: Vec::new(),
        notes: notes.trim().to_string(),
    };
    change(cc, |all| {
        all.push(t.clone());
        Ok(Some(()))
    })?;
    Ok(t)
}

/// The index of temp `id` in `all`, when it may be changed here.
fn editable(known: &[Known], all: &[Temp], id: &str) -> Result<usize> {
    let k = known
        .iter()
        .find(|k| k.id == id)
        .ok_or_else(|| Error::new(format!("project {id} is not known to this client")))?;
    if let Some(why) = k.lock.why() {
        crate::bail!("{} cannot be changed here: {why}", k.name);
    }
    all.iter().position(|t| t.id == id && t.mags.is_empty()).ok_or_else(|| {
        Error::new(format!("{} cannot be changed here: only a project made here, with no mags yet, can be.", k.name))
    })
}

/// Edit a local temp that has no mags.
pub fn edit(cc: &ClientConfig, known: &[Known], id: &str, name: &str, req: Requirements, notes: &str) -> Result<Temp> {
    let out = change(cc, |all| {
        let i = editable(known, all, id)?;
        let name = check(known, name, notes, Some(id))?;
        let t = &mut all[i];
        (t.name, t.req, t.notes) = (name, req, notes.trim().to_string());
        Ok(Some(t.clone()))
    })?;
    out.ok_or_else(|| Error::new("not changed".into()))
}

/// Delete a local temp that has no mags (the caller has asked first).
pub fn delete(cc: &ClientConfig, known: &[Known], id: &str) -> Result<Temp> {
    let out = change(cc, |all| {
        let i = editable(known, all, id)?;
        Ok(Some(all.remove(i)))
    })?;
    out.ok_or_else(|| Error::new("not changed".into()))
}

pub fn get(cc: &ClientConfig, id: &str) -> Option<Temp> {
    load(cc).into_iter().find(|t| t.id == id)
}

/// The temp a card goes to: a new one (`ingest --project <new name>`) is kept, with no mags
/// yet; one kept here already has the requirements it has now, with this card's frame rate.
pub fn remember(cc: &ClientConfig, id: &str, name: &str, req: Requirements, notes: &str) -> Result<()> {
    change(cc, |all| {
        if let Some(t) = all.iter_mut().find(|t| t.id == id) {
            let changed = t.req != req;
            t.req = req;
            return Ok(changed.then_some(()));
        }
        all.push(Temp {
            id: id.to_string(),
            name: name.to_string(),
            req,
            created_at: crate::time::iso_utc(crate::time::now_secs()),
            mags: Vec::new(),
            notes: notes.to_string(),
        });
        Ok(Some(()))
    })?;
    Ok(())
}

/// A mag was assigned to this temp here (it now exists in staging, on a set or on the
/// server): the temp is locked from now on.
pub fn mark_mag(cc: &ClientConfig, id: &str, folder: &str) -> Result<()> {
    change(cc, |all| {
        let Some(t) = all.iter_mut().find(|t| t.id == id) else { return Ok(None) };
        if t.mags.iter().any(|m| m == folder) {
            return Ok(None);
        }
        t.mags.push(folder.to_string());
        Ok(Some(()))
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cc(tag: &str) -> ClientConfig {
        let dir = std::env::temp_dir().join(format!("mv-temps-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        ClientConfig::for_tests(&dir)
    }

    fn fps(n: u32) -> Requirements {
        Requirements { fps: Some(n), ..Default::default() }
    }

    #[test]
    fn create_edit_delete_and_locks() {
        let cc = cc("ced");
        let server = vec![ProjectRow {
            id: "cce28b9f-0000-4000-8000-000000000001".into(),
            name: "ACME".into(),
            kind: Kind::Real,
        }];
        let known = merge(&cc, server.clone(), ListFrom::Server);
        assert!(
            create(&cc, &known, "acme ", fps(25), "").unwrap_err().msg().contains("already used by ACME"),
            "names compare without case"
        );
        let e = need_rate(&Requirements::default()).unwrap_err();
        assert_eq!(
            (e.kind(), e.msg()),
            (ErrorKind::Missing, "A project made here needs a frame rate (24, 25, 30, 50 or 60).")
        );
        assert_eq!(
            create(&cc, &known, "", Requirements::default(), "").unwrap_err().kind(),
            ErrorKind::Other,
            "a name first"
        );
        assert!(create(&cc, &known, "Bad | name", fps(25), "").is_err());
        let t = create(&cc, &known, " Night ", fps(25), "B unit").unwrap();
        assert_eq!((t.name.as_str(), t.notes.as_str()), ("Night", "B unit"));
        let known = merge(&cc, server.clone(), ListFrom::Server);
        let k = known.iter().find(|k| k.id == t.id).unwrap();
        assert_eq!((k.listed_as(&k.name), &k.lock), ("Night · made here".to_string(), &Lock::Free));
        assert!(create(&cc, &known, "NIGHT", fps(50), "").is_err(), "a local temp's name is in use too");
        // Edit: own name is fine; another project's name is not.
        let e = edit(&cc, &known, &t.id, "Night", fps(50), "").unwrap();
        assert_eq!(e.req.fps, Some(50));
        assert!(edit(&cc, &known, &t.id, "ACME", fps(50), "").is_err());
        assert!(edit(&cc, &known, &server[0].id, "X", fps(25), "").unwrap_err().msg().contains("in Projects"));
        // Its first card with video gives a temp its frame rate; the same again writes nothing.
        let none = create(&cc, &known, "Stills", Requirements::default(), "").unwrap();
        remember(&cc, &none.id, "Stills", fps(30), "").unwrap();
        assert_eq!(get(&cc, &none.id).unwrap().req, fps(30));
        delete(&cc, &merge(&cc, server.clone(), ListFrom::Server), &none.id).unwrap();
        // A mag locks it.
        mark_mag(&cc, &t.id, "20261202_aaaa").unwrap();
        let known = merge(&cc, server.clone(), ListFrom::Server);
        assert_eq!(known.iter().find(|k| k.id == t.id).unwrap().lock, Lock::Pending(1));
        assert!(edit(&cc, &known, &t.id, "Night2", fps(25), "").unwrap_err().msg().contains("locked"));
        assert!(delete(&cc, &known, &t.id).unwrap_err().msg().contains("locked"));
        // A mag still on this client keeps it locked; one gone from it is let go at sync.
        assert!(forget_gone(&cc, &|_| true).unwrap().is_empty());
        assert_eq!(forget_gone(&cc, &|_| false).unwrap(), [("Night".to_string(), "20261202_aaaa".to_string())]);
        let known = merge(&cc, server.clone(), ListFrom::Server);
        assert_eq!(known.iter().find(|k| k.id == t.id).unwrap().lock, Lock::Free, "free again");
        mark_mag(&cc, &t.id, "20261202_aaaa").unwrap();
        // The server lists it: server-owned, dropped from the local file.
        let mut s2 = server.clone();
        s2.push(ProjectRow { id: t.id.clone(), name: "Night".into(), kind: Kind::Temp });
        let known = merge(&cc, s2, ListFrom::Server);
        assert_eq!(known.iter().find(|k| k.id == t.id).unwrap().lock, Lock::OnServer);
        assert!(load(&cc).is_empty());
        // Delete a free one.
        let known = merge(&cc, server.clone(), ListFrom::Server);
        let d = create(&cc, &known, "Day", fps(24), "").unwrap();
        let known = merge(&cc, server, ListFrom::Server);
        delete(&cc, &known, &d.id).unwrap();
        assert!(get(&cc, &d.id).is_none());
        let _ = std::fs::remove_dir_all(&cc.dir);
    }

    #[test]
    fn a_temps_file_from_a_newer_build_or_unreadable_is_not_written_over() {
        let cc = cc("newer");
        let newer = "format: magvault-temp-projects/2\nsomething a newer build keeps\n";
        std::fs::write(path(&cc), newer).unwrap();
        assert!(load(&cc).is_empty(), "shown as no temps");
        let e = create(&cc, &[], "Night", fps(25), "").unwrap_err().into_msg();
        assert!(e.contains("not changed: unknown format"), "{e}");
        assert_eq!(std::fs::read_to_string(path(&cc)).unwrap(), newer, "kept as it was");
        // There but unreadable (a folder in its place): refused, and no migration runs.
        std::fs::remove_file(path(&cc)).unwrap();
        std::fs::create_dir(path(&cc)).unwrap();
        assert!(remember(&cc, "cce28b9f-0000-4000-8000-000000000009", "Day", fps(25), "").is_err());
        assert!(path(&cc).is_dir());
        let _ = std::fs::remove_dir_all(&cc.dir);
    }

    #[test]
    fn phase1_local_projects_become_locked_temps() {
        let cc = cc("p1");
        let id = "cce28b9f-0000-4000-8000-000000000002";
        std::fs::write(cc.dir.join("projects.local"), format!("{id} | Old\n")).unwrap();
        std::fs::write(cc.dir.join("requirements.local"), format!("{id} | res=SD\n")).unwrap();
        let known = merge(&cc, Vec::new(), ListFrom::Cache);
        assert_eq!(known[0].listed_as("Old"), "Old · made here");
        assert!(matches!(known[0].lock, Lock::Pending(1)));
        assert_eq!(get(&cc, id).unwrap().req.render(), "res=SD");
        assert!(!cc.dir.join("projects.local").exists());
        let _ = std::fs::remove_dir_all(&cc.dir);
    }

    #[test]
    fn file_roundtrip() {
        let t = Temp {
            id: "cce28b9f-0000-4000-8000-000000000003".into(),
            name: "A b".into(),
            req: fps(30),
            created_at: "2026-12-02T10:00:00Z".into(),
            mags: vec!["x".into(), "y".into()],
            notes: "n, with comma".into(),
        };
        let with = render(std::slice::from_ref(&t));
        assert!(with.starts_with("format: magvault-temp-projects/1\n# magvault temp projects"));
        let now = with.strip_prefix(&crate::textfile::version_line(FORMAT)).unwrap();
        assert_eq!(parse(&with), vec![t.clone()]);
        assert!(parse(&format!("format: magvault-temp-projects/2\n{now}")).is_empty());
        assert_eq!(parse(now), vec![t]);
    }
}
