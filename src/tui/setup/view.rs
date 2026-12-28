//! The setup's panels: boxes of one width in the middle of the screen, at any size.

use super::{App, Help, Panel};
use crate::setup::plan::{number, Choice};
use crate::setup::steps::{State, Way};
use crate::tui::widgets::{
    self, accent, bad, bold, centered, dim, good, header, help_popup, look_mark, needs_look, needs_look_rows,
    next_keys, pane, popup_frame, show_keys, wrap,
};
use crate::tui::{look, password};
use crate::util::{cut, human};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::Frame;

/// The panels' width, and the text's inside them.
const WIDTH: u16 = 116;
pub(in crate::tui) const TEXT: usize = WIDTH as usize - 6;
/// The most drives shown at once.
const ROWS: usize = 12;

pub(super) fn draw(f: &mut Frame, app: &App) {
    let [top, body, last] =
        Layout::vertical([Constraint::Length(1), Constraint::Fill(1), Constraint::Length(1)]).areas(f.area());
    let at = match app.panel {
        Panel::Steps if app.way == Way::New => widgets::State { mark: "", style: dim(), says: "step 2 of 2" },
        Panel::New => widgets::State { mark: "", style: dim(), says: "step 1 of 2" },
        _ => widgets::State { mark: "", style: dim(), says: "" },
    };
    let what = if app.way == Way::Older { "Update this server" } else { "Set up this server" };
    header(f, top, what, &app.user, &at);
    let (title, lines) = match &app.panel {
        Panel::New => ("A new Magvault", new(app)),
        Panel::TooFew => ("Magvault needs drives", too_few(app)),
        Panel::Begun => ("A setup that was begun", begun()),
        Panel::Moved => ("A Magvault was found on the drives", moved(app)),
        Panel::Older => ("An older Magvault", older()),
        Panel::Other(why) => ("Magvault cannot be set up here", other(why)),
        Panel::Steps if app.way == Way::Older => ("Bringing Magvault up to date", steps(app)),
        Panel::Steps if app.way == Way::Moved => ("Making this server its new home", steps(app)),
        Panel::Steps => ("Setting up", steps(app)),
    };
    let mut lines = lines;
    if let (Some(note), None) = (&app.note, &app.asking) {
        lines.push(Line::raw(""));
        lines.extend(needs_look_rows(format!("  {note}"), TEXT));
    }
    panel(f, body, title, lines);
    show_keys(f, last, &keys(app));
    if app.asking.is_some() {
        ask(f, body, app);
    }
    if app.help == Help::Open {
        let (title, lines, w) = help_popup(("Setting up a server", help(), 84));
        popup_frame(f, body, title, lines, w);
    }
}

pub(in crate::tui) fn panel(f: &mut Frame, area: Rect, title: &str, lines: Vec<Line<'static>>) {
    let r = centered(area, WIDTH, area.height.min(lines.len() as u16 + 4));
    let lines: Vec<Line> = std::iter::once(Line::raw("")).chain(lines).collect();
    f.render_widget(Paragraph::new(lines).block(pane(title, true)), r);
}

pub(in crate::tui) fn text(says: &str) -> Vec<Line<'static>> {
    wrap(says, TEXT).into_iter().map(|l| Line::raw(format!("  {l}"))).collect()
}

fn new(app: &App) -> Vec<Line<'static>> {
    let p = &app.plan;
    let found = p.drives.len();
    let drives = if found == 1 { "drive" } else { "drives" };
    let mut l = text(&format!(
        "Magvault is not set up on this server yet. It found {} empty {drives} and will use them like this:",
        number(found)
    ));
    l.push(Line::raw(""));
    l.extend(drive_rows(app));
    l.push(Line::raw(""));
    l.push(Line::styled("  Not shown: the drive Ubuntu is on, and drives that already hold something.", dim()));
    l.push(Line::raw(""));
    let fact =
        |name: &str, says: String| Line::from(vec![Span::styled(format!("  {name:<24}"), dim()), Span::raw(says)]);
    if p.ready() {
        l.push(fact("Room for your footage", format!("about {}", human(p.room()))));
        l.push(fact("Safety", p.safety()));
        if let Some(size) = p.used_at() {
            l.push(fact("Different sizes", format!("each drive is used as if it had {}", human(size))));
        }
        l.push(fact(
            "What goes there",
            "all that Magvault keeps: the mags, the proxies, the database and the settings".into(),
        ));
        l.push(Line::raw(""));
        l.push(needs_look(format!("  The {} marked drives will be erased. This cannot be undone.", number(p.count()))));
        l.push(Line::raw(""));
        l.push(Line::from(vec![
            Span::raw("  To go on, type  "),
            Span::styled(p.words(), bold()),
            Span::raw("  and press Enter:  "),
            Span::styled(app.typed.with_cursor(30), accent()),
        ]));
    } else {
        l.push(fact("Marked", format!("{}: two drives at least, twelve at most", number(p.count()))));
    }
    l.push(Line::raw(""));
    l.push(Line::styled("  Zmags, the drive sets for cold storage, are made later, in the Zmag manager.", dim()));
    l
}

fn drive_rows(app: &App) -> Vec<Line<'static>> {
    let row = |mark: &str, name: &str, size: &str, serial: &str| {
        format!("  {mark:<6}{:<34}  {size:>9}   {:<22}", cut(name, 34), cut(serial, 22))
    };
    let mut l = vec![Line::styled(row("", "drive", "size", "serial"), dim())];
    // The selected one stays in sight.
    let first = app.sel.saturating_sub(ROWS - 1);
    let one = |(i, c): (usize, &Choice)| {
        let mark = match (c.drive.failing, c.taken) {
            (true, _) => "[-]",
            (_, true) => "[x]",
            _ => "[ ]",
        };
        let mark = format!("{}{mark}", widgets::sel(i == app.sel));
        let name = if c.drive.model.is_empty() { &c.drive.name } else { &c.drive.model };
        // A drive without a serial is told apart by its kernel name.
        let serial = if c.drive.serial.is_empty() { &c.drive.name } else { &c.drive.serial };
        let says = row(&mark, name, &human(c.drive.size), serial);
        let why = c.why.map_or(Span::raw(""), |w| Span::styled(w, if c.drive.failing { bad() } else { dim() }));
        Line::from(vec![Span::raw(says), why])
    };
    l.extend(app.plan.drives.iter().enumerate().skip(first).take(ROWS).map(one));
    let hidden = app.plan.drives.len().saturating_sub(ROWS);
    if hidden > 0 {
        l.push(Line::styled(format!("        and {} more: ↑↓ shows them", number(hidden)), dim()));
    }
    l
}

fn too_few(app: &App) -> Vec<Line<'static>> {
    let there = match app.plan.drives.len() {
        0 => "It found none.".to_string(),
        1 => "It found one.".into(),
        n => format!("It found {}, each of another size.", number(n)),
    };
    let mut l = text(&format!("Magvault needs at least two empty drives of one size. {there}"));
    l.push(Line::raw(""));
    if !app.plan.drives.is_empty() {
        for c in &app.plan.drives {
            let name = if c.drive.model.is_empty() { &c.drive.name } else { &c.drive.model };
            l.push(Line::raw(format!("  {:<36}{:>9}   {}", cut(name, 34), human(c.drive.size), c.drive.serial)));
        }
        l.push(Line::raw(""));
    }
    l.push(Line::styled("  Not shown: the drive Ubuntu is on, and drives that already hold something.", dim()));
    l.push(Line::raw(""));
    l.extend(text("Plug the drives in and press r. A drive that holds something is never offered, so it can never be erased from here: empty it elsewhere first."));
    l
}

fn begun() -> Vec<Line<'static>> {
    let mut l = text("The setup of this server was begun and is not finished. Its drives are joined already.");
    l.push(Line::raw(""));
    l.extend(text("Enter goes on with what is left. No drive is erased."));
    l
}

fn moved(app: &App) -> Vec<Line<'static>> {
    let Some(m) = &app.moved else {
        let pool = app.pools.join(" and ");
        let mut l = text(&format!("The drives here hold a Magvault that ran on another server, or on this one before Ubuntu was installed again: the pool {pool}."));
        l.push(Line::raw(""));
        l.extend(text(match app.looking {
            true => "Looking what is in it…",
            false => "Enter looks what is in it. Looking changes nothing on the drives.",
        }));
        l.push(Line::raw(""));
        l.push(Line::styled(
            "  Not what you want?  n sets up a new, empty Magvault on other drives. These drives are then left alone.",
            dim(),
        ));
        return l;
    };
    let mut l =
        text("These drives hold a Magvault that ran on another server. Nothing on them was changed by looking.");
    l.push(Line::raw(""));
    let fact = |(name, says): (&str, String)| {
        Line::from(vec![Span::styled(format!("  {name:<16}"), dim()), Span::raw(cut(&says, TEXT - 18))])
    };
    l.extend(m.facts().into_iter().map(fact));
    l.push(Line::raw(""));
    if let Some(why) = m.refusal() {
        l.extend(needs_look_rows(format!("  {why}"), TEXT));
        return l;
    }
    l.extend(text("Enter makes this server its new home:"));
    l.push(Line::raw(""));
    for says in [
        "the pool is opened here",
        "its files are given to the accounts of this computer, so the clients' keys work as before",
        "the system files Magvault needs are made here again",
        "the database is copied, then brought up to date",
        "Magvault starts",
    ] {
        l.push(Line::raw(format!("    ·  {says}")));
    }
    l.push(Line::raw(""));
    l.extend(text("No mag is changed, moved or copied."));
    l.push(Line::raw(""));
    l.extend(needs_look_rows(
        format!("  {} must not use these drives again while they are here.", m.record.host),
        TEXT,
    ));
    l.push(Line::raw(""));
    l.push(Line::styled(
        "  Not what you want?  n sets up a new, empty Magvault on other drives. These drives are then left alone.",
        dim(),
    ));
    l
}

fn older() -> Vec<Line<'static>> {
    let mut l = text("This server's Magvault was made by an older version. Magvault will copy the database, bring it up to date, and change the few settings that the new version needs.");
    l.push(Line::raw(""));
    l.extend(text("No mag is changed, and every folder stays where it is. Clients wait a minute meanwhile, and go on by themselves."));
    l.push(Line::raw(""));
    l.extend(text("Enter goes on."));
    l
}

fn other(why: &str) -> Vec<Line<'static>> {
    let mut l = needs_look_rows(format!("  {why}"), TEXT);
    l.push(Line::raw(""));
    l.extend(text("Nothing was changed."));
    l
}

fn steps(app: &App) -> Vec<Line<'static>> {
    let mut l = Vec::new();
    let done = app.next().is_none();
    let failed = app.steps.iter().any(|(_, s)| matches!(s, State::Failed(_)));
    l.extend(match (done, failed) {
        (true, _) => text("Everything is done."),
        (_, true) => text("One step did not work. What is done stays done."),
        _ if app.running() => text("Nothing to do but wait. This takes about a minute."),
        _ => text("Nothing runs now. Enter goes on with what is left."),
    });
    l.push(Line::raw(""));
    l.extend(app.steps.iter().flat_map(|(step, state)| step_rows(step.says(), state)));
    l.push(Line::raw(""));
    l.extend(match (done, failed) {
        (true, _) => ready(app.way),
        (_, true) => text("Enter tries again from the step that did not work, and leaves alone what is done. Esc leaves, and the next start of Magvault goes on here."),
        _ => text("Esc leaves when the step that runs is done, and the next start of Magvault goes on here."),
    });
    l
}

/// A step of a list that ticks: its mark, what it says, and beside or under it what came of it.
pub(in crate::tui) fn step_rows(says: &str, state: &State) -> Vec<Line<'static>> {
    let (mark, style, detail) = match state {
        State::Waiting => (look::NOT_YET, dim(), ""),
        State::Running => (look::NOW, accent(), ""),
        State::Done(d) => (look::DONE, good(), d.as_str()),
        State::NotYet(_) => (look::LOOK, look_mark(), "not yet"),
        State::Failed(_) => (look::FAILED, bad(), ""),
    };
    // What does not fit beside its step stands under it.
    let beside = detail.chars().count() + 54 + 5 <= WIDTH as usize - 4;
    let says = Span::styled(format!("{says:<54}"), if *state == State::Waiting { dim() } else { bold() });
    let mut l = vec![Line::from(vec![
        Span::raw("  "),
        Span::styled(mark, style),
        Span::raw("  "),
        says,
        Span::styled(if beside { detail.to_string() } else { String::new() }, dim()),
    ])];
    let under = match state {
        State::Failed(why) | State::NotYet(why) => why,
        _ if !beside => detail,
        _ => return l,
    };
    l.extend(wrap(under, TEXT - 6).into_iter().map(|w| Line::raw(format!("     {w}"))));
    l
}

fn ready(way: Way) -> Vec<Line<'static>> {
    let mut l =
        vec![Line::from(vec![Span::styled("  Magvault is ready.", good()), Span::raw("  Enter opens the dashboard.")])];
    if way != Way::New {
        return l;
    }
    l.push(Line::raw(""));
    l.extend(text("Two things are still to do there:"));
    l.push(Line::raw("    1  Add the people who will dump cards and log"));
    l.push(Line::raw("    2  Make the first two zmags, so every mag gets its two cold copies"));
    l
}

fn keys(app: &App) -> String {
    let steps = || match (app.running(), app.next()) {
        (true, _) => (vec!["● working"], "Esc leave"),
        (_, None) => (vec!["Enter open the dashboard"], "Esc leave"),
        _ => (vec!["Enter try again"], "Esc leave"),
    };
    let (now, leave) = match &app.panel {
        _ if app.asking.is_some() => (vec!["Enter go on"], "Esc not now"),
        Panel::New => {
            (vec!["↑↓ move", "Space leave a drive out, or take it in", "Enter go on"], "Esc leave, nothing changed")
        }
        Panel::TooFew | Panel::Other(_) => (vec!["r look again"], "Esc leave"),
        Panel::Moved if app.looking => (vec!["● working"], "Esc leave"),
        Panel::Moved if app.moved.as_ref().is_some_and(|m| m.refusal().is_some()) => {
            (vec!["n a new one instead", "r look again"], "Esc leave, nothing changed")
        }
        Panel::Moved if app.moved.is_some() => {
            (vec!["Enter use this Magvault here", "n a new one instead"], "Esc leave, nothing changed")
        }
        Panel::Moved => (vec!["Enter look inside", "n a new one instead"], "Esc leave, nothing changed"),
        Panel::Begun | Panel::Older => (vec!["Enter go on"], "Esc leave"),
        Panel::Steps => steps(),
    };
    next_keys(&now, leave)
}

fn ask(f: &mut Frame, area: Rect, app: &App) {
    let Some(pw) = &app.asking else { return };
    let what = match app.way {
        Way::Older => "The update changes this computer",
        Way::Moved => "Opening the drives is for an administrator",
        Way::New => "Setting up changes this computer",
    };
    let why = format!("{what}, so it needs the password of {}.", app.user);
    let lines = password::question(&why, app.note.as_deref(), pw);
    popup_frame(f, area, "Your password", lines, password::QUESTION);
}

fn help() -> Vec<Line<'static>> {
    let mut l = vec![Line::raw("")];
    let says = [
        "Magvault takes every empty drive of the most common size and joins them into one pool. How many may fail follows from their number; there is nothing to choose.",
        "Space leaves the drive under the cursor out, or takes it in.",
        "Nothing is erased before you have typed the words and given your password, and every drive is looked at once more just before.",
        "A drive that holds something is never shown here.",
        "The setup may stop at any step. It goes on from there the next time Magvault is opened.",
    ];
    for s in says {
        l.extend(wrap(s, 78).into_iter().map(|w| Line::raw(format!("  {w}"))));
        l.push(Line::raw(""));
    }
    l
}

#[cfg(test)]
mod tests {
    use super::super::testkit::*;
    use super::super::*;
    use crate::error::{Error, ErrorKind};
    use crate::fieldset::Secret;
    use crate::setup::{moved, samples};
    use crate::tui::testing::{ch, key, row_has};

    #[test]
    fn nothing_is_erased_before_the_words_and_the_password() {
        let mut a = new();
        let s = shown(&a);
        for want in [
            "It found seven empty drives",
            "[x] ST16000NM000J  16.0 TB  ZL2A1B7K",
            "[ ] WDC WD40EFAX  4.0 TB  WX12D80  left out: another size",
            "Room for your footage  about 62.1 TB",
            "Safety  any two of the six drives may fail and nothing is lost",
            "The six marked drives will be erased. This cannot be undone.",
            "erase 6 drives",
        ] {
            assert!(row_has(&s, want), "{want}\n{s}");
        }
        assert_eq!(a.on_key(key(KeyCode::Enter)), None);
        assert!(shown(&a).contains("nothing is erased before that"));
        assert_eq!(typed(&mut a, "erase 5 drives"), None, "another number");
        a.typed.set("");
        assert_eq!(typed(&mut a, "erase 6 drives"), None);
        let s = shown(&a);
        assert!(a.asking.is_some() && s.contains("needs the password of anna"), "{s}");
        assert_eq!(a.on_key(key(KeyCode::Enter)), None, "an empty password is not sent");
        assert_eq!(typed(&mut a, "s3cret"), Some(Act::Run(Step::Pool, Some(Pw("s3cret".into())))));
        assert_eq!(a.panel, Panel::Steps);
    }

    #[test]
    fn the_list_ticks_a_step_that_fails_is_tried_again_and_the_end_opens_the_dashboard() {
        let mut a = new();
        a.panel = Panel::Steps;
        a.told(Step::Pool, State::Done("about 62.1 TB · any two drives may fail".into()));
        let long = "the old server shared /srv/exports, /srv/exports/magvault on the network; that is switched off";
        a.told(Step::Folders, State::Done(long.into()));
        assert!(shown(&a).contains("     the old server shared /srv/exports, /srv/exports/magvault"), "{}", shown(&a));
        a.told(Step::Folders, State::Running);
        let s = shown(&a);
        assert!(row_has(&s, "✓  The drives are joined into one pool  about 62.1 TB"), "{s}");
        assert_eq!(a.on_key(key(KeyCode::Enter)), None, "nothing to press while it works");
        a.known = Some(Secret("pw".into()));
        a.told(Step::Folders, State::Failed("zfs refused: no space".into()));
        let s = shown(&a);
        assert!(s.contains("zfs refused: no space") && s.contains("leaves alone what is done"), "{s}");
        assert_eq!(a.on_key(key(KeyCode::Enter)), Some(Act::Run(Step::Folders, Some(Pw("pw".into())))));
        Way::New.steps().iter().for_each(|s| a.told(*s, State::Done(String::new())));
        let s = shown(&a);
        assert!(s.contains("Magvault is ready.") && s.contains("Make the first two zmags"), "{s}");
        assert_eq!(a.on_key(key(KeyCode::Enter)), Some(Act::Open));
    }

    #[test]
    fn what_cannot_be_set_up_says_why_and_a_begun_setup_goes_on_without_erasing() {
        let mut a = new();
        a.found(Ok(Found::TooFew(samples::drives()[..1].to_vec())));
        let s = shown(&a);
        assert!(s.contains("at least two empty drives of one size. It found one."), "{s}");
        assert_eq!(a.on_key(ch('r')), Some(Act::Look));
        a.found(Ok(Found::Other("ZFS does not work".into())));
        assert!(shown(&a).contains("Nothing was changed."));
        a.found(Ok(samples::begun()));
        assert!(shown(&a).contains("No drive is erased."));
        a.on_key(key(KeyCode::Enter));
        assert_eq!(typed(&mut a, "pw"), Some(Act::Run(Step::Pool, Some(Pw("pw".into())))));
        a.on_key(key(KeyCode::F(1)));
        a.help = Help::Open;
        assert!(shown(&a).contains("Setting up a server"));
    }

    #[test]
    fn a_moved_pool_is_looked_into_first_and_opened_with_one_more_enter() {
        let mut a = new();
        a.found(Ok(Found::Moved(vec!["vault".into()], samples::drives())));
        assert!(shown(&a).contains("the pool vault"));
        a.on_key(key(KeyCode::Enter));
        assert_eq!(typed(&mut a, "pw"), Some(Act::Inside(Some(Pw("pw".into())))));
        assert!(a.on_key(key(KeyCode::Enter)).is_none() && shown(&a).contains("Looking what is in it"));
        a.seen(Err(Error::with(ErrorKind::Refused, "sudo did not take the password")));
        assert!(a.asking.is_some() && a.known.is_none());
        typed(&mut a, "right");
        a.seen(moved::Moved::parse(&samples::MOVED.replace("SCHEMA", "18")));
        let s = shown(&a);
        for want in ["Pool  6 drives · healthy", "Last ran on  vault2", "vault2 must not use these drives again"] {
            assert!(row_has(&s, want), "{want}\n{s}");
        }
        let run = a.on_key(key(KeyCode::Enter));
        assert_eq!(run, Some(Act::Run(Step::Open, Some(Pw("right".into())))));
        assert!(shown(&a).contains("The pool is opened here"));
    }

    #[test]
    fn a_moved_pool_can_be_left_alone_and_one_of_a_newer_magvault_is_not_opened() {
        let mut a = new();
        a.found(Ok(Found::Moved(vec!["vault".into()], samples::drives())));
        a.seen(moved::Moved::parse(&samples::MOVED.replace("SCHEMA", "999")));
        assert!(shown(&a).contains("made by a newer Magvault"));
        assert_eq!(a.on_key(key(KeyCode::Enter)), None);
        a.on_key(ch('n'));
        assert_eq!((&a.panel, a.way), (&Panel::New, Way::New));
        assert_eq!(a.plan.moved, None);
    }

    #[test]
    fn an_older_server_goes_on_with_one_enter_and_has_its_own_steps() {
        let mut a = new();
        a.found(Ok(Found::Older));
        let s = shown(&a);
        assert!(s.contains("made by an older version") && s.contains("No mag is changed"), "{s}");
        a.on_key(key(KeyCode::Enter));
        assert_eq!(typed(&mut a, "pw"), Some(Act::Run(Step::Look, Some(Pw("pw".into())))));
        a.told(Step::Look, State::Failed("the mags folder, /data/mags, is not on ZFS; nothing was changed".into()));
        assert!(shown(&a).contains("is not on ZFS"));
        Way::Older.steps().iter().for_each(|s| a.told(*s, State::Done(String::new())));
        let s = shown(&a);
        assert!(s.contains("Magvault is ready.") && !s.contains("first two zmags"), "{s}");
    }
}
