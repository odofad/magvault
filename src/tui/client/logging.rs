//! Logging in the client TUI (PLAN.md D41, D60): the shared screen (`tui::logging`) on this
//! client's copy of the catalogue. A change goes into the outbox (`client::outbox`) and shows
//! at once, with or without a server; the sender's thread (`loglink`) takes it on from there.
//! So `Esc` never waits.

use super::app::{Action, App, Popup, Screen};
use super::loglink::{Ask as Link, Heard};
use super::refused::settle;
use super::view::{header, server_text};
use crate::claims::Holder;
use crate::client::logging::{load, load_clips};
use crate::client::outbox::{Entry, Outbox, State, Turn};
use crate::client::state;
use crate::cliplog::recent::Recent;
use crate::config::ClientConfig;
use crate::log::Log;
use crate::mag::store::LogMag;
use crate::projects::{Request, RequestAction};
use crate::tui::logging::{draw, keys_line, title, Do, Fresh, Logbook, Place, SaveState};
use crate::tui::question::{answer, Answer, Question};
use crate::tui::widgets::{dim, needs_look, show_keys};
use crate::util::cut;
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::text::Line;
use ratatui::widgets::Paragraph;
use ratatui::Frame;
use std::sync::mpsc::Sender;

/// What the screen asks the runtime for.
#[derive(Debug, Clone, PartialEq)]
pub enum LogAct {
    Open,
    /// Put these in the outbox; then read the clips of the mag named, if one is.
    Keep(Vec<Request>, Option<String>),
    /// The same, and the screen is left.
    Leave(Vec<Request>),
    /// A refused change: to serve again, or taken away.
    Again(Box<Entry>),
    Drop(u64),
}

pub(super) fn screen(f: &mut Frame, area: Rect, app: &App) {
    let [head, body, keys, foot] =
        Layout::vertical([Constraint::Length(1), Constraint::Fill(1), Constraint::Length(1), Constraint::Length(1)])
            .areas(area);
    header(f, head, &title(&app.logbook), app);
    draw(f, body, &app.logbook);
    show_keys(f, keys, &keys_line(&app.logbook, keys.width));
    let line = match &app.log_news {
        None if !app.refused.changes.is_empty() => needs_look(app.refused.line()),
        Some(n) => needs_look(cut(&format!(" {n}"), usize::from(foot.width).saturating_sub(2))),
        None => Line::styled(format!(" {}", server_text(&app.snap.server, false)), dim()),
    };
    f.render_widget(Paragraph::new(line), foot);
}

impl App {
    pub(super) fn open_logging(&mut self) -> Option<Action> {
        self.screen = Screen::Logging;
        let deck = std::mem::take(&mut self.logbook.deck);
        self.logbook = Logbook::at(Place::Client);
        if self.window.is_some() {
            // The player was there before the screen, and goes on.
            self.logbook.deck = deck;
        }
        self.log_news = None;
        Some(Action::Logging(LogAct::Open))
    }

    /// A key on the Logging screen (no popup open).
    pub(super) fn logging_key(&mut self, k: KeyEvent) -> Option<Action> {
        if k.code == KeyCode::Char('f') && self.logbook.at_rest() && !self.refused.changes.is_empty() {
            self.popup = Some(Popup::Refused);
            return None;
        }
        let act = match self.logbook.key(k)? {
            Do::Send(reqs, load) => LogAct::Keep(reqs, load),
            Do::Submit(reqs) => LogAct::Keep(reqs, None),
            Do::Play(p) => return Some(Action::Play(p)),
            Do::Confirm(ask) => {
                self.popup = Some(Popup::Confirm(ask));
                return None;
            }
            Do::Leave(reqs) => {
                self.screen = Screen::Dashboard;
                LogAct::Leave(reqs)
            }
        };
        Some(Action::Logging(act))
    }

    /// The screens wait for something typed or picked, or are not at Logging any more.
    pub(super) fn asks_something(&self) -> bool {
        self.popup.is_some() || self.screen != Screen::Logging || !self.logbook.at_rest()
    }

    /// Open a complete mag again?
    pub(super) fn reopen_key(&mut self, ask: Question, k: KeyEvent) -> Option<Action> {
        match answer(k) {
            Answer::Yes => Some(Action::Logging(LogAct::Keep(ask.reqs, None))),
            Answer::No => None,
            Answer::NotYet => {
                self.popup = Some(Popup::Confirm(ask));
                None
            }
        }
    }

    /// The mag a request is about: the one it names, or the one whose clips are open.
    fn mag_of(&self, r: &Request) -> Option<LogMag> {
        let named = r.logging().map(|b| b.mag.as_str()).unwrap_or_default();
        let id = if named.is_empty() { &self.logbook.open_of } else { named };
        self.logbook.data.mags.iter().find(|m| m.mag.id == id).map(|m| m.mag.clone())
    }

    /// What a turn of sending came to. True: read the copy and the outbox again.
    fn turn(&mut self, t: Turn) -> bool {
        if let Some(label) = &t.me {
            self.logbook.me = Holder::key(label).id;
        }
        self.log_news = t.held.map(|c| format!("The mag is {}: your changes to it will be refused", c.said()));
        let l = &mut self.logbook;
        if let Some(why) = t.refused.first() {
            l.save = SaveState::Failed(format!("not saved: {why}"));
            l.forget_undo();
            self.refused.due = true;
            return true;
        }
        match (&l.save, t.waiting) {
            (SaveState::Failed(_), _) => {}
            (_, 0) => l.save = SaveState::Saved,
            _ => l.save = SaveState::Saving,
        }
        // The mag may be this client's own now, or free.
        t.waiting == 0 && t.done > 0
    }
}

/// The mag list, then the selected mag's clips. What the screen sent is in the outbox, so what
/// is read is never behind it.
pub(super) fn read(cc: &ClientConfig, app: &mut App) {
    app.logbook.set_data(load(cc));
    read_clips(cc, app);
    super::refused::read(cc, app);
}

fn read_clips(cc: &ClientConfig, app: &mut App) {
    let Some(mag) = app.logbook.mag().map(|m| m.mag.clone()) else { return };
    match load_clips(cc, &mag) {
        Ok(open) => {
            app.logbook.set_clips(&mag.id, open, Fresh::Current);
            app.logbook.take_closed(&state::LOGGING_CLOSED.at(cc));
        }
        Err(e) => app.logbook.data.error = Some(e.into_msg()),
    }
}

/// Do what the screen asked; `link` is the sender's thread, none without a server.
pub(super) fn perform(cc: &ClientConfig, app: &mut App, link: Option<&Sender<Link>>, act: LogAct) {
    let tell = |what: Link| {
        // The thread ends only with the TUI.
        let _ = link.map(|l| l.send(what));
    };
    let kept = if link.is_some() { SaveState::Saving } else { SaveState::Kept };
    match act {
        LogAct::Open => {
            // Known from an earlier run: its own mags can be let go before the server answers.
            match Outbox::of(cc).me() {
                Ok(me) => app.logbook.me = me.map(|l| Holder::key(&l).id).unwrap_or_default(),
                Err(e) => crate::log::dbg("logging", e.msg()),
            }
            app.logbook.recent = Recent::read(&state::RECENT_ANIMALS.at(cc)).unwrap_or_else(|e| {
                crate::log::dbg("logging", e.msg());
                Recent::default()
            });
            app.refused.due = true;
            read(cc, app);
            if Outbox::of(cc).entries().is_ok_and(|v| v.iter().any(|e| e.state == State::Waiting)) {
                app.logbook.save = SaveState::Kept;
            }
            tell(Link::Shown(open_mag(app)));
        }
        LogAct::Keep(reqs, load) => {
            keep(cc, app, &reqs, &kept);
            // The screen has its values already; the rest is read again.
            let known = |r: &Request| matches!(r.action, RequestAction::LogItems | RequestAction::LogCard);
            if !reqs.iter().all(known) {
                read(cc, app);
            } else if load.is_some() {
                read_clips(cc, app);
            }
            tell(Link::Shown(open_mag(app)));
            if !reqs.is_empty() {
                tell(Link::Send);
            }
        }
        LogAct::Leave(reqs) => {
            keep(cc, app, &reqs, &kept);
            tell(Link::Left);
        }
        LogAct::Again(e) => {
            settle(cc, app, |o| o.again(&e));
            tell(Link::Send);
        }
        LogAct::Drop(seq) => settle(cc, app, |o| o.drop_entry(seq)),
    }
}

/// The window was closed: what was still being typed goes into the outbox, which every start
/// sends on and the screen shows until then. Nothing waits for a server.
pub(super) fn keep_typed(cc: &ClientConfig, app: &mut App, log: &Log) {
    let typed = app.logbook.edit.is_some();
    let (reqs, closed) = app.logbook.closing();
    if reqs.is_empty() {
        return;
    }
    keep(cc, app, &reqs, &SaveState::Kept);
    if let Some(Err(e)) = closed.map(|c| c.write(&state::LOGGING_CLOSED.at(cc))) {
        log.warn("logging", e.msg());
    }
    match &app.logbook.save {
        SaveState::Failed(why) => log.warn("logging", why),
        _ if typed => log.info("logging", "the window was closed while a text was typed: it is saved"),
        _ => {}
    }
}

fn open_mag(app: &App) -> Option<String> {
    app.logbook.mag().map(|m| m.mag.folder.clone())
}

/// Put changes in the outbox; the screen then says `state`. One that cannot be kept is said, and is not on the screen.
fn keep(cc: &ClientConfig, app: &mut App, reqs: &[Request], state: &SaveState) {
    let outbox = Outbox::of(cc);
    if let Err(e) = app.logbook.recent.keep(&state::RECENT_ANIMALS.at(cc)) {
        crate::log::dbg("logging", e.msg());
    }
    for r in reqs {
        let put = match app.mag_of(r) {
            Some(m) => outbox.add(&m, r),
            None => Err(crate::error::Error::new("its mag is not in the catalogue".to_string())),
        };
        if let Err(e) = put {
            app.logbook.save = SaveState::Failed(format!("not saved: {}", e.msg()));
            app.logbook.forget_undo();
            read(cc, app);
            return;
        }
        app.logbook.save = state.clone();
    }
}

/// News from the sender's thread.
pub(super) fn heard(cc: &ClientConfig, app: &mut App, log: &Log, h: Heard) {
    let again = match h {
        Heard::Turn(t) => {
            t.refused.iter().for_each(|why| log.warn("logging", &format!("not saved: {why}")));
            app.turn(t)
        }
        Heard::NotSent(why) => {
            if app.logbook.save == SaveState::Saving {
                app.logbook.save = SaveState::Kept;
            }
            app.log_news = Some(format!("Not sent yet: {}", why.lines().next().unwrap_or_default()));
            false
        }
        Heard::Fetched(Ok(())) => {
            app.log_news = None;
            true
        }
        Heard::Fetched(Err(why)) => {
            app.log_news = Some(format!("The mags are as last fetched: {}", why.lines().next().unwrap_or_default()));
            false
        }
    };
    if again && app.screen == Screen::Logging {
        read(cc, app);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cliplog::ClipType;
    use crate::tui::client::tests::{ch, key, logging, press, screen as shot};
    use crate::tui::logging::tests::MAG;
    use crate::tui::logging::Pane;

    fn both(a: &App) -> [String; 2] {
        [shot(a, 120, 36, "logging-small"), shot(a, 150, 42, "logging")]
    }

    #[test]
    fn a_value_is_kept_and_shown_and_esc_leaves_at_once() {
        let cc = ClientConfig::for_tests(&crate::testkit::scratch("tui-client-logging"));
        let mut a = logging();
        for k in ['b', '3'] {
            let Some(Action::Logging(act)) = a.on_key(ch(k)) else { panic!("{k} sets a value") };
            perform(&cc, &mut a, None, act);
        }
        assert_eq!(a.logbook.open.clips[0].saved.kind, Some(ClipType::BRoll));
        for s in both(&a) {
            assert!(s.contains("Broll_Medium_001") && s.contains("kept on this client"), "{s}");
            assert!(s.contains("Player") && !s.contains("server has no display"), "{s}");
        }
        assert_eq!(Outbox::of(&cc).entries().unwrap().len(), 2);
        // To the other mag: the card of the one that was left goes to the outbox as its own.
        a.logbook.pane = Pane::Mags;
        let Some(Action::Logging(act)) = a.on_key(key(KeyCode::Down)) else { panic!("the other mag") };
        perform(&cc, &mut a, None, act);
        // Opened again, it does not say that they are saved.
        let mut later = logging();
        perform(&cc, &mut later, None, LogAct::Open);
        assert_eq!(later.logbook.save, SaveState::Kept);
        let last = Outbox::of(&cc).entries().unwrap().pop().unwrap();
        assert_eq!((last.request.action, last.mag.as_str()), (RequestAction::LogCard, MAG));
        let acts = press(&mut a, &[key(KeyCode::Esc)]);
        assert!(matches!(acts.as_slice(), [Action::Logging(LogAct::Leave(_))]) && a.screen == Screen::Dashboard);
        let _ = std::fs::remove_dir_all(&cc.dir);
    }

    #[test]
    fn the_senders_news_is_on_the_screen() {
        let cc = ClientConfig::for_tests(&crate::testkit::scratch("tui-client-log-news"));
        let log = Log::new(&cc.logs);
        let mut a = logging();
        a.logbook.save = SaveState::Saving;
        heard(&cc, &mut a, &log, Heard::NotSent("cannot reach the server: x".into()));
        assert!(both(&a).iter().all(|s| s.contains("Not sent yet: cannot reach the server")));
        assert_eq!(a.logbook.save, SaveState::Kept);
        assert!(!a.turn(Turn { waiting: 2, ..Turn::default() }));
        assert_eq!((a.logbook.save.clone(), &a.log_news), (SaveState::Saving, &None));
        assert!(a.turn(Turn { done: 2, me: Some("dit-a".into()), ..Turn::default() }), "read again");
        assert_eq!((a.logbook.save.clone(), a.logbook.me.as_str()), (SaveState::Saved, "key:dit-a"));
        let held = Some(crate::claims::Claim::other("m", "dit-b", "2026-12-25T16:00:00Z"));
        a.turn(Turn { waiting: 1, held, ..Turn::default() });
        assert!(both(&a)[0].contains("The mag is being logged by dit-b"), "{}", both(&a)[0]);
        assert!(a.turn(Turn { refused: vec!["no clip x".into()], ..Turn::default() }), "read again");
        assert!(both(&a)[0].contains("not saved: no clip x"));
        let _ = std::fs::remove_dir_all(&cc.dir);
    }

    #[test]
    fn a_complete_mag_is_opened_again_only_after_a_yes() {
        let mut a = logging();
        a.logbook.data.mags[0].mag.complete = true;
        assert!(press(&mut a, &[ch('v')]).is_empty());
        assert!(both(&a)[0].contains("Open the logging of 1 Dec 2026 · ACME · FX6 · Mag 01 again?"), "{}", both(&a)[0]);
        assert!(press(&mut a, &[key(KeyCode::Esc)]).is_empty() && a.popup.is_none());
        let acts = press(&mut a, &[ch('v'), key(KeyCode::Enter)]);
        let [Action::Logging(LogAct::Keep(reqs, None))] = acts.as_slice() else { panic!("{acts:?}") };
        assert_eq!(reqs.last().unwrap().action, RequestAction::LogReopen);
        press(&mut a, &[key(KeyCode::F(1))]);
        assert!(both(&a)[1].contains("f shows it"), "{}", both(&a)[1]);
    }

    #[test]
    fn a_text_still_typed_when_the_window_closes_is_in_the_outbox() {
        let cc = ClientConfig::for_tests(&crate::testkit::scratch("tui-client-log-closed"));
        let log = Log::new(&cc.logs);
        let mut a = logging();
        keep_typed(&cc, &mut a, &log);
        assert!(Outbox::of(&cc).entries().unwrap().is_empty(), "nothing was typed");
        press(&mut a, &[ch('d'), ch('S'), ch('u'), ch('n')]);
        keep_typed(&cc, &mut a, &log);
        let kept = Outbox::of(&cc).entries().unwrap();
        assert_eq!(kept[0].request.action, RequestAction::LogItems);
        assert!(state::LOGGING_CLOSED.at(&cc).exists());
        assert!(crate::testkit::log_text(&cc.logs).contains("closed while a text was typed: it is saved"));
        let _ = std::fs::remove_dir_all(&cc.dir);
    }
}
