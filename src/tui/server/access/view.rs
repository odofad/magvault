//! Drawing the Access screen (docs/mockups/access.md): who has access on the left; on the
//! right the selected one, or the step at hand. A code and its words take the whole screen,
//! as they are read out to somebody.

use super::letting::{Letting, Stage};
use super::{computers, AccessScreen, Field, Flow, Form, Own, Row};
use crate::access::{Kind, User};
use crate::keys::Key;
use crate::tui::input::{text_box, Focus};
use crate::tui::password;
use crate::tui::question;
use crate::tui::server::clientkeys;
use crate::tui::server::view::{footer, header};
use crate::tui::server::App;
use crate::tui::widgets::{
    accent, bold, cut, dim, good, key_words, needs_look, needs_look_rows, pane, sel, show_keys, wrap,
};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::text::Line;
use ratatui::widgets::Paragraph;
use ratatui::Frame;

/// The list's width while a generated private key is shown, whose lines must stay whole.
const STRIP: u16 = 24;

/// The screen with its header, keys line and footer.
pub(in crate::tui::server) fn screen(f: &mut Frame, [head, body, keys, foot]: [Rect; 4], app: &App) {
    header(f, head, "Access", app);
    if let Flow::Letting(l) = &app.access.flow {
        let lines = letting(l, usize::from(body.width.saturating_sub(2)));
        f.render_widget(Paragraph::new(lines).block(pane(&format!("Let in · {}", l.who.name), true)), body);
    } else {
        draw(f, body, app);
    }
    show_keys(f, keys, keys_line(app));
    footer(f, foot, app);
}

fn draw(f: &mut Frame, area: Rect, app: &App) {
    let program = !matches!(app.clientkeys.flow, clientkeys::Flow::List);
    let right = if area.width >= 150 { 60 } else { 50 };
    let split = match app.clientkeys.flow {
        clientkeys::Flow::Shown => [Constraint::Length(STRIP), Constraint::Fill(1)],
        _ => [Constraint::Fill(1), Constraint::Length(right)],
    };
    let [left, right] = Layout::horizontal(split).areas(area);
    let list_focus = !program && matches!(app.access.flow, Flow::List | Flow::Sure(_)) && app.access.computer.is_none();
    let lines = list(app, usize::from(left.width.saturating_sub(2)), usize::from(left.height.saturating_sub(2)));
    f.render_widget(Paragraph::new(lines).block(pane("Access", list_focus)), left);
    let w = usize::from(right.width.saturating_sub(2));
    let (title, lines) = if program { clientkeys::view::right_pane(&app.clientkeys, w) } else { side(app, w) };
    f.render_widget(Paragraph::new(lines).block(pane(&title, !list_focus)), right);
}

/// The keys line under the screen, for where it is.
fn keys_line(app: &App) -> &'static str {
    if !matches!(app.clientkeys.flow, clientkeys::Flow::List) {
        return clientkeys::view::keys_line(&app.clientkeys);
    }
    match &app.access.flow {
        Flow::List if app.access.computer.is_some() => {
            " ↑↓ move · x take away (asks) · Tab list · F1 all keys · Esc back"
        }
        Flow::List => {
            " n let in · c computer · e change · p password · x take away (asks) · F1 all keys · Esc dashboard"
        }
        Flow::Choose(_) => " ↑↓ move · Enter go on · Esc back",
        Flow::Form(form) if form.of.is_some() => " ↑↓ move · Space tick · Enter change · Esc cancel",
        Flow::Form(form) if form.kind == Kind::Person => " Tab field · Space tick · Enter make the code · Esc cancel",
        Flow::Form(_) => " Enter make the code · Esc cancel",
        Flow::Sure(_) | Flow::SureOne(..) => " Enter take it away · Esc cancel",
        Flow::Own(_) => " Enter go on · Esc cancel",
        Flow::Password(..) => " Enter run · Esc cancel",
        Flow::Letting(l) => match &l.stage {
            Stage::Readying | Stage::Waiting { .. } => " Esc back (the code stops working)",
            Stage::Came { .. } => " Enter they are the same: let it in · Esc they are not: refuse it",
            Stage::LettingIn { .. } => "",
            Stage::In { .. } | Stage::Over(_) => " Enter done",
        },
    }
}

/// F1 on the Access screen: (title, lines, width).
pub fn help() -> (String, Vec<Line<'static>>, u16) {
    let lines = [
        "",
        "  Everybody who works with this server has access as themselves, on all their",
        "  computers. Everybody may dump cards and log. A producer manages projects too,",
        "  an administrator runs this server.",
        "",
        "  n  let somebody in: a person, a computer that several people use, or a program",
        "     that only reads, here or on another machine",
        "  c  another computer for the selected person",
        "  e  change what the selected person may do, or what a program may read",
        "  p  the password of the selected administrator, which they type themselves: to run",
        "     this server they need one, nobody else does",
        "  x  take access away (asks first): none of their computers can log in any more,",
        "     and what they run on the server ends. Their logging and notes stay.",
        "",
        "  Tab goes to their computers: x there takes away only the one under the cursor, as",
        "  when it is lost. The others go on working.",
        "",
        "  A computer is let in with a code. It works once, for 15 minutes, and only while",
        "  the code is on this screen. When the computer has come, both screens show the",
        "  same three words. If they are not the same, somebody else had the code: Esc.",
        "",
        "  A program gets a key instead of a code: tick what it may read. When the key is",
        "  made here, its private half is shown once; hand it over with w or u.",
        "",
        "  A computer under \"Joined the old way\" has no person yet. n lets it in again with a",
        "  code; until then it goes on working.",
        "",
    ];
    ("Help · Access".into(), lines.iter().map(|s| Line::raw(s.to_string())).collect(), 88)
}

/// The width of the names in the list.
const NAMES: usize = 24;

fn list(app: &App, w: usize, room: usize) -> Vec<Line<'static>> {
    let s = &app.access;
    let keys = &app.clientkeys.list;
    let mut l = vec![Line::raw("")];
    let rows = app.access_rows();
    let mut at = 0;
    let mut before = "";
    for (i, row) in rows.iter().enumerate() {
        let (group, name, what) = of(row, keys);
        if group != before {
            if i > 0 {
                l.push(Line::raw(""));
            }
            l.push(Line::styled(cut(&format!("   {group}"), w), dim()));
            before = group;
        }
        if i == s.sel {
            at = l.len();
        }
        let line = format!(" {}{:<NAMES$}  {what}", sel(i == s.sel), cut(&name, NAMES));
        let line = Line::raw(cut(&line, w));
        l.push(if i == s.sel { line.style(crate::tui::widgets::chosen()) } else { line });
    }
    if rows.is_empty() && s.error.is_none() {
        l.push(Line::raw("   Nobody has access yet."));
        l.push(key_words("   n lets the first one in"));
    }
    let foot = under(app, w);
    let shown = room.saturating_sub(foot.len()).max(1);
    // A long list goes along with the selected row.
    let skip = (at + 2).saturating_sub(shown).min(l.len().saturating_sub(shown));
    let mut l: Vec<_> = l.into_iter().skip(skip).take(shown).collect();
    l.resize(shown, Line::raw(""));
    l.extend(foot);
    l
}

/// Under the list: what is wrong, what happened last, and how many there are.
fn under(app: &App, w: usize) -> Vec<Line<'static>> {
    let mut l = vec![Line::raw("")];
    for p in crate::readers::problems(&app.clientkeys.readers, "s sets it right") {
        l.extend(needs_look_rows(format!(" {p}"), w));
    }
    for e in app.access.error.iter().chain(&app.clientkeys.error) {
        l.extend(needs_look_rows(format!(" {e}"), w));
    }
    if let Some(n) = app.clientkeys.note.as_ref().or(app.access.note.as_ref()) {
        l.extend(n.rows(1, w));
    }
    let n = app.access.users.iter().filter(|u| !u.gone).count();
    let old = app.clientkeys.list.iter().filter(|k| k.reads.is_none() && k.account.is_none()).count();
    let old = if old == 0 {
        String::new()
    } else {
        format!(" · {} joined the old way", crate::util::count(old, "computer"))
    };
    l.push(Line::styled(cut(&format!(" {n} with access{old}"), w), dim()));
    l
}

/// A row's group, its name, and what it may do.
fn of(row: &Row<'_>, keys: &[Key]) -> (&'static str, String, String) {
    match row {
        Row::User(u) => {
            let group = if u.kind == Kind::Person { "People" } else { "Shared computers" };
            let n = computers(u, keys).len();
            (group, u.name.clone(), format!("{:<15}{}", flags(u), crate::util::count(n, "computer")))
        }
        Row::Old(k) => ("Joined the old way", k.label.clone(), String::new()),
        Row::Here(r) => {
            let reads = if r.people { "archive, names of people" } else { "archive" };
            ("Programs that read", r.account.clone(), format!("{reads} · on this server"))
        }
        Row::Program(k) => {
            let reads = k.reads.as_ref().map(|r| r.short()).unwrap_or_default();
            ("Programs that read", k.label.clone(), reads)
        }
    }
}

fn flags(u: &User) -> &'static str {
    match (u.admin, u.producer) {
        (true, true) => "admin producer",
        (true, false) => "admin",
        (false, true) => "producer",
        (false, false) => "",
    }
}

/// The right pane: its title and lines.
fn side(app: &App, w: usize) -> (String, Vec<Line<'static>>) {
    let s: &AccessScreen = &app.access;
    match &s.flow {
        Flow::Choose(at) => ("Let in".into(), choices(*at, w)),
        Flow::Form(form) => form_lines(form, w),
        Flow::Sure(u) => (u.name.clone(), sure(u, &computers(u, &app.clientkeys.list), w)),
        Flow::SureOne(u, label) => {
            let others: Vec<String> = app.computers_here().into_iter().filter(|c| c != label).collect();
            let only = app.only_computer(u);
            (u.name.clone(), sure_one(u, label, if only { None } else { Some(&others) }, w))
        }
        Flow::Own(own) => ("Their own password".into(), own_lines(own, w)),
        Flow::Password(wanted, pw) => {
            let mut l = vec![Line::raw("")];
            let rows = password::lines(&wanted.what(), pw);
            l.extend(rows.iter().flat_map(|r| crate::tui::widgets::wrap_line(r, w.saturating_sub(1))));
            ("Password".into(), l)
        }
        // A code has the screen for itself.
        Flow::List | Flow::Letting(_) => match app.access_rows().get(s.sel) {
            Some(row) => selected(row, &app.clientkeys.list, s.computer, w),
            None => (String::new(), Vec::new()),
        },
    }
}

/// Who comes? One of [`super::COMES`].
fn choices(at: usize, w: usize) -> Vec<Line<'static>> {
    let mut l = vec![Line::raw(""), Line::raw("  Who comes?"), Line::raw("")];
    for (i, (_, who, more)) in super::COMES.iter().enumerate() {
        l.push(Line::raw(cut(&format!("  {}{who}", sel(i == at)), w)));
        l.push(Line::styled(cut(&format!("    {more}"), w), dim()));
        l.push(Line::raw(""));
    }
    l
}

fn selected(row: &Row<'_>, keys: &[Key], on: Option<usize>, w: usize) -> (String, Vec<Line<'static>>) {
    let u = match row {
        Row::User(u) => u,
        Row::Here(r) => {
            let mut l = vec![Line::raw(""), Line::styled(format!(" {}", r.account), bold()), Line::raw("")];
            let about = crate::tui::server::readers::about(r);
            l.extend(about.iter().flat_map(|t| crate::tui::widgets::wrap_line(t, w.saturating_sub(1))));
            l.push(Line::raw(""));
            l.push(key_words(" e  change what it may do"));
            l.push(key_words(" x  take its access away"));
            return (r.account.clone(), l);
        }
        Row::Old(k) | Row::Program(k) => {
            return (k.label.clone(), clientkeys::view::selected(k, w));
        }
    };
    let mut l = vec![Line::raw(""), Line::styled(format!(" {}", cut(&u.name, w.saturating_sub(2))), bold())];
    l.push(Line::raw(""));
    let mut head = " May          ";
    for (on, what) in
        [(true, "dump cards and log"), (u.producer, "manage projects (producer)"), (u.admin, "run this server (admin)")]
    {
        if on {
            l.push(Line::raw(format!("{head}{what}")));
            head = "              ";
        }
    }
    l.push(Line::raw(""));
    let theirs = computers(u, keys);
    let none = ["none yet"];
    for (i, c) in if theirs.is_empty() { none.iter() } else { theirs.iter() }.enumerate() {
        let head = if i == 0 { " Computers  " } else { "            " };
        l.push(Line::raw(cut(&format!("{head}{}{c}", sel(on == Some(i))), w)));
    }
    l.push(Line::raw(""));
    let since =
        crate::time::parse_date(&u.since).map_or_else(|| u.since.clone(), |(y, m, d)| crate::time::date_text(y, m, d));
    l.push(Line::raw(format!(" Since        {since}")));
    l.push(Line::raw(format!(" Account      {}", u.account)));
    l.push(Line::raw(""));
    if let Some(c) = on.and_then(|at| theirs.get(at)) {
        l.push(key_words(&format!(" x  take {c} away, as when it is lost")));
        l.push(key_words(" Tab  back to the list"));
        return (u.name.clone(), l);
    }
    l.push(key_words(" c  another computer"));
    if u.kind == Kind::Person {
        l.push(key_words(" e  change what they may do"));
    }
    if u.admin {
        l.push(key_words(" p  their password, to run this server"));
    }
    let whose = if u.kind == Kind::Person { ["their", "Their"] } else { ["its", "Its"] };
    if !theirs.is_empty() {
        l.push(key_words(" Tab  one computer: x takes only that away"));
    }
    l.push(key_words(&format!(" x  take {} access away", whose[0])));
    l.push(Line::styled(format!("   {} logging and notes stay.", whose[1]), dim()));
    (u.name.clone(), l)
}

/// The new administrator sits at the keyboard for this.
fn own_lines(own: &Own, w: usize) -> Vec<Line<'static>> {
    let mut l = vec![Line::raw("")];
    let say = format!(
        "{} types a password here, for running this server: {} letters or more. Nobody else needs to know it.",
        own.of.name,
        crate::shared::access_rules::PASSWORD_MIN
    );
    l.extend(wrap(&say, w.saturating_sub(2)).into_iter().map(|t| Line::raw(format!(" {t}"))));
    l.push(Line::raw(""));
    let first = if own.again.is_some() { own.first.dots().replace('▏', "") } else { own.first.dots() };
    l.push(Line::raw(cut(&format!(" New password    {first}"), w)));
    if let Some(again) = &own.again {
        l.push(Line::raw(cut(&format!(" The same again  {}", again.dots()), w)));
    }
    l.push(Line::raw(""));
    if let Some(why) = &own.wrong {
        l.extend(needs_look_rows(format!(" {why}"), w));
        l.push(Line::raw(""));
    }
    l.push(key_words("  Enter  Go on    Esc  Cancel"));
    l
}

fn sure(u: &User, computers: &[&str], w: usize) -> Vec<Line<'static>> {
    let its = if u.kind == Kind::Shared { "its" } else { "their" };
    let mut l = vec![Line::raw(""), Line::styled(format!(" Take {its} access away?"), bold()), Line::raw("")];
    let who = if u.kind == Kind::Shared { "It cannot log in any more.".to_string() } else { gone_text(computers) };
    for t in [who.as_str(), "What still runs on the server is ended.", "All logging and notes stay."] {
        l.extend(wrap(t, w.saturating_sub(2)).into_iter().map(|t| Line::raw(format!(" {t}"))));
    }
    l.push(Line::raw(""));
    l.push(question::keys("take it away", "cancel"));
    l
}

/// One of their computers; `others`: the ones that stay, `None` when it is all they have.
fn sure_one(u: &User, label: &str, others: Option<&[String]>, w: usize) -> Vec<Line<'static>> {
    let mut l = vec![Line::raw("")];
    let ask = format!("Take {label} of {} away?", u.name);
    l.extend(wrap(&ask, w.saturating_sub(2)).into_iter().map(|t| Line::styled(format!(" {t}"), bold())));
    l.push(Line::raw(""));
    let (keeps, runs) = match others {
        None => (
            "It is their only computer, so this takes their access away.".to_string(),
            "What still runs on the server is ended.",
        ),
        Some([]) => ("You keep your access.".to_string(), "What it still runs on the server is ended."),
        Some(o) => (
            format!("They keep {}.", o.join(", ")),
            "What still runs on the server is ended; the ones they keep connect again by themselves.",
        ),
    };
    for t in [keeps.as_str(), runs, "All logging and notes stay."] {
        l.extend(wrap(t, w.saturating_sub(2)).into_iter().map(|t| Line::raw(format!(" {t}"))));
    }
    l.push(Line::raw(""));
    l.push(question::keys("take it away", "cancel"));
    l
}

fn gone_text(computers: &[&str]) -> String {
    match computers {
        [] => "They cannot log in without a new code.".into(),
        l => format!("None of their computers can log in any more: {}.", l.join(", ")),
    }
}

fn form_lines(form: &Form, w: usize) -> (String, Vec<Line<'static>>) {
    let mut l = vec![Line::raw("")];
    let on = |at: Field| if form.at == at { Focus::On } else { Focus::Off };
    if form.of.is_none() {
        let (what, hint) = match form.kind {
            Kind::Person => (" Name", "Sipho Ncube"),
            Kind::Shared => (" What is it called?", "Field cart"),
        };
        l.push(Line::raw(what));
        let room = w.saturating_sub(6);
        let text = if form.at == Field::Name { form.name.with_cursor(room) } else { cut(form.name.text(), room) };
        l.extend(text_box(&text, hint, w, on(Field::Name)));
        l.push(Line::raw(""));
    }
    if form.kind == Kind::Person {
        l.push(Line::raw(if form.of.is_some() { " May" } else { " May also" }));
        for (at, ticked, what) in [
            (Field::Producer, form.producer, "manage projects (producer)"),
            (Field::Admin, form.admin, "run this server (admin)"),
        ] {
            let tick = if ticked { "[x]" } else { "[ ]" };
            l.push(Line::raw(format!(" {}{tick} {what}", sel(form.at == at))));
        }
        l.push(Line::raw(""));
        l.push(Line::styled(" Everyone may dump cards and log.", dim()));
    } else {
        l.push(Line::styled(" It dumps cards and logs, and no more.", dim()));
    }
    l.push(Line::raw(""));
    let (title, enter) = match (&form.of, form.kind) {
        (Some(u), _) => (u.name.clone(), "  Enter  Change    Esc  Cancel"),
        (None, Kind::Person) => ("A person".into(), "  Enter  Make the code    Esc  Cancel"),
        (None, Kind::Shared) => ("A shared computer".into(), "  Enter  Make the code    Esc  Cancel"),
    };
    l.push(key_words(enter));
    (title, l)
}

/// A code, and the computer that comes with it.
fn letting(l: &Letting, w: usize) -> Vec<Line<'static>> {
    let mut out = vec![Line::raw("")];
    let name = &l.who.name;
    let say = |out: &mut Vec<Line<'static>>, t: &str| {
        out.extend(wrap(t, w.saturating_sub(4)).into_iter().map(|t| Line::raw(format!("  {t}"))));
    };
    match &l.stage {
        Stage::Readying => say(&mut out, "Making the code …"),
        Stage::Waiting { code, until } => {
            say(&mut out, "On the new computer, open Magvault and type these two lines:");
            out.push(Line::raw(""));
            let (server, address) = crate::util::reached_at();
            out.push(Line::styled(format!("      Server    {server}"), bold()));
            let other = address.map(|ip| format!("                if that is not found: {ip}")).unwrap_or_default();
            out.push(Line::styled(other, dim()));
            out.push(Line::styled(format!("      Code      {code}"), bold()));
            out.push(Line::raw(""));
            let left = until.saturating_duration_since(std::time::Instant::now()).as_secs();
            say(&mut out, &format!("The code works once, for {} more minutes.", left.div_ceil(60)));
            out.push(Line::raw(""));
            out.push(Line::styled(format!("  ●  Waiting for the computer of {name} …"), accent()));
            out.push(Line::raw(""));
            say(
                &mut out,
                "When it comes, this screen shows its name and three words. The other screen shows the same three.",
            );
        }
        Stage::Came { guest, before, .. } => {
            out.push(Line::styled(format!("  ✓  {} has come.", guest.computer), good()));
            out.push(Line::raw(""));
            out.push(Line::styled(format!("      {}", guest.words), bold()));
            out.push(Line::raw(""));
            say(&mut out, &format!("Does the screen of {name} show the same three words?"));
            if let Some(old) = before {
                say(&mut out, &format!("It joined the old way before, as {old}. That way in ends now."));
            }
            out.push(Line::raw(""));
            out.push(question::keys("yes, let it in", "refuse it"));
            out.push(Line::raw(""));
            out.push(needs_look("  Not the same: somebody else had the code. Esc refuses it."));
        }
        Stage::LettingIn { computer } => say(&mut out, &format!("Letting {computer} in …")),
        Stage::In { label } => {
            out.push(Line::styled(format!("  ✓  {label} is let in, for {name}."), good()));
            out.push(Line::raw(""));
            say(&mut out, "It is ready to work; there is nothing more to set up on it.");
            out.push(key_words("  Enter  Done"));
        }
        Stage::Over(why) => {
            out.extend(needs_look_rows(format!("  Nobody was let in: {why}"), w));
            out.push(key_words("  Enter  Done"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::access::person;

    #[test]
    fn a_row_says_what_somebody_may_do() {
        let u = User { admin: true, producer: true, ..person("mg_sipho", 40_001) };
        let (group, _, what) = of(&Row::User(&u), &[]);
        assert_eq!((group, what.as_str()), ("People", "admin producer 0 computers"));
        assert_eq!(flags(&User { admin: false, ..u.clone() }), "producer");
        assert_eq!(of(&Row::User(&User { kind: Kind::Shared, ..u }), &[]).0, "Shared computers");
    }

    #[test]
    fn the_question_names_the_computers_that_are_shut_out() {
        assert_eq!(gone_text(&["a", "b"]), "None of their computers can log in any more: a, b.");
        assert_eq!(gone_text(&[]), "They cannot log in without a new code.");
    }
}
