//! Read access for other programs on this machine (PLAN.md D36, docs/app-access.md §2–§3),
//! the side without root: who has it, whether it holds everywhere, and serve's check of
//! each new mag. The groups and the ACL entries are the root helper's
//! ([`crate::zmag::helper::Op::ReadersAdd`]); the rules are shared with it
//! (`shared/reader_access.rs`).

use crate::cmd::Cmd;
use crate::config::Config;
use crate::log::Log;
use crate::shared::acl::{group_gives, Which};
use crate::shared::reader_access::{refusal, Walk};
pub use crate::shared::reader_access::{valid_account, LIBRARY_GROUP, READERS_GROUP, READER_USER};
use crate::util::full_path;
use crate::zmag::helper::{Give, May, Op};
use std::path::{Path, PathBuf};

/// One account that reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reader {
    pub account: String,
    /// It also reads the catalogue with the names of people.
    pub people: bool,
    /// It may ask for cold mags ([`crate::projects::askers`]).
    pub pulls: bool,
}

/// Who reads, and what stands in the way.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Access {
    pub readers: Vec<Reader>,
    /// The archive's folders the readers' entry is missing on (`mags`, `proxies`, `bins`);
    /// empty when nobody was given access yet.
    pub missing: Vec<&'static str>,
    /// Folders readers must not enter and still could (`db`, `logs`, `config`).
    pub open: Vec<&'static str>,
    /// The programs that closed their folder in the inbox to serve.
    pub shut: Vec<String>,
    /// The reader keys' account is on this machine, with access or without.
    pub keys_account: bool,
    /// The file that tells a reader where everything is; none without an event folder.
    pub share: Option<PathBuf>,
    /// The same for a reader with the names of people.
    pub share_people: Option<PathBuf>,
    /// The archive's folders, as the helper takes them ([`folders`]).
    pub folders: Vec<String>,
    /// The reader keys (programs on other machines) that cannot read what they may.
    pub keys: KeysState,
    /// Their labels.
    pub key_labels: Vec<String>,
}

/// Is [`READER_USER`] ready for the reader keys there are?
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum KeysState {
    /// Ready, or no reader keys.
    #[default]
    Fine,
    /// The account has no read access: no reader key works.
    NoAccount,
    /// A key may read the names of people, and the account may not.
    NoPeople,
}

impl KeysState {
    fn of(keys: &[crate::keys::Key], readers: &[Reader]) -> KeysState {
        use crate::keys::reader::Part;
        let people = keys.iter().filter_map(|k| k.reads.as_ref()).any(|r| r.parts.contains(&Part::CataloguePeople));
        match readers.iter().find(|r| r.account == READER_USER) {
            _ if keys.is_empty() => KeysState::Fine,
            None => KeysState::NoAccount,
            Some(r) if people && !r.people => KeysState::NoPeople,
            Some(_) => KeysState::Fine,
        }
    }
}

/// Is there an account of this name on this machine?
fn exists(account: &str) -> bool {
    let passwd = Cmd::new("getent").args(["passwd", account]).c_locale().timeout(crate::cmd::QUICK).run();
    passwd.is_ok_and(|line| !line.trim().is_empty())
}

/// Has `account` read access?
pub fn reads(account: &str) -> bool {
    group(READERS_GROUP).is_some_and(|(_, members)| members.iter().any(|m| m == account))
}

/// Has the reader keys' account read access? Without it no reader key logs in.
pub fn reader_keys_let_in() -> bool {
    reads(READER_USER)
}

/// What else ends when this account's access is taken away, for the question before it.
pub fn also_ends(a: &Access, account: &str) -> Option<String> {
    if account == READER_USER {
        return Some(match a.key_labels.as_slice() {
            [] => "no reader key can log in after that".into(),
            l => format!("these reader keys cannot log in after that: {}", l.join(", ")),
        });
    }
    let pulls = a.readers.iter().any(|r| r.account == account && r.pulls);
    pulls.then(|| "its right to ask for cold mags goes too; what it asked for stays asked".into())
}

/// What to do about the reader keys' account; `None` when it is ready.
pub fn keys_problem(a: &Access, mend: &str) -> Option<String> {
    match a.keys {
        KeysState::Fine => None,
        KeysState::NoAccount => Some(format!("programs on other machines cannot log in yet; {mend}")),
        KeysState::NoPeople => {
            Some(format!("a program on another machine may read the names of people, and cannot yet; {mend}"))
        }
    }
}

impl Access {
    /// The share file for `r`.
    pub fn share_of(&self, r: &Reader) -> Option<&PathBuf> {
        let file = if r.people { &self.share_people } else { &self.share };
        file.as_ref()
    }

    /// The action that gives `account` what was `asked` (general, or with the names of
    /// people): for one that reads already, only the names change.
    pub fn give(&self, account: String, asked: Give) -> Op {
        let has = self.readers.iter().find(|r| r.account == account).map(|r| r.people);
        let give = match (has, asked) {
            (Some(false), Give::WithPeople) => Give::PeopleToo,
            (Some(true), Give::General) => Give::PeopleNoMore,
            _ => asked,
        };
        Op::ReadersAdd { account, give, folders: self.folders.clone() }
    }

    /// The event folder as the helper takes it, `-` without one.
    fn event_folder(&self) -> String {
        self.folders.last().cloned().unwrap_or_else(|| "-".into())
    }

    /// The action that takes the access of `account` away, with every other right.
    pub fn remove(&self, account: String) -> Op {
        Op::ReadersRemove { account, event_folder: self.event_folder() }
    }

    /// The action that lets `account` ask for cold mags, or no more.
    pub fn pulls(&self, account: String, may: May) -> Op {
        Op::ReadersPulls { account, may, event_folder: self.event_folder() }
    }
}

/// Why the helper would refuse `op`, asked before the password: the same rules, looked up by
/// this account. The helper looks again; what cannot be looked up here is left to it.
pub fn refused(op: &Op) -> Option<String> {
    let ask = |name: &str, args: &[&str]| Cmd::new(name).args(args).c_locale().timeout(crate::cmd::QUICK).run().ok();
    match op {
        // The helper makes this one; it needs only the event folder.
        Op::ReadersAdd { account, folders, .. } if account == READER_USER => {
            let none = folders.last().is_some_and(|f| f == "-");
            none.then(|| "reader keys need an event folder: set event_folder in Settings first".into())
        }
        Op::ReadersAdd { account, .. } => {
            let Some(line) = ask("getent", &["passwd", account]) else {
                return Some(format!("there is no account {account} on this machine"));
            };
            let uid = line.split(':').nth(2)?.parse().ok()?;
            let groups = ask("id", &["-nG", account])?;
            refusal(account, uid, &groups.split_whitespace().collect::<Vec<_>>(), crate::sys::own_ids().0)
        }
        Op::ReadersRemove { account, .. } => {
            let reads = |g| group(g).is_some_and(|(_, m)| m.contains(account));
            (!reads(READERS_GROUP) && !reads(LIBRARY_GROUP)).then(|| format!("{account} has no read access"))
        }
        Op::ReadersPulls { account, .. } if account == READER_USER => Some(PULLS_PER_KEY.into()),
        Op::ReadersPulls { event_folder, .. } if event_folder == "-" => {
            Some("requests need an event folder: set event_folder in Settings first".into())
        }
        Op::ReadersPulls { account, .. } if crate::layout::ROLES.contains(&account.as_str()) => {
            Some(format!("{account} is a sender of Magvault's own, not a program"))
        }
        Op::ReadersPulls { account, may, .. } => (*may == May::Yes && !reads(account)).then(|| {
            // One that can never read (Magvault's own accounts, root) is refused as such.
            account_refused(account).unwrap_or_else(|| format!("{account} has no read access; give it that first"))
        }),
        _ => None,
    }
}

/// The same for an account just typed, before anything else is asked of it.
pub fn account_refused(account: &str) -> Option<String> {
    refused(&Op::ReadersAdd { account: account.into(), give: Give::General, folders: Vec::new() })
}

/// Why the reader keys' account has no right of its own to ask for cold mags.
const PULLS_PER_KEY: &str = "each reader key has its own right to ask for cold mags: Access → e on the key, or \
                             `magvault keys set <label> --pulls yes`";

/// What a reader has, in the CLI's list and in Settings.
pub const GENERAL: &str = "archive and catalogue";
pub const PULLS: &str = " · may ask for cold mags";
pub const WITH_PEOPLE: &str = "archive, and the catalogue with the names of people";

/// The one action that sets right all that [`problems`] says; `None` when nothing is wrong.
/// Giving an account access does everything `readers-setup` does, so the keys' account comes
/// first.
pub fn cure(a: &Access) -> Option<Op> {
    match a.keys {
        KeysState::NoAccount => Some(a.give(READER_USER.into(), Give::General)),
        KeysState::NoPeople => Some(a.give(READER_USER.into(), Give::WithPeople)),
        KeysState::Fine if a.missing.is_empty() && a.open.is_empty() && a.shut.is_empty() => None,
        KeysState::Fine => Some(Op::ReadersSetup(a.folders.clone())),
    }
}

/// What is not as it should be, each with what to do (`mend`: the key or the command that
/// sets the access again).
pub fn problems(a: &Access, mend: &str) -> Vec<String> {
    let mut out = Vec::new();
    if !a.missing.is_empty() {
        out.push(format!("readers cannot read all of {}; {mend}", a.missing.join(", ")));
    }
    if !a.open.is_empty() {
        out.push(format!("readers may still enter {}; {mend}", a.open.join(", ")));
    }
    if !a.shut.is_empty() {
        let who = a.shut.join(", ");
        out.push(format!("{who} closed its folder, so what it asks for cannot be read; {mend}"));
    }
    out.extend(keys_problem(a, mend));
    out
}

/// A group's id and its members, from `getent`; `None` when there is no such group.
fn group(name: &str) -> Option<(u32, Vec<String>)> {
    parse_group(&Cmd::new("getent").args(["group", name]).c_locale().timeout(crate::cmd::QUICK).run().ok()?)
}

/// A group's number; `None` when there is no such group.
pub fn group_id(name: &str) -> Option<u32> {
    group(name).map(|(gid, _)| gid)
}

/// An account's or a group's number (`getent`'s database `passwd` or `group`); `None` when it
/// is not there.
pub fn number(database: &str, name: &str) -> Option<u32> {
    let line = Cmd::new("getent").args([database, name]).c_locale().timeout(crate::cmd::QUICK).run().ok()?;
    line.trim().split(':').nth(2)?.parse().ok()
}

/// Is this account named as a member of the group?
pub fn in_group(account: &str, name: &str) -> bool {
    group(name).is_some_and(|(_, members)| members.iter().any(|m| m == account))
}

/// A line of the groups' file: the number, and the accounts in it.
pub(crate) fn parse_group(line: &str) -> Option<(u32, Vec<String>)> {
    let mut f = line.trim().split(':').skip(2);
    let gid = f.next()?.parse().ok()?;
    let members = f.next().unwrap_or("").split(',').filter(|m| !m.is_empty()).map(String::from).collect();
    Some((gid, members))
}

/// Who reads now.
pub fn access(cfg: &Config) -> Access {
    let file = |dir: &str| Some(cfg.paths.event_folder.as_ref()?.join(dir).join(crate::catalogue::share::FILE));
    let (share, share_people) = (file(crate::layout::READERS), file(crate::layout::LIBRARY));
    // A keys file that cannot be read is said by the Access screen; here it counts as none.
    let keys = crate::keys::reader::read(&cfg.dir).unwrap_or_default();
    let nobody = Access {
        share,
        share_people,
        folders: folders(cfg),
        keys: KeysState::of(&keys, &[]),
        key_labels: keys.iter().map(|k| k.label.clone()).collect(),
        keys_account: exists(READER_USER),
        ..Access::default()
    };
    let Some((gid, members)) = group(READERS_GROUP) else { return nobody };
    let library = group(LIBRARY_GROUP).map(|(_, m)| m).unwrap_or_default();
    let readers: Vec<Reader> = members
        .into_iter()
        .map(|account| {
            let pulls = crate::projects::askers::may_ask(cfg, &account);
            Reader { people: library.contains(&account), pulls, account }
        })
        .collect();
    let p = &cfg.paths;
    let missing = [("mags", &p.mags), ("proxies", &p.proxies), ("bins", &p.bins)];
    let missing = missing.into_iter().filter(|(_, dir)| !lets_in(dir, gid)).map(|(name, _)| name).collect();
    let open = [("db", &p.db_dir), ("logs", &p.logs), ("config", &cfg.dir)];
    let open = open.into_iter().filter(|(_, dir)| !keeps_out(dir, gid)).map(|(name, _)| name).collect();
    let shut = crate::projects::askers::closed_to_serve(cfg);
    Access { keys: KeysState::of(&keys, &readers), readers, missing, open, shut, ..nobody }
}

/// Does `dir` let the group read, and pass that on to what is made in it?
fn lets_in(dir: &Path, gid: u32) -> bool {
    let gives = |f: &std::fs::File, which| group_gives(f, which, gid).ok().flatten().is_some_and(|p| p & 5 == 5);
    std::fs::File::open(dir).is_ok_and(|f| gives(&f, Which::Access) && gives(&f, Which::Default))
}

/// Does `dir` keep the group out, whatever its mode says of others?
fn keeps_out(dir: &Path, gid: u32) -> bool {
    std::fs::File::open(dir).is_ok_and(|f| matches!(group_gives(&f, Which::Access, gid), Ok(Some(0))))
}

/// The archive's folders in the order the helper takes them.
pub fn folders(cfg: &Config) -> Vec<String> {
    let p = &cfg.paths;
    let event_folder = p.event_folder.as_ref().map_or_else(|| "-".to_string(), |d| full_path(d));
    let dirs = [&p.mags, &p.incoming, &p.proxies, &p.bins, &p.db_dir, &p.logs, &cfg.dir];
    dirs.into_iter().map(|d| full_path(d)).chain([event_folder]).collect()
}

/// serve, once a mag is in place: the readers can read it, where they read the mags at all.
/// It arrives readable (the default entries); what serve wrote itself is mended here. A mag
/// with files only root can open to them is said, with what to do.
pub fn let_in(cfg: &Config, log: &Log, folder: &str) {
    let Some((gid, _)) = group(READERS_GROUP) else { return };
    if lets_in(&cfg.paths.mags, gid) {
        mend(&cfg.paths.mags.join(folder), gid, log, folder);
    }
}

fn mend(dir: &Path, gid: u32, log: &Log, folder: &str) {
    let mine = crate::sys::own_ids().0;
    let ours = |uid| uid == mine;
    let mut walk = Walk::new(gid, &ours);
    let done = crate::sys::open_no_link(dir).and_then(|f| walk.tree(&f, dir));
    let why = match (done, walk.walked.left.len()) {
        (Ok(()), 0) => return,
        (Ok(()), n) => format!("{n} of its files or folders are closed to them"),
        (Err(e), _) => e.to_string(),
    };
    log.warn(
        "readers",
        &format!("mag {folder} cannot be read by other programs: {why}; Access (k), then s, sets it right"),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::acl::set_group;

    #[test]
    fn a_group_line_gives_its_id_and_members() {
        assert_eq!(parse_group("magvault-readers:x:990:a,b\n"), Some((990, vec!["a".into(), "b".into()])));
        assert_eq!(parse_group("magvault-readers:x:990:"), Some((990, vec![])));
        assert_eq!(parse_group("nonsense"), None);
    }

    #[test]
    fn reader_keys_need_their_account_and_its_yes_for_the_names() {
        use crate::keys::reader::Reads;
        let key = |folders: &str| crate::keys::Key {
            label: "cuda".into(),
            kind: String::new(),
            blob: String::new(),
            reads: Reads::parse(folders, "").ok(),
            account: None,
        };
        let account = |people| [Reader { account: READER_USER.into(), people, pulls: false }];
        let of = KeysState::of;
        assert_eq!(of(&[], &[]), KeysState::Fine, "no reader keys");
        assert_eq!(of(&[key("mags")], &[]), KeysState::NoAccount);
        assert_eq!(of(&[key("mags")], &account(false)), KeysState::Fine);
        assert_eq!(of(&[key("mags"), key("catalogue-people")], &account(false)), KeysState::NoPeople);
        assert_eq!(of(&[key("catalogue-people")], &account(true)), KeysState::Fine);
        let op = |last: &str| Op::ReadersAdd {
            account: READER_USER.into(),
            give: Give::General,
            folders: vec!["/m".into(), last.into()],
        };
        assert!(refused(&op("-")).is_some_and(|w| w.contains("event folder")));
        assert_eq!(refused(&op("/ef")), None, "the helper makes the account");
        let a = Access { folders: vec!["/m".into(), "/ef".into()], ..Access::default() };
        assert!(refused(&a.pulls(READER_USER.into(), May::Yes)).is_some_and(|w| w.contains("keys set")));
        let none = "nosuchprogram".to_string();
        assert!(refused(&a.pulls(none.clone(), May::Yes)).is_some_and(|w| w.contains("no account nosuchprogram")));
        assert!(refused(&a.pulls("admin".into(), May::Yes)).is_some_and(|w| w.contains("Magvault's own")));
        assert_eq!(refused(&a.pulls(none.clone(), May::No)), None);
        assert!(refused(&Access::default().pulls(none, May::No)).is_some_and(|w| w.contains("event folder")));
    }

    #[test]
    fn a_new_mag_is_mended_where_it_is_serves_own_and_said_where_it_is_not() {
        let s = crate::testkit::server("readers-mend");
        let dir = s.cfg.paths.mags.join("20261201_x");
        std::fs::create_dir_all(dir.join("A")).unwrap();
        std::fs::write(dir.join("A/C1.MP4"), b"one").unwrap();
        let open = |p: &Path| std::fs::File::open(p).unwrap();
        if set_group(&open(&s.cfg.paths.mags), Which::Access, 4242, 5).is_err() {
            return; // no ACLs on this file system
        }
        assert!(!lets_in(&s.cfg.paths.mags, 4242), "new folders in it would not be readable");
        set_group(&open(&s.cfg.paths.mags), Which::Default, 4242, 5).unwrap();
        assert!(lets_in(&s.cfg.paths.mags, 4242));
        assert!(!keeps_out(&s.cfg.paths.db_dir, 4242), "no entry: its mode decides");
        set_group(&open(&s.cfg.paths.db_dir), Which::Access, 4242, 0).unwrap();
        assert!(keeps_out(&s.cfg.paths.db_dir, 4242));
        mend(&dir, 4242, &s.log, "20261201_x");
        assert_eq!(group_gives(&open(&dir.join("A/C1.MP4")), Which::Access, 4242).unwrap(), Some(4));
        assert_eq!(crate::testkit::log_text(&s.cfg.paths.logs), "");
        std::fs::write(dir.join("A/two"), b"x").unwrap();
        std::fs::hard_link(dir.join("A/two"), dir.join("A/three")).unwrap();
        set_group(&open(&dir.join("A/two")), Which::Access, 4242, 0).unwrap();
        mend(&dir, 4242, &s.log, "20261201_x");
        let text = crate::testkit::log_text(&s.cfg.paths.logs);
        assert!(
            text.contains("2 of its files or folders are closed to them; Access (k), then s, sets it right"),
            "{text}"
        );
    }

    #[test]
    fn the_helper_gets_the_folders_in_its_order() {
        let mut s = crate::testkit::server("readers-folders");
        let f = folders(&s.cfg);
        let ends = |i: usize, w: &str| assert!(f[i].ends_with(w), "{f:?}");
        let order = "data/mags mags/.incoming data/proxies data/bins data/db data/logs config data/event_folder";
        for (i, w) in order.split(' ').enumerate() {
            ends(i, w);
        }
        assert!(access(&s.cfg).share.unwrap().ends_with("event_folder/readers/share.txt"));
        s.cfg.paths.event_folder = None;
        assert_eq!(folders(&s.cfg)[7], "-");
        assert_eq!(access(&s.cfg).share, None);
    }

    #[test]
    fn one_action_sets_everything_right() {
        let folders = vec!["/m".to_string()];
        let of = |keys, open: &[&'static str]| {
            cure(&Access { keys, open: open.to_vec(), folders: folders.clone(), ..Access::default() })
        };
        assert_eq!(of(KeysState::Fine, &[]), None);
        assert_eq!(of(KeysState::Fine, &["db"]), Some(Op::ReadersSetup(folders.clone())));
        let add = |give| Some(Op::ReadersAdd { account: READER_USER.into(), give, folders: folders.clone() });
        assert_eq!(of(KeysState::NoAccount, &["db"]), add(Give::General));
        assert_eq!(of(KeysState::NoPeople, &[]), add(Give::WithPeople));
    }
}
