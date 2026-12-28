//! The proxies a client plays in Logging (PLAN.md D41): the cache (`<proxy_cache>/db/<mag
//! folder>/<clip path>.<ext>`, the same tree as the server's), what is fetched into it next,
//! and what goes when it is full.
//!
//! A clip's proxy is named by the catalogue's copy (`db/<mag folder>/…`). Missing ones come
//! one at a time, the selected clip's first; one that is here is played at once, and looked
//! at on the server once a run, for it may have been encoded again since.

use super::Transport;
use crate::config::{ClientConfig, Fetch};
use crate::error::{Context, Error, Result};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// In a mag's folder of the cache, made with the folder: its time is when the mag was last
/// opened. A folder without one was not made here, and is never counted or deleted.
const MARK: &str = ".magvault-cache";
/// How many clips ahead of the selected one are fetched as you play.
const AHEAD: usize = 3;
/// How many proxies that are here are looked at in one go.
const LOOK: usize = 200;
const GB: u64 = 1_000_000_000;
/// What the proxies may take when nobody set it (PLAN.md D73): a fifth of the room, at least
/// this much, while so much stays free for cards; and never less than Logging needs to play.
const AT_LEAST: u64 = 20 * GB;
const FOR_CARDS: u64 = 50 * GB;
const TO_PLAY: u64 = 2 * GB;

/// The limit on a disk with `room` for them: what is free, and what they take already.
fn decided(room: u64) -> u64 {
    (room / 5).max(AT_LEAST).min(room.saturating_sub(FOR_CARDS)).max(TO_PLAY)
}

/// The mag folder of a proxy's path; `None` for a path that is not one in the cache.
pub fn mag_of(rel: &str) -> Option<&str> {
    crate::catalog::safe_rel(rel).ok()?;
    let (folder, clip) = rel.strip_prefix("db/")?.split_once('/')?;
    (!folder.starts_with('.') && !clip.is_empty()).then_some(folder)
}

/// The folder the proxies are kept in.
#[derive(Debug, Clone)]
pub struct Cache {
    root: PathBuf,
    /// As the settings have it.
    limit: Option<u64>,
}

/// A mag in the cache.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Held {
    pub folder: String,
    pub bytes: u64,
    used: SystemTime,
}

impl Cache {
    pub fn of(cc: &ClientConfig) -> Cache {
        Cache { root: cc.proxy_cache.clone(), limit: cc.playing.limit_gb.map(|n| n * GB) }
    }

    /// How many bytes it may hold, while it holds `held`.
    pub fn limit(&self, held: u64) -> u64 {
        self.limit.unwrap_or_else(|| {
            // It is made with the first proxy; until then its disk is that of a folder above.
            let there = self.root.ancestors().find(|p| p.exists()).unwrap_or(&self.root);
            crate::util::free_bytes(there).map_or(AT_LEAST, |free| decided(free + held))
        })
    }

    /// A proxy's file here, whether it has come yet or not.
    pub fn file(&self, rel: &str) -> PathBuf {
        self.root.join(rel)
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn has(&self, rel: &str) -> bool {
        mag_of(rel).is_some() && self.file(rel).is_file()
    }

    fn mag(&self, folder: &str) -> PathBuf {
        self.root.join("db").join(folder)
    }

    /// The mag's folder, made and marked when it is not there.
    fn ready(&self, folder: &str) -> Result<()> {
        let dir = self.mag(folder);
        if dir.exists() {
            return Ok(());
        }
        let what = || format!("cannot make {}", dir.display());
        std::fs::create_dir_all(&dir).ctx(what())?;
        std::fs::write(dir.join(MARK), b"").ctx(what())
    }

    /// The mag is opened: it is the last one to go.
    fn touch(&self, folder: &str) {
        if let Ok(f) = std::fs::File::options().write(true).open(self.mag(folder).join(MARK)) {
            // A cache on a disk that keeps no times lets another mag go first; nothing is lost.
            let _ = f.set_modified(SystemTime::now());
        }
    }

    /// The mags it holds, the one opened longest ago first.
    ///
    /// # Errors
    /// The cache is there and cannot be read.
    pub fn held(&self) -> Result<Vec<Held>> {
        let db = self.root.join("db");
        let mut out = Vec::new();
        for e in entries(&db)? {
            let path = e.path();
            let Ok(mark) = std::fs::metadata(path.join(MARK)) else { continue };
            let used = mark.modified().ctx(format!("no time on {}", path.display()))?;
            let folder = e.file_name().to_string_lossy().into_owned();
            out.push(Held { folder, bytes: bytes_in(&path)?, used });
        }
        out.sort_by(|a, b| (a.used, &a.folder).cmp(&(b.used, &b.folder)));
        Ok(out)
    }

    /// Let mags go until the cache is within its limit, those in `keep` never.
    ///
    /// # Errors
    /// The cache cannot be read, or a mag cannot be deleted from it.
    fn make_room(&self, keep: &BTreeSet<String>) -> Result<Room> {
        let held = self.held()?;
        let bytes = held.iter().map(|h| h.bytes).sum();
        let mut room = Room { bytes, limit: self.limit(bytes), ..Room::default() };
        for h in held.iter().filter(|h| !keep.contains(&h.folder)) {
            if room.bytes <= room.limit {
                break;
            }
            let dir = self.mag(&h.folder);
            std::fs::remove_dir_all(&dir).ctx(format!("cannot delete {}", dir.display()))?;
            room.bytes -= h.bytes;
            room.gone.push(h.folder.clone());
        }
        room.full = room.bytes > room.limit;
        Ok(room)
    }
}

fn entries(dir: &Path) -> Result<Vec<std::fs::DirEntry>> {
    let what = || format!("cannot read {}", dir.display());
    match std::fs::read_dir(dir) {
        Ok(v) => v.collect::<std::io::Result<_>>().ctx(what()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(e).ctx(what()),
    }
}

fn bytes_in(dir: &Path) -> Result<u64> {
    let mut sum = 0;
    for e in entries(dir)? {
        // Another program of this client may have replaced it meanwhile.
        let Ok(m) = std::fs::symlink_metadata(e.path()) else { continue };
        sum += if m.is_dir() { bytes_in(&e.path())? } else { m.len() };
    }
    Ok(sum)
}

/// How full the cache is, and which mags went.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Room {
    pub bytes: u64,
    pub limit: u64,
    /// Over its limit, and every mag in it has to stay: nothing more is fetched.
    pub full: bool,
    pub gone: Vec<String>,
}

/// What Logging needs now.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Want {
    /// The open mag's proxies, the selected clip's first, then in the order they come next.
    pub mag: Vec<String>,
    /// The mags being logged here: their proxies stay.
    pub logging: BTreeSet<String>,
}

/// What one step of fetching did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// Everything wanted is here, or cannot come.
    Idle,
    /// More may follow; the cache is as full as this now.
    Went(Room),
    /// The one asked for again ([`Fetcher::again`]) is here.
    Fresh(String),
    /// The server has no such file, or it did not come whole: not asked again before the next
    /// catalogue.
    Missing { rel: String, why: String },
}

/// Fetches proxies, one step at a time.
pub struct Fetcher {
    t: Transport,
    cache: Cache,
    how: Fetch,
    want: Want,
    /// Every proxy of the mirrored projects.
    mirror: Vec<String>,
    again: Option<String>,
    looked: BTreeSet<String>,
    missing: BTreeMap<String, String>,
    room: Option<Room>,
}

impl Fetcher {
    /// `None` without a server.
    pub fn new(cc: &ClientConfig) -> Option<Fetcher> {
        Some(Fetcher {
            t: Transport::new(cc)?,
            cache: Cache::of(cc),
            how: cc.playing.fetch,
            want: Want::default(),
            mirror: Vec::new(),
            again: None,
            looked: BTreeSet::new(),
            missing: BTreeMap::new(),
            room: None,
        })
    }

    /// Fetch these from now on, as far ahead as the settings say.
    pub fn want(&mut self, mut want: Want) {
        if self.how != Fetch::WholeMag {
            want.mag.truncate(1 + AHEAD);
        }
        self.want_all(want);
    }

    /// Fetch every one of these from now on.
    pub fn want_all(&mut self, want: Want) {
        let folder = |w: &Want| w.mag.first().and_then(|r| mag_of(r)).map(str::to_string);
        let opened = folder(&want).filter(|_| folder(&want) != folder(&self.want));
        if let Some(f) = &opened {
            self.cache.touch(f);
        }
        if opened.is_some() || want.logging != self.want.logging {
            // Another mag may go now.
            self.room = None;
        }
        self.want = want;
    }

    /// The catalogue is new: keep these too, whether their mags are opened or not (`mirror`),
    /// and look again for what was missing.
    pub fn catalogue(&mut self, all: Vec<String>) {
        self.missing.clear();
        if self.how == Fetch::Mirror && all != self.mirror {
            (self.mirror, self.room) = (all, None);
        }
    }

    /// Fetch this one whole again, before everything else: the copy here does not play.
    pub fn again(&mut self, rel: &str) {
        self.missing.remove(rel);
        self.again = Some(rel.to_string());
    }

    fn keep(&self) -> BTreeSet<String> {
        let folders = self.want.mag.iter().chain(&self.mirror).filter_map(|r| mag_of(r));
        folders.map(str::to_string).chain(self.want.logging.iter().cloned()).collect()
    }

    /// Do the next thing there is to do.
    ///
    /// # Errors
    /// The server cannot be reached, or the cache cannot be written: the same step is next
    /// again.
    pub fn step(&mut self) -> Result<Step> {
        let Some(room) = &self.room else {
            let room = self.cache.make_room(&self.keep())?;
            self.room = Some(room.clone());
            return Ok(Step::Went(room));
        };
        if let Some(rel) = self.again.clone() {
            let got = self.fetch(&rel, How::Whole)?;
            self.again = None;
            return Ok(if got == Step::Idle { Step::Fresh(rel) } else { got });
        }
        let wanted = || self.want.mag.iter().chain(&self.mirror).filter(|r| mag_of(r).is_some());
        let next = wanted().find(|r| !self.missing.contains_key(*r) && !self.cache.has(r));
        if let Some(rel) = next.filter(|_| !room.full).cloned() {
            let got = self.fetch(&rel, How::Changed)?;
            self.looked.insert(rel);
            self.room = None;
            return Ok(if got == Step::Idle { self.step()? } else { got });
        }
        let old: Vec<String> =
            wanted().filter(|r| !self.looked.contains(*r) && self.cache.has(r)).take(LOOK).cloned().collect();
        if old.is_empty() {
            return Ok(Step::Idle);
        }
        // One the server no longer has stays as it is here.
        self.t.proxies(&old, &self.cache.root, How::Changed)?;
        self.looked.extend(old);
        Ok(Step::Went(room.clone()))
    }

    /// Fetch one; [`Step::Idle`] when it is here.
    fn fetch(&mut self, rel: &str, how: How) -> Result<Step> {
        let folder = mag_of(rel).ok_or_else(|| Error::new(format!("{rel:?} is not a proxy's path")))?;
        self.cache.ready(folder)?;
        let failed = self.t.proxies(&[rel.to_string()], &self.cache.root, how)?;
        let why = match failed {
            None if self.cache.has(rel) => return Ok(Step::Idle),
            None => "the server has no such file".to_string(),
            Some(why) => why,
        };
        self.missing.insert(rel.to_string(), why.clone());
        Ok(Step::Missing { rel: rel.to_string(), why })
    }
}

/// What rsync takes for the same file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum How {
    /// One of the same size and time.
    Changed,
    /// None: every byte is looked at.
    Whole,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::ServerLink;
    use std::time::Duration;

    /// A client of a server whose proxies are the files named, 10 bytes each.
    fn client(name: &str, files: &[&str]) -> (crate::testkit::Server, ClientConfig) {
        let s = crate::testkit::server(name);
        for f in files {
            let p = s.cfg.paths.proxies.join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, b"0123456789").unwrap();
        }
        let mut cc = ClientConfig::for_tests(&s.root.join("client"));
        cc.server = Some(ServerLink::Local {
            spool: s.root.join("spool"),
            results: s.root.join("results"),
            label: "dit-a".into(),
            config: Some(s.cfg.dir.clone()),
            exe: None,
        });
        (s, cc)
    }

    fn all(f: &mut Fetcher) -> Vec<Step> {
        let mut out = Vec::new();
        while out.len() < 50 {
            match f.step().unwrap() {
                Step::Idle => break,
                Step::Went(r) if r.gone.is_empty() => {}
                s => out.push(s),
            }
        }
        out
    }

    fn want(mag: &[&str]) -> Want {
        Want { mag: mag.iter().map(|s| s.to_string()).collect(), ..Want::default() }
    }

    const A: [&str; 5] = ["db/a/1.MP4.mp4", "db/a/sub/2 x.MP4.mp4", "db/a/3.mp4", "db/a/4.mp4", "db/a/5.mp4"];

    #[test]
    fn only_a_path_below_a_mags_folder_is_a_proxy() {
        assert_eq!(mag_of("db/2026_a/CLIP/C1.MP4.mp4"), Some("2026_a"));
        for bad in ["db/a", "db/a/../../x", "/db/a/b", "hq/a/b", "db/.x/b", "db//b", ""] {
            assert_eq!(mag_of(bad), None, "{bad}");
        }
    }

    #[test]
    fn as_you_play_fetches_the_selected_clip_and_the_next_ones() {
        let (s, cc) = client("px-ahead", &A);
        let mut f = Fetcher::new(&cc).unwrap();
        f.want(want(&A));
        assert!(all(&mut f).is_empty());
        let here = |rel: &&str| Cache::of(&cc).has(rel);
        assert_eq!(A.iter().filter(|r| here(r)).count(), 4, "one and three ahead");
        f.want(want(&A[4..]));
        all(&mut f);
        assert!(A.iter().all(here));
        assert_eq!(Cache::of(&cc).held().unwrap()[0].bytes, 50);
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn a_whole_mag_a_mirror_and_a_file_the_server_lacks() {
        let (s, mut cc) = client("px-whole", &[&A[..4], &["db/b/1.mp4"]].concat());
        cc.playing.fetch = Fetch::WholeMag;
        let mut f = Fetcher::new(&cc).unwrap();
        f.want(want(&A));
        f.catalogue(vec!["db/b/1.mp4".into()]);
        let steps = all(&mut f);
        assert!(matches!(steps.as_slice(), [Step::Missing { rel, .. }] if rel == A[4]), "{steps:?}");
        assert!(!Cache::of(&cc).has("db/b/1.mp4"), "nothing is mirrored");
        cc.playing.fetch = Fetch::Mirror;
        let mut f = Fetcher::new(&cc).unwrap();
        f.catalogue(vec!["db/b/1.mp4".into()]);
        all(&mut f);
        assert!(Cache::of(&cc).has("db/b/1.mp4"));
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn one_encoded_again_and_one_that_does_not_play_are_replaced() {
        let (s, cc) = client("px-again", &A[..1]);
        let mut f = Fetcher::new(&cc).unwrap();
        f.want(want(&A[..1]));
        all(&mut f);
        std::fs::write(s.cfg.paths.proxies.join(A[0]), b"encoded again").unwrap();
        let mut later = Fetcher::new(&cc).unwrap();
        later.want(want(&A[..1]));
        all(&mut later);
        let file = Cache::of(&cc).file(A[0]);
        assert_eq!(std::fs::read(&file).unwrap(), b"encoded again");
        // Damaged here, with the size and the time it had.
        let time = std::fs::metadata(&file).unwrap().modified().unwrap();
        std::fs::write(&file, b"XXXXXXX again").unwrap();
        std::fs::File::options().write(true).open(&file).unwrap().set_modified(time).unwrap();
        later.again(A[0]);
        assert_eq!(all(&mut later), [Step::Fresh(A[0].into())]);
        assert_eq!(std::fs::read(&file).unwrap(), b"encoded again");
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn the_room_for_proxies_follows_the_disk() {
        for (room, want) in [(1_000, 200), (150, 30), (90, 20), (60, 10), (40, 2)] {
            assert_eq!(decided(room * GB), want * GB, "{room} GB");
        }
    }

    #[test]
    fn a_full_cache_lets_the_mag_opened_longest_ago_go_and_never_one_being_logged() {
        let (s, cc) = client("px-room", &["db/a/1.mp4", "db/b/1.mp4", "db/c/1.mp4", "db/d/1.mp4"]);
        let mut f = Fetcher::new(&cc).unwrap();
        f.cache.limit = Some(25);
        for (i, m) in ["db/a/1.mp4", "db/b/1.mp4"].iter().enumerate() {
            f.want(want(&[m]));
            all(&mut f);
            let mark = f.cache.mag(mag_of(m).unwrap()).join(MARK);
            let at = SystemTime::now() - Duration::from_secs(100 - i as u64);
            std::fs::File::options().write(true).open(mark).unwrap().set_modified(at).unwrap();
        }
        // Not made by Magvault: neither counted nor deleted.
        std::fs::create_dir_all(cc.proxy_cache.join("db/theirs")).unwrap();
        std::fs::write(cc.proxy_cache.join("db/theirs/x.mp4"), [0; 100]).unwrap();
        let logging = |m: &str, l: &[&str]| Want { logging: l.iter().map(|s| s.to_string()).collect(), ..want(&[m]) };
        f.want(logging("db/c/1.mp4", &["a"]));
        let gone = Step::Went(Room { bytes: 20, limit: 25, full: false, gone: vec!["b".into()] });
        assert_eq!(all(&mut f), [gone], "a is older, and being logged");
        f.want(logging("db/d/1.mp4", &["a", "c"]));
        all(&mut f);
        assert!(f.room.clone().unwrap().full && f.cache.has("db/a/1.mp4"));
        f.want(logging("db/b/1.mp4", &["a", "c", "d"]));
        all(&mut f);
        assert!(!f.cache.has("db/b/1.mp4"), "full: nothing more comes");
        assert!(cc.proxy_cache.join("db/theirs/x.mp4").exists());
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
