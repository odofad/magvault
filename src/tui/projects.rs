//! The list of projects, one for the Projects screen and the Library (Forgejo issues 35 and
//! 51), so that the two never differ: what waits for an answer first, then the open and the
//! closed projects, one row each.

use super::widgets::{dim, sel};
use crate::client::temps::Known;
use crate::projects::store::{Kind, ProjectStatus, FROM_FIELD, UNASSIGNED_ID};
use crate::util::{count, cut};
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::Frame;

/// The groups, in the order they are listed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Group {
    Waiting,
    Open,
    Closed,
}

impl Group {
    pub fn heading(self) -> &'static str {
        match self {
            Group::Waiting => "Waiting for you",
            Group::Open => "Open",
            Group::Closed => "Closed",
        }
    }
}

/// Where a project stands in the list. A project from the field waits to be answered, and so
/// do the mags in no project; with none of those, "Unsorted" is the last of the open ones.
pub fn place(kind: Kind, status: ProjectStatus, mags: i64) -> (Group, i64) {
    match (kind, status) {
        (_, ProjectStatus::Closed) => (Group::Closed, 0),
        (Kind::Temp, ProjectStatus::Open) => (Group::Waiting, 0),
        (Kind::Unassigned, ProjectStatus::Open) if mags > 0 => (Group::Waiting, 1),
        (Kind::Unassigned, ProjectStatus::Open) => (Group::Open, 1),
        (Kind::Real, ProjectStatus::Open) => (Group::Open, 0),
    }
}

/// A project's name on a screen: spaces for `_`, the case as it was typed.
pub fn on_screen(id: &str, name: &str) -> String {
    match id == UNASSIGNED_ID {
        true => "Unsorted".into(),
        false => name.replace('_', " "),
    }
}

/// A project of the Library in a sentence: its name alone.
pub fn named(p: &crate::library::rows::LibProject) -> String {
    on_screen(&p.id, &p.name)
}

/// A client's project in a list: its name, and where it is from.
pub fn listed(p: &Known) -> String {
    p.listed_as(&on_screen(&p.id, &p.name))
}

/// A project as the list shows it.
#[derive(Debug, Clone)]
pub struct Row {
    pub name: String,
    pub kind: Kind,
    pub status: ProjectStatus,
    pub mags: i64,
    /// What it asks of a card, for the wider list; empty for the other.
    pub asks: String,
}

impl Row {
    /// What stands at the right, the longest first.
    fn says(&self) -> Vec<String> {
        let mags = count(usize::try_from(self.mags).unwrap_or(0), "mag");
        let first = match self.kind {
            Kind::Temp if self.status == ProjectStatus::Open => format!("{FROM_FIELD} · {mags}"),
            Kind::Unassigned => format!("{mags} in no project"),
            _ if self.asks.is_empty() => mags.clone(),
            _ => format!("{mags} · {}", self.asks),
        };
        vec![first, mags, self.mags.to_string()]
    }

    /// One row of `w` cells: what stands at the right gives way before the name does.
    fn line(&self, mark: &str, w: usize) -> Line<'static> {
        let room = w.saturating_sub(mark.chars().count() + 2);
        let name = self.name.chars().count();
        let all = self.says();
        let fits = all.iter().find(|s| name + 2 + s.chars().count() <= room);
        let says = fits.or(all.last()).cloned().unwrap_or_default();
        let name_w = room.saturating_sub(says.chars().count() + 2);
        Line::from(vec![Span::raw(format!(" {mark}{:<name_w$}  ", cut(&self.name, name_w))), Span::styled(says, dim())])
    }
}

/// The list's lines, `at` selected, and which of them is the selected one.
fn lines(rows: &[Row], at: usize, w: usize) -> (Vec<Line<'static>>, usize) {
    let (mut l, mut here, mut last) = (Vec::new(), 0, None);
    for (i, r) in rows.iter().enumerate() {
        let group = place(r.kind, r.status, r.mags).0;
        if last != Some(group) {
            if last.is_some() {
                l.push(Line::raw(""));
            }
            l.push(Line::styled(format!(" {}", group.heading()), dim()));
            last = Some(group);
        }
        if i == at {
            here = l.len();
        }
        l.push(r.line(sel(i == at), w));
    }
    (l, here)
}

/// The list in `block`, scrolled to the selected project; `none` where there is no project.
pub fn draw(f: &mut Frame, area: Rect, block: ratatui::widgets::Block, rows: &[Row], at: usize, none: &str) {
    let (mut l, here) = lines(rows, at, usize::from(area.width.saturating_sub(2)));
    if rows.is_empty() {
        l.push(Line::styled(format!("  {none}"), dim()));
    }
    let h = usize::from(area.height.saturating_sub(2));
    let skip = (here + 2).saturating_sub(h);
    let l: Vec<Line> = l.into_iter().skip(skip).collect();
    f.render_widget(Paragraph::new(l).block(block), area);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::client::temps::Lock;

    fn row(name: &str, kind: Kind, status: ProjectStatus, mags: i64) -> Row {
        Row { name: name.into(), kind, status, mags, asks: String::new() }
    }

    fn text(rows: &[Row], at: usize, w: usize) -> Vec<String> {
        lines(rows, at, w).0.iter().map(|l| l.to_string().trim_end().to_string()).collect()
    }

    #[test]
    fn what_waits_is_first_then_the_open_and_the_closed_one_row_each() {
        let mut rows = [
            row("Unsorted", Kind::Unassigned, ProjectStatus::Open, 12),
            row("Lions At Home", Kind::Real, ProjectStatus::Open, 41),
            row("Night Drive", Kind::Temp, ProjectStatus::Open, 3),
            row("Karoo", Kind::Real, ProjectStatus::Closed, 1),
        ];
        rows.sort_by_key(|r| place(r.kind, r.status, r.mags));
        let want = [
            " Waiting for you",
            "   Night Drive     from the field · 3 mags",
            "   Unsorted          12 mags in no project",
            "",
            " Open",
            " ▶ Lions At Home                   41 mags",
            "",
            " Closed",
            "   Karoo                             1 mag",
        ];
        assert_eq!(text(&rows, 2, 43), want);
        assert_eq!(lines(&rows, 2, 43).1, 5);
        let narrow = text(&rows, 0, 24);
        assert_eq!(narrow[1], " ▶ Night Drive   3 mags", "the count alone where it is tight");
        assert_eq!(
            text(&[row("A Very Long Project Name", Kind::Real, ProjectStatus::Open, 3)], 9, 22)[1].chars().count(),
            21
        );
    }

    #[test]
    fn a_clients_list_says_where_a_project_is_from_in_the_servers_words() {
        let known = |kind, lock| listed(&Known { id: "x".into(), name: "Night_Drive".into(), kind, lock });
        assert_eq!(known(Kind::Temp, Lock::Free), "Night Drive · made here");
        assert_eq!(known(Kind::Temp, Lock::Pending(2)), "Night Drive · made here");
        assert_eq!(known(Kind::Temp, Lock::OnServer), "Night Drive · from the field");
        assert_eq!(known(Kind::Real, Lock::Real), "Night Drive");
        let none =
            Known { id: UNASSIGNED_ID.into(), name: "Unassigned".into(), kind: Kind::Unassigned, lock: Lock::OnServer };
        assert_eq!(listed(&none), "Unsorted");
    }

    #[test]
    fn with_nothing_unsorted_nothing_waits() {
        assert_eq!(place(Kind::Unassigned, ProjectStatus::Open, 0).0, Group::Open);
        assert_eq!(on_screen(UNASSIGNED_ID, "Unassigned"), "Unsorted");
        assert_eq!(on_screen("x", "Lions_At_Home"), "Lions At Home");
    }
}
