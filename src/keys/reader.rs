//! Reader keys (PLAN.md D36, docs/app-access.md §10a): keys of programs on other machines
//! that copy the archive with rsync over SSH, read-only. Each key has its list of what it
//! may read ([`Part`]) and, if the admin wants, a speed limit. All of them log in as
//! [`READER_USER`], and each runs only the gate in reader mode ([`super::reader_gate`]).
//!
//! The file, `<config>/reader-keys.txt`: a version line, then
//! `<label> <type> <base64> folders=<a>,<b> [kbps=<n>] [pulls=yes]` per key. An option or a folder this
//! build does not know gives nothing.

use super::Key;
use crate::error::{Error, Result};
use crate::textfile::{atomic_write_mode, split_list, version_line, versioned};
use std::path::{Path, PathBuf};

pub use crate::shared::reader_access::READER_USER;

pub const FILE: &str = "reader-keys.txt";
pub const FORMAT: &str = "magvault-reader-keys/1";
/// What a key without the right to ask for cold mags is told.
pub const NO_PULLS: &str = "this key may not ask for cold mags; the admin allows it on the Access screen";
/// The highest limit that means anything (KiB/s): 100 GiB/s.
const KBPS_MAX: u32 = 100 * 1024 * 1024;

crate::text_enum! {
    /// Something a reader key may read. The word is also the first part of the path the
    /// program asks for: `mags/<folder>/`.
    pub enum Part {
        /// `share.txt` and the catalogue, without names of people.
        Catalogue = "catalogue",
        /// The same with the names of people: a yes of its own for each key.
        CataloguePeople = "catalogue-people",
        Mags = "mags",
        Proxies = "proxies",
        Exports = "exports",
        Events = "events",
    }
}

impl Part {
    /// Its folder on this server; `None` without an event folder for what is in it.
    pub fn folder(self, cfg: &crate::config::Config) -> Option<PathBuf> {
        let p = &cfg.paths;
        let published = |name: &str| Some(p.event_folder.as_ref()?.join(name));
        match self {
            Part::Catalogue => published(crate::layout::READERS),
            Part::CataloguePeople => published(crate::layout::LIBRARY),
            Part::Mags => Some(p.mags.clone()),
            Part::Proxies => Some(p.proxies.clone()),
            Part::Exports => Some(p.bins.clone()),
            Part::Events => p.events.clone(),
        }
    }

    /// What a person reads about it: at most 20 letters, for the Access screen's narrow pane.
    pub fn about(self) -> &'static str {
        match self {
            Part::Catalogue => "with share.txt",
            Part::CataloguePeople => "names of people too",
            Part::Mags => "on the server now",
            Part::Proxies => "320p, HQ, previews",
            Part::Exports => "whole mags, named",
            Part::Events => "the event files",
        }
    }
}

/// What a reader key may read, and how fast.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Reads {
    /// In [`Part::ALL`]'s order, each once.
    pub parts: Vec<Part>,
    /// KiB/s; `None`: no limit.
    pub kbps: Option<u32>,
    /// It may ask for a cold mag to be brought back (`mag-pull`); a yes of its own.
    pub pulls: bool,
}

impl Reads {
    /// `folders`: words with commas between; `kbps`: a number, 0 or nothing for no limit.
    ///
    /// # Errors
    /// No folder, a word that is none, or a limit that is no number.
    pub fn parse(folders: &str, kbps: &str) -> Result<Reads> {
        let mut asked = Vec::new();
        for w in split_list(folders) {
            let known = || Part::ALL.iter().map(|p| p.as_str()).collect::<Vec<_>>().join(", ");
            let part: Part =
                w.parse().map_err(|_| Error::new(format!("{:?} is not one of: {}", crate::util::esc(&w), known())))?;
            asked.push(part);
        }
        let parts: Vec<Part> = Part::ALL.iter().copied().filter(|p| asked.contains(p)).collect();
        if parts.is_empty() {
            crate::bail!("a reader key needs at least one folder it may read");
        }
        let kbps = match kbps.trim() {
            "" => None,
            n => match n.parse::<u32>() {
                Ok(0) => None,
                Ok(n) if n <= KBPS_MAX => Some(n),
                _ => crate::bail!("the limit is a number of KiB per second (0: none), not {:?}", crate::util::esc(n)),
            },
        };
        Ok(Reads { parts, kbps, pulls: false })
    }

    /// The same with the right to ask for cold mags: `yes`, or `no` or nothing.
    ///
    /// # Errors
    /// Another word.
    pub fn with_pulls(self, word: &str) -> Result<Reads> {
        let pulls = match word {
            "yes" => true,
            "no" | "" => false,
            _ => crate::bail!("pulls is yes or no, not {:?}", crate::util::esc(word)),
        };
        Ok(Reads { pulls, ..self })
    }

    /// `yes`, or nothing: as the file and the request have it.
    pub fn pulls_word(&self) -> String {
        if self.pulls {
            "yes".into()
        } else {
            String::new()
        }
    }

    /// `mags, proxies ≤5000 KiB/s`: for a row of a list.
    pub fn short(&self) -> String {
        let limit = self.kbps.map(|n| format!(" ≤{n} KiB/s")).unwrap_or_default();
        let pulls = if self.pulls { " · may ask" } else { "" };
        format!("{}{limit}{pulls}", self.folders().replace(',', ", "))
    }

    /// `mags,proxies`: as the file, the request and the CLI have it.
    pub fn folders(&self) -> String {
        self.parts.iter().map(|p| p.as_str()).collect::<Vec<_>>().join(",")
    }

    /// `kbps` as the request has it; empty for none.
    pub fn limit(&self) -> String {
        self.kbps.map(|n| n.to_string()).unwrap_or_default()
    }
}

/// `mags, proxies, at most 5000 KiB/s, may ask for cold mags`.
impl std::fmt::Display for Reads {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.folders().replace(',', ", "))?;
        if let Some(n) = self.kbps {
            write!(f, ", at most {n} KiB/s")?;
        }
        f.write_str(if self.pulls { ", may ask for cold mags" } else { "" })
    }
}

/// Why `label` is no reader key: it is a client's, or nobody's.
pub fn not_a_reader(keys: &[Key], label: &str) -> Error {
    let label = crate::util::esc(label);
    if keys.iter().any(|k| k.label == label && k.reads.is_none()) {
        return Error::new(format!("{label} is a client key; only a reader key has folders and a limit"));
    }
    Error::new(format!("there is no reader key labelled {label} (see `magvault keys`)"))
}

/// The managed file in the server's config folder.
pub fn path(config: &Path) -> PathBuf {
    config.join(FILE)
}

/// One line of the file.
fn parse_line(line: &str) -> Option<Key> {
    let mut f = line.split_whitespace();
    let (label, kind, blob) = (f.next()?, f.next()?, f.next()?);
    let mut reads = Reads::default();
    for option in f {
        match option.split_once('=') {
            Some(("folders", v)) => {
                let words = split_list(v);
                reads.parts = Part::ALL.iter().copied().filter(|p| words.iter().any(|w| w == p.as_str())).collect();
            }
            // A limit that cannot be read is the lowest one, never none.
            Some(("kbps", v)) => reads.kbps = Some(v.parse().ok().filter(|n| *n > 0).unwrap_or(1)),
            Some(("pulls", v)) => reads.pulls = v == "yes",
            _ => {}
        }
    }
    crate::gate::client_label(label).then(|| Key {
        label: label.into(),
        kind: kind.into(),
        blob: blob.into(),
        reads: Some(reads),
        account: None,
    })
}

/// The reader keys (none when the file does not exist yet).
///
/// # Errors
/// The file cannot be read, or has another version.
pub fn read(config: &Path) -> Result<Vec<Key>> {
    let p = path(config);
    let Some(text) = super::text_of(&p)? else { return Ok(Vec::new()) };
    let body = versioned(&text, FORMAT).map_err(|e| Error::new(format!("{}: {e}", p.display())))?;
    Ok(body.lines().filter_map(parse_line).collect())
}

pub(super) fn write(config: &Path, keys: &[Key]) -> Result<()> {
    let line = |k: &Key| {
        let reads = k.reads.clone().unwrap_or_default();
        let limit = reads.kbps.map(|n| format!(" kbps={n}")).unwrap_or_default();
        let pulls = if reads.pulls { " pulls=yes" } else { "" };
        format!("{} {} folders={}{limit}{pulls}\n", k.label, k.public(), reads.folders())
    };
    let text: String = std::iter::once(version_line(FORMAT)).chain(keys.iter().map(line)).collect();
    // Read by sshd's AuthorizedKeysCommand user (the admin's group).
    atomic_write_mode(&path(config), text.as_bytes(), crate::layout::SHARED_FILE)
}

/// serve: add a reader key. The label and the key are new, among the client keys too.
/// Returns the fingerprint.
///
/// # Errors
/// As [`super::add`].
pub fn add(config: &Path, label: &str, public: &str, reads: &Reads) -> Result<String> {
    let mut k = super::new_key(config, label, public)?;
    k.reads = Some(reads.clone());
    let fp = k.fingerprint();
    let mut keys = read(config)?;
    keys.push(k);
    write(config, &keys)?;
    Ok(fp)
}

/// serve: remove what a revoked key left in the mailbox, once its last lines are in the log.
/// A copy that still runs holds the key's lock: its folder stays until it ends.
pub fn tidy_mailbox(config: &Path, mailbox: &Path) {
    use crate::layout::{CLIENT_LOG, READER_LOCK};
    let Ok(dirs) = std::fs::read_dir(mailbox) else { return };
    let dirs: Vec<PathBuf> = dirs.flatten().map(|e| e.path()).collect();
    if dirs.is_empty() {
        return;
    }
    // A keys file that cannot be read says nothing about which keys are gone.
    let Ok(keys) = read(config) else { return };
    for dir in dirs {
        let known = |k: &Key| dir.file_name().is_some_and(|n| n == k.label.as_str());
        if keys.iter().any(known) || dir.join(CLIENT_LOG).exists() {
            continue;
        }
        let lock = std::fs::OpenOptions::new().write(true).open(dir.join(READER_LOCK));
        if lock.is_ok_and(|l| l.try_lock().is_err()) {
            continue;
        }
        // Only what the gate and serve make is removed: a folder with anything else stays.
        let ours = |n: &str| n == READER_LOCK || n.ends_with(".result") || n.ends_with(".tmp");
        for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            if ours(&e.file_name().to_string_lossy()) {
                // What stays keeps the folder: tried again on the next pass.
                let _ = std::fs::remove_file(e.path());
            }
        }
        // Not empty: it stays, as said above.
        let _ = std::fs::remove_dir(&dir);
    }
}

/// serve: change what the reader key `label` may read.
///
/// # Errors
/// No reader key has that label, or the file cannot be written.
pub fn set(config: &Path, label: &str, reads: &Reads) -> Result<()> {
    let mut keys = read(config)?;
    let Some(k) = keys.iter_mut().find(|k| k.label == label) else {
        return Err(not_a_reader(&super::read(config)?, label));
    };
    k.reads = Some(reads.clone());
    write(config, &keys)
}

/// What `magvault authorized-keys magvaultreader` prints: one line per key, `restrict` and
/// the gate in reader mode, with everything this key may read on the line itself. The
/// account cannot enter the config folder.
///
/// # Errors
/// No event folder (the keys' log lines have nowhere to go), or a path that cannot go
/// inside the forced command.
pub(super) fn authorized_lines(cfg: &crate::config::Config, exe: &Path) -> Result<String> {
    let keys = read(&cfg.dir)?;
    if keys.is_empty() {
        return Ok(String::new());
    }
    let Some(mailbox) = crate::layout::reader_mailbox(cfg) else {
        crate::bail!("reader keys need an event folder (event_folder: in path.conf)");
    };
    let (exe, mailbox) = (super::in_command(exe)?, super::in_command(&mailbox)?);
    let mut out = String::new();
    for k in keys.iter().filter(|k| super::parse_public(&k.public()).is_ok()) {
        let reads = k.reads.clone().unwrap_or_default();
        let mut roots = Vec::new();
        for part in &reads.parts {
            let Some(dir) = part.folder(cfg) else { continue };
            let dir = super::in_command(&dir)?;
            if dir.contains(',') {
                crate::bail!("{dir:?} cannot go in a forced command (a comma)");
            }
            roots.push(format!("{part}={dir}"));
        }
        let limit = reads.kbps.map(|n| format!(" --kbps {n}")).unwrap_or_default();
        let pulls = if reads.pulls { " --pulls yes" } else { "" };
        out.push_str(&format!(
            "restrict,command=\"{exe} gate --reader {label} --mailbox {mailbox} --read {}{limit}{pulls}\" {} magvault:{label}\n",
            // Nothing to read is said, not left out: the gate then refuses everything.
            if roots.is_empty() { "-".to_string() } else { roots.join(",") },
            k.public(),
            label = k.label,
        ));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::super::fixtures::*;
    use super::*;

    #[test]
    fn what_a_key_may_read_is_checked_and_said() {
        let r = Reads::parse("proxies, mags,mags", "5000").unwrap();
        assert_eq!((r.folders().as_str(), r.kbps), ("mags,proxies", Some(5000)));
        assert_eq!(r.to_string(), "mags, proxies, at most 5000 KiB/s");
        assert_eq!(Reads::parse("events", "0").unwrap().to_string(), "events");
        for (folders, kbps, why) in
            [("", "", "at least one"), ("db", "", "is not one of: catalogue,"), ("mags", "fast", "KiB per second")]
        {
            assert!(Reads::parse(folders, kbps).unwrap_err().msg().contains(why), "{folders} {kbps}");
        }
    }

    #[test]
    fn a_reader_key_is_added_changed_and_revoked_and_shares_no_label_or_key_with_a_client() {
        let s = crate::testkit::server("keys-reader");
        let c = &s.cfg.dir;
        let mags = Reads::parse("mags", "").unwrap();
        super::super::add(c, "dit-cart-a", ED_A).unwrap();
        assert!(add(c, "dit-cart-a", ED_B, &mags).unwrap_err().msg().contains("labelled dit-cart-a already"));
        assert!(add(c, "cuda", ED_A, &mags).unwrap_err().msg().contains("dit-cart-a's already"));
        assert_eq!(add(c, "cuda", ED_B, &mags).unwrap(), ED_B_FP);
        assert!(super::super::add(c, "cuda", ED_B).unwrap_err().msg().contains("labelled cuda already"));
        let text = std::fs::read_to_string(path(c)).unwrap();
        assert_eq!(text, format!("format: magvault-reader-keys/1\ncuda {ED_B} folders=mags\n"));
        let more = Reads::parse("mags,catalogue", "900").unwrap();
        set(c, "cuda", &more).unwrap();
        assert!(set(c, "dit-cart-a", &more).unwrap_err().msg().contains("dit-cart-a is a client key"));
        assert!(set(c, "nobody", &more).unwrap_err().msg().contains("no reader key labelled nobody"));
        assert_eq!(read(c).unwrap()[0].reads, Some(more));
        let all: Vec<String> = super::super::all(c).unwrap().into_iter().map(|k| k.label).collect();
        assert_eq!(all, ["dit-cart-a", "cuda"]);
        assert_eq!(super::super::revoke(c, "cuda").unwrap(), ED_B_FP);
        assert!(read(c).unwrap().is_empty() && super::super::read(c).unwrap().len() == 1);
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn a_revoked_keys_folder_goes_when_its_last_copy_has_ended() {
        let s = crate::testkit::server("keys-reader-mailbox");
        let (c, mailbox) = (&s.cfg.dir, s.root.join("mailbox"));
        add(c, "cuda", ED_B, &Reads::parse("mags", "").unwrap()).unwrap();
        for label in ["cuda", "gone", "copying", "told"] {
            std::fs::create_dir_all(mailbox.join(label)).unwrap();
            std::fs::write(mailbox.join(label).join(crate::layout::READER_LOCK), "").unwrap();
        }
        std::fs::write(mailbox.join("told").join(crate::layout::CLIENT_LOG), "1 INFO x\n").unwrap();
        let held = std::fs::File::open(mailbox.join("copying").join(crate::layout::READER_LOCK)).unwrap();
        held.lock().unwrap();
        let left = || {
            tidy_mailbox(c, &mailbox);
            let mut l: Vec<_> = std::fs::read_dir(&mailbox).unwrap().map(|e| e.unwrap().file_name()).collect();
            l.sort();
            l
        };
        assert_eq!(left(), ["copying", "cuda", "told"], "a line not read yet stays too");
        // Unlocked, not only closed: a program another test starts just now holds a copy of it.
        held.unlock().unwrap();
        assert_eq!(left(), ["cuda", "told"]);
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn a_newer_or_broken_line_gives_less_never_more() {
        let k = parse_line(&format!("cuda {ED_B} folders=mags,mars kbps=x pulls=maybe imports=yes")).unwrap();
        assert_eq!(k.reads, Some(Reads { parts: vec![Part::Mags], kbps: Some(1), pulls: false }));
        let none = parse_line(&format!("cuda {ED_B}")).unwrap();
        assert!(none.reads.unwrap().parts.is_empty());
        assert_eq!(parse_line(&format!("admin {ED_B} folders=mags")), None);
    }

    #[test]
    fn sshd_gets_a_line_with_all_the_key_may_read_and_no_config() {
        let s = crate::testkit::server("keys-reader-lines");
        let exe = Path::new("/usr/local/bin/magvault");
        let lines = || super::super::authorized_lines(&s.cfg, exe, READER_USER);
        assert_eq!(lines().unwrap(), "", "no reader keys");
        add(&s.cfg.dir, "cuda", ED_B, &Reads::parse("exports,mags", "5000").unwrap()).unwrap();
        let mailbox = crate::layout::reader_mailbox(&s.cfg).unwrap();
        let want = format!(
            "restrict,command=\"/usr/local/bin/magvault gate --reader cuda --mailbox {} --read mags={},exports={} --kbps 5000\" {ED_B} magvault:cuda\n",
            mailbox.display(),
            s.cfg.paths.mags.display(),
            s.cfg.paths.bins.display(),
        );
        assert_eq!(lines().unwrap(), want);
        let client = super::super::authorized_lines(&s.cfg, exe, super::super::CLIENT_USER).unwrap();
        assert_eq!(client, "", "a reader key is no client key");
        let mut cfg = s.cfg.clone();
        cfg.paths.bins = "/srv/a,b".into();
        assert!(super::super::authorized_lines(&cfg, exe, READER_USER).unwrap_err().msg().contains("a comma"));
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
