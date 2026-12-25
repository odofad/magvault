//! `z` in the Project manager (PLAN.md D6): send the selected project to a zmag. A popup of
//! the zmags mounted here, each with its free space and how many of the project's mags are on
//! it already (`zmag::view::on_zmags`); Enter asks, then queues a copy of each missing mag
//! (one `zmag-copy` request a mag, as `c` in the Zmag manager). The whole set's size is
//! checked against the free space first. Cold mags are skipped and counted. The admin's
//! only; `magvault zmags project` does the same.

use super::super::*;
use crate::zmag::view::{on_zmags, OnZmag, ZData};

/// The popup: the project, its mag count and the mounted zmags.
#[derive(Debug, Clone, PartialEq)]
pub struct ToZmag {
    pub project: Project,
    /// The Library's marked mags (all in one request), or every mag of the project.
    pub which: Which,
    pub total: usize,
    pub rows: Vec<OnZmag>,
    pub sel: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Which {
    Project,
    Marked,
}

impl ToZmag {
    /// `ACME`, or `ACME (marked mags)`.
    fn label(&self) -> String {
        match self.which {
            Which::Project => self.project.label(),
            Which::Marked => format!("{} (marked mags)", self.project.label()),
        }
    }
}

impl App {
    /// `z`: read the zmags for the selected project (the admin's only; nothing for the
    /// producer, whose keys line does not show it).
    pub(in crate::tui::server) fn send_to_zmag(&mut self) -> Option<Action> {
        if self.producer || self.busy() {
            return None;
        }
        let p = self.selected()?;
        Some(Action::PmZmags(p.id.clone()))
    }

    /// The zmags are read: the popup, or why there is none.
    pub fn zmag_popup_open(&mut self, project: &str, z: &ZData) {
        let Some(p) = self.data.projects.iter().find(|p| p.id == project).cloned() else { return };
        let marks = if self.screen == Screen::Library { self.lib.marks() } else { Vec::new() };
        let which = if marks.is_empty() { Which::Project } else { Which::Marked };
        let mags: Vec<String> = match which {
            Which::Marked => marks,
            Which::Project => self
                .data
                .project_mags
                .get(project)
                .map(|v| v.iter().map(|m| m.id.clone()).collect())
                .unwrap_or_default(),
        };
        let rows = on_zmags(z, &mags);
        self.popup = Some(if rows.is_empty() {
            let mut l = vec![
                "No zmag is mounted here. Plug one in and see it in the Zmag manager (z on the dashboard).".into(),
            ];
            l.extend(z.error.clone());
            Popup::Notice("Send to a zmag".into(), l)
        } else if mags.is_empty() {
            Popup::Notice("Send to a zmag".into(), vec![format!("{} has no mags.", p.label())])
        } else {
            Popup::ToZmag(ToZmag { project: p, which, total: mags.len(), rows, sel: 0 })
        });
    }

    /// The popup's keys: pick a zmag; Enter checks the space and asks.
    pub(in crate::tui::server) fn zmag_popup_key(&mut self, mut t: ToZmag, k: KeyEvent) -> Option<Action> {
        match k.code {
            KeyCode::Esc => return None,
            KeyCode::Up => t.sel = t.sel.saturating_sub(1),
            KeyCode::Down => t.sel = (t.sel + 1).min(t.rows.len().saturating_sub(1)),
            KeyCode::Enter => {
                self.popup = Some(zmag_popup_enter(&t));
                return None;
            }
            _ => {}
        }
        self.popup = Some(Popup::ToZmag(t));
        None
    }
}

/// Enter on a zmag: nothing to send, not enough room, or the question with the requests.
fn zmag_popup_enter(t: &ToZmag) -> Popup {
    let r = &t.rows[t.sel];
    let title = "Send to a zmag".to_string();
    let skipped = if r.cold > 0 { format!(" {} cold mag(s) skipped.", r.cold) } else { String::new() };
    if r.missing.is_empty() {
        return Popup::Notice(
            title,
            vec![format!(
                "Nothing to send: {} of {}'s {} mag(s) are on {}.{skipped}",
                r.here,
                t.label(),
                t.total,
                r.zmag
            )],
        );
    }
    if !r.fits() {
        return Popup::Failed(
            title,
            vec![
                format!("{} missing mag(s) of {} take {}.", r.missing.len(), t.label(), crate::util::human(r.needs())),
                format!("{} has {} free: nothing was queued.", r.zmag, crate::util::human(r.free)),
            ],
        );
    }
    let mut reqs: Vec<Request> = r.missing.iter().filter_map(|(m, _)| Request::zmag_copy(m, &r.zmag).ok()).collect();
    if t.which == Which::Marked {
        // Marked mags are one request: all queued, or none (D7).
        let also: Vec<String> = r.missing.iter().skip(1).map(|(m, _)| m.clone()).collect();
        reqs = reqs.into_iter().take(1).map(|q| q.with_mags(&also)).collect();
    }
    Popup::Confirm {
        text: vec![
            format!(
                "Copy {} mag(s) of {} to {} ({})?{skipped}",
                r.missing.len(),
                t.label(),
                r.zmag,
                crate::util::human(r.needs())
            ),
            format!("{} are there already. Each copy is a job; the Zmag manager shows them.", r.here),
        ],
        reqs,
    }
}

/// The popup's lines.
pub(in crate::tui::server) fn panel(t: &ToZmag) -> super::super::view::Panel {
    let mut l = vec![
        Line::raw(""),
        Line::raw(format!("  Send {} ({} mag(s)) to a zmag mounted here:", t.label(), t.total)),
        Line::raw(""),
    ];
    for (i, r) in t.rows.iter().enumerate() {
        l.push(Line::raw(format!(
            "  {}{:<10}{:>9} free   {} of {} here",
            sel(i == t.sel),
            r.zmag,
            crate::util::human(r.free),
            r.here,
            t.total
        )));
    }
    l.push(Line::raw(""));
    l.push(Line::styled("  ↑↓ pick · Enter copy the missing mags (asks first) · Esc cancel", dim()));
    ("Send to a zmag".into(), l, 84)
}

#[cfg(test)]
mod tests {
    use super::super::super::tests::{admin, app, ch, key, press, screen};
    use super::*;
    use crate::zmag::view::fixture::{project_zmags as zdata, tab};

    fn with_mags(mut a: App) -> App {
        if a.data.projects.is_empty() {
            a.data.projects = app().data.projects.clone();
        }
        let id = a.data.projects[0].id.clone();
        let row = |m: &str| crate::tui::server::app::ProjectMagRow { id: m.into(), ..Default::default() };
        a.data.project_mags.insert(id, ["m1", "m2", "m3", "m4"].map(row).to_vec());
        press(&mut a, &[ch('m')]);
        a
    }

    #[test]
    fn z_is_the_admins_and_queues_the_missing_mags_after_the_space_check() {
        let mut p = with_mags(app());
        assert!(press(&mut p, &[ch('z')]).is_empty(), "the producer: nothing");
        let mut a = with_mags(admin());
        let id = a.data.projects[0].id.clone();
        assert_eq!(press(&mut a, &[ch('z')]), [Action::PmZmags(id.clone())]);
        a.zmag_popup_open(&id, &zdata());
        let s = screen(&a, 150, 42);
        assert!(s.contains("Send ACME (4 mag(s)) to a zmag mounted here:"), "{s}");
        assert!(s.contains("zmag-01") && s.contains("0 of 4 here") && s.contains("1 of 4 here"), "{s}");
        assert!(!s.contains("zmag-03"), "not mounted");
        // zmag-01: 600 bytes missing, 100 free: refused, nothing sent.
        assert!(press(&mut a, &[key(KeyCode::Enter)]).is_empty());
        assert!(matches!(&a.popup, Some(Popup::Failed(_, l)) if l[1].contains("nothing was queued")), "{:?}", a.popup);
        press(&mut a, &[key(KeyCode::Esc), ch('z')]);
        a.zmag_popup_open(&id, &zdata());
        press(&mut a, &[key(KeyCode::Down), key(KeyCode::Enter)]);
        let Some(Popup::Confirm { text, reqs }) = &a.popup else { panic!("{:?}", a.popup) };
        assert!(
            text[0].starts_with("Copy 1 mag(s) of ACME to zmag-02") && text[0].ends_with("1 cold mag(s) skipped."),
            "{text:?}"
        );
        assert_eq!(reqs.len(), 1);
        assert_eq!((reqs[0].action, reqs[0].zmag().unwrap().mag.as_str()), (RequestAction::ZmagCopy, "m2"));
        let acts = press(&mut a, &[ch('y')]);
        assert!(matches!(acts.as_slice(), [Action::Submit(r)] if r.len() == 1), "{acts:?}");
    }

    #[test]
    fn the_librarys_marked_mags_go_in_one_request() {
        let mut a = with_mags(admin());
        let id = a.data.projects[0].id.clone();
        press(&mut a, &[key(KeyCode::Esc), ch('l')]);
        a.lib.mags = ["m1", "m2"]
            .map(|m| crate::mag::store::MagState {
                id: m.into(),
                folder: m.into(),
                status: crate::mag::store::MagStatus::Online,
            })
            .to_vec();
        a.lib.marked = ["m1".to_string(), "m2".to_string()].into();
        let mut z = zdata();
        z.tabs.iter_mut().for_each(|t| t.size = 1 << 40);
        a.zmag_popup_open(&id, &z);
        assert!(screen(&a, 120, 36).contains("Send ACME (marked mags) (2 mag(s)) to a zmag"));
        press(&mut a, &[key(KeyCode::Enter)]);
        let Some(Popup::Confirm { reqs, .. }) = &a.popup else { panic!("{:?}", a.popup) };
        assert_eq!((reqs.len(), reqs[0].zmag().unwrap().also.len()), (1, 1), "{reqs:?}");
    }

    #[test]
    fn with_no_zmag_mounted_it_says_so() {
        let mut a = with_mags(admin());
        let id = a.data.projects[0].id.clone();
        a.zmag_popup_open(
            &id,
            &ZData {
                tabs: vec![tab("zmag-03", 9000, 0, crate::zmag::view::Place::Local { mounted: false })],
                ..Default::default()
            },
        );
        assert!(matches!(&a.popup, Some(Popup::Notice(_, l)) if l[0].starts_with("No zmag is mounted here")));
    }
}
