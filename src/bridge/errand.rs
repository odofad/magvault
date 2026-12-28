//! Root actions from inside the bridge (PLAN.md D68). The screens run as the archive's
//! account, which has no password. The program that the person started waits behind them,
//! under the person's own account; it runs the root helper for them, with the person's own
//! password, through the sudo rule for `magvault-admins`. The helper, and nothing else.
//!
//! They talk over a socket that has a random name and no file. Each side asks the kernel who
//! the other is before a word is said: the errand is run for the archive's account only, and
//! a password is given to nobody but the person who opened the screens.

use crate::error::{Error, ErrorKind, Result};
use crate::fieldset::{self, Secret, Sudo};
use crate::shared::setup_rules::ACCOUNT;
use std::io::{Read, Write};
use std::os::linux::net::SocketAddrExt;
use std::os::unix::net::{SocketAddr, UnixListener, UnixStream};
use std::path::PathBuf;
use std::time::Duration;

/// The hidden option that carries the socket's name over the bridge.
pub const OPTION: &str = "--bridge";
/// The longest text of an errand or its answer.
const MOST: u32 = 16 * 1024 * 1024;
/// The most words of an errand (the password, the verb, its arguments) or its answer.
const WORDS: usize = 100_000;
/// A caller that says nothing is not waited for.
const SPEAKS_IN: Duration = Duration::from_secs(10);

/// What the helper said: its output or why not, and its messages.
pub type Answer = (Result<String>, Vec<String>);

/// Wait for errands behind the screens, until this program ends. The socket's name.
///
/// # Errors
/// The socket cannot be made.
pub fn wait() -> Result<String> {
    let name = format!("magvault-{}", crate::util::uuid_v4()?);
    let listener = UnixListener::bind_addr(&SocketAddr::from_abstract_name(name.as_bytes())?)?;
    std::thread::spawn(move || {
        for one in listener.incoming().flatten() {
            let account = crate::readers::number("passwd", ACCOUNT);
            if account.is_some() && crate::sys::peer(&one).ok() == account {
                // ignore: the screens have gone; the helper's work is done all the same
                let _ = run(one, helper);
            }
        }
    });
    Ok(name)
}

fn helper(args: &[String], password: Option<Secret>) -> Answer {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    fieldset::run_helper_lines(&PathBuf::from(crate::zmag::helper::HELPER), &args, Sudo::Given(password))
}

/// One errand: heard, run and answered.
fn run(mut s: UnixStream, helper: impl Fn(&[String], Option<Secret>) -> Answer) -> Result<()> {
    s.set_read_timeout(Some(SPEAKS_IN))?;
    let mut words = hear(&mut s)?;
    if words.len() < 2 {
        crate::bail!("not an errand");
    }
    let args = words.split_off(1);
    let password = words.pop().filter(|p| !p.is_empty()).map(Secret);
    let (out, lines) = helper(&args, password);
    let (kind, text) = match out {
        Ok(text) => ("ok", text),
        Err(e) if e.kind() == ErrorKind::Refused => ("refused", e.into_msg()),
        Err(e) => ("wrong", e.into_msg()),
    };
    let answer = [kind.to_string(), text].into_iter().chain(lines).collect::<Vec<_>>();
    say(&mut s, &answer)
}

/// The socket's name, in a program that was started over the bridge.
fn name() -> Option<String> {
    let mut args = std::env::args().skip(1);
    (args.next().as_deref() == Some(OPTION)).then(|| args.next()).flatten()
}

/// Who opened the screens, by number: sudo says it.
fn opener() -> Option<u32> {
    std::env::var("SUDO_UID").ok()?.parse().ok()
}

/// Is a password needed for a root action? Not by root, on this side or behind the screens.
pub fn needs_password() -> bool {
    !(fieldset::is_root() || name().is_some() && opener() == Some(0))
}

/// Have the program behind the screens run the helper; `None` when there is none, and this
/// program runs it itself.
pub fn send(args: &[String], password: Option<&Secret>) -> Option<Answer> {
    let (name, opener) = (name()?, opener()?);
    Some(ask(&name, opener, args, password).unwrap_or_else(|e| {
        let why = format!("the program that opened these screens does not answer ({}); open Magvault again", e.msg());
        (Err(Error::new(why)), Vec::new())
    }))
}

fn ask(name: &str, opener: u32, args: &[String], password: Option<&Secret>) -> Result<Answer> {
    let mut s = UnixStream::connect_addr(&SocketAddr::from_abstract_name(name.as_bytes())?)?;
    if crate::sys::peer(&s)? != opener {
        crate::bail!("it is somebody else's");
    }
    let mut words = vec![password.map(|p| p.0.clone()).unwrap_or_default()];
    words.extend(args.iter().cloned());
    let said = say(&mut s, &words);
    // The copy of the password is wiped as it goes.
    drop(Secret(words.swap_remove(0)));
    said?;
    let mut answer = hear(&mut s)?.into_iter();
    let (Some(kind), Some(text)) = (answer.next(), answer.next()) else { crate::bail!("it said nothing") };
    let out = match kind.as_str() {
        "ok" => Ok(text),
        "refused" => Err(Error::with(ErrorKind::Refused, text)),
        _ => Err(Error::new(text)),
    };
    Ok((out, answer.collect()))
}

/// Words on the wire: how many, then each with its length before it.
fn say(s: &mut UnixStream, words: &[String]) -> Result<()> {
    let number = |n: usize| u32::try_from(n).map(u32::to_le_bytes).map_err(|_| Error::new("too long".into()));
    s.write_all(&number(words.len())?)?;
    for w in words {
        s.write_all(&number(w.len())?)?;
        s.write_all(w.as_bytes())?;
    }
    Ok(s.flush()?)
}

fn hear(s: &mut UnixStream) -> Result<Vec<String>> {
    let number = |s: &mut UnixStream| -> Result<u32> {
        let mut b = [0u8; 4];
        s.read_exact(&mut b)?;
        Ok(u32::from_le_bytes(b))
    };
    let many = number(s)? as usize;
    if many > WORDS {
        crate::bail!("too long");
    }
    let mut words = Vec::new();
    for _ in 0..many {
        let len = number(s)?;
        if len > MOST {
            crate::bail!("too long");
        }
        let mut b = vec![0u8; len as usize];
        s.read_exact(&mut b)?;
        words.push(String::from_utf8(b).map_err(|_| Error::new("not text".into()))?);
    }
    Ok(words)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn door(name: &str, times: usize) -> std::thread::JoinHandle<()> {
        let at = SocketAddr::from_abstract_name(name.as_bytes()).unwrap();
        let listener = UnixListener::bind_addr(&at).unwrap();
        std::thread::spawn(move || {
            for _ in 0..times {
                let (s, _) = listener.accept().unwrap();
                let _ = run(s, |args, pw| match pw {
                    Some(p) if p.0 == "right" => (Ok(format!("did {}\n", args.join("|"))), vec!["a line".into()]),
                    _ => (Err(Error::with(ErrorKind::Refused, "no")), Vec::new()),
                });
            }
        })
    }

    #[test]
    fn an_errand_goes_over_with_its_password_and_the_answer_comes_back_as_it_was() {
        let name = format!("magvault-test-{}", crate::util::uuid_v4().unwrap());
        let me = crate::sys::own_ids().0;
        let d = door(&name, 2);
        let args = ["zmag-scrub".to_string(), "with\na new line".into()];
        let (out, lines) = ask(&name, me, &args, Some(&Secret("right".into()))).unwrap();
        assert_eq!(
            (out.unwrap().as_str(), lines.as_slice()),
            ("did zmag-scrub|with\na new line\n", &["a line".into()][..])
        );
        let (out, _) = ask(&name, me, &args, Some(&Secret("wrong".into()))).unwrap();
        assert_eq!(out.unwrap_err().kind(), ErrorKind::Refused);
        d.join().unwrap();
    }

    #[test]
    fn a_password_is_given_to_nobody_but_the_one_who_opened_the_screens() {
        let name = format!("magvault-test-{}", crate::util::uuid_v4().unwrap());
        let at = SocketAddr::from_abstract_name(name.as_bytes()).unwrap();
        let listener = UnixListener::bind_addr(&at).unwrap();
        let other = crate::sys::own_ids().0 + 1;
        let e = ask(&name, other, &["x".to_string()], Some(&Secret("right".into()))).unwrap_err();
        assert!(e.msg().contains("somebody else's"), "{}", e.msg());
        let mut heard = Vec::new();
        listener.accept().unwrap().0.read_to_end(&mut heard).unwrap();
        assert!(heard.is_empty(), "not a byte was said");
    }
}
