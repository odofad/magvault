//! Dashboard → Snapshots (PLAN.md D36): what the daily snapshots of mags and proxies hold,
//! and Free snapshot space. A popup opened with `f`: each choice with what it frees (a dry
//! run), Enter destroys the chosen ones after the question and your password, `s` sets the
//! nightly timer up. Both are root helper actions, as `magvault snapshots`. Never automatic.

use super::*;
use crate::config::Config;
use crate::snapshots::{Choice, View, DAYS};
use crate::tui::nav;
use crate::tui::password::{self, Pw, PwKey};
use crate::tui::question::{self, answer, Answer};
use crate::tui::widgets::{bold, dim, good, key_words, needs_look, needs_look_rows, sel, wrap_line, Note};
use crate::zmag::helper::Op;
use ratatui::text::Span;

/// What the popup is doing.
#[derive(Debug, Clone, Default, PartialEq)]
pub enum Step {
    #[default]
    Rest,
    /// Destroy these?
    Sure(Choice),
    Password(Op, Pw),
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Snapshots {
    pub view: View,
    /// `None` until read.
    pub choices: Option<Vec<Choice>>,
    /// What sets the timers right; only when one of them is wrong.
    pub setup: Option<Op>,
    pub sel: usize,
    pub step: Step,
    pub error: Option<String>,
    /// What the last action did, in the helper's words.
    pub done: Option<String>,
}

/// The loop's work for the popup.
#[derive(Debug, Clone, PartialEq)]
pub enum SnapAct {
    Load,
    Helper(Op, Option<Pw>),
}

impl App {
    /// `f` on the Dashboard.
    pub(in crate::tui::server) fn open_snapshots(&mut self) -> Option<Action> {
        if self.producer {
            let why = "Snapshots are the administrator's: only they may free their space.";
            self.popup = Some(Popup::Notice("Snapshots".into(), vec![why.into()]));
            return None;
        }
        self.popup = Some(Popup::Snapshots(Snapshots::default()));
        Some(Action::Snapshots(SnapAct::Load))
    }

    pub(in crate::tui::server) fn snapshots_key(&mut self, mut s: Snapshots, k: KeyEvent) -> Option<Action> {
        (s.error, s.done) = (None, None);
        let act = match std::mem::take(&mut s.step) {
            Step::Rest if k.code == KeyCode::Esc => return None,
            Step::Rest => rest_key(&mut s, k),
            Step::Sure(c) if answer(k) == Answer::Yes => ask_password(&mut s, c.op()),
            Step::Sure(c) if answer(k) == Answer::NotYet => {
                s.step = Step::Sure(c);
                None
            }
            Step::Sure(_) => {
                s.error = Some("every snapshot stays; nothing was run".into());
                None
            }
            Step::Password(op, mut text) => match text.key(k) {
                PwKey::Cancel => {
                    s.error = Some("cancelled; nothing was run".into());
                    None
                }
                PwKey::Run => {
                    self.status = Some(Note::good(format!("{}: running …", op.what())));
                    Some(Action::Snapshots(SnapAct::Helper(op, Some(text))))
                }
                PwKey::On => {
                    s.step = Step::Password(op, text);
                    None
                }
            },
        };
        self.popup = Some(Popup::Snapshots(s));
        act
    }
}

fn rest_key(s: &mut Snapshots, k: KeyEvent) -> Option<Action> {
    let choices = s.choices.as_deref().unwrap_or_default();
    match k.code {
        c if nav::moves(c) => s.sel = nav::step(c, s.sel, choices.len()),
        KeyCode::Char('r') => return Some(Action::Snapshots(SnapAct::Load)),
        KeyCode::Enter => match choices.get(s.sel).cloned() {
            Some(c) if c.names.is_empty() => s.error = Some(format!("{}: there is none", c.what)),
            Some(c) => s.step = Step::Sure(c),
            None => {}
        },
        KeyCode::Char('s') => {
            let op = s.setup.clone()?;
            return ask_password(s, op);
        }
        _ => {}
    }
    None
}

/// The password first, unless Magvault runs as root.
fn ask_password(s: &mut Snapshots, op: Op) -> Option<Action> {
    if !crate::bridge::errand::needs_password() {
        return Some(Action::Snapshots(SnapAct::Helper(op, None)));
    }
    s.step = Step::Password(op, Pw(String::new()));
    None
}

/// The loop's side: read the snapshots, or run the helper and then read.
pub fn perform(cfg: &Config, app: &mut App, act: SnapAct) {
    let mut s = if let Some(Popup::Snapshots(s)) = &app.popup { s.clone() } else { Snapshots::default() };
    if let SnapAct::Helper(op, pw) = act {
        let pw = pw.map(Pw::secret);
        match crate::zmag::helper::run_logged(cfg, &op, &app.user, pw) {
            Ok(ran) => {
                app.status = Some(Note::good(format!("{}: done", op.what())));
                s.done = Some(ran.said);
            }
            Err(f) => {
                app.status = Some(Note::warn(format!("{} did not run: the reason is on the screen", op.what())));
                app.popup = Some(Popup::Failed(format!("{} did not run", op.what()), vec![f.msg]));
                return;
            }
        }
    }
    let now = crate::time::now_secs();
    s.view = crate::snapshots::read(cfg);
    s.choices = Some(if s.view.kept.is_empty() { Vec::new() } else { DAYS.map(|d| s.view.choice(d, now)).into() });
    let old = |l: &String| l == crate::health::DATABASE_SNAPSHOT_OLD;
    let late = matches!(&app.data.health, Some(crate::health::Check::Problems(p)) if p.iter().any(old));
    s.setup = (late || s.view.timer_wrong(now)).then(|| crate::snapshots::setup(cfg));
    s.sel = s.sel.min(DAYS.len() - 1);
    app.data.snapshots = s.view.clone();
    app.popup = Some(Popup::Snapshots(s));
}

/// The Dashboard's rows: what they hold, amber with what is wrong. Nothing off ZFS.
pub(in crate::tui::server) fn dashboard_lines(v: &View, now: i64) -> Vec<Line<'static>> {
    if v.kept.is_empty() {
        return Vec::new();
    }
    // What is wrong comes first: read last, it was missed.
    let mut rows: Vec<Line<'static>> = v.problems(now).into_iter().map(needs_look).collect();
    if !rows.is_empty() {
        rows.push(key_words("  f opens the snapshots"));
    }
    rows.extend(v.summary(now).map(Line::raw));
    for (i, row) in rows.iter_mut().enumerate() {
        row.spans.insert(0, Span::raw(format!("  {:<13}", if i == 0 { "Snapshots" } else { "" })));
    }
    rows
}

/// The popup's width.
const WIDTH: u16 = 90;

/// A line of the popup, wrapped under its margin.
fn say(l: &mut Vec<Line<'static>>, text: &str, style: Style) {
    l.extend(wrap_line(&Line::styled(format!("  {text}"), style), usize::from(WIDTH) - 4));
}

/// The popup's lines.
pub(in crate::tui::server) fn panel(s: &Snapshots, now: i64) -> super::view::Panel {
    let mut l = vec![Line::raw("")];
    say(&mut l, "A snapshot of the mags and the proxies is taken every night and the 7 newest stay, so a mistake can be undone.", Style::default());
    say(&mut l, "Mags do not change, so they hold little, until mags are cleared: that space comes back when the last snapshot of them goes.", Style::default());
    say(&mut l, "", Style::default());
    if let Some(why) = &s.view.none {
        l.extend(needs_look_rows(format!("  {}", why), usize::from(WIDTH) - 4));
    }
    for k in &s.view.kept {
        say(&mut l, &format!("{:<9}{}", k.root, k.dataset), Style::default());
        say(&mut l, &format!("{:<9}{}", "", k.says()), Style::default());
    }
    for p in s.view.problems(now) {
        l.extend(needs_look_rows(format!("  {}", &p), usize::from(WIDTH) - 4));
    }
    if s.setup.is_some() {
        l.push(key_words("  s  sets them up again: of these every night, of the database every hour"));
    }
    say(&mut l, "", Style::default());
    match &s.choices {
        None => say(&mut l, "reading …", dim()),
        Some(c) if !c.is_empty() => {
            say(&mut l, "Free the space of the daily snapshots:", Style::default());
            for (i, c) in c.iter().enumerate() {
                say(&mut l, &format!("{}{:<20}{}", sel(i == s.sel), c.what, c.says()), Style::default());
            }
            say(&mut l, "", Style::default());
        }
        Some(_) => {}
    }
    let told = s.done.iter().flat_map(|d| d.split("; ")).map(|d| (d, good()));
    for (text, style) in told {
        say(&mut l, text, style);
    }
    l.extend(s.error.iter().flat_map(|e| needs_look_rows(format!("  {e}"), usize::from(WIDTH) - 4)));
    if s.done.is_some() || s.error.is_some() {
        say(&mut l, "", Style::default());
    }
    l.extend(step_lines(s));
    ("Snapshots of mags and proxies".into(), l, WIDTH)
}

fn step_lines(s: &Snapshots) -> Vec<Line<'static>> {
    let keys = |t: &'static str| Line::styled(t, dim());
    match &s.step {
        Step::Rest if s.view.kept.is_empty() => vec![keys("  r read again · Esc close")],
        Step::Rest => vec![keys("  ↑↓ select · Enter free it (asks) · r read again · Esc close")],
        Step::Sure(c) => vec![
            Line::styled(format!("  Destroy the daily snapshots, {}: {}?", c.what, c.says()), bold()),
            Line::raw("  The mags and proxies stay. What was deleted before then cannot be brought back."),
            question::keys("destroy them", "keep them"),
        ],
        Step::Password(op, text) => password::lines(&op.what(), text),
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{admin, app, ch, key, press, screen};
    use super::*;
    use crate::snapshots::samples;

    fn open() -> App {
        let mut a = admin();
        assert_eq!(press(&mut a, &[ch('f')]), [Action::Snapshots(SnapAct::Load)]);
        assert!(screen(&a, 120, 36).contains("reading …"));
        let Some(Popup::Snapshots(s)) = &mut a.popup else { panic!("{:?}", a.popup) };
        s.view = samples::view(crate::time::now_secs(), 5);
        let choice = |what: &str, n: usize| Choice {
            what: what.into(),
            names: (0..n).map(|i| format!("tank/mags@{i}")).collect(),
            frees: Ok(n as u64 * 1_000_000_000),
        };
        s.choices = Some(vec![choice("older than 3 days", 6), choice("older than 1 day", 0), choice("all", 12)]);
        s.setup = Some(Op::SnapshotsSetup { mags: "/m".into(), proxies: "/p".into(), db: None });
        a
    }

    /// What a key led to: the action at once as root, else the password waiting for it.
    fn op(a: &App, acts: &[Action]) -> Op {
        let Some(Popup::Snapshots(s)) = &a.popup else { panic!("{:?}", a.popup) };
        match (acts, &s.step) {
            ([Action::Snapshots(SnapAct::Helper(op, None))], _) | ([], Step::Password(op, _)) => op.clone(),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_choice_is_asked_before_it_is_destroyed() {
        let mut a = open();
        for (w, h) in [(120, 36), (150, 42)] {
            let s = screen(&a, w, h);
            for want in [
                "mags     tank/mags  ",
                "         400.0 GB held · about 360.0 GB can be freed · 7 daily · 1 of others  ",
                "▶ older than 3 days   6 snapshots · frees about 6.0 GB",
                "older than 1 day    none",
                "Enter free it (asks)",
            ] {
                assert!(s.contains(want), "{w}x{h}: {want}\n{s}");
            }
        }
        press(&mut a, &[key(KeyCode::Enter)]);
        assert!(screen(&a, 120, 36).contains("older than 3 days: 6 snapshots · frees about 6.0 GB?"));
        assert!(press(&mut a, &[ch('y'), key(KeyCode::Esc)]).is_empty());
        assert!(screen(&a, 120, 36).contains("every snapshot stays; nothing was run"));
        press(&mut a, &[key(KeyCode::Down), key(KeyCode::Enter)]);
        assert!(screen(&a, 120, 36).contains("older than 1 day: there is none"));
        let acts = press(&mut a, &[key(KeyCode::Down), key(KeyCode::Enter), key(KeyCode::Enter)]);
        assert!(matches!(op(&a, &acts), Op::SnapshotsClear { names, what } if names.len() == 12 && what == "all"));
    }

    #[test]
    fn the_timer_is_set_up_with_the_password_and_esc_runs_nothing() {
        let mut a = open();
        assert!(screen(&a, 120, 36).contains("s sets them up again"));
        let acts = press(&mut a, &[ch('s')]);
        let setup = op(&a, &acts);
        assert_eq!(setup.what(), "Set up the daily snapshots");
        let Some(Popup::Snapshots(s)) = &mut a.popup else { panic!() };
        s.step = Step::Password(setup.clone(), Pw("pw".into()));
        let shown = screen(&a, 120, 36);
        assert!(shown.contains("Set up the daily snapshots needs your password") && shown.contains("••▏"));
        let mut b = a;
        let acts = press(&mut b, &[key(KeyCode::Enter)]);
        assert_eq!(acts, [Action::Snapshots(SnapAct::Helper(setup.clone(), Some(Pw("pw".into()))))]);
        let Some(Popup::Snapshots(s)) = &mut b.popup else { panic!() };
        s.step = Step::Password(setup, Pw("pw".into()));
        assert!(press(&mut b, &[key(KeyCode::Esc)]).is_empty());
        assert!(screen(&b, 120, 36).contains("cancelled; nothing was run"));
        assert!(press(&mut b, &[key(KeyCode::Esc)]).is_empty() && b.popup.is_none());
    }

    #[test]
    fn the_timers_are_offered_only_when_one_is_wrong() {
        let mut a = open();
        let Some(Popup::Snapshots(s)) = &mut a.popup else { panic!() };
        s.setup = None;
        assert!(!screen(&a, 120, 36).contains("sets them up again"));
        assert!(press(&mut a, &[ch('s')]).is_empty());
        let now = crate::time::now_secs();
        let mut v = samples::view(now, 5);
        assert!(!v.timer_wrong(now) && v.timer_wrong(now + 3 * 86_400));
        v.failed = true;
        assert!(v.timer_wrong(now));
        assert!(!View::default().timer_wrong(now), "not on ZFS");
    }

    #[test]
    fn the_dashboard_shows_them_on_zfs_and_the_producer_only_reads() {
        let mut a = admin();
        assert!(!screen(&a, 120, 36).contains("Snapshots  "), "not on ZFS: no row");
        a.data.snapshots = samples::view(crate::time::now_secs(), 5);
        let s = screen(&a, 120, 36);
        assert!(s.contains("Snapshots    410.0 GB held · about 369.0 GB can be freed  "), "{s}");
        assert!(s.contains("               7 of mags, 7 of proxies · newest 5 hours ago"), "{s}");
        // The longest lines fit the pane at 120.
        a.data.snapshots.low = vec![("wildraid".into(), 4)];
        a.data.snapshots.failed = true;
        let s = screen(&a, 120, 36);
        for want in ["wildraid has 4% left; freeing these gives back about 369.0 GB", "(magvault-snapshots.service)"] {
            assert!(s.contains(want), "{s}");
        }
        a.data.snapshots.not_set_up = Some("no daily snapshots are taken yet: set them up".into());
        assert!(screen(&a, 120, 36).contains("no daily snapshots are taken yet: set them up"));
        let mut p = app();
        assert!(press(&mut p, &[ch('f')]).is_empty());
        assert!(screen(&p, 120, 36).contains("only they may free their space"));
    }
}
