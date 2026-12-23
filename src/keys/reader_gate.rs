//! `magvault gate --reader …`: the forced command of a reader key (PLAN.md D36,
//! docs/app-access.md §10a). Runs as `magvaultreader`. It knows only what its command line
//! says, as the account cannot enter the config folder.
//!
//! Allowed commands (`SSH_ORIGINAL_COMMAND`), nothing else:
//!   rsync --server --sender …   a copy of something the key may read. The path starts with
//!                               the folder's word: `mags/<folder>/`, `catalogue/share.txt`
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
use std::process::ExitCode;
use std::time::Instant;

/// The answer to `folders`: `folder: <word>` lines and `kbps: <n>` when there is a limit.
pub const FOLDERS_FORMAT: &str = "magvault-reader-folders/1";
/// Seconds without a byte before rsync gives up: a program that went away must not keep its
/// key's one transfer. A shorter `--timeout` of the program's own stays.
const TIMEOUT: u32 = 1800;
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
            return Err(refused("no path was asked for".into()));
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
        Ok(Transfer { part: *part, root: root.clone(), command, asked: paths.join(" ") })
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
        for (part, _) in &self.read {
            out.push_str(&format!("folder: {part}\n"));
        }
        if let Some(n) = self.kbps {
            out.push_str(&format!("kbps: {n}\n"));
        }
        out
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
    fn copy(&self, mine: &Path, t: &Transfer) -> Result<ExitCode> {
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
            return Ok(ExitCode::SUCCESS);
        }
        let code = status.code().and_then(|c| u8::try_from(c).ok()).unwrap_or(1);
        queue_lines(mine, &[(Level::Warn, format!("reading {what} ended with status {code} after {secs} s"))]);
        Ok(ExitCode::from(code))
    }
}

/// The forced command. The exit status is rsync's own for a transfer.
///
/// # Errors
/// A refusal ([`ErrorKind::Refused`]), a transfer that runs already, or a server that is not
/// set up for reader keys.
pub fn run(g: &ReaderGate) -> Result<ExitCode> {
    if !crate::gate::client_label(&g.label) {
        crate::bail!("invalid key label");
    }
    let command =
        std::env::var("SSH_ORIGINAL_COMMAND").map_err(|_| Error::new("this key only runs the Magvault gate".into()))?;
    // What it leaves in the mailbox is serve's group's too.
    crate::sys::set_umask(0o007);
    let mine = g.own_folder()?;
    if command.trim() == "folders" {
        reply(&g.folders())?;
        return Ok(ExitCode::SUCCESS);
    }
    let t = g.transfer(&command).inspect_err(|e| {
        queue_lines(&mine, &[(Level::Warn, format!("{} (command: {command})", e.msg()))]);
    })?;
    g.copy(&mine, &t)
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
        let want = "format: magvault-reader-folders/1\nfolder: mags\nfolder: catalogue\nkbps: 7\n";
        assert_eq!(gate(Some(7)).folders(), want);
    }
}
