//! Letting a computer in, from the code to the answer (PLAN.md D72; `crate::join`): a thread
//! holds the door and does what takes time, and the screen shows what it says. When the
//! screen goes, the thread sees it and shuts the door.

use crate::access::steps::{self, Hands};
use crate::access::User;
use crate::config::Config;
use crate::error::Result;
use crate::fieldset::Secret;
use crate::join::door::{Door, Guest, Place, Seen};
use crate::join::scrypt::SLOW;
use crate::tui::question::{answer, Answer};
use crate::tui::widgets::Note;
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

/// How far it is.
#[derive(Debug, Clone, PartialEq)]
pub enum Stage {
    /// The door is made ready, and the code.
    Readying,
    /// The code, and when it works no more.
    Waiting { code: String, until: Instant },
    /// A computer has come, at this moment.
    Came {
        guest: Guest,
        at: Instant,
        /// The key of before that goes when it is let in.
        before: Option<String>,
    },
    /// Its account, its folders and its key are being made.
    LettingIn { computer: String },
    /// Let in, under this label.
    In { label: String },
    /// Over: why.
    Over(String),
}

/// `Enter` counts only after this: nobody has read three words sooner.
const READ: Duration = Duration::from_secs(1);
const LOOK: Duration = Duration::from_millis(300);

/// What the screen says to the thread; leaving says it by dropping.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Word {
    LetIn,
    Refuse,
}

#[derive(Debug)]
pub struct Letting {
    pub who: User,
    pub stage: Stage,
    tell: Sender<Word>,
    news: Receiver<Stage>,
}

/// What a key leads to.
#[derive(Debug)]
pub enum Next {
    Stay,
    Leave(Option<Note>),
}

impl Letting {
    pub fn start(cfg: &Config, by: String, password: Option<Secret>, who: User) -> Letting {
        let (tell, told) = channel();
        let (say, news) = channel();
        let (cfg, of) = (cfg.clone(), who.clone());
        std::thread::spawn(move || {
            let hands = Hands { cfg: &cfg, by: &by, password, wait: super::super::ANSWER_WAIT };
            let end = through(&hands, &of, &told, &say).unwrap_or_else(|e| Stage::Over(e.into_msg()));
            // ignore: nobody looks any more
            let _ = say.send(end);
        });
        Letting { who, stage: Stage::Readying, tell, news }
    }

    /// Take what the thread said.
    pub fn news(&mut self) {
        while let Ok(stage) = self.news.try_recv() {
            self.stage = stage;
        }
    }

    pub fn key(&mut self, k: KeyEvent) -> Next {
        match &self.stage {
            Stage::Came { guest, at, .. } => match answer(k) {
                Answer::Yes if at.elapsed() >= READ => {
                    let computer = guest.computer.clone();
                    self.say(Word::LetIn);
                    self.stage = Stage::LettingIn { computer };
                    Next::Stay
                }
                _ if k.code == KeyCode::Esc => {
                    let why = format!(
                        "{} was not let in. When the words were not the same, somebody else had the code: make a new one",
                        guest.computer
                    );
                    self.say(Word::Refuse);
                    Next::Leave(Some(Note::warn(why)))
                }
                _ => Next::Stay,
            },
            // Half made is worse than a moment's wait.
            Stage::LettingIn { .. } => Next::Stay,
            Stage::Readying | Stage::Waiting { .. } if k.code == KeyCode::Esc => {
                Next::Leave(Some(Note::warn("nobody was let in; the code works no more".into())))
            }
            Stage::In { label } if matches!(k.code, KeyCode::Enter | KeyCode::Esc) => {
                Next::Leave(Some(Note::good(format!("{label} is let in, for {}", self.who.name))))
            }
            Stage::Over(_) if matches!(k.code, KeyCode::Enter | KeyCode::Esc) => Next::Leave(None),
            _ => Next::Stay,
        }
    }

    fn say(&self, w: Word) {
        // ignore: the thread has ended, and its last word is on its way
        let _ = self.tell.send(w);
    }

    /// At a stage of a test's choice, with nobody behind it.
    #[cfg(test)]
    pub fn at(who: User, stage: Stage) -> Letting {
        let (tell, _) = channel();
        let (_, news) = channel();
        Letting { who, stage, tell, news }
    }
}

const LEFT: &str = "the screen was left";

/// The thread's work, to its last word.
fn through(hands: &Hands<'_>, who: &User, told: &Receiver<Word>, say: &Sender<Stage>) -> Result<Stage> {
    let place = Place::here(hands.cfg)?;
    hands.take(&steps::ready(hands.cfg)?)?;
    let mut door = Door::open(place, &std::env::current_exe()?, SLOW)?;
    let until = Instant::now() + door.left();
    if say.send(Stage::Waiting { code: door.code(), until }).is_err() {
        return Ok(Stage::Over(LEFT.into()));
    }
    let mut waiting: Option<Guest> = None;
    loop {
        match door.look()? {
            Seen::Nothing => {}
            Seen::Came(guest) => {
                waiting = Some(guest.clone());
                let before = crate::join::key_of_before(hands.cfg, &guest)?;
                if say.send(Stage::Came { guest, at: Instant::now(), before }).is_err() {
                    return Ok(Stage::Over(LEFT.into()));
                }
            }
            Seen::Left => {
                return Ok(Stage::Over("the computer went away before it was let in; make a new code".into()))
            }
            Seen::TooLate => return Ok(Stage::Over("no computer came in 15 minutes; the code works no more".into())),
        }
        match (told.recv_timeout(LOOK), &waiting) {
            (Ok(Word::LetIn), Some(guest)) => {
                return crate::join::admit(&mut door, guest, who, hands).map(|label| Stage::In { label })
            }
            (Err(RecvTimeoutError::Timeout) | Ok(Word::LetIn), _) => {}
            (Ok(Word::Refuse), Some(guest)) => {
                crate::join::turn_away(&mut door, guest, hands)?;
                return Ok(Stage::Over(LEFT.into()));
            }
            // The screen has gone: the door tells the computer as it shuts.
            (Ok(Word::Refuse) | Err(RecvTimeoutError::Disconnected), _) => return Ok(Stage::Over(LEFT.into())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn came(ago: Duration) -> Letting {
        let guest = Guest::for_tests("thabo-laptop", "river · anvil · sunbird");
        let at = Instant::now().checked_sub(ago).unwrap();
        Letting::at(crate::access::person("mg_thabo", 40_001), Stage::Came { guest, at, before: None })
    }

    #[test]
    fn enter_counts_after_a_second_and_esc_refuses_at_once() {
        let press = |l: &mut Letting, c| l.key(KeyEvent::from(c));
        let mut l = came(Duration::ZERO);
        assert!(matches!(press(&mut l, KeyCode::Enter), Next::Stay));
        assert!(matches!(l.stage, Stage::Came { .. }), "too soon to have read them");
        let mut l = came(READ);
        assert!(matches!(press(&mut l, KeyCode::Char('y')), Next::Stay));
        assert!(matches!(press(&mut l, KeyCode::Enter), Next::Stay));
        assert!(matches!(&l.stage, Stage::LettingIn { computer } if computer == "thabo-laptop"));
        assert!(matches!(press(&mut l, KeyCode::Esc), Next::Stay), "not left half made");
        assert!(matches!(press(&mut came(Duration::ZERO), KeyCode::Esc), Next::Leave(Some(n)) if !n.ok()));
        assert!(matches!(press(&mut came(READ), KeyCode::Char('x')), Next::Stay), "one key refuses");
    }

    #[test]
    fn a_server_that_is_not_ready_says_why_and_leaving_is_free() {
        let mut s = crate::testkit::server("access-letting");
        s.cfg.paths.event_folder = None;
        let mut l = Letting::start(&s.cfg, "anna".into(), None, crate::access::person("mg_thabo", 40_001));
        let end = Instant::now() + Duration::from_secs(10);
        while matches!(l.stage, Stage::Readying) && Instant::now() < end {
            l.news();
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(matches!(&l.stage, Stage::Over(why) if why.contains("event folder")), "{:?}", l.stage);
        assert!(matches!(l.key(KeyEvent::from(KeyCode::Enter)), Next::Leave(None)));
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
