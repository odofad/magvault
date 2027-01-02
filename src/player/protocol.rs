//! The lines of `magplay/1` Magvault writes and reads (`docs/protocol.md` in MagPlay's
//! repository). An event or a field Magvault does not know is passed over: a newer player
//! may say more.

use super::json::{quoted, Json};
use std::path::{Path, PathBuf};

pub const PROTOCOL: &str = "magplay/1";

/// What Magvault asks of the player.
#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    /// Paused, on its first frame.
    Open {
        path: PathBuf,
        title: String,
        /// Where it starts.
        frame: i64,
    },
    Close,
    Play,
    Toggle,
    /// The shuttle's speed; 0 is a pause.
    Rate(i64),
    Step(i64),
    Seek(f64),
    /// The channels heard, left and right in camera order.
    Hear(Vec<usize>),
    Keys(Keys),
    Quit,
}

/// Which keys pressed in its window the player keeps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Keys {
    /// Its own: playing, stepping, the full screen, its overlay. The rest come to Magvault.
    Playing,
    /// The same without the full screen, which the one window has itself.
    InWindow,
    /// None: a text is being typed.
    None,
}

/// The player's own keys, by its names for them.
const PLAYING: [&str; 10] = ["Space", "Left", "Right", "Esc", "j", "k", "l", "f", "M", "O"];
/// Those of them for the full screen.
const FULL: [&str; 2] = ["Esc", "f"];

impl Command {
    /// The line that asks this; the player answers it with `id`.
    pub fn line(&self, id: u64) -> String {
        let (name, fields) = match self {
            Command::Open { path, title, frame } => {
                let (path, title) = (quoted(&path.to_string_lossy()), quoted(title));
                ("open", format!(",\"path\":{path},\"title\":{title},\"frame\":{frame}"))
            }
            Command::Close => ("close", String::new()),
            Command::Play => ("play", String::new()),
            Command::Toggle => ("toggle", String::new()),
            Command::Rate(n) => ("rate", format!(",\"value\":{n}")),
            Command::Step(n) => ("step", format!(",\"frames\":{n}")),
            Command::Seek(s) => ("seek", format!(",\"seconds\":{s:.3}")),
            Command::Hear(channels) => {
                let list: Vec<String> = channels.iter().map(usize::to_string).collect();
                ("audio", format!(",\"channels\":[{}],\"map\":\"lr\"", list.join(",")))
            }
            Command::Keys(keys) => {
                let own: Vec<String> = match keys {
                    Keys::Playing => PLAYING.iter().map(|k| quoted(k)).collect(),
                    Keys::InWindow => PLAYING.iter().filter(|k| !FULL.contains(k)).map(|k| quoted(k)).collect(),
                    Keys::None => Vec::new(),
                };
                ("keys", format!(",\"own\":[{}]", own.join(",")))
            }
            Command::Quit => ("quit", String::new()),
        };
        format!("{{\"cmd\":\"{name}\"{fields},\"id\":{id}}}\n")
    }
}

/// What the player says.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    Hello {
        protocol: String,
        /// The picture is drawn by the CPU.
        software: bool,
    },
    Opened(Opened),
    Position(Position),
    Ended,
    Key(Key),
    Error(Fault),
    /// The answer to a command, or something Magvault has no use for.
    Other,
}

/// The clip that is open.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Opened {
    pub path: PathBuf,
    pub seconds: f64,
    /// The channels the player can play, and how many the clip has.
    pub channels: usize,
    pub channels_total: usize,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Position {
    pub frame: i64,
    pub seconds: f64,
    /// 0 is paused.
    pub rate: i64,
}

/// A key pressed in the player's window.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Key {
    /// The character it gives, or its name (`Enter`, `Up`, `F1`).
    pub name: String,
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
}

/// An `error`: what to do is decided on `code`; `message` is for people.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Fault {
    pub code: String,
    pub message: String,
    /// The clip and where it was, for one that fails while it plays.
    pub path: Option<PathBuf>,
    pub frame: i64,
}

/// Codes that say the clip's own file is not right, or not there.
const DAMAGED: [&str; 4] = ["decode_failed", "unreadable", "no_video", "not_found"];

impl Fault {
    pub fn of_the_file(&self) -> bool {
        DAMAGED.contains(&self.code.as_str())
    }
}

/// A line of the player: the command it answers, if one, and what it says. `None` for a line
/// that is not an event.
pub fn read(line: &str) -> Option<(Option<u64>, Event)> {
    let j = Json::parse(line)?;
    let text = |k: &str| j.get(k).and_then(Json::text).unwrap_or_default().to_string();
    let number = |k: &str| j.get(k).and_then(Json::number);
    let whole = |k: &str| number(k).unwrap_or_default() as i64;
    let id = number("id").map(|n| n as u64);
    let path = || j.get("path").and_then(Json::text).map(|p| Path::new(p).to_path_buf());
    let event = match j.get("event")?.text()? {
        "hello" => Event::Hello { protocol: text("protocol"), software: j.get("software") == Some(&Json::Bool(true)) },
        "opened" => {
            let channels = j.get("audio").map(|a| a.list().len()).unwrap_or_default();
            Event::Opened(Opened {
                path: path().unwrap_or_default(),
                seconds: number("duration_s").unwrap_or_default(),
                channels,
                channels_total: number("channels_total").map_or(channels, |n| n as usize),
            })
        }
        "position" => Event::Position(Position {
            frame: whole("frame"),
            seconds: number("seconds").unwrap_or_default(),
            rate: whole("rate"),
        }),
        "state" if text("state") == "ended" => Event::Ended,
        "key" => {
            let with = |m: &str| j.get("mods").is_some_and(|l| l.list().iter().any(|v| v.text() == Some(m)));
            Event::Key(Key { name: text("key"), shift: with("shift"), ctrl: with("ctrl"), alt: with("alt") })
        }
        "error" => {
            let fault = Fault { code: text("code"), message: text("message"), path: path(), frame: whole("frame") };
            Event::Error(fault)
        }
        _ => Event::Other,
    };
    Some((id, event))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_command_is_the_line_the_protocol_has() {
        let open = Command::Open { path: "/c/A \"1\".mp4".into(), title: "B-roll".into(), frame: 7 };
        let want = [
            (open, r#"{"cmd":"open","path":"/c/A \"1\".mp4","title":"B-roll","frame":7,"id":1}"#),
            (Command::Hear(vec![0, 1]), r#"{"cmd":"audio","channels":[0,1],"map":"lr","id":1}"#),
            (Command::Rate(-2), r#"{"cmd":"rate","value":-2,"id":1}"#),
            (Command::Step(-1), r#"{"cmd":"step","frames":-1,"id":1}"#),
            (Command::Seek(4.0), r#"{"cmd":"seek","seconds":4.000,"id":1}"#),
            (Command::Keys(Keys::None), r#"{"cmd":"keys","own":[],"id":1}"#),
            (
                Command::Keys(Keys::InWindow),
                r#"{"cmd":"keys","own":["Space","Left","Right","j","k","l","M","O"],"id":1}"#,
            ),
            (Command::Quit, r#"{"cmd":"quit","id":1}"#),
        ];
        for (c, line) in want {
            assert_eq!(c.line(1), format!("{line}\n"));
            assert!(Json::parse(&c.line(1)).is_some());
        }
    }

    #[test]
    fn events_are_read_and_unknown_ones_passed_over() {
        let said = |l: &str| read(l).unwrap();
        assert_eq!(
            said(r#"{"event":"hello","protocol":"magplay/1","version":"1","backend":"gl","software":true}"#).1,
            Event::Hello { protocol: PROTOCOL.into(), software: true }
        );
        let opened =
            r#"{"event":"opened","path":"/c/a.mp4","frames":144,"duration_s":6.0,"audio":[{},{}],"channels_total":20}"#;
        assert_eq!(
            said(opened).1,
            Event::Opened(Opened { path: "/c/a.mp4".into(), seconds: 6.0, channels: 2, channels_total: 20 })
        );
        assert_eq!(
            said(r#"{"event":"position","frame":40,"seconds":1.6,"tc":null,"rate":-1}"#).1,
            Event::Position(Position { frame: 40, seconds: 1.6, rate: -1 })
        );
        assert_eq!(said(r#"{"event":"state","state":"ended"}"#).1, Event::Ended);
        let key = Key { name: "Down".into(), shift: true, ..Key::default() };
        assert_eq!(said(r#"{"event":"key","key":"Down","mods":["shift"]}"#).1, Event::Key(key));
        let line = r#"{"event":"error","id":null,"code":"decode_failed","message":"m","path":"/c/a.mp4","frame":90}"#;
        let (None, Event::Error(f)) = said(line) else { panic!("an error of no command") };
        assert!(f.of_the_file() && f.path == Some("/c/a.mp4".into()) && f.frame == 90);
        assert_eq!(said(r#"{"event":"ok","id":3}"#), (Some(3), Event::Other));
        assert_eq!(said(r#"{"event":"of-a-later-version","x":{}}"#), (None, Event::Other));
        assert!(read("a stray line").is_none() && read("{}").is_none());
    }
}
