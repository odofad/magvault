//! The player beside the Logging screen (PLAN.md D39, D56): MagPlay, a program of its own
//! with its own window, started here as a child and spoken to in lines on its stdin and
//! stdout. Logging works without it: whatever goes wrong here is a reason to show, never an
//! error that stops anything.

pub(crate) mod json;
mod protocol;
pub use protocol::{Command, Event, Fault, Key, Keys, Opened, Position, PROTOCOL};

use crate::cmd::Cmd;
use crate::error::{Error, ErrorKind, Result};
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin};

/// The program, when `magvault.conf` names no other.
pub const PROGRAM: &str = "magplay";

/// Commands without an answer yet, at most: a player that is stuck gets no more, so writing
/// to it never waits.
const UNANSWERED_MOST: u64 = 40;

/// What the player's thread tells.
#[derive(Debug, Clone, PartialEq)]
pub enum News {
    Said(Option<u64>, Event),
    /// It has gone, with this exit code; none when it was killed.
    Gone(Option<i32>),
}

/// A running player. Dropping it ends it: the player goes when its stdin closes.
pub struct Player {
    stdin: ChildStdin,
    asked: u64,
    answered: u64,
}

impl Player {
    /// Start `program`; `tell` gets what it says, on a thread, until it has gone.
    ///
    /// # Errors
    /// It is not installed, or cannot be started.
    pub fn start(program: &str, tell: impl Fn(News) + Send + 'static) -> Result<Player> {
        Self::talk(Cmd::new(program), tell).map_err(|e| match e.kind() {
            ErrorKind::ToolMissing => Error::with(e.kind(), format!("{program} is not installed")),
            _ => e,
        })
    }

    fn talk(program: Cmd, tell: impl Fn(News) + Send + 'static) -> Result<Player> {
        let mut child = program.converse()?;
        let stdin = child.stdin.take().ok_or_else(|| Error::new("the player has no input".to_string()))?;
        std::thread::spawn(move || listen(child, &tell));
        Ok(Player { stdin, asked: 0, answered: 0 })
    }

    /// Ask for something: the number its answer has. `None` when it cannot be asked: the
    /// player has gone, or answers nothing any more.
    pub fn ask(&mut self, c: &Command) -> Option<u64> {
        if self.silent() {
            return None;
        }
        self.asked += 1;
        self.stdin.write_all(c.line(self.asked).as_bytes()).ok().map(|()| self.asked)
    }

    /// It answers nothing any more.
    pub fn silent(&self) -> bool {
        self.asked - self.answered >= UNANSWERED_MOST
    }

    /// The player answered command `id`; it answers them in order.
    pub fn answered(&mut self, id: u64) {
        self.answered = self.answered.max(id.min(self.asked));
    }
}

/// Read what it says to the end, then see how it ended.
fn listen(mut child: Child, tell: &dyn Fn(News)) {
    if let Some(out) = child.stdout.take() {
        // A line that cannot be read ends the conversation, as its end does.
        for line in BufReader::new(out).lines().map_while(std::result::Result::ok) {
            match protocol::read(&line) {
                Some((id, event)) => tell(News::Said(id, event)),
                None => crate::log::dbg("magplay", &format!("not an event: {}", crate::util::cut(&line, 200))),
            }
        }
    }
    tell(News::Gone(child.wait().ok().and_then(|s| s.code())));
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::{channel, Receiver};
    use std::time::Duration;

    /// A player made of shell lines, and what it says.
    fn play(script: &str) -> (Player, Receiver<News>) {
        let (tx, rx) = channel();
        // The test may have ended before the player did.
        let p = Player::talk(Cmd::new("sh").args(["-c", script]), move |n| drop(tx.send(n))).unwrap();
        (p, rx)
    }

    fn next(rx: &Receiver<News>) -> News {
        rx.recv_timeout(Duration::from_secs(10)).expect("the player says something")
    }

    #[test]
    fn it_is_asked_and_answers_until_its_input_closes() {
        let (mut p, rx) = play(
            r#"echo '{"event":"hello","protocol":"magplay/1"}'; echo noise
               read l; echo '{"event":"ok","id":1}'; cat >/dev/null; exit 0"#,
        );
        assert!(matches!(next(&rx), News::Said(None, Event::Hello { .. })));
        assert_eq!(p.ask(&Command::Play), Some(1));
        assert_eq!(next(&rx), News::Said(Some(1), Event::Other));
        drop(p);
        assert_eq!(next(&rx), News::Gone(Some(0)));
    }

    #[test]
    fn one_that_answers_nothing_is_not_asked_without_end() {
        let (mut p, _rx) = play("exec sleep 3");
        let asked = (0..1000).filter(|_| p.ask(&Command::Step(1)).is_some()).count() as u64;
        assert_eq!(asked, UNANSWERED_MOST);
        p.answered(5);
        assert!(p.ask(&Command::Play).is_some());
    }

    #[test]
    fn a_missing_program_and_one_that_stops_say_so() {
        let e = Player::start("/no/such/magplay", |_| {}).err().unwrap();
        assert_eq!(e.msg(), "/no/such/magplay is not installed");
        let (_p, rx) = play("exit 3");
        assert_eq!(next(&rx), News::Gone(Some(3)));
    }
}
