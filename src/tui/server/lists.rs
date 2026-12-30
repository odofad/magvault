//! The lists pickers offer (PLAN.md D37, D39), on the server: the locations and the people.
//! One popup, opened with `l` in the Project manager (producers and the admin) and with
//! Ctrl+L in Settings (the admin; D10's Logging setup takes it over in Phase 8). Tab switches
//! the list; `a` adds a name; `x` retires a location (asks first: a retired name is never
//! taken again); a place from the field is confirmed with Enter, or merged into another with
//! `m`; `c` corrects a person's name (the id stays). Each change is a request serve
//! applies and logs with the account. `magvault locations` and `magvault people` do the same.

use super::*;
use crate::lists::{places, Location, Person, State};
use crate::tui::nav;
use crate::tui::question::{answer, keys, Answer};
use crate::tui::widgets::{bold, key_words, needs_look};

/// Which list the popup shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Locations,
    People,
}

/// What the line being typed becomes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Typing {
    AddLocation,
    AddPerson,
    /// A corrected name for the person with this id.
    Correct(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lists {
    pub tab: Tab,
    pub sel: usize,
    pub typing: Option<(Typing, String)>,
    /// The location `x` asks about; Enter retires it.
    pub retiring: Option<String>,
    /// The place from the field `m` merges, and the chosen place of [`targets`].
    pub merging: Option<(String, usize)>,
    /// The last line said: what went wrong, or what was not done.
    pub error: Option<String>,
}

impl App {
    /// `l` / Ctrl+L: the lists, read again.
    pub(in crate::tui::server) fn open_lists(&mut self) -> Option<Action> {
        if self.busy() {
            return None;
        }
        self.popup = Some(Popup::Lists(Lists {
            tab: Tab::Locations,
            sel: 0,
            typing: None,
            retiring: None,
            merging: None,
            error: None,
        }));
        // Read again: another session may have changed the lists.
        Some(Action::Refresh)
    }

    pub(in crate::tui::server) fn lists_key(&mut self, mut l: Lists, k: KeyEvent) -> Option<Action> {
        l.error = None;
        if let Some((what, text)) = l.typing.take() {
            return self.lists_typing(l, what, text, k);
        }
        if let Some(name) = l.retiring.take() {
            return self.lists_retiring(l, name, k);
        }
        if let Some((name, at)) = l.merging.take() {
            return self.lists_merging(l, name, at, k);
        }
        let rows = rows(&l, &self.data);
        let waits = waiting(&l, &self.data).map(|p| p.name.clone());
        match k.code {
            KeyCode::Esc => return None,
            KeyCode::Tab | KeyCode::BackTab => {
                l.tab = if l.tab == Tab::Locations { Tab::People } else { Tab::Locations };
                l.sel = 0;
                self.popup = Some(Popup::Lists(l));
                return Some(Action::Refresh);
            }
            c if nav::moves(c) => l.sel = nav::step(c, l.sel, rows),
            KeyCode::Char('a') => {
                let what = if l.tab == Tab::Locations { Typing::AddLocation } else { Typing::AddPerson };
                l.typing = Some((what, String::new()));
            }
            KeyCode::Enter if waits.is_some() => {
                return self.lists_send(l, Request::location_confirm(&waits.unwrap_or_default()));
            }
            KeyCode::Char('m') if waits.is_some() => l.merging = waits.map(|name| (name, 0)),
            KeyCode::Char('x') if l.tab == Tab::Locations => match self.data.locations.get(l.sel) {
                Some(loc) if loc.in_use() => l.retiring = Some(loc.name.clone()),
                Some(loc) => l.error = Some(format!("{} is {} already", loc.name, loc.state)),
                None => {}
            },
            KeyCode::Char('c') if l.tab == Tab::People => {
                if let Some(p) = self.data.people.get(l.sel) {
                    l.typing = Some((Typing::Correct(p.id.clone()), p.name.clone()));
                }
            }
            _ => {}
        }
        self.popup = Some(Popup::Lists(l));
        None
    }
}

impl App {
    /// The retire question: Enter sends it; Esc keeps the list, saying nothing was sent.
    fn lists_retiring(&mut self, mut l: Lists, name: String, k: KeyEvent) -> Option<Action> {
        if answer(k) == Answer::NotYet {
            l.retiring = Some(name);
            self.popup = Some(Popup::Lists(l));
            return None;
        }
        if answer(k) == Answer::Yes {
            return self.lists_send(l, Request::location_retire(&name));
        }
        l.error = Some(format!("{name} not retired; nothing sent"));
        self.popup = Some(Popup::Lists(l));
        None
    }

    fn lists_send(&mut self, mut l: Lists, r: crate::error::Result<Request>) -> Option<Action> {
        match r {
            Ok(r) => Some(Action::Submit(vec![r])),
            Err(e) => {
                l.error = Some(crate::tui::words::on_screen(e.msg()));
                self.popup = Some(Popup::Lists(l));
                None
            }
        }
    }

    /// Which place the one from the field is: Enter merges it, Esc keeps the list.
    fn lists_merging(&mut self, mut l: Lists, name: String, mut at: usize, k: KeyEvent) -> Option<Action> {
        let targets = targets(&self.data.locations, &name);
        match k.code {
            KeyCode::Esc => l.error = Some(format!("{name} not merged; nothing sent")),
            KeyCode::Enter if at < targets.len() => {
                return self.lists_send(l, Request::location_merge(&name, &targets[at]));
            }
            c => {
                if nav::moves(c) {
                    at = nav::step(c, at, targets.len());
                }
                l.merging = Some((name, at));
            }
        }
        self.popup = Some(Popup::Lists(l));
        None
    }

    /// A key while a name is typed: Enter sends it, Esc drops it.
    fn lists_typing(&mut self, mut l: Lists, what: Typing, mut text: String, k: KeyEvent) -> Option<Action> {
        match k.code {
            KeyCode::Esc => {}
            KeyCode::Enter => match typed_request(&what, &text, &self.data) {
                Ok(r) => return Some(Action::Submit(vec![r])),
                Err(e) => {
                    l.error = Some(e);
                    l.typing = Some((what, text));
                }
            },
            KeyCode::Backspace => {
                text.pop();
                l.typing = Some((what, text));
            }
            KeyCode::Char(c) if !c.is_control() => {
                text.push(c);
                l.typing = Some((what, text));
            }
            _ => l.typing = Some((what, text)),
        }
        self.popup = Some(Popup::Lists(l));
        None
    }
}

/// The chosen place, when it came from the field and waits for an answer.
fn waiting<'a>(l: &Lists, d: &'a Data) -> Option<&'a Location> {
    let on = (l.tab == Tab::Locations).then(|| d.locations.get(l.sel)).flatten();
    on.filter(|p| p.state == State::FromField)
}

/// The places one from the field can be merged into, those that look like it first.
fn targets(list: &[Location], name: &str) -> Vec<String> {
    let sure: Vec<Location> = list.iter().filter(|l| l.state == State::InUse).cloned().collect();
    let (mut out, _) = places::like(&sure, name);
    let others: Vec<String> = sure.into_iter().map(|l| l.name).filter(|n| !out.contains(n)).collect();
    out.extend(others);
    out
}

fn rows(l: &Lists, d: &Data) -> usize {
    match l.tab {
        Tab::Locations => d.locations.len(),
        Tab::People => d.people.len(),
    }
}

/// The request a typed line sends. The screen checks what it can; serve checks again.
fn typed_request(what: &Typing, text: &str, d: &Data) -> std::result::Result<Request, String> {
    let made = |r: crate::error::Result<Request>| r.map_err(|e| crate::tui::words::on_screen(e.msg()));
    match what {
        Typing::AddLocation => {
            let name = crate::lists::location_name(text)?;
            if let Some(l) = d.locations.iter().find(|l| l.name.eq_ignore_ascii_case(&name)) {
                return Err(format!("{} is on the list already ({})", l.name, l.state));
            }
            made(Request::location_add(&name))
        }
        Typing::AddPerson => made(Request::person_add(&crate::lists::person_name(text)?)),
        Typing::Correct(id) => {
            let name = crate::lists::person_name(text)?;
            if d.people.iter().any(|p| p.id == *id && p.name == name) {
                return Err("nothing changed".into());
            }
            made(Request::person_rename(id, &name))
        }
    }
}

/// The popup's lines.
pub(in crate::tui::server) fn panel(l: &Lists, d: &Data) -> super::view::Panel {
    let tab = |t: Tab, name: &str| if l.tab == t { format!("[{name}]") } else { format!(" {name} ") };
    let mut lines = vec![
        Line::raw(""),
        Line::raw(format!("  {}  {}", tab(Tab::Locations, "Places"), tab(Tab::People, "People"))),
        Line::raw(""),
    ];
    match l.tab {
        Tab::Locations => lines.extend(location_lines(&d.locations, l.sel)),
        Tab::People => lines.extend(people_lines(&d.people, l.sel)),
    }
    lines.push(Line::raw(""));
    if let Some((name, at)) = &l.merging {
        lines.extend(merge_lines(&targets(&d.locations, name), name, *at));
    } else if let Some(name) = &l.retiring {
        lines.push(Line::styled(format!("  Retire {name}?"), bold()));
        lines.push(Line::raw("  It leaves the pickers and is never taken again; mags that have it keep it."));
        lines.push(keys("retire it", "keep it"));
    } else if let Some((what, text)) = &l.typing {
        let label = match what {
            Typing::AddLocation => "New place (spaces become -)",
            Typing::AddPerson => "New person",
            Typing::Correct(_) => "Corrected name",
        };
        lines.push(Line::raw(format!("  {label}: {text}▏")));
        lines.push(key_words("  Enter save · Esc cancel"));
    } else {
        if let Some(p) = waiting(l, d) {
            lines.push(Line::raw(format!("  {} was typed in the field. Is it a place of its own?", p.name)));
            lines.push(key_words("  Enter confirm · m merge into another place"));
        }
        lines.push(Line::styled(
            match l.tab {
                Tab::Locations => "  ↑↓ · a add · x retire (asks) · Tab people · Esc close",
                Tab::People => "  ↑↓ · a add · c correct the name · Tab places · Esc close",
            },
            dim(),
        ));
    }
    if let Some(e) = &l.error {
        lines.push(needs_look(format!("  {e}")));
    }
    ("Places and people".into(), lines, 84)
}

/// The question which place it is, a part of the list around the chosen one.
fn merge_lines(targets: &[String], name: &str, at: usize) -> Vec<Line<'static>> {
    const SHOWN: usize = 8;
    let mut out = vec![Line::styled(format!("  Which place is {name}?"), bold())];
    if targets.is_empty() {
        out.push(Line::raw("  There is no confirmed place on the list yet."));
        out.push(key_words("  Esc back"));
        return out;
    }
    let shown = targets.iter().enumerate().skip(at.saturating_sub(SHOWN - 1)).take(SHOWN);
    out.extend(shown.map(|(i, t)| Line::raw(format!("  {}{t}", sel(i == at)))));
    out.push(Line::raw("  Its mags say that place from now on; only their folders keep the typed name."));
    out.push(key_words("  Enter merge · Esc back"));
    out
}

fn location_lines(list: &[Location], at: usize) -> Vec<Line<'static>> {
    if list.is_empty() {
        return vec![Line::styled("  no places yet: a adds one", dim())];
    }
    let mut out: Vec<Line<'static>> = list
        .iter()
        .enumerate()
        .map(|(i, x)| {
            let line = format!("  {}{:<26}{:<16}added by {}", sel(i == at), x.name, x.state, x.added_by);
            if x.in_use() {
                Line::raw(line)
            } else {
                Line::styled(line, dim())
            }
        })
        .collect();
    out.push(Line::styled(format!("  {} in use", list.iter().filter(|x| x.in_use()).count()), dim()));
    out
}

fn people_lines(list: &[Person], at: usize) -> Vec<Line<'static>> {
    if list.is_empty() {
        return vec![Line::styled("  nobody on the list yet: a adds a person", dim())];
    }
    let mut out: Vec<Line<'static>> = list
        .iter()
        .enumerate()
        .map(|(i, p)| Line::raw(format!("  {}{:<50}added by {}", sel(i == at), p.name, p.added_by)))
        .collect();
    out.push(Line::styled(format!("  {} people", list.len()), dim()));
    out
}

#[cfg(test)]
mod tests {
    use super::super::tests::{app, ch, key, press, screen};
    use super::*;

    fn with_lists(mut a: App) -> App {
        let loc = |n: &str, state| Location { name: n.into(), state, added_at: "t".into(), added_by: "anna".into() };
        a.data.locations = vec![loc("Arusha", State::Retired), loc("Maasai-Mara", State::InUse)];
        a.data.people = vec![Person {
            id: "cce28b9f-0000-4000-8000-0000000000b1".into(),
            name: "John Smith".into(),
            added_at: "t".into(),
            added_by: "anna".into(),
        }];
        a
    }

    fn typed(a: &mut App, text: &str) -> Vec<Action> {
        for c in text.chars() {
            press(a, &[ch(c)]);
        }
        press(a, &[key(KeyCode::Enter)])
    }

    #[test]
    fn a_producer_adds_and_retires_locations_from_the_project_manager() {
        let mut a = with_lists(app());
        press(&mut a, &[ch('m'), ch('l')]);
        let s = screen(&a, 120, 36);
        assert!(s.contains("[Places]") && s.contains("Maasai-Mara") && s.contains("1 in use"), "{s}");
        // Retire: the retired one says so; the one in use asks first.
        press(&mut a, &[ch('x')]);
        assert!(screen(&a, 120, 36).contains("Arusha is retired already"));
        press(&mut a, &[key(KeyCode::Down), ch('x')]);
        assert!(screen(&a, 120, 36).contains("Retire Maasai-Mara?"));
        // n keeps the list open and says nothing was sent.
        assert!(press(&mut a, &[key(KeyCode::Esc)]).is_empty());
        assert!(screen(&a, 120, 36).contains("Maasai-Mara not retired; nothing sent"));
        let acts = press(&mut a, &[ch('x'), key(KeyCode::Enter)]);
        let [Action::Submit(r)] = acts.as_slice() else { panic!("{acts:?}") };
        assert_eq!((r[0].action, r[0].list().unwrap().name.as_str()), (RequestAction::LocationRetire, "Maasai-Mara"));
        // Opening the popup reads the lists again.
        assert_eq!(press(&mut a, &[ch('l')]), [Action::Refresh]);
        press(&mut a, &[ch('a')]);
        assert!(typed(&mut a, "maasai mara").is_empty(), "on the list already, in any case");
        assert!(screen(&a, 120, 36).contains("Maasai-Mara is on the list already (in use)"));
        press(&mut a, &[key(KeyCode::Esc), ch('a')]);
        let acts = typed(&mut a, "Ngorongoro Crater");
        let [Action::Submit(r)] = acts.as_slice() else { panic!("{acts:?}") };
        assert_eq!(
            (r[0].action, r[0].list().unwrap().name.as_str()),
            (RequestAction::LocationAdd, "Ngorongoro-Crater")
        );
    }

    #[test]
    fn a_place_from_the_field_is_confirmed_or_merged() {
        let mut a = with_lists(app());
        let new = Location { name: "Masai-Mara".into(), state: State::FromField, ..a.data.locations[1].clone() };
        a.data.locations.insert(0, new);
        press(&mut a, &[ch('m'), ch('l')]);
        let s = screen(&a, 120, 36);
        assert!(s.contains("Masai-Mara was typed in the field") && s.contains("2 in use"), "{s}");
        let acts = press(&mut a, &[key(KeyCode::Enter)]);
        let [Action::Submit(r)] = acts.as_slice() else { panic!("{acts:?}") };
        assert_eq!((r[0].action, r[0].list().unwrap().name.as_str()), (RequestAction::LocationConfirm, "Masai-Mara"));
        press(&mut a, &[ch('l'), ch('m')]);
        let s = screen(&a, 150, 42);
        assert!(s.contains("Which place is Masai-Mara?") && s.contains("▶ Maasai-Mara"), "{s}");
        press(&mut a, &[key(KeyCode::Esc)]);
        assert!(screen(&a, 120, 36).contains("Masai-Mara not merged; nothing sent"));
        let acts = press(&mut a, &[ch('m'), key(KeyCode::Enter)]);
        let [Action::Submit(r)] = acts.as_slice() else { panic!("{acts:?}") };
        let b = r[0].list().unwrap();
        assert_eq!((b.name.as_str(), b.into.as_str()), ("Masai-Mara", "Maasai-Mara"));
        // A place that waits for nothing has neither key.
        press(&mut a, &[ch('l'), key(KeyCode::Down), key(KeyCode::Down)]);
        assert!(press(&mut a, &[key(KeyCode::Enter), ch('m')]).is_empty());
        assert!(!screen(&a, 120, 36).contains("Which place"));
    }

    #[test]
    fn people_are_added_and_corrected_by_id() {
        let mut a = with_lists(app());
        press(&mut a, &[ch('m'), ch('l'), key(KeyCode::Tab)]);
        assert!(screen(&a, 120, 36).contains("[People]") && screen(&a, 120, 36).contains("John Smith"));
        press(&mut a, &[ch('c')]);
        assert!(press(&mut a, &[key(KeyCode::Enter)]).is_empty());
        assert!(screen(&a, 120, 36).contains("nothing changed"));
        press(&mut a, &[key(KeyCode::Backspace), key(KeyCode::Backspace), key(KeyCode::Backspace)]);
        let acts = typed(&mut a, "yth");
        let [Action::Submit(r)] = acts.as_slice() else { panic!("{acts:?}") };
        let b = r[0].list().unwrap();
        assert_eq!(
            (r[0].action, b.person.as_str(), b.name.as_str()),
            (RequestAction::PersonRename, "cce28b9f-0000-4000-8000-0000000000b1", "John Smyth")
        );
        press(&mut a, &[ch('l'), key(KeyCode::Tab), ch('a')]);
        assert!(typed(&mut a, "Anna_K").is_empty());
        assert!(screen(&a, 120, 36).contains("a name has letters, digits, spaces and - ' . only"));
    }
}
