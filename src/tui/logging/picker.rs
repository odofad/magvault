//! The Logging screen's lists to pick from: the movements, people, animals, the clip's
//! location and the mag's camera operator. Nothing is typed into a list from here: a name
//! that is not on it goes into a note (PLAN.md D39).

use super::Logbook;
use crate::cliplog::{Field, Kind, Movement, Value, TEXT_MAX};
use crate::lists::species;
use crate::projects::Request;
use crate::tui::input::TextInput;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pick {
    Movements,
    People,
    Animals,
    Location,
    Operator,
}

impl Pick {
    pub fn title(self, of: Kind) -> &'static str {
        match self {
            Pick::Movements => "Movements",
            Pick::People => "People",
            Pick::Animals => "Animals",
            Pick::Location => "Location",
            Pick::Operator => of.operator_word(),
        }
    }

    /// The clip's list field it adds to; `None` for a single value.
    fn list(self) -> Option<Field> {
        match self {
            Pick::Movements => Some(Field::Movements),
            Pick::People => Some(Field::People),
            Pick::Animals => Some(Field::Animals),
            Pick::Location | Pick::Operator => None,
        }
    }

    /// Whether typing narrows it down (the movements have digits instead).
    pub fn types(self) -> bool {
        self != Pick::Movements
    }
}

/// Where a line of the animals comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum From {
    /// Picked here lately.
    Recent,
    /// The project's own animals.
    Short,
    List,
    /// Nothing has the name typed; this one is a letter away.
    Near,
}

/// One line of the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    /// What a clip keeps: an id, a location's name, a movement's word; empty clears.
    pub word: String,
    pub name: String,
    /// The scientific and other names.
    pub more: (String, String),
    pub from: From,
    /// The clip has it: Enter takes it off.
    pub on: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Picker {
    pub what: Pick,
    pub query: TextInput,
    pub sel: usize,
    /// A line was chosen, by typing or with the arrows: `Enter` picks nothing before that.
    pub chosen: bool,
    /// Something was picked since it was opened: `Enter` with nothing typed closes it.
    picked: bool,
}

impl Logbook {
    pub(super) fn open_picker(&mut self, what: Pick) {
        let needs = if what == Pick::Operator { self.mag().is_some() } else { self.clip().is_some() };
        if needs {
            self.note = None;
            self.picker = Some(Picker {
                what,
                query: TextInput::new("", TEXT_MAX),
                sel: 0,
                chosen: !what.types(),
                picked: false,
            });
        }
    }

    /// The lines that answer what was typed.
    pub fn choices(&self) -> Vec<Choice> {
        let Some(p) = &self.picker else { return Vec::new() };
        let typed = p.query.text().trim();
        let q = typed.to_lowercase();
        let has = |w: &str| p.what.list().is_some_and(|f| self.shown().value(f).words().iter().any(|h| h == w));
        let line = |word: &str, name: &str, on: bool| Choice {
            word: word.into(),
            name: name.into(),
            more: Default::default(),
            from: From::List,
            on,
        };
        let lists = &self.data.lists;
        let people = || {
            let mut hits: Vec<&crate::lists::Person> =
                lists.people.iter().filter(|p| p.name.to_lowercase().contains(&q)).collect();
            // Stable: by name within those that start with it, then the others.
            hits.sort_by_key(|p| !p.name.to_lowercase().starts_with(&q));
            hits
        };
        match p.what {
            Pick::Movements => Movement::ALL.iter().map(|m| line(m.as_str(), m.label(), has(m.as_str()))).collect(),
            Pick::People => people().iter().map(|p| line(&p.id, &p.name, has(&p.id))).collect(),
            Pick::Animals => self.animals(typed),
            Pick::Location => {
                let now = self.shown().location;
                let of_mag = self.mag().map(|m| m.mag.location.clone()).unwrap_or_default();
                let mut out = Vec::new();
                if q.is_empty() {
                    out.push(line(
                        "",
                        &format!("the mag's ({})", if of_mag.is_empty() { "none" } else { &of_mag }),
                        now.is_empty(),
                    ));
                }
                let used = lists.locations.iter().filter(|l| l.in_use() && l.name.to_lowercase().contains(&q));
                out.extend(used.map(|l| line(&l.name, &l.name, l.name == now)));
                out
            }
            Pick::Operator => {
                let now = self.mag().map(|m| m.mag.camera_operator.clone()).unwrap_or_default();
                let none = q.is_empty().then(|| line("", "nobody", now.is_empty()));
                none.into_iter().chain(people().iter().map(|p| line(&p.id, &p.name, p.id == now))).collect()
            }
        }
    }

    /// The animals that answer what was typed: the last ones picked on this computer first,
    /// then the project's own; the ones a letter away when none does.
    fn animals(&self, typed: &str) -> Vec<Choice> {
        let (species, recent) = (&self.data.lists.species, self.recent.ids());
        let short: Vec<String> = recent.iter().chain(&self.open.animals).cloned().collect();
        let held = self.shown().animals;
        let mut found = species::search(species, &short, typed);
        let near = found.is_empty();
        if near {
            found = species::near(species, typed);
        }
        let from = |id: &str| match near {
            true => From::Near,
            false if recent.iter().any(|s| s == id) => From::Recent,
            false if short.iter().any(|s| s == id) => From::Short,
            false => From::List,
        };
        found
            .into_iter()
            .map(|s| Choice {
                word: s.id.into(),
                name: s.name.into(),
                more: (s.scientific.into(), s.others.join(", ")),
                from: from(s.id),
                on: held.iter().any(|h| h == s.id),
            })
            .collect()
    }

    /// `Enter`: the chosen line goes onto the clip, or off it; a single value closes the list.
    /// With none chosen it picks nothing, and closes the list after a pick.
    pub(super) fn pick(&mut self) -> Vec<Request> {
        let choices = self.choices();
        let Some(p) = &mut self.picker else { return Vec::new() };
        if !p.chosen {
            if p.picked {
                self.picker = None;
            }
            return Vec::new();
        }
        let Some(choice) = choices.get(p.sel).cloned() else { return Vec::new() };
        match p.what {
            Pick::Location => {
                self.picker = None;
                self.set_all(vec![Value::Location(choice.word)])
            }
            Pick::Operator => {
                self.picker = None;
                self.set_operator(&choice.word)
            }
            Pick::Movements => self.toggle(&choice),
            what @ (Pick::People | Pick::Animals) => {
                p.query.set("");
                (p.sel, p.chosen, p.picked) = (0, false, true);
                if what == Pick::Animals && !choice.on {
                    self.recent.picked(&choice.word);
                }
                self.toggle(&choice)
            }
        }
    }

    /// A digit in the movements: that one on or off.
    pub(super) fn pick_digit(&mut self, c: char) -> Vec<Request> {
        let at = c.to_digit(10).and_then(|n| n.checked_sub(1)).map(|n| n as usize);
        match at.and_then(|i| self.choices().get(i).cloned()) {
            Some(choice) => self.toggle(&choice),
            None => Vec::new(),
        }
    }

    /// Put the choice on every target, or take it off when the first one has it. Each
    /// target's other values stay.
    fn toggle(&mut self, choice: &Choice) -> Vec<Request> {
        let Some(field) = self.picker.as_ref().and_then(|p| p.what.list()) else { return Vec::new() };
        self.change(|log| {
            let mut words = log.value(field).words();
            words.retain(|w| *w != choice.word);
            if !choice.on {
                words.push(choice.word.clone());
            }
            // Words of the field's own list: they are read back as they were written.
            Value::from_words(field, &words).into_iter().collect()
        })
    }

    /// `Backspace` with nothing typed: the last one comes off every target.
    pub(super) fn pick_last_off(&mut self) -> Vec<Request> {
        let Some(field) = self.picker.as_ref().and_then(|p| p.what.list()) else { return Vec::new() };
        let Some(last) = self.shown().value(field).words().pop() else { return Vec::new() };
        self.toggle(&Choice { word: last, name: String::new(), more: Default::default(), from: From::List, on: true })
    }

    /// The mag's camera operator, corrected.
    fn set_operator(&mut self, person: &str) -> Vec<Request> {
        let Some(m) = self.data.mags.get_mut(self.msel) else { return Vec::new() };
        if m.mag.camera_operator == person {
            return Vec::new();
        }
        match Request::log_mag(&m.mag.id, person) {
            Ok(r) => {
                m.mag.camera_operator = person.to_string();
                self.edited();
                vec![r]
            }
            Err(e) => {
                self.note = Some(e.into_msg());
                Vec::new()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::*;
    use super::*;

    #[test]
    fn the_animals_list_has_the_projects_own_first_and_enter_twice_is_done() {
        let mut a = logging();
        press(&mut a, &[key(KeyCode::Down), ch('a')]);
        for s in both(&a) {
            assert!(s.contains("Used in ACME") && s.contains("Catalogue") && s.contains("Panthera leo"), "{s}");
        }
        // Nothing typed and no arrow: Enter picks nothing.
        assert!(!both(&a)[0].contains("▶   Lion") && press(&mut a, &[key(KeyCode::Enter)]).is_empty());
        assert!(a.log.picker.is_some() && a.log.shown().animals.is_empty());
        press(&mut a, &[key(KeyCode::Down)]);
        assert!(both(&a)[0].contains("▶   Lion"), "{}", both(&a)[0]);
        press(&mut a, &typed("liom"));
        assert!(both(&a)[0].contains("Nothing has that name; near it") && a.log.choices()[0].name == "Lion");
        press(&mut a, &[key(KeyCode::Esc), ch('a')]);
        press(&mut a, &typed("painted d"));
        assert_eq!(a.log.choices()[0].name, "African_Wild_Dog");
        let dog = animal(&lists(), "African_Wild_Dog");
        assert_eq!(items(&press(&mut a, &[key(KeyCode::Enter)])).1, [Value::Animals(vec![dog.clone()])]);
        press(&mut a, &typed("lion"));
        assert_eq!(items(&press(&mut a, &[key(KeyCode::Enter)])).1, [Value::Animals(vec![dog.clone(), lion()])]);
        assert_eq!(items(&press(&mut a, &[key(KeyCode::Backspace)])).1, [Value::Animals(vec![dog])]);
        assert!(press(&mut a, &[key(KeyCode::Enter)]).is_empty() && a.log.picker.is_none());
        press(&mut a, &[ch('a')]);
        // What was picked here last comes first, and once.
        let first: Vec<(String, From)> = a.log.choices().into_iter().take(3).map(|c| (c.name, c.from)).collect();
        assert_eq!(first[..2], [("Lion".into(), From::Recent), ("African_Wild_Dog".into(), From::Recent)]);
        assert!(first[2].1 != From::Recent && both(&a)[0].contains("Last picked here"), "{first:?}");
        press(&mut a, &typed("xyzzy"));
        assert!(press(&mut a, &[key(KeyCode::Enter)]).is_empty());
        assert!(both(&a)[0].contains("Not on the list: put the name in a note"), "{}", both(&a)[0]);
    }

    #[test]
    fn movements_people_location_and_operator_are_picked() {
        let mut a = logging();
        press(&mut a, &[key(KeyCode::Down), ch('s')]);
        assert_eq!(items(&press(&mut a, &[ch('1')])).1, [Value::Movements(vec![Movement::Zoom])]);
        assert_eq!(items(&press(&mut a, &[ch('6')])).1, [Value::Movements(vec![Movement::Zoom, Movement::Aerial])]);
        assert_eq!(items(&press(&mut a, &[ch('1')])).1, [Value::Movements(vec![Movement::Aerial])]);
        press(&mut a, &[ch('s'), ch('h')]);
        press(&mut a, &typed("smi"));
        assert_eq!(items(&press(&mut a, &[key(KeyCode::Enter)])).1, [Value::People(vec![JOHN.into()])]);
        press(&mut a, &[key(KeyCode::Esc), ch('g')]);
        let names: Vec<String> = a.log.choices().into_iter().map(|c| c.name).collect();
        assert_eq!(names, ["the mag's (Mana-Pools)", "Mana-Pools"], "not the retired one");
        let acts = press(&mut a, &[key(KeyCode::Down), key(KeyCode::Down), key(KeyCode::Enter)]);
        assert_eq!(items(&acts).1, [Value::Location("Mana-Pools".into())]);
        assert!(a.log.picker.is_none(), "one location is one pick");
        // The camera operator is the mag's: from its pane.
        press(&mut a, &[key(KeyCode::Tab)]);
        assert!(both(&a)[1].contains("Camera operator Ana · Enter corrects it"), "{}", both(&a)[1]);
        press(&mut a, &[key(KeyCode::Enter)]);
        press(&mut a, &typed("john"));
        let reqs = sent(&press(&mut a, &[key(KeyCode::Enter)]));
        assert_eq!((actions(&reqs), reqs[0].logging().unwrap().operator.as_str()), (vec![RequestAction::LogMag], JOHN));
    }
}
