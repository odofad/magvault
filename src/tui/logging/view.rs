//! Drawing the Logging screen (docs/mockups/logging.md): the mags above the clips on the
//! left; the mag's facts, the clip's fields (`form`) and the player's line on the right; the
//! lists to pick from and the questions over them.

use super::form::{self, stars};
use super::picker::{Choice, From};
use super::rows::{Row, What};
use super::{import, photo, player, Ask, ClipRow, Logbook, Pane, Pick, Place, Typing};
use crate::cliplog::{Kind, Subject, TEXT_MAX};
use crate::mag::shown;
use crate::tui::input::{text_box, Focus};
use crate::tui::look;
use crate::tui::widgets::{dim, good, key_words, pane, popup_frame, sel};
use crate::util::{cut, number};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Padding, Paragraph};
use ratatui::Frame;

/// The rows a list shows at most.
const PICK_ROWS: usize = 8;

pub fn draw(f: &mut Frame, area: Rect, l: &Logbook) {
    let lists = if l.closer {
        photo::closer(f, area, l);
        area
    } else {
        panes(f, area, l)
    };
    if l.picker.is_some() {
        picker(f, lists, l);
    }
    import::draw(f, area, l);
    questions(f, area, l);
}

/// The panes; returns where the lists to pick from go.
fn panes(f: &mut Frame, area: Rect, l: &Logbook) -> Rect {
    let wide = area.width >= 150;
    let [left, right] =
        Layout::horizontal([Constraint::Length(if wide { 54 } else { 46 }), Constraint::Fill(1)]).areas(area);
    let [mags, clips] =
        Layout::vertical([Constraint::Length(if wide { 12 } else { 10 }), Constraint::Fill(1)]).areas(left);
    mags_pane(f, mags, l);
    clips_pane(f, clips, l);
    let facts = if l.kind() == Kind::Photo { 4 } else { 5 };
    let [facts, rest] = Layout::vertical([Constraint::Length(facts), Constraint::Fill(1)]).areas(right);
    mag_pane(f, facts, l);
    if l.kind() == Kind::Photo {
        photo::draw(f, rest, l);
        // Low, so most of the picture stays in sight.
        let height = rest.height.min(PICK_ROWS as u16 + 10);
        return Rect { y: rest.bottom() - height, height, ..rest };
    }
    let [clip, deck] = Layout::vertical([Constraint::Fill(1), Constraint::Length(player::height(l.place))]).areas(rest);
    form::draw(f, clip, l);
    player::draw(f, deck, l.place, &l.deck);
    clip
}

fn mags_pane(f: &mut Frame, area: Rect, l: &Logbook) {
    let w = area.width.saturating_sub(2) as usize;
    let mut lines = vec![Line::styled(format!("  {}  LOGGED ", shown::heads(w.saturating_sub(11))), dim())];
    if l.data.mags.is_empty() {
        lines.push(Line::styled("  No online mag with clips.", dim()));
    }
    if let Some(e) = &l.data.error {
        lines.push(Line::raw(cut(&format!("  {e}"), w)));
    }
    // Inside the border: the heading, the rows, the hint. The rows scroll with the selection.
    let room = area.height.saturating_sub(2) as usize;
    let rows = room.saturating_sub(2 + usize::from(l.import_line().is_some())).max(1);
    let start = l.msel.saturating_sub(rows - 1);
    for (i, m) in l.data.mags.iter().enumerate().skip(start).take(rows) {
        let (mark, style) = match (m.mag.complete, m.mag.edited) {
            (true, true) => (crate::tui::look::LOOK, Style::default()),
            (true, false) => ("✓", good()),
            (false, _) => (" ", Style::default()),
        };
        let count = format!("{}/{}{mark}", number(m.mag.logged), number(m.mag.clips));
        let pad = w.saturating_sub(11);
        let taken = if m.claim.is_some() { "●" } else { " " };
        let row = format!("{}{}{taken}{count:>8}", sel(i == l.msel), shown::columns(&m.name, pad));
        lines.push(Line::styled(row, style));
    }
    while lines.len() + 1 < room {
        lines.push(Line::raw(""));
    }
    let hint = match l.mag().map(|m| (&m.claim, m.mag.complete, m.mag.edited)) {
        Some((Some(c), ..)) => match l.is_mine(c) {
            Some(true) => "  ● being logged by you · u lets it go".to_string(),
            _ => format!("  ● being logged by {}", c.holder.name),
        },
        Some((None, true, true)) => "  ! edited after · c complete · v open again".to_string(),
        Some((None, true, false)) => "  Enter open · x note · v open again".to_string(),
        _ => "  Enter open · x note · c complete".to_string(),
    };
    let offered = l.import_line();
    if offered.is_some() && lines.len() + 1 >= room {
        lines.pop();
    }
    lines.extend(offered.map(|t| Line::styled(cut(&t, w), good())));
    lines.push(Line::styled(cut(&hint, w), dim()));
    f.render_widget(Paragraph::new(lines).block(pane("Mags", l.pane == Pane::Mags)), area);
}

/// One row of the list: the cursor, marked, logged or not, the name, stars, slow motion. A
/// burst has its best rating and how many of its photos have one.
fn list_row(r: &Row, l: &Logbook, on: Focus, w: usize) -> Line<'static> {
    let of: Vec<&ClipRow> = r.items.iter().map(|&i| &l.open.clips[i]).collect();
    let logged = of.iter().filter(|c| c.saved.is_logged()).count();
    let marked = r.what != What::Opened && of.iter().all(|c| l.marked.contains(&c.id));
    let mark = if marked { "◆" } else { " " };
    let done = match logged {
        0 => look::NOT_YET,
        n if n == of.len() => look::DONE,
        _ => look::PARTLY,
    };
    let rated = of.iter().filter(|c| c.saved.rating.is_some()).count();
    let more = match r.what {
        What::One if of[0].is_slow() => "SM".to_string(),
        What::Burst | What::Opened if rated > 0 => rated.to_string(),
        _ => String::new(),
    };
    let tail = format!("  {} {more:<2}", stars(of.iter().filter_map(|c| c.saved.rating).max()));
    let room = w.saturating_sub(tail.chars().count() + 5);
    let name = match r.what {
        What::One => l.mag().map(|m| of[0].name(&m.mag, &l.data.lists)).unwrap_or_default(),
        What::Inside => format!("    {:03}", of[0].number),
        What::Burst => format!("{:<1$} →", cut(&burst_text(l, r, &of), room - 2), room - 2),
        What::Opened => format!("{:<1$} ←", cut(&burst_text(l, r, &of), room - 2), room - 2),
    };
    let cursor = if on == Focus::On { look::SELECTED } else { " " };
    let text = format!("{cursor}{mark}{done} {:<room$}{tail}", shown::fitted(&name, room));
    match (marked, logged == of.len()) {
        (true, _) => Line::styled(text, good()),
        (false, true) => Line::raw(text),
        (false, false) => Line::styled(text, dim()),
    }
}

/// `Burst 015-032 · 18 photos`, and their name once they all have the same.
fn burst_text(l: &Logbook, r: &Row, of: &[&ClipRow]) -> String {
    let named = |c: &ClipRow| {
        let name = l.mag().map(|m| c.name(&m.mag, &l.data.lists)).unwrap_or_default();
        name.rsplit_once('_').map_or(String::new(), |(what, _)| what.to_string())
    };
    let first = named(of[0]);
    let one = of.iter().all(|c| c.saved.is_logged() && named(c) == first);
    let what = if one { first } else { crate::util::count(of.len(), "photo") };
    format!("{} · {what}", l.burst_name(&r.items))
}

/// The first row shown, with the cursor on row `at`: the list moves as little as it must,
/// and makes room for the photos of a burst that is opened.
fn first_row(rows: &[Row], at: usize, room: usize) -> usize {
    let start = at.saturating_sub(room.saturating_sub(1));
    let Some(heading) = rows.iter().position(|r| r.what == What::Opened) else { return start };
    let end = heading + rows[heading].items.len();
    start.max((end + 1).saturating_sub(room).min(heading))
}

fn clips_pane(f: &mut Frame, area: Rect, l: &Logbook) {
    let w = area.width.saturating_sub(2) as usize;
    let room = area.height.saturating_sub(4) as usize;
    let rows = l.rows();
    let is_on = |r: &Row| r.what != What::Opened && r.items.contains(&l.csel);
    let start = first_row(&rows, rows.iter().position(is_on).unwrap_or(0), room);
    let focus = |r: &Row| if is_on(r) { Focus::On } else { Focus::Off };
    let mut lines: Vec<Line> = rows.iter().skip(start).take(room).map(|r| list_row(r, l, focus(r), w)).collect();
    if rows.is_empty() {
        lines.push(Line::styled("  No clips.", dim()));
    }
    while lines.len() < room {
        lines.push(Line::raw(""));
    }
    let marked = if l.marked.is_empty() { String::new() } else { format!(" · {} marked", l.marked.len()) };
    let (held, all) = (l.held(), l.open.clips.len());
    let of = if held.photos > 0 { format!("{} {} logged", number(all), held.name()) } else { format!("{all} logged") };
    lines.push(Line::raw(format!(" {} of {of}{marked}", number(l.logged()))));
    let hint = match (l.burst().is_empty(), l.inside) {
        (true, _) => " n next unlogged · m mark · Shift+↓ run",
        (false, false) => " → opens the burst · m mark · Shift+↓ run",
        (false, true) => " ← closes the burst · m mark · Shift+↓ run",
    };
    lines.push(Line::styled(hint, dim()));
    let title = match held.name() {
        "photos" => "Photos",
        "clips" => "Clips",
        _ => "Clips and photos",
    };
    f.render_widget(Paragraph::new(lines).block(pane(title, l.pane == Pane::Clips)), area);
}

/// What every clip inherits from its mag, and the mag's own notes.
fn mag_pane(f: &mut Frame, area: Rect, l: &Logbook) {
    let w = area.width.saturating_sub(4) as usize;
    let mut lines = Vec::new();
    if let Some(m) = l.mag() {
        let or_none = |s: &str| if s.is_empty() { "—".to_string() } else { s.to_string() };
        let date = crate::time::day_text(&m.mag.shoot_date);
        lines.push(Line::raw(cut(
            &format!(
                "{date} · {} · {} · project {}",
                or_none(&m.mag.location),
                or_none(&m.camera),
                or_none(&m.primary)
            ),
            w,
        )));
        let named = l.data.lists.person(&m.mag.camera_operator);
        let operator = named.unwrap_or("—");
        // On a mag with both, the word of what the cursor is on.
        let who = l.clip().map_or_else(|| m.mag.held().kind(), |c| c.kind()).operator_word();
        let hint = match l.pane {
            _ if m.mag.edited => " · Complete, edited after · c signs it off again",
            Pane::Mag if named.is_none() => " · Enter names them",
            Pane::Mag => " · Enter corrects it",
            _ if named.is_none() => " · Tab to name them",
            _ => " · Tab here to correct it",
        };
        // The pane of a photo has one line less: a note on the mag stands beside its photographer.
        let last_note = l.open.notes.last().filter(|_| l.kind() == Kind::Photo).map(form::note_text);
        lines.push(match l.taken() {
            None if last_note.is_some() => {
                Line::raw(cut(&format!("{who} {operator} · {}", last_note.unwrap_or_default()), w))
            }
            Some(c) => Line::raw(cut(&format!("{} {} · {} {operator}", look::NOW, c.said(), who.to_lowercase()), w)),
            None => Line::from(vec![Span::raw(format!("{who} {operator}")), Span::styled(hint, dim())]),
        });
        lines.push(match l.open.notes.last() {
            Some(n) => {
                let more = l.open.notes.len() - 1;
                let more = if more > 0 { format!("  (+{more})") } else { String::new() };
                Line::raw(format!("{}{more}", cut(&form::note_text(n), w.saturating_sub(more.len()))))
            }
            None if m.mag.notes.is_empty() => Line::styled("No notes on this mag · x here adds one", dim()),
            None => Line::raw(cut(&format!("At ingest: {}", m.mag.notes), w)),
        });
    }
    let block = pane("Mag", l.pane == Pane::Mag).padding(Padding::horizontal(1));
    f.render_widget(Paragraph::new(lines).block(block), area);
}

/// One line of a list: the cursor, `●` when the clip has it, the names.
fn choice_line(c: &Choice, digit: Option<usize>, on: Focus, w: usize) -> Line<'static> {
    let has = if c.on { "●" } else { " " };
    let digit = digit.map(|d| format!("{d} ")).unwrap_or_default();
    let (scientific, others) = &c.more;
    let name = format!("{}{has} {digit}{:<28}", sel(on == Focus::On), cut(&c.name, 28));
    let rest = cut(&format!("{scientific:<24}{others}"), w.saturating_sub(name.chars().count() + 1));
    Line::from(vec![Span::raw(name), Span::raw(" "), Span::styled(rest, dim())])
}

/// The list being picked from, over the clip's pane.
fn picker(f: &mut Frame, area: Rect, l: &Logbook) {
    let Some(p) = &l.picker else { return };
    let choices = l.choices();
    let w = area.width.saturating_sub(8).min(84);
    let inner = w.saturating_sub(4) as usize;
    let mut lines = Vec::new();
    if p.what.types() {
        lines.extend(text_box(&p.query.with_cursor(inner - 4), "", inner, Focus::On));
    }
    let start = p.sel.saturating_sub(PICK_ROWS - 1);
    let project = l.mag().map(|m| m.project.clone()).unwrap_or_default();
    let mut section = None;
    for (i, c) in choices.iter().enumerate().skip(start).take(PICK_ROWS) {
        if p.what == Pick::Animals && section != Some(c.from) {
            section = Some(c.from);
            let head = match c.from {
                From::Recent => "Last picked here".to_string(),
                From::Short => format!("Used in {project}"),
                From::List => "Catalogue".to_string(),
                From::Near => "Nothing has that name; near it:".to_string(),
            };
            lines.push(Line::styled(head, dim()));
        }
        let on = if p.chosen && i == p.sel { Focus::On } else { Focus::Off };
        lines.push(choice_line(c, (!p.what.types()).then_some(i + 1), on, inner));
    }
    if choices.is_empty() {
        lines.push(Line::styled("Not on the list: put the name in a note (x)", dim()));
    } else if choices.len() > PICK_ROWS {
        lines.push(Line::styled(format!("{} in all", choices.len()), dim()));
    }
    if p.what == Pick::Animals {
        lines.push(Line::styled("Not sure? Pick a broader one, like Bird or Mongoose_Family", dim()));
    }
    lines.push(Line::styled(
        match p.what {
            Pick::Movements => "1-6 or Enter on and off · Esc done",
            _ if !p.chosen => "Type a name, or ↓ to choose · Enter or Esc closes",
            Pick::People | Pick::Animals => "Enter picks, Enter again is done · Backspace last off · Esc",
            Pick::Location | Pick::Operator => "↑↓ move · Enter picks · Esc",
        },
        dim(),
    ));
    let h = (lines.len() as u16 + 2).min(area.height);
    let r = Rect { x: area.x + 4, y: area.y + (area.height - h) / 2, width: w, height: h };
    crate::tui::look::clear(f, r);
    f.render_widget(
        Paragraph::new(lines).block(pane(p.what.title(l.held().kind()), true).padding(Padding::horizontal(1))),
        r,
    );
}

/// A note being typed, a changed text to keep or not, and the Complete offer.
fn questions(f: &mut Frame, area: Rect, l: &Logbook) {
    if let Some(e) = l.edit.as_ref().filter(|e| e.what != Typing::Description || l.closer) {
        let (title, how) = match (e.what, l.kind()) {
            (Typing::MagNote, _) => ("Note on the mag", "Enter adds it"),
            (Typing::ClipNote, Kind::Video) => ("Note on the clip", "Enter adds it"),
            (Typing::ClipNote, Kind::Photo) => ("Note on the photo", "Enter adds it"),
            (Typing::Description, _) => ("Description", "Enter keeps it"),
        };
        let only = if e.what == Typing::Description { "" } else { "; notes are only added" };
        let mut lines = Vec::from(text_box(&e.input.with_cursor(72), "", 76, Focus::On));
        lines.push(Line::styled(format!("{how} · Esc · at most {TEXT_MAX} characters{only}"), dim()));
        popup_frame(f, area, title, lines, 80);
    }
    match (l.ask, &l.edit) {
        (Ask::Discard, Some(e)) => {
            let lines = vec![
                Line::raw(""),
                Line::raw(format!("  Keep the {} you typed?", e.what.label())),
                Line::raw(""),
                key_words("  s / Enter keep · x discard · Esc go on typing"),
            ];
            popup_frame(f, area, "Not saved yet", lines, 60);
        }
        (Ask::Complete, _) => {
            let lines = vec![
                Line::raw(format!("All {} are logged.", l.held().some(l.open.clips.len()))),
                Line::raw("Mark this mag complete? It is a manual sign-off."),
                Line::raw(""),
                Line::raw("Enter complete · Esc not yet"),
                Line::styled("Later: c completes, v opens it again.", dim()),
            ];
            popup_frame(f, area, "Complete", lines, 54);
        }
        _ => {}
    }
}

/// The screen's title: the mag it is on.
pub fn title(l: &Logbook) -> String {
    match l.mag() {
        Some(m) => format!("Logging  ·  {}", shown::on_screen(&m.name)),
        None => "Logging".to_string(),
    }
}

/// The keys, for the line above the footer: what comes next here, in words, in the order the
/// work is done. All of them are in F1.
pub fn keys_line(l: &Logbook, width: u16) -> String {
    let next = match l.pane {
        _ if l.leaving => "saving, then back to the dashboard".to_string(),
        // A list, a question or a text says its own keys.
        _ if !l.at_rest() || l.ask != Ask::Nothing => String::new(),
        Pane::Mags => "Enter opens the mag · n next one to log · x note on the mag · Tab pane".into(),
        Pane::Mag => {
            let who = l.held().kind().operator_word().to_lowercase();
            format!("Enter {who} · x note on the mag · Tab pane")
        }
        Pane::Clips | Pane::Form if l.clip().is_none() => "Esc back to the mags".into(),
        Pane::Clips | Pane::Form if l.taken().is_some() => "n next one to log · x a note on it".into(),
        Pane::Clips | Pane::Form if l.kind() == Kind::Photo => photo::keys(l),
        Pane::Clips | Pane::Form => clip_keys(l),
    };
    let leave = match l.pane {
        // The list, the question or the text says what it does there.
        _ if l.leaving || !l.at_rest() || l.ask != Ask::Nothing => "Esc",
        _ if l.closer || !l.marked.is_empty() => "",
        Pane::Mags => "Esc dashboard",
        _ if l.clip().is_none() => "",
        _ => "Esc mags",
    };
    let all = [next.as_str(), "F1 all keys", leave];
    let all: Vec<&str> = all.into_iter().filter(|t| !t.is_empty()).collect();
    cut(&format!(" {}", all.join(" · ")), width as usize)
}

/// What the selected clip, or the marked ones, still need.
fn clip_keys(l: &Logbook) -> String {
    let mut log = l.targets().iter().map(|c| &c.saved).find(|s| !s.is_logged()).cloned().unwrap_or_else(|| l.shown());
    let suggested = l.suggested().map(|(_, v)| v).unwrap_or_default();
    let taken = suggested.iter().fold(log.clone(), |mut t, v| {
        t.set(v.clone());
        t
    });
    if !suggested.is_empty() && taken.is_logged() {
        return "Enter keeps the values in brackets · or its own: a type, 1-5 the size".into();
    }
    if log.kind.is_none() {
        let types: Vec<String> = l.kind().types().iter().map(|t| format!("{} {}", t.key(), t.label())).collect();
        return types.join(" · ");
    }
    if log.size.is_none() {
        return "Size: 1 extreme wide to 5 extreme close · s movements".into();
    }
    match log.missing() {
        Some(_) if log.kind.take().is_some_and(|k| k.subject() == Subject::Person) => "h who is in it".into(),
        Some(_) => "a which animal".into(),
        None if !l.marked.is_empty() => "r rating · d description · x note · m mark · Esc takes the marks away".into(),
        None => "Enter next clip · r rating · d description · x note · m mark".into(),
    }
}

/// F1: the title, the lines and the width.
pub fn help(place: Place) -> (String, Vec<Line<'static>>, u16) {
    let here = [
        "  On a client: what you set is kept here first and sent when the server answers,",
        "  so this works without a server too. What the server refuses is not lost:",
        "  f shows it, to send again or drop.",
        "",
        "  Space plays and pauses · j k l back, stop, forward; again is faster",
        "  ← → a frame · [ ] 5 seconds · . sound: both channels, CH1, CH2",
        "  The player shows the selected clip. These keys work in its window too.",
        "",
    ];
    let lines = [
        "",
        "  Enter on a mag opens its clips. Each value is saved as you set it; the mag",
        "  card gets the logging when you leave the clip, the mag or the screen.",
        "  A clip is logged with its type, a size, and a person (Interview, Presenter)",
        "  or an animal (Wildlife). Then it has its name.",
        "",
        "  i p w b e o t  type · 1-5 size, extreme wide to extreme close",
        "  s movements · a animals · h people · g location · d description",
        "  y  take the animals an outside tool saw in the clip (named beside Animals)",
        "  r then 1-5 rating (0 clears) · z slow motion on, off or automatic",
        "  x a note, on the clip or in the Mags pane",
        "  Enter  keep the values suggested from the clip before (in brackets), then",
        "         on to the next unlogged",
        "  Photos: w p l b t type · Space the whole screen, ← → go on there · → opens a",
        "     burst, ← closes it; a key on a closed one sets all its photos",
        "  n next unlogged, in the next mag too · m mark · Shift+↓ mark a run",
        "     (the next value goes to every marked clip)",
        "  Ctrl+Z  the last change goes back, on every clip it was made on",
        "  c  mark the mag complete, once every clip is logged · v open it again",
        "  !  a complete mag was edited after: c signs it off again",
        "  ●  somebody is logging the mag. It is reserved for them from the first value",
        "     on: u lets it go. Notes can always be added",
        "  Tab  pane. Mag: Enter picks the camera operator. Clip: ↓ goes down its lines",
        "  Esc  takes the marks away, then to the mag list, then to the dashboard",
        "",
        "  A person, place or animal that is not on the list goes into a note, for the",
        "  admin to add. For the animal, pick the nearest broader one too.",
        "",
    ];
    let server = [
        "  i  in the Mags pane: look through a whole mag's import from an outside tool, and",
        "     take it. Animals are only added, never replaced",
        "",
    ];
    let more = if place == Place::Client { &here[..] } else { &server[..] };
    ("Help · Logging".into(), lines.iter().chain(more).map(|s| Line::raw(s.to_string())).collect(), 82)
}

#[cfg(test)]
mod tests {
    use super::super::tests::*;
    use super::{first_row, Row, What};

    #[test]
    fn the_keys_line_says_what_the_clip_still_needs() {
        let mut a = logging();
        let line = |a: &App| [super::keys_line(&a.log, 120), super::keys_line(&a.log, 150)];
        let ends = |a: &App, want: &str, end: &str| {
            for l in line(a) {
                assert!(l.contains(want) && l.ends_with(&format!("F1 all keys{end}")), "{want}: {l}");
            }
        };
        let has = |a: &App, want: &str| ends(a, want, " · Esc mags");
        has(&a, "Enter next clip · r rating");
        press(&mut a, &[key(KeyCode::Down)]);
        has(&a, "Enter keeps the values in brackets");
        // Nothing to carry forward: from the type on.
        a.log.open.clips[0].saved = ClipLog::default();
        has(&a, " i Interview · p Presenter · w Wildlife");
        press(&mut a, &[ch('i')]);
        has(&a, "Size: 1 extreme wide");
        press(&mut a, &[ch('3')]);
        has(&a, "h who is in it");
        press(&mut a, &[ch('w')]);
        has(&a, "a which animal");
        press(&mut a, &[ch('b')]);
        has(&a, "Enter next clip");
        press(&mut a, &[ch('m')]);
        ends(&a, "Esc takes the marks away", "");
        press(&mut a, &[key(KeyCode::Esc)]);
        a.log.pane = Pane::Mags;
        ends(&a, "Enter opens the mag", " · Esc dashboard");
        press(&mut a, &[ch('x')]);
        assert_eq!(line(&a)[0], " F1 all keys · Esc", "the note's box says its keys");
    }

    #[test]
    fn an_opened_burst_at_the_bottom_makes_room_for_its_photos() {
        let row = |what, items: &[usize]| Row { what, items: items.to_vec() };
        let list = |photos: usize| {
            let mut rows: Vec<Row> = (0..10).map(|i| row(What::One, &[i])).collect();
            let of: Vec<usize> = (10..10 + photos).collect();
            rows.push(row(What::Opened, &of));
            rows.extend(of.iter().map(|&i| row(What::Inside, &[i])));
            rows
        };
        assert_eq!(first_row(&list(3), 11, 8), 6, "the heading (10) and its three photos");
        assert_eq!(first_row(&list(20), 11, 8), 10, "more than there is room for: from the heading on");
        assert_eq!(first_row(&list(20), 20, 8), 13, "the cursor stays in sight");
        assert_eq!(first_row(&list(3)[..10], 9, 8), 2, "none is open");
    }

    #[test]
    fn the_mag_list_scrolls_and_the_panes_are_all_there() {
        let mut a = logging();
        for s in both(&a) {
            for want in ["Mags", "Clips", " Mag ", " Clip ", " Player ", "1 Dec 2026 · Mana-Pools · FX6 · project ACME"]
            {
                assert!(s.contains(want), "{want}\n{s}");
            }
            for want in ["★★★★☆", "Wildlife_Lion_Wide_001", "Shot *", "Pan", "short free text", "saved ✓", "1/4"]
            {
                assert!(s.contains(want), "{want}\n{s}");
            }
        }
        a.log
            .data
            .mags
            .extend((3..25).map(|n| mag_row(&format!("m{n}"), &format!("2026_11_30_ACME_FX6_Mag{n:02}"), 1)));
        a.log.pane = Pane::Mags;
        a.log.msel = 23;
        for s in both(&a) {
            assert!(
                crate::tui::testing::row_has(&s, "▶ 30 Nov 2026 ACME  FX6  24") && !s.contains("FX6     03"),
                "{s}"
            );
        }
    }
}
