//! What an outside tool offers on the Logging screen (PLAN.md D31, D60): a clip's animals,
//! taken with `y`; and on the server a whole mag's, looked through and applied at once (`i`).

use super::edit::Keep;
use super::{Do, Logbook, Place};
use crate::cliplog::Value;
use crate::imports::apply::Shown;
use crate::imports::{file, Import, Offer, SURE};
use crate::projects::Request;
use crate::tui::nav;
use crate::tui::widgets::{bold, dim, popup_frame, sel};
use crate::util::cut;
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::Line;
use ratatui::Frame;
use std::collections::BTreeSet;

/// `+` and `-` change how sure it must be by this much.
const STEP: u8 = 5;

/// A mag's import being looked through.
#[derive(Debug, Clone, PartialEq)]
pub struct Preview {
    /// Which of the mag's imports.
    at: usize,
    /// The least confidence that is taken, in hundredths.
    least: u8,
    /// The clips left out.
    out: BTreeSet<String>,
    sel: usize,
}

impl Logbook {
    /// The animals offered for a clip that it does not have: the sure ones; when none is
    /// sure, the surest. With the tool that saw each.
    fn offered(&self, clip: &str) -> Vec<(&str, &Offer)> {
        let Some(row) = self.open.clips.iter().find(|c| c.id == clip) else { return Vec::new() };
        let of_clip = |i| -> Vec<(&str, &Offer)> { of(i).filter(|(_, o): &(&str, &Offer)| o.clip == clip).collect() };
        let mut all = of_clip(&self.open.imports);
        all.sort_by_key(|(_, o)| std::cmp::Reverse(o.confidence.unwrap_or(u8::MAX)));
        let sure = all.iter().filter(|(_, o)| o.reaches(SURE)).count();
        all.truncate(sure.max(1));
        let mut seen = BTreeSet::new();
        all.retain(|(_, o)| !row.saved.animals.contains(&o.animal) && seen.insert(o.animal.clone()));
        all
    }

    /// Beside the animals: what `y` would add to the selected clip, or to the marked ones.
    pub(super) fn offered_line(&self) -> Option<String> {
        if !self.marked.is_empty() {
            let n = self.targets().iter().filter(|c| !self.offered(&c.id).is_empty()).count();
            return (n > 0).then(|| format!("y takes what is offered for {n} of them"));
        }
        let offered = self.offered(&self.clip()?.id);
        let (source, _) = *offered.first()?;
        let each: Vec<String> = offered.iter().map(|(_, o)| self.named(o)).collect();
        Some(format!("y takes {} ({source})", each.join(", ")))
    }

    fn named(&self, o: &Offer) -> String {
        let name = self.data.lists.animal(&o.animal).unwrap_or(&o.animal);
        match o.confidence {
            Some(_) => format!("{name} {}", file::shown(o.confidence)),
            None => name.to_string(),
        }
    }

    /// `y`: every target gets the animals offered for it, beside those it has.
    pub(super) fn take_offered(&mut self) -> Vec<Request> {
        let mut changes = Vec::new();
        for c in self.targets() {
            let new: Vec<String> = self.offered(&c.id).into_iter().map(|(_, o)| o.animal.clone()).collect();
            if !new.is_empty() {
                let animals = c.saved.animals.iter().cloned().chain(new).collect();
                changes.push((c.id.clone(), vec![Value::Animals(animals)]));
            }
        }
        if changes.is_empty() {
            self.note = Some("No outside tool offers an animal here that is not logged already".into());
            return Vec::new();
        }
        self.send(changes, Keep::ForUndo)
    }

    /// In the mag list: the selected mag has something to look through.
    pub(super) fn import_line(&self) -> Option<String> {
        let first = self.open.imports.first()?;
        let more = match self.open.imports.len() {
            1 => String::new(),
            n => format!(" (+{})", n - 1),
        };
        let key = if self.place == Place::Server { "i " } else { "" };
        Some(format!("  {key}Import: {}{more} · {}", first.source, first.said()))
    }

    /// `i` in the mag list.
    pub(super) fn open_preview(&mut self) -> Option<Do> {
        self.note = match (self.place, self.open.imports.is_empty()) {
            (_, true) => Some("No outside tool offers anything for this mag".into()),
            (Place::Client, _) => {
                Some("A whole mag's import is applied on the server; y takes what is offered for a clip".into())
            }
            (Place::Server, _) => {
                self.preview = Some(Preview { at: 0, least: SURE, out: BTreeSet::new(), sel: 0 });
                None
            }
        };
        None
    }

    fn previewed(&self) -> Option<(&Preview, &Import)> {
        let p = self.preview.as_ref()?;
        Some((p, self.open.imports.get(p.at)?))
    }

    /// The clips the import has something for: its number, its file, what it would gain.
    fn gains(&self) -> Vec<Gain<'_>> {
        let Some((p, i)) = self.previewed() else { return Vec::new() };
        i.clips()
            .into_iter()
            .filter_map(|id| {
                let c = self.open.clips.iter().find(|c| c.id == id)?;
                let offers = i.adds(&c.id, &c.saved.animals, p.least).collect();
                Some(Gain { clip: &c.id, number: c.number, rel: &c.rel, offers, kept: !p.out.contains(id) })
            })
            .collect()
    }

    pub(super) fn preview_key(&mut self, k: KeyEvent) -> Option<Do> {
        let rows: Vec<String> = self.gains().iter().map(|g| g.clip.to_string()).collect();
        let imports = self.open.imports.len().max(1);
        let p = self.preview.as_mut()?;
        match k.code {
            KeyCode::Esc => self.preview = None,
            c if nav::moves(c) => p.sel = nav::step(c, p.sel, rows.len()),
            KeyCode::Tab if imports > 1 => {
                *p = Preview { at: (p.at + 1) % imports, least: p.least, out: BTreeSet::new(), sel: 0 };
            }
            KeyCode::Char('+') => p.least = (p.least + STEP).min(100),
            KeyCode::Char('-') => p.least = p.least.saturating_sub(STEP),
            KeyCode::Char(' ') => {
                if let Some(id) = rows.get(p.sel).filter(|id| !p.out.remove(*id)) {
                    p.out.insert(id.clone());
                }
            }
            KeyCode::Enter => return self.apply_preview(),
            _ => {}
        }
        None
    }

    fn apply_preview(&mut self) -> Option<Do> {
        let clips: Vec<String> =
            self.gains().iter().filter(|g| g.kept && !g.offers.is_empty()).map(|g| g.clip.to_string()).collect();
        if clips.is_empty() {
            return None;
        }
        let (p, i) = self.previewed()?;
        let shown = Shown { source: i.source.clone(), sha256: i.sha256.clone(), least: p.least };
        let made = Request::log_import(&self.open_of, clips, shown);
        self.preview = None;
        self.undo.clear();
        match made {
            Ok(r) => Some(Do::Submit(vec![r])),
            Err(e) => {
                self.note = Some(e.into_msg());
                None
            }
        }
    }
}

fn of(imports: &[Import]) -> impl Iterator<Item = (&str, &Offer)> {
    imports.iter().flat_map(|i| i.offers.iter().map(move |o| (i.source.as_str(), o)))
}

/// A clip in the preview.
struct Gain<'a> {
    clip: &'a str,
    number: i64,
    rel: &'a str,
    offers: Vec<&'a Offer>,
    kept: bool,
}

/// The preview, over the screen.
pub(super) fn draw(f: &mut Frame, area: Rect, l: &Logbook) {
    let Some((p, i)) = l.previewed() else { return };
    let gains = l.gains();
    let taken: Vec<&Gain> = gains.iter().filter(|g| g.kept && !g.offers.is_empty()).collect();
    let values: usize = taken.iter().map(|g| g.offers.len()).sum();
    let width = area.width.saturating_sub(16).min(112);
    let w = width.saturating_sub(4) as usize;
    let at = crate::time::stored_when(&i.created);
    let mut lines = vec![
        Line::raw(format!("{} · created {at}", i.said())),
        Line::raw(format!(
            "Minimum confidence  {}    {values_n} would be added to {items}",
            file::shown(Some(p.least)),
            values_n = crate::util::count(values, "value"),
            items = crate::util::count(taken.len(), "item")
        )),
        Line::raw(""),
        Line::styled(format!("      {:<10}{:<26}would add (animal)", "item", "camera file"), dim()),
    ];
    let rows = (area.height.saturating_sub(12) as usize).clamp(1, 16);
    let start = p.sel.saturating_sub(rows - 1);
    for (n, g) in gains.iter().enumerate().skip(start).take(rows) {
        let names: Vec<String> = g.offers.iter().map(|o| l.named(o)).collect();
        let adds = match (g.offers.is_empty(), g.kept) {
            (true, _) => "(nothing new that sure)".to_string(),
            (false, true) => names.join(", "),
            (false, false) => format!("left out: {}", names.join(", ")),
        };
        let tick = if g.kept { "[x]" } else { "[ ]" };
        let file = g.rel.rsplit('/').next().unwrap_or(g.rel);
        let text = format!("{}{tick} Clip_{:03}  {:<26}{adds}", sel(n == p.sel), g.number, cut(file, 25));
        let style = match (n == p.sel, g.kept && !g.offers.is_empty()) {
            (true, _) => bold(),
            (false, true) => Style::default(),
            (false, false) => dim(),
        };
        lines.push(Line::styled(cut(&text, w), style));
    }
    let below = gains.len().saturating_sub(start + rows);
    lines.push(Line::styled(
        if below > 0 {
            format!("      ↓ {items}", items = crate::util::count(below, "more item"))
        } else {
            String::new()
        },
        dim(),
    ));
    lines.push(Line::raw("Only added: nothing a person logged is replaced or removed. All of it or none."));
    let other = if l.open.imports.len() > 1 { " · Tab next import" } else { "" };
    lines.push(Line::styled(
        format!("↑↓ item · Space leave out / put back · + - confidence{other} · Enter apply · Esc close"),
        dim(),
    ));
    popup_frame(f, area, &format!("Import: {}", i.source), lines, width);
}

#[cfg(test)]
mod tests {
    use super::super::tests::*;
    use super::*;

    fn offered() -> App {
        let mut a = logging();
        let bird = animal(&lists(), "Bird");
        let o = |n, animal: &str, c| Offer { clip: clip_id(n), animal: animal.into(), confidence: c };
        a.log.open.imports = vec![Import {
            source: "speciesnet".into(),
            created: "2026-12-26T10:00:00Z".into(),
            sha256: "ab".repeat(32),
            offers: vec![
                o(1, &lion(), Some(97)),
                o(2, &lion(), Some(91)),
                o(2, &bird, Some(84)),
                o(3, &bird, Some(40)),
            ],
        }];
        a
    }

    #[test]
    fn y_adds_the_animals_a_tool_saw_in_the_clip() {
        let mut a = offered();
        assert!(press(&mut a, &[ch('y')]).is_empty(), "clip 1 has its lion");
        assert!(both(&a)[0].contains("No outside tool offers an animal here"));
        press(&mut a, &[key(KeyCode::Down)]);
        for s in both(&a) {
            assert!(s.contains("y takes Lion 0.91, Bird 0.84 (speciesnet)"), "{s}");
        }
        let bird = animal(&lists(), "Bird");
        let got = items(&press(&mut a, &[ch('y')]));
        assert_eq!(got, (vec![2], vec![Value::Animals(vec![lion(), bird.clone()])]));
        assert!(press(&mut a, &[ch('y')]).is_empty() && !both(&a)[1].contains("y takes"));
        // Nothing sure: the surest. It goes back like any value.
        press(&mut a, &[key(KeyCode::Down)]);
        assert!(both(&a)[0].contains("y takes Bird 0.40"));
        assert_eq!(items(&press(&mut a, &[ch('y')])).1, [Value::Animals(vec![bird])]);
        assert_eq!(items(&press(&mut a, &[ctrl_z()])).1, [Value::Animals(vec![])]);
    }

    #[test]
    fn a_whole_import_is_looked_through_and_applied_at_once() {
        let mut a = offered();
        a.log.pane = Pane::Mags;
        assert!(both(&a).iter().all(|s| s.contains("i Import: speciesnet · 4 values for 3")));
        press(&mut a, &[ch('i')]);
        for s in both(&a) {
            assert!(s.contains("2 values would be added to 1 item"), "{s}");
            assert!(s.contains("Minimum confidence  0.80") && s.contains("Clip_002  A001_C002.MP4"), "{s}");
            assert!(s.contains("Lion 0.91, Bird 0.84") && s.contains("nothing new that sure"), "{s}");
        }
        press(&mut a, &[key(KeyCode::Down), ch(' ')]);
        assert!(both(&a)[0].contains("left out: Lion") && press(&mut a, &[key(KeyCode::Enter)]).is_empty());
        press(&mut a, &[ch(' ')]);
        press(&mut a, &[ch('-'); 8]);
        assert!(both(&a)[0].contains("Minimum confidence  0.40"));
        let acts = press(&mut a, &[key(KeyCode::Enter)]);
        let [Action::Submit(reqs)] = acts.as_slice() else { panic!("{acts:?}") };
        let b = reqs[0].logging().unwrap();
        assert_eq!((b.items.clone(), b.mag.as_str()), (vec![clip_id(2), clip_id(3)], MAG));
        assert_eq!(b.import.as_ref().unwrap().render(), format!("speciesnet {} 0.40", "ab".repeat(32)));
        assert!(a.log.preview.is_none());
        // On a client only y.
        a.log.place = Place::Client;
        assert!(press(&mut a, &[ch('i')]).is_empty() && a.log.preview.is_none());
        assert!(both(&a)[1].contains("applied on the server"));
    }
}
