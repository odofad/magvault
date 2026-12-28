//! The panel that brings a lost database back (PLAN.md D76, issue 72). It stands before the
//! dashboard, because no other screen works without the database, and goes by itself when the
//! database is there. What is done is [`crate::restore::steps`]'s; this is the drawing, the
//! keys and the thread that runs the steps.

use crate::config::Config;
use crate::error::{ErrorKind, Result};
use crate::fieldset::Secret;
use crate::restore::steps::{self, Lost, Offer, Step};
use crate::setup::steps::State;
use crate::time;
use crate::tui::password::{self, Pw, PwKey};
use crate::tui::setup::view::{panel, step_rows, text, TEXT};
use crate::tui::widgets::{self, dim, good, header, help_popup, needs_look_rows, popup_frame, show_keys};
use crate::tui::{look, terminal_error};
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::{Constraint, Layout};
use ratatui::text::{Line, Span};
use ratatui::Frame;
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};

pub use crate::restore::steps::lost as is_needed;

/// How the panel ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    /// The database is there.
    Open,
    Leave,
}

/// Who sits here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Who {
    /// root itself: no password.
    Root,
    Admin,
    /// Another account; the administrator brings it back.
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Act {
    Look,
    /// Run the steps from this one on.
    Run(Step, Option<Pw>),
    End(End),
}

struct Panel {
    file: String,
    offer: Offer,
    user: String,
    who: Who,
    steps: Vec<(Step, State)>,
    /// Enter was pressed: the list that ticks is shown.
    begun: bool,
    asking: Option<Pw>,
    /// Why the password was refused.
    note: Option<String>,
    help: bool,
}

impl Panel {
    fn new(file: String, offer: Offer, user: &str, who: Who) -> Panel {
        let steps = Step::ALL.map(|s| (s, State::Waiting)).to_vec();
        Panel { file, offer, user: user.into(), who, steps, begun: false, asking: None, note: None, help: false }
    }

    fn running(&self) -> bool {
        self.steps.iter().any(|(_, st)| *st == State::Running)
    }

    fn next(&self) -> Option<Step> {
        self.steps.iter().find(|(_, st)| !matches!(st, State::Done(_) | State::NotYet(_))).map(|(s, _)| *s)
    }

    fn on_key(&mut self, k: KeyEvent) -> Option<Act> {
        if std::mem::take(&mut self.help) {
            return None;
        }
        if let Some(mut pw) = self.asking.take() {
            match pw.key(k) {
                PwKey::Cancel => self.note = None,
                PwKey::Run if !pw.0.is_empty() => return self.run(Some(pw)),
                _ => self.asking = Some(pw),
            }
            return None;
        }
        let ctrl_c = k.code == KeyCode::Char('c') && k.modifiers.contains(KeyModifiers::CONTROL);
        if k.code == KeyCode::F(1) {
            self.help = true;
            return None;
        }
        match k.code {
            // A step cannot be left half done.
            _ if self.running() => {}
            KeyCode::Esc | KeyCode::Char('q') => return Some(Act::End(End::Leave)),
            _ if ctrl_c => return Some(Act::End(End::Leave)),
            KeyCode::Char('r') if !self.begun => return Some(Act::Look),
            KeyCode::Enter => return self.enter(),
            _ => {}
        }
        None
    }

    fn enter(&mut self) -> Option<Act> {
        match (self.who, self.next()) {
            (Who::Other, _) => None,
            (_, None) => Some(Act::End(End::Open)),
            (Who::Root, _) | (_, Some(Step::Compare)) => self.run(None),
            _ => {
                self.asking = Some(Pw::empty());
                None
            }
        }
    }

    fn run(&mut self, pw: Option<Pw>) -> Option<Act> {
        (self.begun, self.note) = (true, None);
        self.next().map(|s| Act::Run(s, pw))
    }

    fn told(&mut self, step: Step, state: State) {
        if let Some(s) = self.steps.iter_mut().find(|(s, _)| *s == step) {
            s.1 = state;
        }
    }

    /// The password was not right: what is done stays done, and it is asked for again.
    fn refused(&mut self, step: Step, why: String) {
        self.told(step, State::Waiting);
        (self.asking, self.note) =
            (Some(Pw::empty()), Some(format!("{why} for the server. The database is back already.")));
    }
}

/// What the steps' thread says.
enum News {
    At(Step, State),
    Refused(Step, String),
}

struct Work {
    news: Receiver<News>,
    thread: std::thread::JoinHandle<()>,
}

fn work(cfg: &Config, from: Step, by: &str, pw: Option<Pw>) -> Work {
    let (tx, news) = channel();
    let (cfg, by, pw) = (cfg.clone(), by.to_string(), pw.map(Pw::secret));
    let thread = std::thread::spawn(move || {
        for s in Step::ALL.into_iter().skip_while(|s| *s != from) {
            // ignore (all): the screen that listened has gone, and the steps end all the same
            drop(tx.send(News::At(s, State::Running)));
            let password = pw.as_ref().map(|p| Secret(p.0.clone()));
            let (news, on) = match steps::step(&cfg, s, &by, password) {
                Ok(state) => (News::At(s, state), true),
                Err(e) if s == Step::Server && e.kind() == ErrorKind::Refused => {
                    (News::Refused(s, e.into_msg()), false)
                }
                Err(e) => (News::At(s, State::Failed(e.into_msg())), false),
            };
            drop(tx.send(news));
            if !on {
                return;
            }
        }
    });
    Work { news, thread }
}

/// Show it until the database is there, or the person leaves.
///
/// # Errors
/// The terminal cannot be drawn on or read.
pub fn show(cfg: &Config, terminal: &mut ratatui::DefaultTerminal, lost: Lost, user: &str) -> Result<End> {
    let who = match crate::projects::running_as_admin(cfg) {
        _ if crate::fieldset::is_root() => Who::Root,
        true => Who::Admin,
        false => Who::Other,
    };
    let file = cfg.paths.db_file().display().to_string();
    let mut p = Panel::new(file, steps::offer(cfg, lost), user, who);
    let mut at_work: Option<Work> = None;
    let mut looked = Instant::now();
    loop {
        if let Some(w) = at_work.take() {
            at_work = listen(&mut p, w);
        }
        terminal.draw(|f| look::frame(f, |f| draw(f, &p))).map_err(terminal_error)?;
        if at_work.is_none() && crate::interrupt::closed() {
            return Ok(End::Leave);
        }
        // Somebody else brought it back, or connected the drive it is on.
        if !p.begun && p.asking.is_none() && looked.elapsed() > Duration::from_secs(3) {
            if is_needed(cfg).is_none() {
                return Ok(End::Open);
            }
            looked = Instant::now();
        }
        if !crate::tui::event_within(Duration::from_millis(200)).map_err(terminal_error)? {
            continue;
        }
        let Event::Key(k) = event::read().map_err(terminal_error)? else { continue };
        if k.kind != KeyEventKind::Press {
            continue;
        }
        match p.on_key(k) {
            Some(Act::End(end)) => return Ok(end),
            Some(Act::Look) => match is_needed(cfg) {
                Some(lost) => p.offer = steps::offer(cfg, lost),
                None => return Ok(End::Open),
            },
            Some(Act::Run(from, pw)) => at_work = Some(work(cfg, from, user, pw)),
            None => {}
        }
    }
}

/// The news so far; the work while it goes on.
fn listen(p: &mut Panel, w: Work) -> Option<Work> {
    let ended = w.thread.is_finished();
    while let Ok(news) = w.news.try_recv() {
        match news {
            News::At(step, state) => p.told(step, state),
            News::Refused(step, why) => p.refused(step, why),
        }
    }
    if ended && p.running() {
        // Its thread fell over without a word.
        let at = p.steps.iter().find(|(_, st)| *st == State::Running).map(|(s, _)| *s);
        at.into_iter().for_each(|s| p.told(s, State::Failed("it ended early; the log says more".into())));
    }
    (!ended).then_some(w)
}

fn draw(f: &mut Frame, p: &Panel) {
    let [top, body, last] =
        Layout::vertical([Constraint::Length(1), Constraint::Fill(1), Constraint::Length(1)]).areas(f.area());
    header(f, top, "The database", &p.user, &widgets::State { mark: "", style: dim(), says: "" });
    let (title, lines) = match (p.begun, p.offer.lost) {
        (true, _) => ("Bringing the database back", steps_lines(p)),
        (_, Lost::Damaged) => ("The database is damaged", offered(p)),
        _ => ("The database is lost", offered(p)),
    };
    panel(f, body, title, lines);
    show_keys(f, last, &keys(p));
    if let Some(pw) = &p.asking {
        let why = format!("Starting the server needs the password of {}.", p.user);
        let lines = password::question(&why, p.note.as_deref(), pw);
        popup_frame(f, body, "Your password", lines, password::QUESTION);
    }
    if p.help {
        let (title, lines, w) = help_popup(("The database", help(), 84));
        popup_frame(f, body, title, lines, w);
    }
}

fn offered(p: &Panel) -> Vec<Line<'static>> {
    let what = match p.offer.lost {
        Lost::Damaged => format!("The database of this server is damaged and cannot be read: {}", p.file),
        _ => format!("The database of this server is not there any more: {}", p.file),
    };
    let mut l = text(&what);
    l.push(Line::raw(""));
    l.extend(text("The mags are safe. Each one carries its own card, with its clips, its logging and its project."));
    l.push(Line::raw(""));
    if p.offer.lost == Lost::FolderGone {
        let says = "The folder it was in is empty too, so a drive may not be connected. Connect it and press r: then nothing is lost.";
        l.extend(needs_look_rows(format!("  {says}"), TEXT));
        l.push(Line::raw(""));
    }
    if p.who == Who::Other {
        l.extend(text(
            "The administrator of this server brings it back here. This screen goes on by itself when it is there.",
        ));
        return l;
    }
    let fact =
        |name: &str, says: String| Line::from(vec![Span::styled(format!("  {name:<16}"), dim()), Span::raw(says)]);
    match &p.offer.copy {
        Some((taken, place)) => {
            l.push(fact("Brought back", format!("from the copy of {}, on {place}", time::when(*taken))));
            l.push(fact("Newer than that", "what the mags' own cards say is put over it".into()));
        }
        None => {
            l.push(fact(
                "Brought back",
                "from the mags' own cards alone: no copy of the database was found here".into(),
            ));
            l.push(fact(
                "Not on a card",
                "what projects require, which are closed, export lists, \"logging complete\"".into(),
            ));
            l.push(Line::raw(""));
            let says = "Every zmag holds copies too. If one is not connected, connect it first and press r.";
            l.extend(needs_look_rows(format!("  {says}"), TEXT));
        }
    }
    if p.offer.lost == Lost::Damaged {
        l.push(fact("The damaged one", "is set aside, not deleted".into()));
    }
    l.push(Line::raw(""));
    l.extend(text("Enter brings it back and starts the server. No footage is changed."));
    l
}

fn steps_lines(p: &Panel) -> Vec<Line<'static>> {
    let failed = p.steps.iter().any(|(_, s)| matches!(s, State::Failed(_)));
    let done = p.next().is_none();
    let mut l = text(match (done, failed) {
        (true, _) => "Everything is done.",
        (_, true) => "One step did not work. What is done stays done.",
        _ if p.running() => "Nothing to do but wait. With many mags this takes a few minutes.",
        _ => "Nothing runs now. Enter goes on with what is left.",
    });
    l.push(Line::raw(""));
    l.extend(p.steps.iter().flat_map(|(step, state)| step_rows(step.says(), state)));
    l.push(Line::raw(""));
    match (done, failed) {
        (true, _) => l.push(Line::from(vec![
            Span::styled("  The database is back.", good()),
            Span::raw("  Enter opens the dashboard."),
        ])),
        (_, true) => l.extend(text("Enter tries again from the step that did not work.")),
        _ => {}
    }
    l
}

fn keys(p: &Panel) -> String {
    let (now, leave): (&[&str], _) = match p.next() {
        _ if p.asking.is_some() => (&["Enter go on"], "Esc not now"),
        _ if p.running() => (&["● working"], ""),
        None => (&["Enter open the dashboard"], "Esc leave"),
        Some(_) if p.begun => (&["Enter try again"], "Esc leave"),
        _ if p.who == Who::Other => (&["r look again"], "Esc leave"),
        _ => (&["Enter bring it back", "r look again"], "Esc leave, nothing changed"),
    };
    widgets::next_keys(now, leave)
}

fn help() -> Vec<Line<'static>> {
    let says = [
        "Magvault copies its database every day, on this server and on every zmag that is mounted. The newest copy that is whole is taken, and then every mag's card is read for what came after it.",
        "The database that was here is set aside in the same folder, not deleted.",
        "Then the server is started, and every mag is compared with its card. No footage is changed.",
        "Clients wait meanwhile and go on by themselves.",
    ];
    let mut l = vec![Line::raw("")];
    for s in says {
        l.extend(widgets::wrap(s, 78).into_iter().map(|w| Line::raw(format!("  {w}"))));
        l.push(Line::raw(""));
    }
    l
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tui::testing::{ch, key, render, row_has};

    fn of(lost: Lost, copy: Option<(i64, String)>, who: Who) -> Panel {
        Panel::new("/srv/magvault/db/magvault.sqlite".into(), Offer { lost, copy }, "anna", who)
    }

    fn shown(p: &Panel) -> String {
        render(150, 42, "restore", |f| draw(f, p));
        render(120, 36, "restore", |f| draw(f, p))
    }

    fn typed(p: &mut Panel, text: &str) -> Option<Act> {
        text.chars().for_each(|c| assert_eq!(p.on_key(ch(c)), None));
        p.on_key(key(KeyCode::Enter))
    }

    #[test]
    fn a_lost_database_comes_back_with_one_enter_and_the_password() {
        let mut p = of(Lost::Gone, Some((1_798_000_000, "zmag-02".into())), Who::Admin);
        let s = shown(&p);
        for want in ["The database is lost", "The mags are safe.", "Brought back  from the copy of 23 Dec 2026"] {
            assert!(row_has(&s, want), "{want}\n{s}");
        }
        assert!(s.contains("on zmag-02") && !s.contains("may not be connected"), "{s}");
        assert_eq!(p.on_key(key(KeyCode::Enter)), None);
        assert!(shown(&p).contains("needs the password of anna"));
        assert_eq!(p.on_key(key(KeyCode::Enter)), None, "an empty password is not sent");
        assert_eq!(typed(&mut p, "pw"), Some(Act::Run(Step::Database, Some(Pw("pw".into())))));
        p.told(Step::Database, State::Running);
        assert!(p.on_key(key(KeyCode::Esc)).is_none(), "not left half done");
        p.told(Step::Database, State::Done("from the copy of 22 Dec 2026 06:26".into()));
        p.refused(Step::Server, "that password was not right".into());
        assert!(shown(&p).contains("that password was not right"));
        assert_eq!(typed(&mut p, "pw2"), Some(Act::Run(Step::Server, Some(Pw("pw2".into())))), "what is done stays");
        p.told(Step::Server, State::Done(String::new()));
        p.told(Step::Compare, State::NotYet("3 mags; these are not as their card says: x".into()));
        let s = shown(&p);
        assert!(s.contains("The database is back.") && s.contains("not as their card says: x"), "{s}");
        assert_eq!(p.on_key(key(KeyCode::Enter)), Some(Act::End(End::Open)));
    }

    #[test]
    fn without_a_copy_it_says_what_is_lost_and_to_connect_the_drive_or_a_zmag_first() {
        let mut p = of(Lost::FolderGone, None, Who::Root);
        let s = shown(&p);
        assert!(s.contains("a drive may not be connected") && s.contains("Every zmag holds copies too"), "{s}");
        assert!(row_has(&s, "Not on a card  what projects require"), "{s}");
        assert_eq!(p.on_key(ch('r')), Some(Act::Look));
        assert_eq!(p.on_key(key(KeyCode::Enter)), Some(Act::Run(Step::Database, None)), "root has no password");
        p.told(Step::Database, State::Failed("there is no good copy and no mag card".into()));
        assert!(shown(&p).contains("Enter tries again"));
        let s = shown(&of(Lost::Damaged, None, Who::Admin));
        assert!(row_has(&s, "The damaged one  is set aside, not deleted"), "{s}");
        p.on_key(key(KeyCode::F(1)));
        assert!(shown(&p).contains("Clients wait meanwhile"));
    }

    #[test]
    fn another_account_is_told_who_brings_it_back() {
        let mut p = of(Lost::Gone, None, Who::Other);
        let s = shown(&p);
        assert!(s.contains("The administrator of this server brings it back") && !s.contains("Enter"), "{s}");
        assert_eq!(p.on_key(key(KeyCode::Enter)), None);
        assert_eq!(p.on_key(key(KeyCode::Esc)), Some(Act::End(End::Leave)));
    }
}
