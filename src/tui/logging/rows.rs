//! The rows of the Logging screen's list, and the way through them. A clip or a photo is a
//! row; a burst is one row for all its photos (PLAN.md D40) and holds them under it while it
//! is open. It is open as long as the cursor is in it. Looking closer goes photo by photo.

use super::{Do, Logbook, Pane};
use crate::cliplog::{Field, Kind};
use crate::projects::Request;
use crate::tui::nav;
use std::collections::{BTreeSet, HashMap};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum What {
    One,
    /// Closed: the row stands for all its photos.
    Burst,
    /// The heading of the open burst: the cursor goes past it.
    Opened,
    /// A photo of the open burst.
    Inside,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Row {
    pub what: What,
    /// Its clips' or photos' places in the list, in order.
    pub items: Vec<usize>,
}

impl Logbook {
    pub(super) fn rows(&self) -> Vec<Row> {
        let mut rows: Vec<Row> = Vec::new();
        let mut at: HashMap<i64, usize> = HashMap::new();
        for (i, c) in self.open.clips.iter().enumerate() {
            match c.burst().map(|b| (b, at.get(&b).copied())) {
                Some((_, Some(row))) => {
                    rows[row].items.push(i);
                    rows[row].what = What::Burst;
                    continue;
                }
                Some((b, None)) => at.insert(b, rows.len()),
                None => None,
            };
            rows.push(Row { what: What::One, items: vec![i] });
        }
        if !self.inside {
            return rows;
        }
        if let Some(r) = rows.iter().position(|r| r.what == What::Burst && r.items.contains(&self.csel)) {
            rows[r].what = What::Opened;
            let photos = rows[r].items.iter().map(|&i| Row { what: What::Inside, items: vec![i] }).collect::<Vec<_>>();
            rows.splice(r + 1..r + 1, photos);
        }
        rows
    }

    /// The rows the cursor goes to, and which it is on.
    fn stops(&self) -> (Vec<Row>, usize) {
        let mut rows = self.rows();
        rows.retain(|r| r.what != What::Opened);
        let at = rows.iter().position(|r| r.items.contains(&self.csel)).unwrap_or(0);
        (rows, at)
    }

    /// The photos of the burst the cursor is on or in, by their places; empty for one that is
    /// in none.
    pub(super) fn burst(&self) -> Vec<usize> {
        let Some(b) = self.clip().and_then(|c| c.burst()) else { return Vec::new() };
        let of = self.open.clips.iter().enumerate().filter(|(_, c)| c.burst() == Some(b));
        Some(of.map(|(i, _)| i).collect::<Vec<_>>()).filter(|all| all.len() > 1).unwrap_or_default()
    }

    /// What the cursor is on: a closed burst's photos, or the one clip or photo.
    pub(super) fn under_cursor(&self) -> Vec<usize> {
        let burst = if self.inside { Vec::new() } else { self.burst() };
        match burst.is_empty() {
            true => (self.csel..self.open.clips.len()).take(1).collect(),
            false => burst,
        }
    }

    /// Put the cursor on item `i`. A burst it comes to from outside is a closed row.
    pub(super) fn select_clip(&mut self, i: usize) -> Vec<Request> {
        if i == self.csel || i >= self.open.clips.len() {
            return Vec::new();
        }
        let before = self.clip().and_then(|c| c.burst());
        let out = self.leave_clip();
        self.csel = i;
        self.closer &= self.kind() == Kind::Photo;
        let burst = self.burst();
        let same = self.inside && self.clip().and_then(|c| c.burst()) == before;
        self.inside = !burst.is_empty() && (self.closer || same);
        if !self.inside {
            self.csel = burst.first().copied().unwrap_or(i);
        }
        if !self.fields().contains(&self.field) {
            self.field = Field::Type;
        }
        out
    }

    /// `d` rows on; looking closer, `d` photos.
    pub(super) fn move_by(&mut self, d: i32) -> Vec<Request> {
        if !self.closer {
            let (rows, at) = self.stops();
            let to = rows.get(nav::go(at, d, rows.len())).map(|r| r.items[0]);
            return to.map(|i| self.select_clip(i)).unwrap_or_default();
        }
        let is_photo = |i: &usize| self.open.clips[*i].kind() == Kind::Photo;
        let photos: Vec<usize> = (0..self.open.clips.len()).filter(is_photo).collect();
        let at = photos.iter().position(|i| *i == self.csel).unwrap_or(0);
        photos.get(nav::go(at, d, photos.len())).map(|&i| self.select_clip(i)).unwrap_or_default()
    }

    /// The next row with something that is not logged, from the cursor on and round the end:
    /// where the cursor goes.
    pub(super) fn next_unlogged(&self) -> Option<usize> {
        let open = |i: &usize| !self.open.clips[*i].saved.is_logged();
        if self.closer {
            let n = self.open.clips.len();
            return (1..=n).map(|k| (self.csel + k) % n).find(open);
        }
        let (rows, at) = self.stops();
        (1..=rows.len()).map(|k| &rows[(at + k) % rows.len()]).find(|r| r.items.iter().any(&open)).map(|r| r.items[0])
    }

    /// `→` on a closed burst opens it, `←` in an open one closes it; looking closer they go to
    /// the photo after and the one before.
    pub(super) fn sideways(&mut self, d: i32) -> Vec<Request> {
        if self.closer {
            return self.move_by(d);
        }
        let burst = self.burst();
        let Some(&first) = burst.first() else { return Vec::new() };
        if d < 0 && self.inside {
            (self.inside, self.csel) = (false, first);
        } else if d > 0 {
            self.inside = true;
        }
        self.pane = Pane::Clips;
        Vec::new()
    }

    /// `Space` on a photo: the picture on the whole screen, and back.
    pub(super) fn look(&mut self) -> Option<Do> {
        self.closer = !self.closer;
        if self.closer {
            self.pane = Pane::Clips;
            self.inside = !self.burst().is_empty();
        }
        None
    }

    /// `m`: the marks of what is under the cursor go on, or off when all of it has one.
    pub(super) fn turn_mark(&mut self) {
        let ids = self.ids_under_cursor();
        if ids.is_subset(&self.marked) {
            self.marked.retain(|id| !ids.contains(id));
        } else {
            self.marked.extend(ids);
        }
    }

    pub(super) fn ids_under_cursor(&self) -> BTreeSet<String> {
        self.under_cursor().into_iter().map(|i| self.open.clips[i].id.clone()).collect()
    }

    /// The fields the item under the cursor has.
    pub(super) fn fields(&self) -> Vec<Field> {
        let of_video = |f: &Field| matches!(f, Field::Movements | Field::SlowMotion);
        Field::ALL.iter().copied().filter(|f| self.kind() == Kind::Video || !of_video(f)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::*;

    /// The numbers under the cursor.
    fn on(a: &App) -> Vec<i64> {
        a.log.under_cursor().iter().map(|i| a.log.open.clips[*i].number).collect()
    }

    #[test]
    fn a_burst_is_one_row_until_it_is_opened_and_closes_behind_the_cursor() {
        let mut a = photos();
        let (down, up) = (key(KeyCode::Down), key(KeyCode::Up));
        press(&mut a, &[down, down]);
        assert_eq!(on(&a), [4, 5, 6, 7]);
        for s in both(&a) {
            assert!(s.contains("○ Burst 004-007 · 4 photos") && !s.contains("Photo_005"), "{s}");
            assert!(s.contains("Clips and photos") && s.contains("→ opens the burst"), "{s}");
        }
        // Every key on the closed row is for all of it.
        assert_eq!(items(&press(&mut a, &[ch('l')])), (vec![4, 5, 6, 7], vec![Value::Type(Some(ClipType::Landscape))]));
        press(&mut a, &[ch('2')]);
        assert!(both(&a)[1].contains("✓ Burst 004-007 · Landscape_Mana-"), "{}", both(&a)[1]);
        press(&mut a, &[key(KeyCode::Right), down, ch('r')]);
        assert_eq!(items(&press(&mut a, &[ch('4')])), (vec![5], vec![Value::Rating(Some(4))]), "one photo of it");
        for s in both(&a) {
            assert!(crate::tui::testing::row_has(&s, "▶ ✓     005"), "{s}");
            assert!(s.contains("← closes the burst") && s.contains("★★★★☆ 1"), "{s}");
        }
        // Down past its last photo it closes; a value there is the next row's.
        press(&mut a, &[down, down, down]);
        assert_eq!((on(&a), a.log.inside), (vec![8], false));
        press(&mut a, &[up]);
        assert_eq!(on(&a), [4, 5, 6, 7], "a closed row again");
        press(&mut a, &[key(KeyCode::Right), down, key(KeyCode::Left)]);
        assert_eq!((on(&a), a.log.csel), (vec![4, 5, 6, 7], 3));
        // Read again from the database: the open burst stays open.
        press(&mut a, &[key(KeyCode::Right), down]);
        let same = a.log.open.clone();
        a.log.set_clips(MAG, same, Fresh::Current);
        assert_eq!(on(&a), [5]);
    }

    #[test]
    fn next_and_undo_go_to_the_row_and_marks_are_a_rows() {
        let mut a = photos();
        press(&mut a, &[ch('n')]);
        assert_eq!(on(&a), [3]);
        press(&mut a, &[ch('n')]);
        assert_eq!(on(&a), [4, 5, 6, 7]);
        press(&mut a, &[ch('n'), ch('n'), ch('n')]);
        assert_eq!(on(&a), [3], "round the end, past what is logged");
        press(&mut a, &[with(KeyCode::Down, KeyModifiers::SHIFT)]);
        assert_eq!(a.log.marked.len(), 5);
        press(&mut a, &[ch('m')]);
        assert_eq!(a.log.marked.len(), 1, "the burst's went");
        press(&mut a, &[key(KeyCode::Esc), key(KeyCode::Right), ch('b')]);
        press(&mut a, &[key(KeyCode::Home)]);
        press(&mut a, &[ctrl_z()]);
        assert_eq!(on(&a), [4, 5, 6, 7], "the closed row of what went back");
        assert!(both(&a)[0].contains("Undone on photo 004: Type"), "{}", both(&a)[0]);
    }

    #[test]
    fn looking_closer_goes_photo_by_photo_and_every_logging_key_works() {
        let mut a = photos();
        press(&mut a, &[key(KeyCode::Down), key(KeyCode::Down), ch(' '), key(KeyCode::Right)]);
        assert_eq!(on(&a), [5]);
        for s in both(&a) {
            assert!(s.contains("Burst 004-007") && s.contains("photo 2 of 4 in burst 004-007"), "{s}");
            assert!(s.contains("Photo_005  → Wildlife_Lion_Wide_005 when accepted") && !s.contains(" Mags "), "{s}");
            assert!(!s.contains("In brackets"), "nothing here is in brackets: {s}");
        }
        assert_eq!(items(&press(&mut a, &[ch('p')])).0, [5]);
        press(&mut a, &[ch('d')]);
        assert!(both(&a)[0].contains(" Description ") && a.log.is_covered());
        press(&mut a, &[key(KeyCode::Esc), key(KeyCode::Tab), key(KeyCode::End)]);
        assert!(a.log.closer && on(&a) == [8] && a.log.pane == Pane::Clips);
        press(&mut a, &[key(KeyCode::Left)]);
        assert!(on(&a) == [7] && a.log.inside, "a burst it comes to is open");
        press(&mut a, &[key(KeyCode::Esc)]);
        assert!(!a.log.closer && a.log.pane == Pane::Clips && on(&a) == [7]);
        // The next one to log is a clip: that is not looked at closer.
        a.log.open.clips.iter_mut().filter(|c| c.number < 9).for_each(|c| c.saved = lion_wide());
        press(&mut a, &[ch(' '), ch('n')]);
        assert_eq!((on(&a), a.log.closer), (vec![9], false));
    }

    #[test]
    fn a_photo_has_its_own_keys_and_a_value_goes_to_one_kind_only() {
        let mut a = photos();
        for k in ['j', 'k', '[', ']', '.', 's', 'z', 'o', 'i'] {
            assert!(press(&mut a, &[ch(k)]).is_empty() && a.log.note.is_none() && a.log.picker.is_none(), "{k}");
        }
        press(&mut a, &[key(KeyCode::Tab), key(KeyCode::Tab)]);
        let fields: Vec<Field> = (0..7)
            .map(|_| {
                let f = a.log.field;
                press(&mut a, &[key(KeyCode::Down)]);
                f
            })
            .collect();
        assert!(!fields.contains(&Field::Movements) && !fields.contains(&Field::SlowMotion), "{fields:?}");
        a.log.pane = Pane::Clips;
        a.log.marked = [clip_id(1), clip_id(3), clip_id(8)].into();
        assert_eq!(items(&press(&mut a, &[ch('l')])).0, [3, 8]);
        for s in both(&a) {
            assert!(s.contains("2 photos marked; 1 clip left as they are"), "{s}");
        }
        press(&mut a, &[key(KeyCode::Up)]);
        press(&mut a, &[ch('l')]);
        assert!(a.log.note.as_deref().unwrap().contains("No player"), "on a clip it plays");
        a.log.marked.remove(&clip_id(1));
        a.log.note = None;
        assert!(press(&mut a, &[ch('w')]).is_empty() && both(&a)[0].contains("2 photos marked: go to one of them"));
    }

    #[test]
    fn a_photo_is_suggested_only_what_a_photo_had_and_a_burst_keeps_what_it_has() {
        let mut a = photos();
        press(&mut a, &[key(KeyCode::Down), key(KeyCode::Down), key(KeyCode::Right), ch('l'), key(KeyCode::Left)]);
        let (from, values) = a.log.suggested().unwrap();
        assert_eq!((from, values.len()), (2, 3), "{values:?}");
        for s in both(&a) {
            assert!(s.contains("Enter keeps Wildlife, Wide, Lion") && s.contains("(Wide?)"), "{s}");
        }
        press(&mut a, &[key(KeyCode::Enter)]);
        let kind = |i: usize| a.log.open.clips[i].saved.kind;
        assert_eq!((kind(3), kind(4)), (Some(ClipType::Landscape), Some(ClipType::Wildlife)));
        assert_eq!(on(&a), [8], "and on");
    }
}
