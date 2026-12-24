//! `magvault gate --reader …`: the forced command of a reader key (PLAN.md D36,
//! docs/app-access.md §10a). Runs as `magvaultreader`. It knows only what its command line
//! says, as the account cannot enter the config folder.
//!
//! Allowed commands (`SSH_ORIGINAL_COMMAND`), nothing else:
//!   rsync --server --sender …   a copy of something the key may read. The path starts with
//!                               the folder's word: `mags/<folder>/`, `catalogue/share.txt`
//!   pull <mag folder> [reason]  asks serve for a cold mag, with a key that may (`--pulls yes`):
//!                               the answer is `ok <what happens next>`, or why not
//!   folders                     what the key may read ([`FOLDERS_FORMAT`])
//!
//! The gate finds the folder the paths are in, takes its word off, adds the key's speed
//! limit, and gives the rest to `rrsync -ro <folder>`, which checks every option and path
//! itself: read only, nothing outside the folder. One transfer at a time per key: a lock
//! held to the end of it. What was read and what was refused goes to the server log.

use super::reader::Part;
use crate::cmd::Cmd;
use crate::error::{Context, Error, ErrorKind, Result};
use crate::gate::{queue_lines, reply, REFUSED};
use crate::log::Level;
use std::path::{Path, PathBuf};
use std::time::Instant;

/// The answer to `folders`: `folder: <word>` lines, `closed: <word>` for a folder the key names
/// and the account cannot enter, `kbps: <n>` when there is a limit, and `pulls: yes`
/// when the key may ask for cold mags.
pub const FOLDERS_FORMAT: &str = "magvault-reader-folders/1";
/// Seconds without a byte before rsync gives up: a program that went away must not keep its
/// key's one transfer. A shorter `--timeout` of the program's own stays.
const TIMEOUT: u32 = 1800;
/// How long the gate waits for serve's answer to a `pull`.
const ANSWER_WAIT: std::time::Duration = std::time::Duration::from_secs(30);
/// rsync's status when some of the files could not be read.
const PARTIAL: u8 = 23;
/// rsync's status when no byte came for `--timeout` seconds.
const STALLED: u8 = 30;
const OWN_PARTS: &str = "Magvault: a mag's .magvault/ and the folders in mags/ that start with a dot are closed; \
                         leave them out with --exclude=.magvault --exclude='/.*'";
/// What rrsync takes: a sender, said exactly like this.
const SENDER: &str = "rsync --server --sender ";

/// The key as its command line names it.
#[derive(Debug, Clone)]
pub struct ReaderGate {
    pub label: String,
    /// [`crate::layout::reader_mailbox`].
    pub mailbox: PathBuf,
    /// Each folder the key may read, with where it is here.
    pub read: Vec<(Part, PathBuf)>,
    pub kbps: Option<u32>,
    /// It may ask for cold mags.
    pub pulls: bool,
    pub rrsync: PathBuf,
}

/// `--read`'s value: `mags=/m,proxies=/p`, or `-` for nothing.
///
/// # Errors
/// A word that is no folder, or no full path.
pub fn parse_read(text: &str) -> Result<Vec<(Part, PathBuf)>> {
    let one = |s: &str| {
        let (word, dir) =
            s.split_once('=').ok_or_else(|| Error::new(format!("--read: {s:?} is not <folder>=<path>")))?;
        if !dir.starts_with('/') {
            crate::bail!("--read: {dir:?} is not a full path");
        }
        Ok((word.parse::<Part>()?, PathBuf::from(dir)))
    };
    text.split(',').filter(|s| *s != "-").map(one).collect()
}

/// A transfer a key asked for, as rrsync gets it.
#[derive(Debug, PartialEq, Eq)]
struct Transfer {
    part: Part,
    root: PathBuf,
    command: String,
    /// The paths as the program asked for them.
    asked: String,
    /// Each path below the root, as rrsync gets it.
    inside: Vec<String>,
}

/// The words of an rsync command as rrsync splits them: at white space, a backslash keeping
/// the character after it.
fn words(text: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c.is_whitespace() {
            out.push(String::new());
            continue;
        }
        let Some(word) = out.last_mut() else { continue };
        word.push(c);
        if c == '\\' {
            word.extend(chars.next());
        }
    }
    out.retain(|w| !w.is_empty());
    out
}

/// `path` without the backslashes that keep a character; `None` when it has a pattern
/// (`*`, `{a,b}`), which only rrsync resolves.
fn plain(path: &str) -> Option<String> {
    let mut out = String::new();
    let mut chars = path.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => out.extend(chars.next()),
            c if "*?[]{}".contains(c) => return None,
            c => out.push(c),
        }
    }
    Some(out)
}

/// Can this account read the folder or the file?
fn open(path: &Path) -> std::io::Result<()> {
    if std::fs::metadata(path)?.is_dir() {
        std::fs::read_dir(path).map(drop)
    } else {
        std::fs::File::open(path).map(drop)
    }
}

/// Why the account cannot enter the folder of `part`, with what the admin does about it.
fn closed(part: Part) -> String {
    let who = crate::keys::reader::READER_USER;
    match part {
        Part::CataloguePeople => {
            format!("{who} may not read the names of people yet; the admin allows it in Settings → a → p")
        }
        _ => format!("{who} cannot read {part}/ on the server; the admin sets the access again: Settings → a → s"),
    }
}

impl ReaderGate {
    fn may_read(&self) -> String {
        let all: Vec<String> = self.read.iter().map(|(p, _)| format!("{p}/")).collect();
        if all.is_empty() {
            "nothing".into()
        } else {
            all.join(", ")
        }
    }

    /// `rsync --server --sender <options> . <paths>` with the paths' folder found and its word
    /// taken off. What the options may be is rrsync's to say.
    fn transfer(&self, command: &str) -> Result<Transfer> {
        let refused = |why: String| Error::with(ErrorKind::Refused, format!("{REFUSED}: {why}"));
        let Some(rest) = command.strip_prefix(SENDER).filter(|r| !r.contains(char::is_control)) else {
            return Err(refused("this key only copies from the server, with rsync".into()));
        };
        let mut options = words(rest);
        let Some(dot) = options.iter().position(|w| w == ".") else {
            // With -s (--secluded-args, --protect-args) rsync sends the paths later, unseen here.
            let hidden = options.iter().any(|w| w.starts_with('-') && !w.starts_with("--") && w.contains('s'));
            let why = if hidden {
                "rsync's -s (--secluded-args) is not taken; leave it out"
            } else {
                "no path was asked for"
            };
            return Err(refused(why.into()));
        };
        let paths = options.split_off(dot).split_off(1);
        let mut found: Option<&(Part, PathBuf)> = None;
        let mut inside = Vec::new();
        for p in &paths {
            let path = p.trim_start_matches('/');
            let (word, below) = path.split_once('/').unwrap_or((path, ""));
            let below = below.trim_start_matches('/');
            let Some(at) = self.read.iter().find(|(part, _)| part.as_str() == word) else {
                return Err(refused(format!("{p} is not in what this key may read ({})", self.may_read())));
            };
            if found.is_some_and(|f| f.0 != at.0) {
                return Err(refused("one folder at a time".into()));
            }
            if below.starts_with('-') || below.starts_with("\\-") {
                return Err(refused(format!("{p} starts with a dash")));
            }
            found = Some(at);
            inside.push(if below.is_empty() { ".".to_string() } else { below.to_string() });
        }
        let Some((part, root)) = found else {
            return Err(refused(format!("name what to copy: {}", self.may_read())));
        };
        self.add_limits(&mut options);
        let command = format!("{SENDER}{} . {}", options.join(" "), inside.join(" "));
        Ok(Transfer { part: *part, root: root.clone(), command, asked: paths.join(" "), inside })
    }

    /// Is what was asked for there, and open to this account? rrsync says the same in words
    /// that sound like a fault of the server (serval, finding 10).
    fn look(t: &Transfer) -> Result<()> {
        if open(&t.root).is_err() {
            crate::bail!("{}", closed(t.part));
        }
        for path in t.inside.iter().filter_map(|p| plain(p)) {
            let shown = format!("{}/{path}", t.part);
            if path.split('/').any(|w| w == "..") {
                return Err(Error::with(ErrorKind::Refused, format!("{REFUSED}: {shown}: no .. in a path")));
            }
            match open(&t.root.join(&path)) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => crate::bail!("{shown} is not on the server"),
                Err(_) => crate::bail!("{shown} is closed to other programs"),
            }
        }
        Ok(())
    }

    /// The key's speed limit, unless the program asked for a lower one, and the timeout.
    fn add_limits(&self, options: &mut Vec<String>) {
        let given = |name: &str| {
            let of = |o: &String| o.strip_prefix(name)?.parse::<u32>().ok().filter(|n| *n > 0);
            options.iter().filter_map(of).min()
        };
        let (asked, waits) = (given("--bwlimit="), given("--timeout="));
        if let Some(limit) = self.kbps {
            options.push(format!("--bwlimit={}", asked.unwrap_or(limit).min(limit)));
        }
        if waits.is_none_or(|t| t > TIMEOUT) {
            options.push(format!("--timeout={TIMEOUT}"));
        }
    }

    /// `folders`.
    fn folders(&self) -> String {
        let mut out = crate::textfile::version_line(FOLDERS_FORMAT);
        for (part, root) in &self.read {
            let word = if open(root).is_ok() { "folder" } else { "closed" };
            out.push_str(&format!("{word}: {part}\n"));
        }
        if let Some(n) = self.kbps {
            out.push_str(&format!("kbps: {n}\n"));
        }
        if self.pulls {
            out.push_str("pulls: yes\n");
        }
        out
    }

    /// `pull <mag folder> [reason]`: the request goes into this key's folder in the mailbox,
    /// where serve takes it and leaves its answer.
    fn pull(&self, mine: &Path, asked: &str) -> Result<Ended> {
        let refused = |why: &str| Error::with(ErrorKind::Refused, format!("{REFUSED}: {why}"));
        if !self.pulls {
            return Err(refused(super::reader::NO_PULLS));
        }
        let asked = asked.trim();
        if asked.is_empty() {
            return Err(refused("say which mag: pull <mag folder> [reason]"));
        }
        let (mag, reason) = asked.split_once(char::is_whitespace).unwrap_or((asked, ""));
        let r = crate::projects::Request::mag_pull(mag, reason.trim()).map_err(|e| refused(e.msg()))?;
        // Checked as serve checks it, before it is sent.
        crate::projects::Request::parse(&r.render()).map_err(|e| refused(&e.to_string()))?;
        let out = mine.join(format!("{}.result", r.id));
        let o = crate::projects::jobcard::queue_and_wait(mine, &out, &r, Instant::now() + ANSWER_WAIT)?;
        // Read: serve clears one that stays.
        let _ = std::fs::remove_file(&out);
        match o.into_result() {
            Ok(o) => {
                reply(&format!("ok {}\n", o.message))?;
                Ok(Ended::default())
            }
            // serve has logged why.
            Err(e) => {
                let code = if e.kind() == ErrorKind::Refused { crate::gate::REFUSED_EXIT } else { 1 };
                Ok(Ended { code, hint: Some(e.into_msg()) })
            }
        }
    }

    /// This key's own folder in the mailbox. Its group (serve's) comes from the mailbox.
    fn own_folder(&self) -> Result<PathBuf> {
        let mine = self.mailbox.join(&self.label);
        if !mine.exists() {
            std::fs::create_dir(&mine).ctx("the server is not set up for reader keys")?;
        }
        Ok(mine)
    }

    /// Run the transfer to its end, with the key's lock held.
    fn copy(&self, mine: &Path, t: &Transfer) -> Result<Ended> {
        let path = mine.join(crate::layout::READER_LOCK);
        let lock = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(&path);
        let lock = lock.ctx("cannot open this key's lock")?;
        match lock.try_lock() {
            Ok(()) => {}
            Err(std::fs::TryLockError::WouldBlock) => {
                crate::bail!("this key is copying something already; one transfer at a time, try again later")
            }
            Err(std::fs::TryLockError::Error(e)) => crate::bail!("cannot take this key's lock: {e}"),
        }
        let from = Instant::now();
        // Nothing of the environment is the program's: sshd may let a client set some of it.
        let status = Cmd::new(&self.rrsync)
            .arg("-ro")
            .arg(&t.root)
            .clear_env()
            .env("PATH", "/usr/local/bin:/usr/bin:/bin")
            .env("LC_ALL", "C.UTF-8")
            .env("SSH_ORIGINAL_COMMAND", &t.command)
            .same_group()
            .status()?;
        let (what, secs) = (&t.asked, from.elapsed().as_secs());
        if status.success() {
            // Read every few minutes by some programs: only for a look with debug on.
            let often = matches!(t.part, Part::Catalogue | Part::CataloguePeople | Part::Events);
            let level = if often { Level::Debug } else { Level::Info };
            queue_lines(mine, &[(level, format!("read {what} ({secs} s)"))]);
            return Ok(Ended::default());
        }
        let code = status.code().and_then(|c| u8::try_from(c).ok()).unwrap_or(1);
        let line = match code {
            // rrsync's own refusal: the program saw which option, the log has them all.
            1 if secs == 0 => format!("reading {what} refused by rrsync, an option it does not allow (command: {})", t.command),
            1 => format!("reading {what} ended with status 1 after {secs} s (command: {})", t.command),
            STALLED => format!("reading {what} ended after {secs} s: no byte went through for the time allowed (30 minutes, or the program's own --timeout)"),
            _ => format!("reading {what} ended with status {code} after {secs} s"),
        };
        queue_lines(mine, &[(Level::Warn, line)]);
        let hint = (code == PARTIAL && t.part == Part::Mags).then(|| OWN_PARTS.to_string());
        Ok(Ended { code, hint })
    }
}

/// How the forced command ended.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Ended {
    /// rsync's own exit status for a transfer.
    pub code: u8,
    /// What the program is told on stderr besides.
    pub hint: Option<String>,
}

/// The forced command.
///
/// # Errors
/// A refusal ([`ErrorKind::Refused`]), a transfer that runs already, or a server that is not
/// set up for reader keys.
pub fn run(g: &ReaderGate) -> Result<Ended> {
    if !crate::gate::client_label(&g.label) {
        crate::bail!("invalid key label");
    }
    // What it leaves in the mailbox is serve's group's too.
    crate::sys::set_umask(0o007);
    let mine = g.own_folder()?;
    let command = std::env::var("SSH_ORIGINAL_COMMAND").unwrap_or_default();
    answer(g, &mine, &command).inspect_err(|e| {
        let asked = if command.is_empty() { "none".to_string() } else { command.clone() };
        queue_lines(&mine, &[(Level::Warn, format!("{} (command: {asked})", e.msg()))]);
    })
}

fn answer(g: &ReaderGate, mine: &Path, command: &str) -> Result<Ended> {
    if command.trim().is_empty() {
        crate::bail!("this key only runs the Magvault gate");
    }
    if command.trim() == "folders" {
        reply(&g.folders())?;
        return Ok(Ended::default());
    }
    let asked = command.trim().strip_prefix("pull");
    if let Some(asked) = asked.filter(|a| a.is_empty() || a.starts_with(' ')) {
        return g.pull(mine, asked);
    }
    let t = g.transfer(command)?;
    ReaderGate::look(&t)?;
    g.copy(mine, &t)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gate(kbps: Option<u32>) -> ReaderGate {
        ReaderGate {
            label: "cuda".into(),
            mailbox: "/x".into(),
            read: parse_read("mags=/srv/m,catalogue=/srv/ef/readers").unwrap(),
            kbps,
            pulls: false,
            rrsync: "/usr/bin/rrsync".into(),
        }
    }

    #[test]
    fn a_copy_goes_to_its_folder_with_the_word_taken_off() {
        let t =
            gate(None).transfer(r"rsync --server --sender -logDtpre.iLsfxCIvu . mags/Mag\ 18/A mags//Mag19/").unwrap();
        assert_eq!((t.part, t.root.to_str().unwrap()), (Part::Mags, "/srv/m"));
        assert_eq!(
            t.command, r"rsync --server --sender -logDtpre.iLsfxCIvu --timeout=1800 . Mag\ 18/A Mag19/",
            "a leading slash is gone, an escaped space stays one word"
        );
        assert_eq!(t.asked, r"mags/Mag\ 18/A mags//Mag19/");
        let t = gate(None).transfer("rsync --server --sender -de.LsfxCIvu . /catalogue/").unwrap();
        assert!(t.command.ends_with(" . .") && t.root.ends_with("readers"), "{t:?}");
    }

    #[test]
    fn the_limit_is_the_keys_or_a_lower_one() {
        let options = |kbps, asked: &str| {
            let t = gate(kbps).transfer(&format!("rsync --server --sender -te.L {asked} . mags/a")).unwrap();
            t.command.split_once("-te.L ").unwrap().1.split_once(" . ").unwrap().0.to_string()
        };
        assert_eq!(options(Some(500), ""), "--bwlimit=500 --timeout=1800");
        assert_eq!(options(Some(500), "--bwlimit=100 --timeout=60"), "--bwlimit=100 --timeout=60 --bwlimit=100");
        assert_eq!(options(Some(500), "--bwlimit=0"), "--bwlimit=0 --bwlimit=500 --timeout=1800");
        assert_eq!(options(Some(500), "--bwlimit=9999"), "--bwlimit=9999 --bwlimit=500 --timeout=1800");
        assert_eq!(options(None, "--timeout=0"), "--timeout=0 --timeout=1800");
    }

    #[test]
    fn everything_else_is_refused() {
        for bad in [
            "",
            "sh",
            "rsync --server -logDtpre.iLsfxCIvu . mags/",
            "rsync --server  --sender -te.L . mags/a",
            "rsync --server --sender -te.L mags/a",
            "rsync --server --sender -te.L . ",
            "rsync --server --sender -te.L . .",
            "rsync --server --sender -te.L . proxies/db",
            "rsync --server --sender -te.L . magsx/a",
            "rsync --server --sender -te.L . mags/a catalogue/share.txt",
            "rsync --server --sender -te.L . {mags,/etc}/a",
            "rsync --server --sender -te.L . mags/--daemon",
            "rsync --server --sender -te.L . mags/a\nid",
            "scp -f mags/a",
            "cat /etc/passwd",
        ] {
            let e = gate(None).transfer(bad).unwrap_err();
            assert_eq!(e.kind(), ErrorKind::Refused, "{bad:?}");
        }
        let none = ReaderGate { read: parse_read("-").unwrap(), ..gate(None) };
        assert!(none.transfer("rsync --server --sender -te.L . mags/a").unwrap_err().msg().contains("(nothing)"));
        assert!(parse_read("mags=m").is_err() && parse_read("mars=/m").is_err() && parse_read("mags").is_err());
    }

    #[test]
    fn the_program_can_ask_what_it_may_read() {
        let root = crate::testkit::scratch("reader-gate-folders");
        std::fs::create_dir_all(root.join("mags")).unwrap();
        let read = parse_read(&format!("mags={0}/mags,catalogue-people={0}/no", root.display())).unwrap();
        let want = "format: magvault-reader-folders/1\nfolder: mags\nclosed: catalogue-people\nkbps: 7\npulls: yes\n";
        assert_eq!(ReaderGate { read, pulls: true, ..gate(Some(7)) }.folders(), want);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_pull_is_asked_of_serve_by_a_key_that_may_and_its_answer_is_passed_on() {
        let mine = crate::testkit::scratch("reader-gate-pull");
        let may = ReaderGate { pulls: true, ..gate(None) };
        let e = answer(&gate(None), &mine, "pull 20261201_x run").unwrap_err();
        assert!(e.kind() == ErrorKind::Refused && e.msg().contains("may not ask for cold mags"), "{}", e.msg());
        for bad in ["pull", "pull ../db", "pull  ", "pull m a\nb", "pull m a\naction: mag-purge"] {
            assert_eq!(answer(&may, &mine, bad).unwrap_err().kind(), ErrorKind::Refused, "{bad:?}");
        }
        let e = answer(&may, &mine, "rsync --server --sender -logDtpsre.iLsfxCIvu").unwrap_err();
        assert!(e.msg().contains("-s (--secluded-args) is not taken"), "{}", e.msg());
        assert!(answer(&may, &mine, "pullx").unwrap_err().msg().contains("only copies"));
        // serve's side: the request it finds, answered as refused.
        let serve = std::thread::spawn({
            let mine = mine.clone();
            move || loop {
                let all = std::fs::read_dir(&mine).unwrap().flatten().map(|e| e.path());
                if let Some(req) = all.into_iter().find(|p| p.extension().is_some_and(|x| x == "req")) {
                    let text = std::fs::read_to_string(&req).unwrap();
                    let said = "format: magvault-outcome/1\nstatus: refused\nmessage: it is online already\n";
                    crate::textfile::atomic_write_mode(&req.with_extension("result"), said.as_bytes(), 0o644).unwrap();
                    return text;
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
        });
        let end = answer(&may, &mine, "pull 20261201_x species run 7").unwrap();
        assert_eq!(end.code, crate::gate::REFUSED_EXIT);
        assert!(end.hint.unwrap().contains("it is online already"));
        let text = serve.join().unwrap();
        assert!(text.contains("mag: 20261201_x\nreason: species run 7\n"), "{text}");
        let left =
            |x: &str| std::fs::read_dir(&mine).unwrap().flatten().any(|e| e.path().extension().is_some_and(|y| y == x));
        assert!(!left("result"), "read and removed");
        let _ = std::fs::remove_dir_all(mine);
    }

    #[test]
    fn a_path_that_is_not_there_or_goes_up_is_said_so() {
        let root = crate::testkit::scratch("reader-gate-look");
        std::fs::create_dir_all(root.join("mags/Mag 18")).unwrap();
        let read = parse_read(&format!("mags={0}/mags,catalogue-people={0}/no", root.display())).unwrap();
        let g = ReaderGate { read, ..gate(None) };
        let look = |path: &str| {
            ReaderGate::look(&g.transfer(&format!("rsync --server --sender -te.L . {path}")).unwrap())
                .map_err(|e| e.into_msg())
        };
        for ok in [r"mags/Mag\ 18/", "mags/", "mags/{x,y}", "mags/*"] {
            assert_eq!(look(ok), Ok(()), "{ok}");
        }
        assert_eq!(look("mags/Mag19").unwrap_err(), "mags/Mag19 is not on the server");
        assert!(look("mags/../db").unwrap_err().ends_with("mags/../db: no .. in a path"));
        assert!(look("catalogue-people/").unwrap_err().contains("may not read the names of people yet"));
        let _ = std::fs::remove_dir_all(root);
    }
}
