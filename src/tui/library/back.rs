//! `u` in the Library: a cold mag back on the server (PLAN.md D66; Forgejo issue 53, screen
//! 1). One still in the recycle bin comes back at once; for one on its zmags only, the
//! question says first whether there is room and which zmag to dock. `x` on a mag that is
//! coming back takes the request back.

use super::Library;
use crate::library::store::{Asker, PullStatus};
use crate::mag::store::MagStatus;
use crate::projects::Request;
use crate::tui::look::{DONE, FAILED, NOT_YET, NOW};
use crate::tui::question::Question;
use crate::tui::widgets::{bad, cut, dim, good, key_words, look_mark};
use crate::util::human;
use crate::zmag::asks::Needs;
use ratatui::text::{Line, Span};

/// The question: which mags, and what they need.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Back {
    /// Their ids.
    pub mags: Vec<String>,
    /// The mag's name, or how many.
    pub name: String,
    pub needs: Needs,
    /// The zmags docked here now; `None`: they could not be read.
    pub docked: Option<Vec<String>>,
}

/// One line of the question.
struct Need {
    mark: &'static str,
    what: String,
    says: String,
}

impl Library {
    /// `u`: the cold mags among the marked ones, or the selected one, that nobody here asked
    /// for yet, with their name.
    pub fn back(&mut self) -> Option<(Vec<String>, String)> {
        let (mut mags, name) = self.acted_on();
        let all = mags.len();
        let status = |id: &str| self.mags.iter().find(|m| m.id == id).map(|m| m.status);
        let asked = |id: &str| self.pulls.get(id).is_some_and(|p| p.asker() == Asker::Person);
        let coming = mags.iter().any(|id| asked(id));
        mags.retain(|id| status(id) == Some(MagStatus::Cold) && !asked(id));
        self.note = match (all, mags.len()) {
            (0, _) => Some("no mag to bring back".into()),
            (_, 0) if coming => Some("it is asked for already".into()),
            (_, 0) => Some("nothing to bring back: it is on the server".into()),
            _ => None,
        };
        let name = match mags.len() {
            n if n == all => name,
            1 => "the cold one of them".into(),
            n => format!("the {n} cold ones of them"),
        };
        (!mags.is_empty()).then(|| (mags, crate::mag::shown::on_screen(&name)))
    }

    /// Are all of `mags` still on the server, in the recycle bin? Then nothing is copied and
    /// nothing is asked.
    pub fn in_bin(&self, mags: &[String]) -> bool {
        mags.iter().all(|m| self.hot.contains(m))
    }

    /// `x` on a mag that a person asked back: the question to take the request back, and its
    /// request. `None`: the selected mag is not one, or mags are marked.
    pub fn cancel_ask(&self) -> Option<Question> {
        let m = self.mag().filter(|_| self.marked.is_empty())?;
        let p = self.pulls.get(&m.id).filter(|p| p.asker() == Asker::Person && p.status != PullStatus::Pulling)?;
        let name = crate::mag::shown::on_screen(&self.name_of(m));
        let text = vec![format!("Leave {name} on its zmags?"), format!("It was {}.", p.asked())];
        Some(Question { text, yes: "leave it there", reqs: vec![Request::pull_cancel(&p.id).ok()?] })
    }

    /// What a mag's row says while it is on its way back: `○ coming back · dock zmag-03`.
    pub(super) fn coming(&self, id: &str) -> Option<String> {
        let p = self.pulls.get(id)?;
        Some(match p.status {
            PullStatus::Pulling => format!("{NOW} coming back from {}", p.zmag_id),
            _ => format!("{NOT_YET} coming back · {}", p.waits_for()),
        })
    }
}

impl Back {
    /// A request for each mag.
    pub fn requests(&self) -> Vec<Request> {
        self.mags.iter().filter_map(|m| Request::mag_pull(m, "").ok()).collect()
    }

    /// There is room, and every mag has a zmag to come from.
    pub fn can(&self) -> bool {
        self.lines().iter().all(|n| n.mark != FAILED)
    }

    fn lines(&self) -> [Need; 2] {
        [self.room(), self.zmag()]
    }

    fn room(&self) -> Need {
        let what = "Room on the server".to_string();
        match self.needs.free {
            None => Need { mark: NOT_YET, what, says: "not known: the server looks before it copies".into() },
            Some(free) if free < self.needs.size => {
                Need { mark: FAILED, what, says: format!("{} more is needed", human(self.needs.size - free)) }
            }
            Some(free) => Need { mark: DONE, what, says: format!("{} free", human(free)) },
        }
    }

    fn zmag(&self) -> Need {
        let need = |mark, what: String, says: &str| Need { mark, what, says: says.into() };
        let ways = &self.needs.zmags;
        if ways.iter().any(Vec::is_empty) {
            return need(FAILED, "No zmag has a whole copy".into(), "see the Zmag manager");
        }
        let here = |z: &String| self.docked.as_ref().is_some_and(|d| d.contains(z));
        let ready = ways.iter().filter(|w| w.iter().any(here)).count();
        match ways.as_slice() {
            [one] => match (one.iter().find(|z| here(z)), &self.docked) {
                (Some(z), _) => need(DONE, format!("{z} is docked"), ""),
                (None, None) => need(NOT_YET, format!("Dock {}", one.join(" or ")), "not known if it is docked"),
                (None, _) => {
                    let says = if one.len() > 1 { "neither is docked now" } else { "not docked now" };
                    need(NOT_YET, format!("Dock {}", one.join(" or ")), says)
                }
            },
            all if ready == all.len() => need(DONE, "Their zmags are docked".into(), ""),
            all => need(NOT_YET, "Dock their zmags".into(), &format!("{ready} of {} can come now", all.len())),
        }
    }

    /// The popup's lines.
    pub fn panel(&self) -> Vec<Line<'static>> {
        let mut l = vec![Line::raw(""), Line::raw(format!("  {} · {}", cut(&self.name, 56), human(self.needs.size)))];
        l.push(Line::raw(""));
        let lines = self.lines();
        let docked = lines[1].mark == DONE;
        for n in &lines {
            let style = match n.mark {
                DONE => good(),
                FAILED => bad(),
                _ => look_mark(),
            };
            l.push(Line::from(vec![
                Span::styled(format!("  {}  ", n.mark), style),
                Span::raw(format!("{:<31}", cut(&n.what, 30))),
                Span::styled(n.says.clone(), dim()),
            ]));
        }
        l.push(Line::raw(""));
        let text: &[&str] = match (self.can(), docked) {
            (false, _) => &["It cannot come back now."],
            (true, true) => &["It is copied back and checked by itself. You can leave this screen."],
            (true, false) => &[
                "It is copied back and checked by itself when one is docked.",
                "You can leave this screen; the dashboard says which zmag to dock.",
            ],
        };
        l.extend(text.iter().map(|t| Line::styled(format!("  {t}"), dim())));
        l.push(Line::raw(""));
        l.push(key_words(if self.can() { "  Enter ask for it · Esc not now" } else { "  Esc back" }));
        l
    }
}

#[cfg(test)]
mod tests {
    use super::super::fixtures::*;
    use super::*;
    use crate::library::store::OpenPull;
    use crate::projects::RequestAction;

    fn library() -> Library {
        let mut l = Library::default();
        fill(&mut l);
        l
    }

    fn text(b: &Back) -> String {
        let row = |l: &Line| l.spans.iter().map(|s| s.content.as_ref()).collect::<String>() + "\n";
        b.panel().iter().map(row).collect()
    }

    fn back(zmags: &[&[&str]], docked: &[&str]) -> Back {
        let own = |z: &[&str]| z.iter().map(|z| z.to_string()).collect::<Vec<_>>();
        Back {
            mags: zmags.iter().map(|_| COLD.to_string()).collect(),
            name: "a mag".into(),
            needs: Needs { size: 100, free: Some(5000), zmags: zmags.iter().map(|z| own(z)).collect() },
            docked: Some(own(docked)),
        }
    }

    #[test]
    fn only_a_cold_mag_that_nobody_asked_for_is_brought_back() {
        let mut l = library();
        assert_eq!(l.back(), None);
        assert!(l.note.as_deref().unwrap().contains("on the server"), "{:?}", l.note);
        l.marked = [WARM.to_string(), COLD.to_string()].into();
        assert_eq!(l.back().unwrap(), (vec![COLD.to_string()], "the cold one of them".into()));
        l.marked.clear();
        l.msel = 1;
        assert_eq!(l.back().unwrap().0, [COLD]);
        assert!(!l.in_bin(&[COLD.into()]));
        l.hot.insert(COLD.into());
        assert!(l.in_bin(&[COLD.into()]));
        assert!(l.cancel_ask().is_none() && l.coming(COLD).is_none());
        l.pulls.insert(COLD.into(), pull("anna", ""));
        assert_eq!(l.back(), None);
        assert_eq!(l.note.as_deref(), Some("it is asked for already"));
        assert_eq!(l.coming(COLD).unwrap(), "○ coming back · dock zmag-03 or zmag-07");
        let Question { text: question, reqs, .. } = l.cancel_ask().unwrap();
        assert!(question[1].contains("asked by anna"), "{question:?}");
        assert_eq!(reqs[0].action, RequestAction::PullCancel);
        // An export's request, or a program's, is not a person's to take back here; asking
        // beside it keeps the mag coming when that one ends.
        for p in [pull("anna", "an-export"), pull("program speciesnet", "")] {
            l.pulls.insert(COLD.into(), p);
            assert!(l.cancel_ask().is_none() && l.back().is_some());
        }
    }

    fn pull(by: &str, export: &str) -> OpenPull {
        OpenPull {
            id: X.into(),
            mag_id: COLD.into(),
            folder: "20250412_55d0aa".into(),
            export_id: export.into(),
            export_name: String::new(),
            by: by.into(),
            reason: String::new(),
            asked_at: "2026-12-24T10:00:00Z".into(),
            zmag_id: "zmag-03".into(),
            held_by: "zmag-03 or zmag-07".into(),
            status: PullStatus::DockNeeded,
        }
    }

    #[test]
    fn the_question_says_whether_there_is_room_and_which_zmag_to_dock() {
        let two: &[&str] = &["zmag-03", "zmag-07"];
        let b = back(&[two], &["zmag-01"]);
        let t = text(&b);
        assert!(t.contains("✓  Room on the server") && t.contains("○  Dock zmag-03 or zmag-07"), "{t}");
        assert!(t.contains("neither is docked now") && t.contains("Enter ask for it"), "{t}");
        assert_eq!((b.requests().len(), b.requests()[0].action), (1, RequestAction::MagPull));
        let t = text(&back(&[two], &["zmag-07"]));
        assert!(t.contains("✓  zmag-07 is docked") && !t.contains("when one is docked"), "{t}");
        let t = text(&back(&[two, &["zmag-01"]], &["zmag-01"]));
        assert!(t.contains("○  Dock their zmags") && t.contains("1 of 2 can come now"), "{t}");
        let none = back(&[&[]], &["zmag-01"]);
        assert!(!none.can() && text(&none).contains("✖  No zmag has a whole copy"));
        let mut full = back(&[two], &["zmag-07"]);
        full.needs.free = Some(40);
        let t = text(&full);
        assert!(!full.can() && t.contains("✖  Room on the server") && t.contains("60 B more is needed"), "{t}");
        assert!(t.contains("Esc back") && !t.contains("Enter"), "{t}");
        full.needs.free = None;
        full.docked = None;
        assert!(full.can(), "not known is not no: serve looks again\n{}", text(&full));
    }
}
