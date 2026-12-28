//! The first screen of a client that has no server yet (PLAN.md D72; docs/mockups/access.md):
//! two lines to type, then the wait until the server's administrator lets this computer in.
//! A thread does the joining ([`crate::join::ask`]); what it learns is kept before the
//! screen says that it is done.

use crate::config::{typed_host, ClientConfig, ServerLink};
use crate::error::Result;
use crate::join::{ask, code::Code, keep};
use crate::tui::input::{text_box, Focus, TextInput};
use crate::tui::widgets::{accent, bold, cut, good, key_words, needs_look_rows, pane, show_keys, wrap};
use crate::tui::{look, nav};
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::text::Line;
use ratatui::widgets::Paragraph;
use ratatui::Frame;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::Duration;

/// How far the joining is.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Going {
    Looking,
    /// The three words.
    Waiting(String),
    In,
    Not(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum At {
    Server,
    Code,
}

#[derive(Debug)]
struct Welcome {
    /// The server it has already, if any.
    now: Option<String>,
    server: TextInput,
    code: TextInput,
    at: At,
    going: Option<Going>,
    /// What was wrong with what was typed.
    wrong: Option<String>,
    news: Option<Receiver<Going>>,
    /// Set when the person leaves: the thread ends.
    left: Arc<AtomicBool>,
}

/// How the screen ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    /// This computer was let in; its settings have the server now.
    Joined,
    /// On without one.
    Without,
    /// The window was closed.
    Closed,
}

/// What a key leads to.
#[derive(Debug, PartialEq, Eq)]
enum Next {
    Stay,
    Join(String, Code),
    Leave(End),
}

impl Welcome {
    fn new(now: Option<String>) -> Welcome {
        Welcome {
            server: TextInput::new(now.as_deref().unwrap_or_default(), 100),
            code: TextInput::new("", 60),
            at: if now.is_some() { At::Code } else { At::Server },
            now,
            going: None,
            wrong: None,
            news: None,
            left: Arc::default(),
        }
    }

    fn key(&mut self, k: KeyEvent) -> Next {
        match &self.going {
            Some(Going::Looking | Going::Waiting(_)) => {
                if k.code == KeyCode::Esc {
                    self.left.store(true, Ordering::Relaxed);
                    (self.going, self.news) = (None, None);
                }
                return Next::Stay;
            }
            Some(Going::In) if matches!(k.code, KeyCode::Enter | KeyCode::Esc) => return Next::Leave(End::Joined),
            Some(Going::In) => return Next::Stay,
            // Any key goes on typing: both lines are still there.
            Some(Going::Not(_)) | None => self.going = None,
        }
        match k.code {
            KeyCode::Esc => return Next::Leave(End::Without),
            c if nav::field(c).is_some() => self.other(),
            KeyCode::Enter if self.at == At::Server && self.code.text().is_empty() => self.other(),
            KeyCode::Enter => match self.typed() {
                Ok((host, code)) => return Next::Join(host, code),
                Err(e) => self.wrong = Some(e.into_msg()),
            },
            _ => {
                self.wrong = None;
                let line = if self.at == At::Server { &mut self.server } else { &mut self.code };
                line.key(&k);
            }
        }
        Next::Stay
    }

    fn other(&mut self) {
        self.at = if self.at == At::Server { At::Code } else { At::Server };
    }

    fn typed(&self) -> Result<(String, Code)> {
        let host = self.server.text().trim().to_string();
        if host.is_empty() {
            crate::bail!("the server's name is needed; it is on the administrator's screen, above the code");
        }
        Ok((typed_host(&host)?.to_string(), Code::parse(self.code.text())?))
    }

    /// The thread is on its way; `join` is its work.
    fn go(&mut self, join: impl FnOnce(Sender<Going>, Arc<AtomicBool>) + Send + 'static) {
        let (tx, news) = channel();
        self.left = Arc::default();
        let left = Arc::clone(&self.left);
        std::thread::spawn(move || join(tx, left));
        (self.going, self.news, self.wrong) = (Some(Going::Looking), Some(news), None);
    }

    fn take_news(&mut self) {
        while let Some(g) = self.news.as_ref().and_then(|n| n.try_recv().ok()) {
            self.going = Some(g);
        }
    }
}

/// The thread: join, keep what was learned, and say how it went.
fn join(cc: &ClientConfig, host: &str, code: &Code, tx: &Sender<Going>, left: &AtomicBool) {
    let mut tell = |step| {
        let going = match step {
            ask::Step::Looking => Going::Looking,
            ask::Step::Waiting(words) => Going::Waiting(words),
        };
        // ignore: the screen was left
        let _ = tx.send(going);
    };
    let joined = ask::join(host, code, &mut tell, &|| left.load(Ordering::Relaxed))
        .and_then(|j| keep::keep(&cc.dir, host, &j).map(|()| j.label));
    let log = crate::log::Log::new(&cc.logs);
    let end = match joined {
        Ok(label) => {
            log.info("client", &format!("let in at {host}; this computer is {label} there"));
            Going::In
        }
        Err(e) => {
            log.warn("client", &format!("not let in at {host}: {}", e.msg()));
            Going::Not(e.into_msg())
        }
    };
    // ignore: as above
    let _ = tx.send(end);
}

/// Show it, until this computer is let in or the person goes on without.
///
/// # Errors
/// The terminal cannot be drawn on or read.
pub fn show(cc: &ClientConfig, terminal: &mut ratatui::DefaultTerminal) -> Result<End> {
    turns(cc, terminal).map_err(crate::tui::terminal_error)
}

fn turns(cc: &ClientConfig, terminal: &mut ratatui::DefaultTerminal) -> std::io::Result<End> {
    let mut w = Welcome::new(match &cc.server {
        Some(ServerLink::Ssh { host, .. }) => Some(host.clone()),
        Some(ServerLink::Local { .. }) | None => None,
    });
    loop {
        w.take_news();
        terminal.draw(|f| look::frame(f, |f| draw(f, f.area(), &w)))?;
        if crate::interrupt::closed() {
            w.left.store(true, Ordering::Relaxed);
            return Ok(End::Closed);
        }
        if !crate::tui::event_within(Duration::from_millis(250))? {
            continue;
        }
        let Event::Key(k) = event::read()? else { continue };
        if k.kind != KeyEventKind::Press {
            continue;
        }
        match w.key(k) {
            Next::Stay => {}
            Next::Leave(end) => return Ok(end),
            Next::Join(host, code) => {
                let cc = cc.clone();
                w.go(move |tx, left| join(&cc, &host, &code, &tx, &left));
            }
        }
    }
}

/// The width of what is said and typed, in the middle of the screen.
const WIDTH: u16 = 76;

fn draw(f: &mut Frame, area: Rect, w: &Welcome) {
    let [body, keys] = Layout::vertical([Constraint::Fill(1), Constraint::Length(1)]).areas(area);
    let block = pane("Welcome", true);
    let inner = block.inner(body);
    f.render_widget(block, body);
    let [_, middle, _] =
        Layout::horizontal([Constraint::Fill(1), Constraint::Length(WIDTH), Constraint::Fill(1)]).areas(inner);
    f.render_widget(Paragraph::new(lines(w, usize::from(WIDTH))), middle);
    let text = match &w.going {
        Some(Going::Looking | Going::Waiting(_)) => " Esc stop",
        Some(Going::In) => " Enter go on",
        _ if w.now.is_some() => " Tab field · Enter connect · Esc back, nothing changes",
        _ => " Tab field · Enter connect · Esc work without a server for now",
    };
    show_keys(f, keys, text);
}

fn lines(w: &Welcome, width: usize) -> Vec<Line<'static>> {
    let mut l = vec![Line::raw(""); 3];
    let head = match &w.now {
        Some(host) => format!("This computer is set up for the server {host}."),
        None => "This computer is not connected to a Magvault server yet.".into(),
    };
    l.push(Line::styled(cut(&head, width), bold()));
    l.push(Line::raw(""));
    let ask = if w.now.is_some() {
        "With a new code it is let in again, or by another server. Ask the person who runs the server for one."
    } else {
        "Ask the person who runs the server for a code, then type both lines here."
    };
    l.extend(wrap(ask, width).into_iter().map(Line::raw));
    l.push(Line::raw(""));
    let typing = matches!(w.going, None | Some(Going::Not(_)));
    for (name, at, input, hint) in [
        ("Server", At::Server, &w.server, "server.example.co.lan"),
        ("Code", At::Code, &w.code, "three words and four digits"),
    ] {
        let on = typing && w.at == at;
        let text = if on { input.with_cursor(width.saturating_sub(4)) } else { input.text().to_string() };
        l.push(Line::raw(format!(" {name}")));
        l.extend(text_box(&text, hint, width, if on { Focus::On } else { Focus::Off }));
    }
    l.push(Line::raw(""));
    if let Some(why) = &w.wrong {
        l.extend(needs_look_rows(why, width));
    }
    match &w.going {
        None => {}
        Some(Going::Looking) => l.push(Line::styled("●  Looking for the server …", accent())),
        Some(Going::Waiting(words)) => {
            l.push(Line::styled("✓  The server is found.", good()));
            l.push(Line::raw(""));
            l.push(Line::styled("●  Waiting for its administrator to let this computer in.", accent()));
            l.push(Line::raw("   Tell them these three words:"));
            l.push(Line::raw(""));
            l.push(Line::styled(format!("      {words}"), bold()));
        }
        Some(Going::In) => {
            l.push(Line::styled("✓  This computer is let in.", good()));
            l.push(Line::raw("   It reads the projects, the people and the places now."));
            l.push(key_words("   Enter  Go on"));
        }
        Some(Going::Not(why)) => l.extend(needs_look_rows(why, width)),
    }
    l
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tui::testing::{render, row_has};

    fn typed(w: &mut Welcome, text: &str) {
        for c in text.chars() {
            assert_eq!(w.key(KeyEvent::from(KeyCode::Char(c))), Next::Stay);
        }
    }

    fn has(w: &Welcome, want: &[&str]) {
        for (width, height) in [(120, 36), (150, 42)] {
            let t = render(width, height, "welcome", |f| draw(f, f.area(), w));
            for x in want {
                assert!(row_has(&t, x), "{width}x{height}: {x}\n{t}");
            }
        }
    }

    #[test]
    fn two_lines_are_typed_and_a_wrong_one_is_said() {
        let mut w = Welcome::new(None);
        let enter = || KeyEvent::from(KeyCode::Enter);
        has(&w, &["not connected to a Magvault server yet", "three words and four digits", "Enter connect"]);
        w.at = At::Code;
        typed(&mut w, "x");
        assert_eq!(w.key(enter()), Next::Stay);
        has(&w, &["the server's name is needed"]);
        w.key(KeyEvent::from(KeyCode::Backspace));
        w.key(KeyEvent::from(KeyCode::Tab));
        typed(&mut w, "archive");
        assert_eq!(w.key(enter()), Next::Stay, "to the next line");
        typed(&mut w, "river 48 river river");
        assert_eq!(w.key(enter()), Next::Stay);
        has(&w, &["archive", "the number has four digits"]);
        w.code.set("river 4821 river river");
        assert!(matches!(w.key(enter()), Next::Join(host, _) if host == "archive"));
        assert_eq!(w.key(KeyEvent::from(KeyCode::Esc)), Next::Leave(End::Without));
    }

    #[test]
    fn a_computer_with_a_server_types_only_the_code() {
        let mut w = Welcome::new(Some("archive".into()));
        has(&w, &["set up for the server archive", "let in again, or by another server", "Esc back, nothing changes"]);
        typed(&mut w, "river 4821 river river");
        assert!(matches!(w.key(KeyEvent::from(KeyCode::Enter)), Next::Join(host, _) if host == "archive"));
    }

    #[test]
    fn the_words_the_end_and_a_refusal_are_shown_and_esc_ends_the_wait() {
        let mut w = Welcome::new(None);
        w.server.set("archive");
        w.go(|tx, _| tx.send(Going::Waiting("river · anvil · sunbird".into())).unwrap());
        while w.going == Some(Going::Looking) {
            w.take_news();
        }
        has(&w, &["The server is found", "Tell them these three words", "river · anvil · sunbird", "Esc stop"]);
        assert_eq!(w.key(KeyEvent::from(KeyCode::Esc)), Next::Stay);
        assert!(w.left.load(Ordering::Relaxed) && w.going.is_none());
        w.going = Some(Going::Not("the administrator did not let this computer in".into()));
        has(&w, &["did not let this computer in", "archive"]);
        typed(&mut w, "x");
        assert_eq!(w.going, None, "typing goes on");
        w.going = Some(Going::In);
        has(&w, &["This computer is let in", "Enter go on"]);
        assert_eq!(w.key(KeyEvent::from(KeyCode::Enter)), Next::Leave(End::Joined));
    }
}
