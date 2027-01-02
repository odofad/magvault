//! The Player pane of the Logging screen (docs/mockups/logging.md "Player line states"): what
//! it shows of the player beside the screen, and what the playing keys ask of it. The client
//! fills it in (`tui::client::playlink`); a server has no display, so no player.

use super::Place;
use crate::player::{Opened, Position};
use crate::tui::widgets::{dim, good, look_mark, needs_look, pane};
use crate::util::cut;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Padding, Paragraph};
use ratatui::Frame;

/// What a playing key asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Press {
    Toggle,
    /// `j`, `k`, `l`.
    Back,
    Stop,
    Forward,
    /// Frames.
    Step(i64),
    /// Seconds.
    Jump(i64),
    /// The next sound choice.
    Sound,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub enum Running {
    #[default]
    Starting,
    Ready,
    /// There is none, and why.
    No(String),
    /// It ended twice on the selected clip: it stays down until another one is selected.
    Stops,
}

/// The selected clip's proxy.
#[derive(Debug, Clone, Default, PartialEq)]
pub enum Proxy {
    /// The server has none (yet).
    #[default]
    None,
    Coming,
    /// It cannot be fetched now, and why.
    Stuck(String),
    Here,
}

/// What the logger hears. A choice for listening only, kept from clip to clip.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Sound {
    #[default]
    Both,
    One,
    Two,
}

impl Sound {
    pub fn next(self) -> Sound {
        match self {
            Sound::Both => Sound::One,
            Sound::One => Sound::Two,
            Sound::Two => Sound::Both,
        }
    }

    /// The channels to hear of a clip that has `of`.
    pub fn channels(self, of: usize) -> Vec<usize> {
        let of_two = match self {
            Sound::Both => vec![0, 1],
            Sound::One => vec![0],
            // A clip with one channel has only that one to hear.
            Sound::Two => vec![1.min(of.saturating_sub(1))],
        };
        of_two.into_iter().filter(|c| *c < of).collect()
    }

    fn label(self, of: usize) -> String {
        let heard: Vec<String> = self.channels(of).iter().map(|c| format!("CH{}", c + 1)).collect();
        if heard.is_empty() {
            "no sound".into()
        } else {
            heard.join(" ")
        }
    }
}

/// What the pane shows.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Deck {
    pub running: Running,
    /// The picture is drawn by the CPU.
    pub software: bool,
    /// There is no sound device.
    pub silent: bool,
    pub proxy: Proxy,
    pub open: Option<Opened>,
    pub at: Position,
    pub ended: bool,
    pub sound: Sound,
    pub bytes: u64,
    pub limit: u64,
    pub full: bool,
    /// It is beside the screens in the one window: `F11` shows it large.
    pub in_window: bool,
    /// It ended and was started again; until the next key.
    pub again: bool,
    /// About the clip, or the player.
    pub note: Option<String>,
}

/// `0:41`.
fn clock(seconds: f64) -> String {
    let s = seconds.max(0.0) as u64;
    format!("{}:{:02}", s / 60, s % 60)
}

impl Deck {
    /// How the clip plays: `paused · 0:04 / 0:41 · CH1 CH2 · 8 channels`.
    fn state(&self) -> Option<String> {
        let o = self.open.as_ref()?;
        let how = match self.at.rate {
            0 if self.ended => "at the end".to_string(),
            0 => "paused".into(),
            1 => "playing".into(),
            n => format!("playing {n}×"),
        };
        let channels = match (o.channels_total, o.channels) {
            (0, _) => String::new(),
            (1, _) => " · 1 channel".into(),
            (all, n) if all > n => format!(" · {n} of {all} channels"),
            (all, _) => format!(" · {all} channels"),
        };
        let sound = self.sound.label(o.channels);
        Some(format!("{how} · {} / {} · {sound}{channels}", clock(self.at.seconds), clock(o.seconds)))
    }

    /// This key makes a clip that stands still play.
    pub fn begins(&self, p: Press) -> bool {
        self.open.is_some() && self.at.rate == 0 && matches!(p, Press::Toggle | Press::Back | Press::Forward)
    }

    /// The first line: the player, and the clip in it.
    fn first(&self) -> Line<'static> {
        if let Running::No(why) = &self.running {
            return Line::raw(format!("MagPlay  no player: {why}"));
        }
        if self.running == Running::Stops {
            return Line::raw("MagPlay  The player stops on this clip. It has been reported.");
        }
        let (mark, what, style) = match &self.proxy {
            Proxy::Here => ("●", "proxy ready".to_string(), good()),
            Proxy::Coming => ("◌", "fetching the proxy …".into(), dim()),
            Proxy::Stuck(why) => ("○", format!("proxy not here: {why}"), look_mark()),
            Proxy::None => ("○", "no proxy on the server yet".into(), dim()),
        };
        let more = match (&self.running, self.state()) {
            (Running::Starting, _) => " · starting …".into(),
            (_, Some(state)) if self.proxy == Proxy::Here => format!(" · {state}"),
            _ => String::new(),
        };
        Line::from(vec![Span::raw("MagPlay  "), Span::styled(mark, style), Span::raw(format!(" {what}{more}"))])
    }

    /// The last line: what is wrong, or how the cache fills.
    fn last(&self) -> (String, bool) {
        let gb = self.bytes as f64 / 1e9;
        let cache = format!("Proxies kept here: {gb:.1} of {:.0} GB", self.limit as f64 / 1e9);
        if let Some(n) = &self.note {
            return (n.clone(), true);
        }
        if self.again {
            return ("The player started again. Space plays.".into(), false);
        }
        if self.full {
            return (format!("{cache} · full: let a mag go (u)"), true);
        }
        let more = match (self.software, self.silent) {
            (true, _) => " · drawn by the CPU: it may stutter",
            (false, true) => " · no sound device",
            _ => "",
        };
        (format!("{cache}{more}"), false)
    }
}

/// The pane's height, with its border.
pub(super) fn height(place: Place) -> u16 {
    match place {
        Place::Server => 4,
        Place::Client => 5,
    }
}

/// What goes on when there is no player.
fn without(r: &Running) -> &'static str {
    match r {
        Running::Stops => "Logging works without it. The next clip starts it again.",
        _ => "Logging works without it. Space starts it again.",
    }
}

pub(super) fn draw(f: &mut Frame, area: Rect, place: Place, d: &Deck) {
    let w = area.width.saturating_sub(4) as usize;
    let lines = match (place, &d.running) {
        (Place::Server, _) => vec![
            Line::raw("No player: the server has no display"),
            Line::styled("Logging works without it. Loggers play the proxies on a client.", dim()),
        ],
        (Place::Client, Running::No(_) | Running::Stops) => {
            vec![d.first(), Line::styled(without(&d.running), dim()), Line::styled(cut(&d.last().0, w), dim())]
        }
        (Place::Client, _) => {
            let keys = if w >= 90 && d.in_window {
                "Space  j k l play · ←/→ frame · [ ] 5 s · . sound · F11 the video large, and back"
            } else if w >= 90 {
                "Space  j k l play · ←/→ frame · [ ] 5 s · . sound · the same keys work in the player window"
            } else if d.in_window {
                "Space  j k l play · ←/→ frame · [ ] 5 s · . sound · F11 large"
            } else {
                "Space  j k l play · ←/→ frame · [ ] 5 s · . sound"
            };
            let (last, wrong) = d.last();
            let last = match wrong {
                true => needs_look(cut(&last, w.saturating_sub(2))),
                false => Line::styled(cut(&last, w), dim()),
            };
            vec![d.first(), Line::styled(keys, dim()), last]
        }
    };
    f.render_widget(Paragraph::new(lines).block(pane("Player", false).padding(Padding::horizontal(1))), area);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(l: Line) -> String {
        l.spans.iter().map(|s| s.content.as_ref()).collect()
    }

    #[test]
    fn the_line_says_how_the_clip_plays() {
        let open = Opened { seconds: 41.5, channels: 8, channels_total: 8, ..Opened::default() };
        let mut d = Deck { running: Running::Ready, proxy: Proxy::Here, open: Some(open), ..Deck::default() };
        assert_eq!(text(d.first()), "MagPlay  ● proxy ready · paused · 0:00 / 0:41 · CH1 CH2 · 8 channels");
        (d.at.rate, d.at.seconds, d.sound) = (-2, 61.0, Sound::Two);
        assert!(text(d.first()).contains("playing -2× · 1:01 / 0:41 · CH2 · 8"), "{}", text(d.first()));
        d.open.as_mut().unwrap().channels_total = 24;
        assert!(text(d.first()).ends_with("8 of 24 channels"));
        assert!(!d.begins(Press::Toggle), "it plays already");
        d.at.rate = 0;
        assert!(d.begins(Press::Toggle) && d.begins(Press::Back) && !d.begins(Press::Step(1)));
        d.proxy = Proxy::Coming;
        assert_eq!(text(d.first()), "MagPlay  ◌ fetching the proxy …", "not the clip before");
        d.running = Running::No("magplay is not installed".into());
        assert_eq!(text(d.first()), "MagPlay  no player: magplay is not installed");
        (d.bytes, d.limit) = (1_250_000_000, 50_000_000_000);
        assert_eq!(d.last(), ("Proxies kept here: 1.2 of 50 GB".into(), false));
        d.again = true;
        assert_eq!(d.last(), ("The player started again. Space plays.".into(), false), "not a warning");
        (d.again, d.running) = (false, Running::Stops);
        assert_eq!(text(d.first()), "MagPlay  The player stops on this clip. It has been reported.");
        d.full = true;
        assert!(d.last().1 && d.last().0.contains("full"));
    }

    #[test]
    fn a_clip_with_fewer_channels_is_still_heard() {
        assert_eq!(Sound::Both.channels(8), [0, 1]);
        assert_eq!((Sound::Both.channels(1), Sound::Two.channels(1)), (vec![0], vec![0]));
        assert!(Sound::Both.channels(0).is_empty() && Sound::Two.channels(0).is_empty());
        assert_eq!(Sound::Both.next().next().next(), Sound::Both);
    }
}
