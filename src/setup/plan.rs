//! The drives a new server would use: every empty one of the most common size, as one pool
//! with the layout D33 gives for their number. The person may leave one out or take one in;
//! there is no layout to choose.

use crate::shared::setup_rules::{erase_words, shown_drive};
use crate::shared::zmag_rules::{layouts_for, room, ZLayout, MAX_DRIVES};
use crate::zmag::drives::RawDrive;

/// A drive of the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    pub drive: RawDrive,
    pub taken: bool,
    /// Why Magvault left it out by itself.
    pub why: Option<&'static str>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Plan {
    pub drives: Vec<Choice>,
    /// The pool of another server that is opened here, by its number: then no drive is erased.
    pub moved: Option<String>,
    /// Who becomes the administrator, when it is not the person who sits here.
    pub admin: Option<String>,
    /// What was wrong with the server before.
    pub before: Before,
}

/// What a server's health was before the steps, which the last check compares with.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Before {
    /// It is a new one: nothing may be wrong.
    #[default]
    New,
    /// These were wrong already.
    Had(Vec<String>),
    /// It did not run, or did not say.
    Unknown,
}

impl Before {
    /// The server as it is now.
    pub fn now() -> Before {
        use crate::health::{path, read, Check, NOT_RUNNING};
        match read(&path(), crate::time::now_secs()) {
            Check::Ok => Before::Had(Vec::new()),
            Check::Problems(p) if p != [NOT_RUNNING] => Before::Had(p),
            Check::Problems(_) | Check::Unreadable(_) => Before::Unknown,
        }
    }
}

/// Two drives sold as one size differ by less than a hundredth.
fn same_size(a: u64, b: u64) -> bool {
    a.abs_diff(b) < a.max(b) / 100
}

impl Plan {
    /// Magvault's own proposal.
    pub fn of(raw: Vec<RawDrive>) -> Plan {
        let healthy = |d: &&RawDrive| !d.failing;
        let alike = |size: u64| raw.iter().filter(healthy).filter(|d| same_size(d.size, size)).count();
        // The most common size; of two as common, the larger.
        let size = raw.iter().filter(healthy).map(|d| d.size).max_by_key(|s| (alike(*s), *s)).unwrap_or_default();
        let mut taken = 0;
        let choose = |drive: RawDrive| {
            let why = match () {
                () if drive.failing => Some("failing: it cannot be used"),
                () if !same_size(drive.size, size) => Some("left out: another size"),
                () if taken == MAX_DRIVES => Some("left out: a pool has 12 drives at most"),
                () => None,
            };
            taken += usize::from(why.is_none());
            Choice { drive, taken: why.is_none(), why }
        };
        Plan { drives: raw.clone().into_iter().map(choose).collect(), ..Plan::default() }
    }

    /// Leave a drive out, or take it in. A failing one stays out.
    pub fn turn(&mut self, at: usize) {
        let Some(c) = self.drives.get_mut(at).filter(|c| !c.drive.failing) else { return };
        c.taken = !c.taken;
        c.why = None;
    }

    pub fn taken(&self) -> impl Iterator<Item = &RawDrive> {
        self.drives.iter().filter(|c| c.taken).map(|c| &c.drive)
    }

    pub fn count(&self) -> usize {
        self.taken().count()
    }

    /// The archive's own pool survives two dead drives from 4 on: until a mag is on two
    /// zmags it is only here.
    pub fn layout(&self) -> Option<ZLayout> {
        let offered = layouts_for(self.count());
        offered.iter().find(|l| **l == ZLayout::Raidz2).or(offered.first()).copied()
    }

    /// Enough drives for a pool that survives the loss of one.
    pub fn ready(&self) -> bool {
        self.layout().is_some()
    }

    /// About how much footage goes on them, in bytes.
    pub fn room(&self) -> u64 {
        let sizes: Vec<u64> = self.taken().map(|d| d.size).collect();
        self.layout().map_or(0, |l| room(l, &sizes))
    }

    /// The smallest drive's size, where the taken ones differ: each is used at that size.
    pub fn used_at(&self) -> Option<u64> {
        let (min, max) = (self.taken().map(|d| d.size).min()?, self.taken().map(|d| d.size).max()?);
        (!same_size(min, max)).then_some(min)
    }

    /// `any two of the six drives may fail and nothing is lost`.
    pub fn safety(&self) -> String {
        let n = self.count();
        let lost = self.layout().map_or(0, |l| l.survives(n));
        let drives = if n == 2 {
            "either of the two drives".to_string()
        } else {
            format!("any {} of the {} drives", number(lost), number(n))
        };
        format!("{drives} may fail and nothing is lost")
    }

    /// What the person types before these are erased.
    pub fn words(&self) -> String {
        erase_words(self.count())
    }

    /// The helper's arguments.
    pub fn args(&self) -> Vec<String> {
        let layout = self.layout().map(|l| l.word().to_string());
        layout.into_iter().chain(self.taken().map(|d| shown_drive(&d.name, d.size, &d.serial))).collect()
    }

    /// The drives sent are found failing by the helper, by the serial in its refusal: take
    /// them out. Whether one was.
    pub fn failing(&mut self, serial: &str) -> bool {
        let found = self.drives.iter_mut().filter(|c| c.drive.serial == serial);
        found.fold(false, |_, c| {
            c.drive.failing = true;
            (c.taken, c.why) = (false, Some("failing: it cannot be used"));
            true
        })
    }
}

/// `six`; a number above twelve in digits.
pub fn number(n: usize) -> String {
    const WORDS: [&str; 13] =
        ["no", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve"];
    WORDS.get(n).map_or_else(|| n.to_string(), |w| (*w).to_string())
}

#[cfg(test)]
mod tests {
    use super::super::samples;
    use super::*;

    #[test]
    fn the_most_common_size_is_taken_and_the_layout_follows_the_number() {
        let mut p = Plan::of(samples::drives());
        assert_eq!((p.count(), p.layout(), p.words().as_str()), (6, Some(ZLayout::Raidz2), "erase 6 drives"));
        assert_eq!(p.drives[2].why, Some("left out: another size"));
        assert_eq!(p.safety(), "any two of the six drives may fail and nothing is lost");
        assert_eq!(p.args()[..2], ["raidz2", "sdb:16000900661248:ZL2A1B7K"]);
        assert_eq!(p.args().len(), 7);
        assert!((61..=63).contains(&(p.room() / 1_000_000_000_000)));
        // The small one in: every drive counts as large as it.
        p.turn(2);
        assert_eq!((p.count(), p.used_at()), (7, Some(4_000_787_030_016)));
        p.turn(2);
        for i in [0, 1, 3] {
            p.turn(i);
        }
        assert_eq!((p.layout(), p.used_at()), (Some(ZLayout::Raidz1), None));
        p.turn(4);
        assert_eq!(p.safety(), "either of the two drives may fail and nothing is lost");
        p.turn(5);
        assert!(!p.ready() && p.room() == 0);
    }

    #[test]
    fn a_failing_drive_goes_out_and_cannot_come_back() {
        let mut p = Plan::of(samples::drives());
        assert!(p.failing("ZL2A1C03") && !p.failing("another"));
        p.turn(1);
        assert_eq!((p.count(), p.drives[1].why), (5, Some("failing: it cannot be used")));
    }

    #[test]
    fn a_pool_has_twelve_drives_at_most() {
        let one = samples::drives().remove(0);
        let many: Vec<RawDrive> = (0..14).map(|i| RawDrive { serial: i.to_string(), ..one.clone() }).collect();
        let p = Plan::of(many);
        assert_eq!((p.count(), p.drives[12].why), (12, Some("left out: a pool has 12 drives at most")));
        assert_eq!((number(12), number(13)), ("twelve".to_string(), "13".to_string()));
    }
}
