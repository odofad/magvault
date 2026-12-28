//! The new computer's side of a join: the server's key is fetched, the typed code is made into
//! a key with it, and that key opens the door once (the design, §3). Nothing that
//! helps anybody is sent before the server has proved that it knows the code too.

use super::code::{Code, Known};
use super::letter::{Answer, Knock};
use super::scrypt::{Cost, SLOW};
use super::ACCOUNT;
use crate::cmd::Cmd;
use crate::error::{Context, Error, ErrorKind, Result};
use crate::keys::handover::{self, PrivateKey};
use crate::keys::parse_public;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// What the screen shows while it goes on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    Looking,
    /// The server is found and knows the code: these words are on both screens.
    Waiting(String),
}

/// What a computer that was let in keeps.
#[derive(Debug)]
pub struct Joined {
    pub account: String,
    /// What it is called on the server.
    pub label: String,
    /// Its own key, which never left it.
    pub key: PrivateKey,
    /// The server's line for `known_hosts`: every later connection asks for this key.
    pub known: String,
}

/// Join the server at `host` with `code`. Waits for the administrator, for as long as a code
/// works; `gone` asked now and then ends it.
///
/// # Errors
/// Why not, in words for the person who typed it.
pub fn join(host: &str, code: &Code, tell: &mut dyn FnMut(Step), gone: &dyn Fn() -> bool) -> Result<Joined> {
    tell(Step::Looking);
    let known = server_key(host)?;
    let server = known.split_once(' ').map(|(_, key)| key.to_string()).unwrap_or_default();
    let keys = code.keys(&server, SLOW)?;
    let name = super::letter::label(&this_computer());
    let mine = handover::generate(&name)?;
    let (kind, blob) = parse_public(&mine.public)?;
    let knock = Knock { computer: name, public: format!("{kind} {blob}") };
    let files = Files::new(&keys.door, &known)?;
    let line = Line::open(host, &files, &knock)?;
    let talk = Talk { server: &server, knock: &knock, secret: &keys.secret, cost: SLOW };
    let (account, label) = talk.through(&line, tell, gone)?;
    Ok(Joined { account, label, key: mine.private, known })
}

fn this_computer() -> String {
    crate::util::hostname()
}

/// `<host> ssh-ed25519 <base64>`, as the computer at `host` says it: whether that is the right
/// one is known only by its proof.
fn server_key(host: &str) -> Result<String> {
    let out = Cmd::new("ssh-keyscan").args(["-T", "8", "-t", "ed25519", "--", host]).timeout(SCAN).output()?;
    let text = out.stdout_text();
    let line = text.lines().find(|l| !l.starts_with('#') && l.contains(" ssh-ed25519 "));
    let key = line.and_then(|l| l.split_once(' ')).map(|(_, key)| key.trim());
    match key {
        Some(key) => parse_public(key).map(|(kind, blob)| format!("{host} {kind} {blob}")),
        None => {
            crate::log::dbg("client", &format!("ssh-keyscan: {}", out.first_error_line().unwrap_or_default()));
            Err(Error::with(
                ErrorKind::Refused,
                format!("no server answers at {host}: is the name right, and is this computer on its network?"),
            ))
        }
    }
}

const SCAN: Duration = Duration::from_secs(15);

/// The two files ssh needs, in memory, for this one connection.
struct Files(PathBuf);

impl Files {
    fn new(door: &PrivateKey, known: &str) -> Result<Files> {
        let files = Files(handover::private_folder(Path::new("/dev/shm"))?);
        handover::write_private(door, &files.0.join("door"))?;
        std::fs::write(files.0.join("known"), format!("{known}\n")).ctx("cannot write in memory")?;
        Ok(files)
    }
}

impl Drop for Files {
    fn drop(&mut self) {
        // ignore: the folder is in memory, and goes with the login
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The connection: its answers come from a thread, so that the wait can be given up.
struct Line {
    ssh: std::process::Child,
    answers: std::sync::mpsc::Receiver<Result<Answer>>,
}

impl Line {
    fn open(host: &str, files: &Files, knock: &Knock) -> Result<Line> {
        let known = format!("UserKnownHostsFile={}", files.0.join("known").display());
        let mut ssh = Cmd::new("ssh")
            .args(["-F", "none", "-T", "-o", "BatchMode=yes", "-o", "ConnectTimeout=10", "-o", "IdentitiesOnly=yes"])
            .args(["-o", "StrictHostKeyChecking=yes", "-o", "HostKeyAlgorithms=ssh-ed25519", "-o", &known])
            .args(["-o", "ServerAliveInterval=10", "-o", "ServerAliveCountMax=3", "-i"])
            .arg(files.0.join("door"))
            .arg(format!("{ACCOUNT}@{host}"))
            .converse()?;
        // The letter goes first; the line stays open, as its end means that this computer went.
        if let Some(to) = ssh.stdin.as_mut() {
            if let Err(e) = to.write_all(knock.text().as_bytes()).and_then(|()| to.flush()) {
                crate::log::dbg("client", &format!("the door did not take the letter: {e}"));
            }
        }
        let (tx, answers) = std::sync::mpsc::channel();
        if let Some(out) = ssh.stdout.take() {
            std::thread::spawn(move || read_answers(BufReader::new(out), &tx));
        }
        Ok(Line { ssh, answers })
    }

    /// The next answer; `None` when the line ended.
    fn next(&self, gone: &dyn Fn() -> bool) -> Result<Option<Answer>> {
        use std::sync::mpsc::RecvTimeoutError as E;
        loop {
            match self.answers.recv_timeout(Duration::from_millis(200)) {
                Ok(a) => return a.map(Some),
                Err(E::Disconnected) => return Ok(None),
                Err(E::Timeout) if gone() => crate::bail!("you left; nothing was joined"),
                Err(E::Timeout) => {}
            }
        }
    }
}

impl Drop for Line {
    fn drop(&mut self) {
        drop(self.ssh.stdin.take());
        // ignore: it may have ended by itself
        let _ = self.ssh.kill();
        // ignore: only so that no ended program stays behind
        let _ = self.ssh.wait();
    }
}

fn read_answers(mut from: impl BufRead, tx: &std::sync::mpsc::Sender<Result<Answer>>) {
    let mut letter = String::new();
    loop {
        let before = letter.len();
        match from.read_line(&mut letter) {
            Ok(n) if n > 0 && (letter.len() as u64) < super::letter::LONGEST => {}
            _ => return,
        }
        let whole = letter[before..].trim().is_empty();
        if whole && tx.send(Answer::parse(&std::mem::take(&mut letter))).is_err() {
            return;
        }
    }
}

/// What is said over the line.
struct Talk<'a> {
    server: &'a str,
    knock: &'a Knock,
    secret: &'a Known,
    cost: Cost,
}

const NOT_TAKEN: &str = "this code was not taken. Look at the code and the server's name again; a code works once, \
                         for 15 minutes. When both are right, ask the administrator to look at \"Still to do\" on the server";
const USED: &str = "this code has been used by another computer. Ask the administrator for a new one, and tell them";
const REFUSED: &str = "the administrator did not let this computer in";
const NOT_THE_ONE: &str =
    "this is not the server that the code is from. Nothing was given to it; ask the administrator";

impl Talk<'_> {
    fn through(&self, line: &Line, tell: &mut dyn FnMut(Step), gone: &dyn Fn() -> bool) -> Result<(String, String)> {
        let no = |why: &str| Err(Error::with(ErrorKind::Refused, why));
        let mut proved = false;
        while let Some(answer) = line.next(gone)? {
            match answer {
                Answer::Wait { proof } if proof == self.secret.proof(self.server, &self.knock.public)? => {
                    proved = true;
                    tell(Step::Waiting(self.secret.words(self.server, &self.knock.public, self.cost)?));
                }
                Answer::In { account, label } if proved => {
                    if !crate::shared::access_rules::valid_account(&account) || !crate::gate::client_label(&label) {
                        crate::bail!("the server gave no account that this Magvault knows; is it a newer one?");
                    }
                    return Ok((account, label));
                }
                Answer::Wait { .. } | Answer::In { .. } => return no(NOT_THE_ONE),
                Answer::Used => return no(USED),
                Answer::Refused => return no(REFUSED),
            }
        }
        no(if proved {
            "the connection to the server broke off; ask the administrator for a new code"
        } else {
            NOT_TAKEN
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys::fixtures::{ED_A, ED_B};

    const QUICK: Cost = Cost { n: 16, r: 1, p: 1 };

    /// What comes of these letters from the server.
    fn after(letters: &[Answer]) -> (Vec<Step>, Result<(String, String)>) {
        let secret = Known::of_hex(&"07".repeat(32)).unwrap();
        let knock = Knock { computer: "ws".into(), public: ED_B.into() };
        let (tx, answers) = std::sync::mpsc::channel();
        read_answers(letters.iter().map(Answer::text).collect::<String>().as_bytes(), &tx);
        drop(tx);
        let line = Line { ssh: Cmd::new("cat").converse().unwrap(), answers };
        let mut steps = Vec::new();
        let talk = Talk { server: ED_A, knock: &knock, secret: &secret, cost: QUICK };
        let end = talk.through(&line, &mut |s| steps.push(s), &|| false);
        (steps, end)
    }

    #[test]
    fn it_believes_only_a_server_that_proved_it_knows_the_code() {
        let secret = Known::of_hex(&"07".repeat(32)).unwrap();
        let wait = Answer::Wait { proof: secret.proof(ED_A, ED_B).unwrap() };
        let open = Answer::In { account: "mg_thabo".into(), label: "ws".into() };
        let (steps, end) = after(&[wait.clone(), open.clone()]);
        assert_eq!(steps, [Step::Waiting(secret.words(ED_A, ED_B, QUICK).unwrap())]);
        assert_eq!(end.unwrap(), ("mg_thabo".into(), "ws".into()));
        let why = |letters: &[Answer]| after(letters).1.unwrap_err().into_msg();
        assert_eq!(why(&[open]), NOT_THE_ONE);
        assert_eq!(why(&[Answer::Wait { proof: "00".into() }]), NOT_THE_ONE);
        assert_eq!(why(&[]), NOT_TAKEN);
        assert_eq!(why(&[Answer::Used]), USED);
        assert_eq!(why(&[wait.clone(), Answer::Refused]), REFUSED);
        assert!(why(std::slice::from_ref(&wait)).contains("broke off"));
        let strange = Answer::In { account: "root".into(), label: "ws".into() };
        assert!(why(&[wait, strange]).contains("no account"));
    }
}
