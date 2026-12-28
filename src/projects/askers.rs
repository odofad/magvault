//! The programs that may ask for cold mags (PLAN.md D36, docs/app-access.md §10b), and
//! where: the right is a yes of its own, off until the admin gives it.
//!
//! - A program on this server: the right is its own folder `inbox/<account>/`, which the
//!   root helper makes (`readers-pulls`) as the account's. A folder in `inbox/` that is
//!   serve's own is a client key's, and one of an account that Magvault made (`mg_…`) is a
//!   computer's of that person. It is answered in `answers/<account>/`.
//! - A reader key: `pulls` in `reader-keys.txt`. The gate writes its request into the key's
//!   folder in the mailbox, and waits for the answer beside it.

use super::sender::Sender;
use super::{own_uid, user_name};
use crate::config::Config;
use crate::layout::{reader_mailbox, CLIENT_ANSWERS, INBOX, READER_ANSWER, ROLES, SHARED_FILE};
use crate::shared::access_rules::valid_number;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// A program with a request waiting.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asker {
    pub sender: Sender,
    /// Why it may not ask; `None` when it may.
    pub refused: Option<String>,
    pub inbox: PathBuf,
    pub answers: PathBuf,
    /// The mode of an answer, so that the program can read it.
    pub mode: u32,
}

/// Is `dir`, in `inbox/`, a program's own, and not a client's?
pub fn is_programs(dir: &Path) -> bool {
    std::fs::symlink_metadata(dir).is_ok_and(|m| m.is_dir() && program_owns(m.uid()))
}

/// A client's folder is serve's own, or belongs to the person whose computer it is.
fn program_owns(owner: u32) -> bool {
    Some(owner) != own_uid() && !valid_number(owner)
}

/// May the program that reads as `account` ask for cold mags?
pub fn may_ask(cfg: &Config, account: &str) -> bool {
    let Some(root) = &cfg.paths.event_folder else { return false };
    let dir = root.join(INBOX).join(account);
    is_programs(&dir) && std::fs::metadata(&dir).is_ok_and(|m| user_name(m.uid()) == account)
}

/// The programs that closed their folder in the inbox to serve: it is theirs, so they can,
/// and only root can open it again (`magvault readers setup`).
pub fn closed_to_serve(cfg: &Config) -> Vec<String> {
    let group = crate::sys::own_ids().1;
    let shut = |p: &Place| std::fs::symlink_metadata(&p.dir).is_ok_and(|m| !serve_gets_in(m.mode(), m.gid(), group));
    programs(cfg).into_iter().filter(shut).map(|p| p.name).collect()
}

/// serve's `group` reads and removes what is there, and what is made there is its group's.
fn serve_gets_in(mode: u32, gid: u32, group: u32) -> bool {
    gid == group && mode & 0o2070 == 0o2070
}

/// A program's folder of requests.
struct Place {
    /// The account's name, or the reader key's label.
    name: String,
    dir: PathBuf,
    uid: u32,
}

/// The folders in `dir` whose names `is` takes; none when it is not there.
fn folders(dir: &Path, is: impl Fn(&str) -> bool) -> Vec<Place> {
    let Ok(all) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut out = Vec::new();
    for e in all.flatten() {
        let (name, dir) = (e.file_name().to_string_lossy().into_owned(), e.path());
        match std::fs::symlink_metadata(&dir) {
            Ok(m) if m.is_dir() && is(&name) => out.push(Place { name, dir, uid: m.uid() }),
            _ => {}
        }
    }
    out
}

/// The programs on this server that may ask, in the inbox.
fn programs(cfg: &Config) -> Vec<Place> {
    let Some(root) = &cfg.paths.event_folder else { return Vec::new() };
    let mut out = folders(&root.join(INBOX), |n| !n.starts_with('.') && !ROLES.contains(&n));
    out.retain(|p| program_owns(p.uid));
    out
}

/// The reader keys that have a folder in the mailbox.
fn reader_keys(cfg: &Config) -> Vec<Place> {
    reader_mailbox(cfg).map(|m| folders(&m, crate::gate::client_label)).unwrap_or_default()
}

fn requests(dir: &Path) -> Vec<PathBuf> {
    let Ok(all) = std::fs::read_dir(dir) else { return Vec::new() };
    all.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "req")).collect()
}

/// Every request of a program that waits for serve.
pub fn waiting(cfg: &Config) -> Vec<PathBuf> {
    programs(cfg).into_iter().chain(reader_keys(cfg)).flat_map(|p| requests(&p.dir)).collect()
}

/// The programs with a request waiting, each with whether it may ask; and why the reader
/// keys are not among them, when `reader-keys.txt` cannot be read: their requests wait.
pub fn asking(cfg: &Config) -> (Vec<Asker>, Option<crate::error::Error>) {
    let asks = |p: &Place| !requests(&p.dir).is_empty();
    // A folder that is not the account's it is named after gives nobody a right.
    let own = |p: &Place| user_name(p.uid) == p.name;
    let mut out: Vec<Asker> =
        programs(cfg).into_iter().filter(|p| asks(p) && own(p)).map(|p| program(cfg, p)).collect();
    let remote: Vec<Place> = reader_keys(cfg).into_iter().filter(asks).collect();
    if remote.is_empty() {
        return (out, None);
    }
    let keys = match crate::keys::reader::read(&cfg.dir) {
        Ok(k) => k,
        Err(e) => return (out, Some(e)),
    };
    out.extend(remote.into_iter().map(|Place { name: label, dir, .. }| {
        let refused = match keys.iter().find(|k| k.label == label).map(|k| k.reads.as_ref().is_some_and(|r| r.pulls)) {
            Some(true) => None,
            Some(false) => Some(crate::keys::reader::NO_PULLS.to_string()),
            None => Some(format!("there is no reader key {label}")),
        };
        Asker { sender: Sender::Reader { label }, refused, inbox: dir.clone(), answers: dir, mode: READER_ANSWER }
    }));
    (out, None)
}

fn program(cfg: &Config, Place { name, dir, uid }: Place) -> Asker {
    let refused = (!crate::readers::reads(&name)).then(|| format!("{name} has no read access to the archive"));
    let answers = CLIENT_ANSWERS.at(cfg).join(&name);
    Asker { sender: Sender::Program { uid, name }, refused, inbox: dir, answers, mode: SHARED_FILE }
}

/// How long an answer stays for its program to read.
const ANSWERS_STAY: Duration = Duration::from_secs(7 * 86_400);

/// Old answers to programs go: they cannot remove serve's files themselves.
pub fn tidy(cfg: &Config, now: SystemTime) {
    let answers = CLIENT_ANSWERS.at(cfg);
    let local = programs(cfg).into_iter().map(|p| answers.join(p.name));
    let dirs = local.chain(reader_keys(cfg).into_iter().map(|p| p.dir));
    for dir in dirs {
        for (name, path) in files(&dir) {
            let old = std::fs::symlink_metadata(&path)
                .and_then(|m| m.modified())
                .is_ok_and(|t| now.duration_since(t).is_ok_and(|age| age > ANSWERS_STAY));
            if old && name.ends_with(".result") {
                // One that cannot be removed is tried again on the next pass.
                let _ = std::fs::remove_file(&path);
            }
        }
    }
}

fn files(dir: &Path) -> Vec<(String, PathBuf)> {
    let Ok(all) = std::fs::read_dir(dir) else { return Vec::new() };
    all.flatten().map(|e| (e.file_name().to_string_lossy().into_owned(), e.path())).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys::reader::{add, set, Reads};
    use crate::projects::spool::{apply_programs, Held};
    use crate::projects::Request;
    use crate::testkit;

    /// A reader key's folder in the mailbox, with the right to ask or without.
    fn key(s: &testkit::Server, label: &str, pulls: &str) -> PathBuf {
        let reads = Reads::parse("mags", "").unwrap().with_pulls(pulls).unwrap();
        add(&s.cfg.dir, label, crate::keys::fixtures::ED_B, &reads).unwrap();
        let dir = reader_mailbox(&s.cfg).unwrap().join(label);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn send(dir: &Path, r: &Request) -> PathBuf {
        std::fs::write(dir.join(format!("{}.req", r.id)), r.render()).unwrap();
        dir.join(format!("{}.result", r.id))
    }

    #[test]
    fn a_reader_key_asks_for_mags_with_the_right_and_for_nothing_else() {
        let s = testkit::server("askers-key");
        crate::event_folder::make_folders(&s.cfg, &s.log).unwrap();
        let dir = key(&s, "cuda", "");
        let apply = || apply_programs(&s.cfg, &s.db, &s.log, &mut Held::default());
        assert_eq!(apply(), 0);
        let read = |p: &Path| std::fs::read_to_string(p).unwrap();
        let out = send(&dir, &Request::mag_pull("20261201_x", "run").unwrap());
        assert_eq!(waiting(&s.cfg).len(), 1);
        assert_eq!(apply(), 1);
        assert!(read(&out).contains("status: refused") && read(&out).contains("may not ask for cold mags"));
        set(&s.cfg.dir, "cuda", &Reads::parse("mags", "").unwrap().with_pulls("yes").unwrap()).unwrap();
        let out = send(&dir, &Request::mag_pull("20261201_x", "run").unwrap());
        let other = send(&dir, &Request::key_revoke("dit-cart-a").unwrap());
        assert_eq!(apply(), 2);
        assert!(read(&out).contains("there is no mag"), "{}", read(&out));
        assert!(read(&other).contains("asks for cold mags (mag-pull) and nothing else"));
        // The account that reads the answer is not in serve's group.
        assert_eq!(std::fs::metadata(&out).unwrap().mode() & 0o777, READER_ANSWER);
        assert!(waiting(&s.cfg).is_empty(), "answered and gone");
        let log = testkit::log_text(&s.cfg.paths.logs);
        assert!(log.contains("mag-pull by reader key cuda refused: this key may not"), "{log}");
        assert!(log.contains("key-revoke by reader key cuda refused"), "{log}");
        tidy(&s.cfg, SystemTime::now());
        assert!(out.exists(), "it stays for its program");
        tidy(&s.cfg, SystemTime::now() + ANSWERS_STAY + Duration::from_secs(60));
        assert!(!out.exists());
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn the_folder_of_a_persons_computer_is_no_programs() {
        assert!(!program_owns(40_000) && !program_owns(40_999));
        assert!(!own_uid().is_some_and(program_owns));
        assert!(program_owns(41_000), "another account on this server");
    }

    #[test]
    fn serve_needs_the_folders_group_and_its_setgid_bit() {
        assert!(serve_gets_in(0o42770, 7, 7));
        assert!(!serve_gets_in(0o40770, 7, 7), "what is made there has another group");
        assert!(!serve_gets_in(0o42750, 7, 7) && !serve_gets_in(0o42770, 8, 7));
    }

    #[test]
    fn a_programs_folder_is_its_own_and_a_client_keys_is_serves() {
        let s = testkit::server("askers-program");
        crate::event_folder::make_folders(&s.cfg, &s.log).unwrap();
        let inbox = s.cfg.paths.event_folder.as_ref().unwrap().join(INBOX);
        for name in ["daemon", "dit-a"] {
            std::fs::create_dir(inbox.join(name)).unwrap();
        }
        // Only root can give a folder away; elsewhere the folder stays serve's.
        let uid = 1;
        if std::os::unix::fs::chown(inbox.join("daemon"), Some(uid), None).is_err() || user_name(uid) != "daemon" {
            assert!(!is_programs(&inbox.join("daemon")));
            return;
        }
        assert!(may_ask(&s.cfg, "daemon") && !may_ask(&s.cfg, "dit-a") && !may_ask(&s.cfg, "nobody"));
        assert_eq!(closed_to_serve(&s.cfg), ["daemon"], "made without the setgid bit");
        std::fs::create_dir(CLIENT_ANSWERS.at(&s.cfg).join("daemon")).unwrap();
        let r = Request::mag_pull("20261201_x", "").unwrap();
        send(&inbox.join("daemon"), &r);
        let (askers, unread) = asking(&s.cfg);
        assert!(unread.is_none());
        let [a] = askers.as_slice() else { panic!("{askers:?}") };
        assert_eq!(a.sender.to_string(), "program daemon");
        assert!(a.refused.as_ref().is_some_and(|w| w.contains("no read access")), "not in the group any more");
        assert_eq!(apply_programs(&s.cfg, &s.db, &s.log, &mut Held::default()), 1);
        let answer = std::fs::read_to_string(a.answers.join(format!("{}.result", r.id))).unwrap();
        assert!(answer.contains("the request file is not daemon's own"), "root wrote it: {answer}");
        let e = crate::projects::apply(
            &s.cfg,
            &s.db,
            &s.log,
            &Request::key_add("daemon", crate::keys::fixtures::ED_B).unwrap(),
            "magvault",
        );
        assert!(e.unwrap_err().msg().contains("choose another label"));
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
