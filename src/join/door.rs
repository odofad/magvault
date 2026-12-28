//! The administrator's side of a join. Whoever holds a [`Door`] holds the code: a screen or
//! `magvault access`. Dropping it ends the code, also when the program dies: nobody answers
//! any more then, and sshd takes no key after its time. The secret is in this program's memory
//! alone, and nothing of it is in a file or a request.
//!
//! sshd reads the one file it needs (`/run/magvault/join/key`, a line for the key of the
//! waiting code) as [`super::ACCOUNT`]. The file goes as soon as somebody has knocked, so a
//! code opens the door once.

use super::code::{Code, Keys};
use super::letter::{Answer, Knock};
use super::scrypt::Cost;
use super::WORKS_FOR;
use crate::error::{Context, Error, ErrorKind, Result};
use crate::layout::{JoinMail, SHARED_FILE};
use crate::textfile::atomic_write_mode;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Instant;

/// Where the door is on this computer.
#[derive(Debug, Clone)]
pub struct Place {
    /// In memory; serve's service makes the folder it is in.
    pub run: PathBuf,
    /// The public half of the server's own SSH key.
    pub host_key: PathBuf,
    pub mail: JoinMail,
}

impl Place {
    /// # Errors
    /// The server has no folder for requests, as one set up by hand may not have.
    pub fn here(cfg: &crate::config::Config) -> Result<Place> {
        let mail = JoinMail::of(cfg)
            .ok_or_else(|| Error::new("this server has no event folder, which letting a computer in needs".into()))?;
        let host_key = PathBuf::from("/etc/ssh/ssh_host_ed25519_key.pub");
        Ok(Place { run: PathBuf::from("/run/magvault/join"), host_key, mail })
    }

    fn key(&self) -> PathBuf {
        self.run.join("key")
    }
}

/// Who may read the line for sshd: it holds a public key, which opens nothing.
const FOR_SSHD: u32 = 0o644;

/// A waiting code, and what becomes of it.
#[derive(Debug)]
pub struct Door {
    place: Place,
    code: Code,
    keys: Keys,
    /// The server's own public key.
    server: String,
    cost: Cost,
    until: Instant,
    /// The computer that came, once one has.
    guest: Option<Guest>,
    over: bool,
    /// One code at a time: held for as long as this is.
    _one: std::fs::File,
}

/// A computer that knew the code and waits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Guest {
    id: String,
    /// What it calls itself, as a label.
    pub computer: String,
    /// Its public key.
    pub public: String,
    /// The three words that its own screen shows now.
    pub words: String,
}

#[cfg(test)]
impl Guest {
    pub fn for_tests(computer: &str, words: &str) -> Guest {
        Guest { id: "a".into(), computer: computer.into(), public: String::new(), words: words.into() }
    }
}

/// What happened since the last look.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Seen {
    Nothing,
    /// Compare the words, then [`Door::let_in`] or [`Door::refuse`].
    Came(Guest),
    /// The computer that waited went away.
    Left,
    /// Nobody came in time.
    TooLate,
}

impl Door {
    /// Make a code and have sshd take its key. Takes about a second, on purpose.
    ///
    /// # Errors
    /// Somebody else's code waits ([`ErrorKind::Busy`]), or the server is not ready for it.
    pub fn open(place: Place, exe: &Path, cost: Cost) -> Result<Door> {
        std::fs::create_dir_all(&place.run)
            .map_err(|e| Error::new(format!("Magvault does not run on this server; start it first ({e})")))?;
        let one = std::fs::File::create(place.run.join("one")).ctx("cannot open the door")?;
        if !locked(&one) {
            let why = "another computer is being let in from another screen just now; try again when that is done";
            return Err(Error::with(ErrorKind::Busy, why));
        }
        place.mail.empty()?;
        let server = std::fs::read_to_string(&place.host_key)
            .ctx(format!("cannot read the server's own SSH key, {}", place.host_key.display()))?;
        let code = Code::new()?;
        let keys = code.keys(&server, cost)?;
        let line = line_for_sshd(&place.mail, exe, &keys.public, crate::time::now_secs())?;
        atomic_write_mode(&place.key(), line.as_bytes(), FOR_SSHD)?;
        let until = Instant::now() + WORKS_FOR;
        Ok(Door { place, code, keys, server, cost, until, guest: None, over: false, _one: one })
    }

    /// `KUDU RIVER 4821 MOPANE`, for the screen only.
    pub fn code(&self) -> String {
        self.code.shown()
    }

    /// How long the code still works.
    pub fn left(&self) -> std::time::Duration {
        self.until.saturating_duration_since(Instant::now())
    }

    /// Look in the mailbox. When somebody has come this takes half a second, on purpose.
    ///
    /// # Errors
    /// The answer to a computer cannot be written.
    pub fn look(&mut self) -> Result<Seen> {
        let waiting = self.place.mail.knocks();
        if self.over {
            return Ok(Seen::Nothing);
        }
        if let Some(guest) = &self.guest {
            let id = guest.id.clone();
            for late in waiting.iter().filter(|w| **w != id) {
                self.answer(late, &Answer::Used)?;
            }
            if waiting.contains(&id) {
                return Ok(Seen::Nothing);
            }
            self.over = true;
            return Ok(Seen::Left);
        }
        if let Some(first) = waiting.first() {
            // Before anything else: the code has been used.
            self.shut();
            return self.greet(first).inspect_err(|_| self.over = true);
        }
        if self.left().is_zero() {
            self.shut();
            self.over = true;
            return Ok(Seen::TooLate);
        }
        Ok(Seen::Nothing)
    }

    fn greet(&mut self, id: &str) -> Result<Seen> {
        let mut text = String::new();
        crate::sys::open_no_link(&self.place.mail.knock(id))
            .and_then(|f| f.take(super::letter::LONGEST).read_to_string(&mut text))
            .ctx("cannot read what the computer sent")?;
        let Knock { computer, public } = Knock::parse(&text)?;
        let words = self.keys.secret.words(&self.server, &public, self.cost)?;
        let proof = self.keys.secret.proof(&self.server, &public)?;
        self.answer(id, &Answer::Wait { proof })?;
        let guest = Guest { id: id.into(), computer, public, words };
        self.guest = Some(guest.clone());
        Ok(Seen::Came(guest))
    }

    /// Its account, its folders and its key are there: tell it.
    ///
    /// # Errors
    /// Nobody waits, or the answer cannot be written.
    pub fn let_in(&mut self, account: &str, label: &str) -> Result<()> {
        self.end(&Answer::In { account: account.into(), label: label.into() })
    }

    /// # Errors
    /// As [`Door::let_in`].
    pub fn refuse(&mut self) -> Result<()> {
        self.end(&Answer::Refused)
    }

    fn end(&mut self, with: &Answer) -> Result<()> {
        let Some(id) = self.guest.as_ref().filter(|_| !self.over).map(|g| g.id.clone()) else {
            crate::bail!("no computer is waiting any more");
        };
        self.answer(&id, with)?;
        self.over = true;
        Ok(())
    }

    fn answer(&self, id: &str, with: &Answer) -> Result<()> {
        atomic_write_mode(&self.place.mail.answer(id), with.text().as_bytes(), SHARED_FILE)
    }

    /// sshd finds no key any more.
    fn shut(&self) {
        if let Err(e) = std::fs::remove_file(self.place.key()) {
            crate::log::dbg("keys", &format!("the door's key is gone already: {e}"));
        }
    }
}

impl Drop for Door {
    fn drop(&mut self) {
        self.shut();
        if self.guest.is_some() && !self.over {
            // ignore: nobody is there to be told; the key is gone, so the guest cannot come in
            let _ = self.refuse();
        }
    }
}

/// Take the lock. A program that is just being started from this one holds it too, for a
/// moment: an earlier code's lock is gone only then.
fn locked(one: &std::fs::File) -> bool {
    (0..20).any(|n| {
        std::thread::sleep(std::time::Duration::from_millis(if n == 0 { 0 } else { 50 }));
        one.try_lock().is_ok()
    })
}

/// The line that `AuthorizedKeysCommand` hands sshd: the code's key, for as long as the code
/// works, and one command for it.
fn line_for_sshd(mail: &JoinMail, exe: &Path, public: &str, now: i64) -> Result<String> {
    let (exe, root) = (crate::keys::in_command(exe)?, crate::keys::in_command(&mail.root)?);
    let t = crate::time::iso_utc(now + WORKS_FOR.as_secs() as i64);
    // 2026-12-28T14:35:00Z is 20261228143500Z here.
    let until: String = t.chars().filter(char::is_ascii_alphanumeric).filter(|c| *c != 'T').collect();
    Ok(format!("restrict,expiry-time=\"{until}\",command=\"{exe} gate --join {root}\" {public}\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys::fixtures::{ED_A, ED_B};

    const QUICK: Cost = Cost { n: 16, r: 1, p: 1 };

    fn place(name: &str) -> Place {
        let d = crate::testkit::scratch(name);
        std::fs::write(d.join("host.pub"), format!("{ED_A}\n")).unwrap();
        let mail = JoinMail { root: d.join("event_folder") };
        for dir in [mail.inbox(), mail.answers()] {
            std::fs::create_dir_all(dir).unwrap();
        }
        Place { run: d.join("run"), host_key: d.join("host.pub"), mail }
    }

    fn open(p: &Place) -> Result<Door> {
        Door::open(p.clone(), Path::new("/usr/bin/magvault"), QUICK)
    }

    fn knock(p: &Place, id: &str) {
        let k = Knock { computer: "Thabo's Laptop".into(), public: ED_B.into() };
        std::fs::write(p.mail.knock(id), k.text()).unwrap();
    }

    fn answer(p: &Place, id: &str) -> Answer {
        Answer::parse(&std::fs::read_to_string(p.mail.answer(id)).unwrap()).unwrap()
    }

    #[test]
    fn a_code_lets_one_computer_in_and_the_second_hears_that_it_is_used() {
        let p = place("door-one");
        let mut d = open(&p).unwrap();
        let line = std::fs::read_to_string(p.key()).unwrap();
        assert!(
            line.starts_with("restrict,expiry-time=\"20") && line.contains("/usr/bin/magvault gate --join "),
            "{line}"
        );
        assert!(line.trim_end().ends_with(&d.keys.public) && line.lines().count() == 1, "{line}");
        assert_eq!(open(&p).unwrap_err().kind(), ErrorKind::Busy, "one code at a time");
        assert_eq!(d.look().unwrap(), Seen::Nothing);
        assert!(d.let_in("mg_x", "x").is_err(), "nobody is there");
        knock(&p, "a");
        let Seen::Came(guest) = d.look().unwrap() else { panic!("it came") };
        assert!(!p.key().exists(), "used by the first that logs in");
        assert_eq!((guest.computer.as_str(), guest.public.as_str()), ("thabo-s-laptop", ED_B));
        // What the computer works out from the code it was told.
        let its = Code::parse(&d.code()).unwrap().keys(ED_A, QUICK).unwrap().secret;
        assert_eq!(its.words(ED_A, ED_B, QUICK).unwrap(), guest.words);
        assert_eq!(answer(&p, "a"), Answer::Wait { proof: its.proof(ED_A, ED_B).unwrap() });
        knock(&p, "b");
        assert_eq!(d.look().unwrap(), Seen::Nothing);
        assert_eq!(answer(&p, "b"), Answer::Used);
        d.let_in("mg_thabo", "thabo-s-laptop").unwrap();
        assert!(matches!(answer(&p, "a"), Answer::In { account, .. } if account == "mg_thabo"));
        drop(d);
        assert!(matches!(answer(&p, "a"), Answer::In { .. }), "leaving changes nothing afterwards");
        let _ = std::fs::remove_dir_all(p.run.parent().unwrap());
    }

    #[test]
    fn a_code_ends_with_its_time_its_screen_or_its_computer() {
        let p = place("door-ends");
        let mut d = open(&p).unwrap();
        d.until = Instant::now();
        assert_eq!(d.look().unwrap(), Seen::TooLate);
        assert!(!p.key().exists());
        drop(d);
        let mut d = open(&p).unwrap();
        knock(&p, "a");
        assert!(matches!(d.look().unwrap(), Seen::Came(_)));
        drop(d);
        assert_eq!(answer(&p, "a"), Answer::Refused, "the screen was left");
        let mut d = open(&p).unwrap();
        assert!(p.mail.knocks().is_empty(), "nothing of an old code is taken for a new one's");
        knock(&p, "c");
        d.look().unwrap();
        std::fs::remove_file(p.mail.knock("c")).unwrap();
        assert_eq!(d.look().unwrap(), Seen::Left);
        assert!(d.let_in("mg_x", "x").is_err(), "it is not there to be told");
        let _ = std::fs::remove_dir_all(p.run.parent().unwrap());
    }
}
