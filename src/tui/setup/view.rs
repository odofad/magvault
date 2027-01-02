//! The setup's panels: boxes of one width in the middle of the screen, at any size.

use super::{App, Help, Panel, OWN_LOGIN};
use crate::setup::plan::{number, Choice};
use crate::setup::steps::{State, Way, REMOTE_LOGIN};
use crate::setup::Runs;
use crate::shared::in_the_way::KEPT;
use crate::tui::widgets::{
    self, accent, bad, bold, centered, dim, good, header, help_popup, look_mark, needs_look, needs_look_rows,
    next_keys, pane, popup_frame, sel, show_keys, wrap,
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
    let what = match app.way {
        Way::Older => "Update this server",
        Way::Unled => "This server",
        Way::New | Way::Moved => "Set up this server",
    };
    header(f, top, what, &app.user, &at);
    let (title, lines) = match &app.panel {
        Panel::New => ("A new Magvault", new(app)),
        Panel::TooFew => ("Magvault needs drives", too_few(app)),
        Panel::Begun => ("A setup that was begun", begun()),
        Panel::Moved => ("A Magvault was found on the drives", moved(app)),
        Panel::Older => ("An older Magvault", older(app)),
        Panel::Unled => ("This server has no administrator", unled(app)),
        Panel::InTheWay(lines) => ("Magvault cannot be set up here yet", in_the_way(app, lines)),
        Panel::Archive(lines) => ("A Magvault was found here", archive(lines)),
        Panel::Other(why) => ("Magvault cannot be set up here", other(why)),
        Panel::Steps if app.way == Way::Older => ("Bringing Magvault up to date", steps(app)),
        Panel::Steps if app.way == Way::Moved => ("Making this server its new home", steps(app)),
        Panel::Steps if app.way == Way::Unled => ("The administrator of this server", steps(app)),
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

/// Each line under the last, with a mark; what lies there is somebody's.
fn listed(lines: &[String]) -> Vec<Line<'static>> {
    lines.iter().flat_map(|w| needs_look_rows(format!("  {w}"), TEXT)).chain([Line::raw("")]).collect()
}

fn in_the_way(app: &App, lines: &[String]) -> Vec<Line<'static>> {
    let mut l = listed(lines);
    if !lines.iter().any(|w| w.starts_with(KEPT)) {
        l.extend(text("When that is put right, press r."));
        return l;
    }
    l.extend(text("Magvault does not write over it, move it or delete it."));
    l.push(Line::raw(""));
    // What nobody looked into is never called something to take away.
    if !app.is_unseen() {
        l.extend(text("If it is not needed here, take it away from that place, then press r."));
        return l;
    }
    l.extend(text("Find out what it is before anything else."));
    l.push(Line::raw(""));
    l.extend(text(match app.looking {
        true => "Looking what is in it…",
        false => "Enter and your password look inside. Nothing is changed by looking.",
    }));
    l
}

fn archive(lines: &[String]) -> Vec<Line<'static>> {
    let mut l = text("Footage that Magvault took in is on this computer, where a new Magvault keeps its archive:");
    l.push(Line::raw(""));
    l.extend(listed(lines));
    l.extend(text(
        "Magvault cannot take it over by itself, because its settings are missing. Nothing on it has been changed.",
    ));
    l.push(Line::raw(""));
    l.extend(text("Keep it: it may be the only copy."));
    l.push(Line::raw(""));
    l.extend(text("For a new Magvault beside it, have it mounted at another place, then press r."));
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

fn older(app: &App) -> Vec<Line<'static>> {
    let mut l = text("This server's Magvault was made by an older version. Magvault will copy the database, bring it up to date, and change the few settings that the new version needs.");
    l.push(Line::raw(""));
    l.extend(text("The settings move to the place a new server keeps them. No mag moves. Clients wait a minute meanwhile, and go on by themselves."));
    l.push(Line::raw(""));
    l.extend(text(REMOTE_LOGIN));
    l.push(Line::raw(""));
    l.extend(who(app));
    l
}

fn unled(app: &App) -> Vec<Line<'static>> {
    let mut l = text("This server has no administrator yet, so nobody can let people in.");
    l.push(Line::raw(""));
    l.extend(who(app));
    l
}

/// Who will run the server, or the question.
fn who(app: &App) -> Vec<Line<'static>> {
    let mut l = match &app.runs {
        Runs::You => text(&format!("You will be this server's administrator: {}.", app.user)),
        Runs::Somebody(who) => text(&format!("The administrator is {who}.")),
        Runs::OneOf(all) => match all.as_slice() {
            [] => return needs_look_rows(format!("  {OWN_LOGIN}"), TEXT),
            [one] => text(&format!("The administrator will be {one}, who administers this computer.")),
            _ => {
                let mut l = text("Who runs this server?");
                l.extend(all.iter().enumerate().map(|(i, w)| Line::raw(format!("  {}{w}", sel(i == app.sel)))));
                l
            }
        },
    };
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
        (true, _) => ready(app),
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

/// Ready only when another computer can be let in; what is in the way stands under its step.
fn ready(app: &App) -> Vec<Line<'static>> {
    let shut = app.steps.iter().any(|(_, s)| matches!(s, State::NotYet(_)));
    let opens = "Enter opens the dashboard.";
    let mut l = match shut {
        true => {
            let mut l = needs_look_rows("  Magvault runs. No other computer can be let in yet: see above.", TEXT);
            l.extend(text(opens));
            l
        }
        false => vec![Line::from(vec![Span::styled("  Magvault is ready.", good()), Span::raw(format!("  {opens}"))])],
    };
    if app.way != Way::New {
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
        Panel::InTheWay(_) if app.looking => (vec!["● working"], "Esc leave"),
        Panel::InTheWay(_) if app.is_unseen() => {
            (vec!["Enter look inside", "r look again"], "Esc leave, nothing changed")
        }
        Panel::InTheWay(_) | Panel::Archive(_) => (vec!["r look again"], "Esc leave, nothing changed"),
        Panel::TooFew | Panel::Other(_) => (vec!["r look again"], "Esc leave"),
        Panel::Moved if app.looking => (vec!["● working"], "Esc leave"),
        Panel::Moved if app.moved.as_ref().is_some_and(|m| m.refusal().is_some()) => {
            (vec!["n a new one instead", "r look again"], "Esc leave, nothing changed")
        }
        Panel::Moved if app.moved.is_some() => {
            (vec!["Enter use this Magvault here", "n a new one instead"], "Esc leave, nothing changed")
        }
        Panel::Moved => (vec!["Enter look inside", "n a new one instead"], "Esc leave, nothing changed"),
        Panel::Older | Panel::Unled if app.runs == Runs::OneOf(Vec::new()) => (Vec::new(), "Esc leave"),
        Panel::Older | Panel::Unled if app.people().len() > 1 => (vec!["↑↓ move", "Enter take this one"], "Esc leave"),
        Panel::Begun | Panel::Older | Panel::Unled => (vec!["Enter go on"], "Esc leave"),
        Panel::Steps => steps(),
    };
    next_keys(&now, leave)
}

fn ask(f: &mut Frame, area: Rect, app: &App) {
    let Some(pw) = &app.asking else { return };
    let what = match app.way {
        _ if matches!(app.panel, Panel::InTheWay(_)) => "Looking inside is for an administrator",
        Way::Older => "The update changes this computer",
        Way::Unled => "Naming an administrator changes this computer",
        Way::Moved => "Opening the drives is for an administrator",
        Way::New => "Setting up changes this computer",
    };
    // Not the password of whoever will run the server.
    let whose = match app.runs {
        Runs::You => app.user.clone(),
        _ => format!("the account you are logged in as: {}", app.user),
    };
    let why = format!("{what}, so it needs the password of {whose}.");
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
    use crate::shared::in_the_way::{KEPT, MAYBE_FOOTAGE};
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
    fn what_is_in_the_way_is_said_in_place_of_the_drives_and_an_archive_is_no_obstacle() {
        let mut a = new();
        let line = format!("{KEPT}/srv/magvault: a drive is mounted there, and it holds files (1.2 TB).");
        a.found(Ok(Found::InTheWay(vec![line.clone()])));
        let s = shown(&a);
        for want in ["cannot be set up here yet", &line, "does not write over it", "take it away from that place"] {
            assert!(s.contains(want), "{want}\n{s}");
        }
        assert!(!s.contains("erase") && !s.contains("TB  ZL2A"), "no drives and no words: {s}");
        assert_eq!(a.on_key(key(KeyCode::Enter)), None);
        assert_eq!((a.on_key(ch('r')), a.asking.is_none()), (Some(Act::Look), true));
        let unseen = format!("{KEPT}/srv/exports: a folder that Magvault cannot look into: {MAYBE_FOOTAGE}.");
        a.found(Ok(Found::InTheWay(vec![line.clone(), unseen])));
        let s = shown(&a);
        assert!(s.contains("Find out what it is before anything else.") && !s.contains("take it away"), "{s}");
        a.found(Ok(Found::Archive(vec![line])));
        let s = shown(&a);
        assert!(s.contains("A Magvault was found here") && s.contains("Keep it") && !s.contains("take it away"), "{s}");
        assert!(s.contains("its settings are missing") && s.contains("Nothing on it has"), "{s}");
        assert_eq!(a.on_key(key(KeyCode::Esc)), Some(Act::Leave));
    }

    #[test]
    fn what_only_root_can_look_into_is_looked_into_with_the_password() {
        let mut a = new();
        let unseen = format!("{KEPT}/srv/exports: a folder that Magvault cannot look into: {MAYBE_FOOTAGE}.");
        a.found(Ok(Found::InTheWay(vec![unseen])));
        assert!(shown(&a).contains("Enter and your password look inside. Nothing is changed by looking."));
        assert_eq!(a.on_key(key(KeyCode::Enter)), None);
        let head = shown(&a);
        let head = head.lines().find(|l| l.contains("MAGVAULT")).unwrap();
        assert!(head.contains("Set up this server") && !head.contains("Looking inside"), "{head}");
        assert!(shown(&a).contains("Looking inside is for an administrator"));
        assert_eq!(typed(&mut a, "no"), Some(Act::Looks(At::Places, Some(Pw("no".into())))));
        assert_eq!(a.on_key(key(KeyCode::Enter)), None, "one look at a time");
        a.within(Err(Error::with(ErrorKind::Refused, "wrong password")));
        assert!(a.asking.is_some() && a.known.is_none());
        assert_eq!(typed(&mut a, "pw"), Some(Act::Looks(At::Places, Some(Pw("pw".into())))));
        a.within(Err(Error::with(ErrorKind::Refused, crate::fieldset::MAY_NOT)));
        assert!(a.asking.is_none() && shown(&a).contains("may not administer this computer"), "another try is no use");
        assert_eq!(a.on_key(key(KeyCode::Enter)), None);
        assert_eq!(typed(&mut a, "pw"), Some(Act::Looks(At::Places, Some(Pw("pw".into())))));
        a.within(Ok(Found::InTheWay(vec![format!("{KEPT}/srv/exports: a folder that is not empty (3 GB).")])));
        let s = shown(&a);
        assert!(s.contains("take it away") && !s.contains("look inside"), "{s}");
        assert_eq!(a.on_key(key(KeyCode::Enter)), None);
    }

    #[test]
    fn what_came_in_the_way_after_the_first_screen_brings_the_same_panel() {
        use crate::shared::in_the_way::Early;
        let begin = || {
            let mut a = new();
            typed(&mut a, "erase 6 drives");
            typed(&mut a, "pw");
            a
        };
        let mut a = begin();
        let why = Early::InTheWay(vec!["The settings for logging in have a fault.".into()]);
        a.overtaken(why.clone(), Ok(Found::Drives(samples::drives())));
        let said = shown(&a);
        assert!(
            said.contains("cannot be set up here yet") && said.contains("settings for logging in"),
            "only root saw it: {said}"
        );
        assert!(!said.contains("take it away") && a.typed.text().is_empty());
        a.overtaken(why, Ok(Found::Archive(vec!["x".into()])));
        assert!(matches!(a.panel, Panel::Archive(_)), "what the screen can see itself says more");
        let mut a = begin();
        a.overtaken(Early::OtherDrives, Ok(Found::Drives(samples::drives())));
        let said = shown(&a);
        assert!(a.panel == Panel::New && said.contains("nothing was erased") && a.typed.text().is_empty(), "{said}");
    }

    #[test]
    fn a_moved_pool_is_looked_into_first_and_opened_with_one_more_enter() {
        let mut a = new();
        a.found(Ok(Found::Moved(vec!["vault".into()], samples::drives())));
        assert!(shown(&a).contains("the pool vault"));
        a.on_key(key(KeyCode::Enter));
        assert_eq!(typed(&mut a, "pw"), Some(Act::Looks(At::Pool, Some(Pw("pw".into())))));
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
        assert_eq!(a.on_key(ch('n')), Some(Act::Beside));
        a.found(Ok(crate::setup::of_empty(samples::drives())));
        assert_eq!((&a.panel, a.way), (&Panel::New, Way::New));
        assert_eq!(a.plan.moved, None);
    }

    #[test]
    fn an_older_server_goes_on_with_one_enter_and_has_its_own_steps() {
        let mut a = new();
        a.found(Ok(Found::Older));
        let s = shown(&a);
        for want in [
            "made by an older version",
            "No mag moves",
            "settings for remote login get one more file",
            "You will be this server's administrator: anna.",
        ] {
            assert!(s.contains(want), "{want}\n{s}");
        }
        a.on_key(key(KeyCode::Enter));
        assert_eq!(typed(&mut a, "pw"), Some(Act::Run(Step::Look, Some(Pw("pw".into())))));
        a.told(Step::Look, State::Failed("the mags folder, /data/mags, is not on ZFS; nothing was changed".into()));
        assert!(shown(&a).contains("is not on ZFS"));
        Way::Older.steps().iter().for_each(|s| a.told(*s, State::Done(String::new())));
        let s = shown(&a);
        assert!(s.contains("Magvault is ready.") && !s.contains("first two zmags"), "{s}");
        a.told(Step::Ready, State::NotYet("/data is closed, so who is let in cannot reach /data/proxies".into()));
        let s = shown(&a);
        assert!(!s.contains("is ready") && s.contains("No other computer can be let in yet"), "{s}");
        assert!(s.contains("not yet") && s.contains("/data is closed"), "{s}");
    }

    #[test]
    fn the_archives_account_names_a_person_who_will_run_the_server() {
        let people = |who: &[&str]| Runs::OneOf(who.iter().map(|w| w.to_string()).collect());
        let of = |runs: Runs| {
            let mut a = App::new("magvault", By::Password);
            a.found(Ok(Found::Unled));
            a.runs = runs;
            a
        };
        let mut a = of(people(&["anna", "ben"]));
        let s = shown(&a);
        assert!(s.contains("Who runs this server?") && row_has(&s, "▶ anna"), "{s}");
        a.on_key(key(KeyCode::Down));
        a.on_key(key(KeyCode::Enter));
        assert_eq!(typed(&mut a, "pw"), Some(Act::Run(Step::Admin, Some(Pw("pw".into())))));
        assert_eq!(a.plan.admin.as_deref(), Some("ben"));

        let mut a = of(people(&["anna"]));
        assert!(shown(&a).contains("The administrator will be anna, who administers this computer."));
        a.on_key(key(KeyCode::Enter));
        assert!(a.asking.is_some() && a.plan.admin.as_deref() == Some("anna"));
        // The popup breaks its lines.
        let popup = shown(&a).replace(['│', '\n'], " ").split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(popup.contains("logged in as") && popup.contains("magvault."), "{popup}");
        typed(&mut a, "pw");
        let why = Error::with(ErrorKind::Refused, crate::fieldset::MAY_NOT);
        a.stopped(&crate::setup::steps::Stopped { at: Step::Admin, why });
        assert!(a.asking.is_none() && shown(&a).contains("Open Magvault from your own login"), "it is not asked again");

        let mut a = of(people(&[]));
        assert!(shown(&a).contains("Open Magvault from your own login"));
        assert_eq!(a.on_key(key(KeyCode::Enter)), None);
        assert!(a.asking.is_none(), "nothing begins");
        assert_eq!(a.on_key(key(KeyCode::Esc)), Some(Act::Leave));
    }
}
