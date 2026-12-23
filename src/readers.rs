//! Read access for other programs on this machine (PLAN.md D36, docs/app-access.md §2–§3),
//! the side without root: who has it, whether it holds everywhere, and serve's check of
//! each new mag. The groups and the ACL entries are the root helper's
//! ([`crate::zmag::helper::Op::ReadersAdd`]); the rules are shared with it
//! (`shared/reader_access.rs`).

use crate::cmd::Cmd;
use crate::config::Config;
use crate::log::Log;
use crate::shared::acl::{group_gives, Which};
use crate::shared::reader_access::Walk;
pub use crate::shared::reader_access::{valid_account, LIBRARY_GROUP, READERS_GROUP};
use std::path::Path;

/// One account that reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reader {
    pub account: String,
    /// It also reads the catalogue with the names of people.
    pub people: bool,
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
    /// The file that tells a reader where everything is; none without an event folder.
    pub share: Option<std::path::PathBuf>,
    /// The archive's folders, as the helper takes them ([`folders`]).
    pub folders: Vec<String>,
}

/// What a reader has, in the CLI's list and in Settings.
pub const GENERAL: &str = "archive and catalogue";
pub const WITH_PEOPLE: &str = "archive, and the catalogue with the names of people";

/// What is not as it should be, each with what to do.
pub fn problems(a: &Access) -> Vec<String> {
    let mend = "`magvault readers setup` mends it";
    let mut out = Vec::new();
    if !a.missing.is_empty() {
        out.push(format!("readers cannot read all of {}; {mend}", a.missing.join(", ")));
    }
    if !a.open.is_empty() {
        out.push(format!("readers may still enter {}; {mend}", a.open.join(", ")));
    }
    out
}

/// A group's id and its members, from `getent`; `None` when there is no such group.
fn group(name: &str) -> Option<(u32, Vec<String>)> {
    parse_group(&Cmd::new("getent").args(["group", name]).c_locale().timeout(crate::cmd::QUICK).run().ok()?)
}

fn parse_group(line: &str) -> Option<(u32, Vec<String>)> {
    let mut f = line.trim().split(':').skip(2);
    let gid = f.next()?.parse().ok()?;
    let members = f.next().unwrap_or("").split(',').filter(|m| !m.is_empty()).map(String::from).collect();
    Some((gid, members))
}

/// Who reads now.
pub fn access(cfg: &Config) -> Access {
    let share = cfg.paths.event_folder.as_ref();
    let share = share.map(|r| r.join(crate::layout::READERS).join(crate::catalogue::share::FILE));
    let folders = folders(cfg);
    let Some((gid, members)) = group(READERS_GROUP) else { return Access { share, folders, ..Access::default() } };
    let library = group(LIBRARY_GROUP).map(|(_, m)| m).unwrap_or_default();
    let readers = members.into_iter().map(|account| Reader { people: library.contains(&account), account }).collect();
    let p = &cfg.paths;
    let missing = [("mags", &p.mags), ("proxies", &p.proxies), ("bins", &p.bins)];
    let missing = missing.into_iter().filter(|(_, dir)| !lets_in(dir, gid)).map(|(name, _)| name).collect();
    let open = [("db", &p.db_dir), ("logs", &p.logs), ("config", &cfg.dir)];
    let open = open.into_iter().filter(|(_, dir)| !keeps_out(dir, gid)).map(|(name, _)| name).collect();
    Access { readers, missing, open, share, folders }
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
    // A folder that cannot be followed goes as written: the helper refuses it, naming it.
    let full = |d: &Path| match std::fs::canonicalize(d) {
        Ok(real) => real.display().to_string(),
        Err(_) => d.display().to_string(),
    };
    let event_folder = p.event_folder.as_ref().map_or_else(|| "-".to_string(), |d| full(d));
    let dirs = [&p.mags, &p.incoming, &p.proxies, &p.bins, &p.db_dir, &p.logs, &cfg.dir];
    dirs.into_iter().map(|d| full(d)).chain([event_folder]).collect()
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
    log.warn("readers", &format!("mag {folder} cannot be read by other programs: {why}; run `magvault readers setup`"));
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
        assert!(text.contains("2 of its files or folders are closed to them; run `magvault readers setup`"), "{text}");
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
}
