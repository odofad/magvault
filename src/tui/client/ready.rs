//! "Ready for the field" (PLAN.md D64, docs/sop/field-shoot.md §1): what a person would check
//! before leaving, checked by Magvault and shown on the dashboard; and what waits on this
//! computer, the first of it named on the dashboard's Next line.

use super::app::App;
use super::data::{ServerState, Snapshot};
use crate::client::staging::DumpStatus;
use crate::fieldset::{self, FieldSet, SetStatus};
use crate::util::human;

/// The room a day of cards needs where this computer has not dumped more in a day: one
/// large card.
const A_CARD: u64 = 128_000_000_000;
/// Seconds the clock may differ from the server's.
const CLOCK_OFF: i64 = 60;

/// How a line stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stand {
    /// It has its tick.
    Good,
    /// Something is to be done.
    ToDo,
    /// This computer cannot tell: not a thing to do.
    Unknown,
}

/// One line of the pane. With a tick: the good state, and its proof. Without: what is so,
/// and what to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Check {
    pub stand: Stand,
    pub what: String,
    pub says: String,
}

fn good(what: impl Into<String>, proof: impl Into<String>) -> Check {
    Check { stand: Stand::Good, what: what.into(), says: proof.into() }
}

fn to_do(what: impl Into<String>, todo: impl Into<String>) -> Check {
    Check { stand: Stand::ToDo, what: what.into(), says: todo.into() }
}

fn unknown(what: impl Into<String>, why: impl Into<String>) -> Check {
    Check { stand: Stand::Unknown, what: what.into(), says: why.into() }
}

/// The checks are for a computer that takes cards: a logger's workstation does not show them.
pub fn shown(snap: &Snapshot) -> bool {
    snap.dumped_here || !snap.sets.is_empty() || !snap.drives.is_empty() || !snap.cards.is_empty()
}

/// Every check, in the order a person would make them.
pub fn checks(app: &App) -> Vec<Check> {
    let snap = &app.snap;
    let mut all = vec![server(snap), lists(snap, app.now()), waits(app), room(snap), clock(snap, app.now())];
    if snap.sets.is_empty() {
        all.push(to_do("No field drives are connected", "connect both, or prepare a pair on Ingest (i, then o)"));
    }
    all.extend(snap.sets.iter().map(drives));
    all
}

/// The line under the list.
pub fn verdict(checks: &[Check]) -> String {
    let left = checks.iter().filter(|c| c.stand == Stand::ToDo).count();
    match left {
        0 if checks.iter().any(|c| c.stand == Stand::Unknown) => {
            "Ready, as far as this computer can tell without the server.".into()
        }
        0 => "Ready for the field.".into(),
        n => format!("{} to do before this computer is ready for the field.", many(n, "thing", "things")),
    }
}

fn server(snap: &Snapshot) -> Check {
    match &snap.server {
        ServerState::Ready(_) => good("The server answers", ""),
        ServerState::Connecting => unknown("The server is being asked", "one moment"),
        ServerState::Offline(..) => to_do("The server is not reached", "check the network on this computer"),
        ServerState::NoAccess(_) => to_do("The server does not let this computer in", "ask for a code, then s, c"),
        ServerState::CommitterDown(..) => to_do("The server is not taking mags", "tell the admin"),
        ServerState::NotConfigured => to_do("No server is set up", "ask the admin to join this computer"),
    }
}

fn lists(snap: &Snapshot, now: i64) -> Check {
    let what = "Projects, places and people are";
    let Some(at) = snap.lists_at else {
        return to_do("Projects, places and people are missing", "they come when the server is reached");
    };
    let days = day_number(now) - day_number(at);
    if days > 0 {
        return to_do(
            format!("{what} {} old", many(days as usize, "day", "days")),
            "they refresh when the server is reached",
        );
    }
    let ago = match (now - at).max(0) / 60 {
        0 => "just now".to_string(),
        m if m < 60 => format!("{} ago", many(m as usize, "minute", "minutes")),
        m => format!("{} ago", many(m as usize / 60, "hour", "hours")),
    };
    good(format!("{what} fresh"), format!("fetched {ago}"))
}

/// The day of `secs` by this computer's clock, counted.
fn day_number(secs: i64) -> i64 {
    let (y, m, d) = crate::time::local_date(secs);
    crate::time::days_from_civil(y, m, d)
}

fn waits(app: &App) -> Check {
    match app.pending_total() {
        0 => good("Nothing waits from the last shoot", ""),
        n => to_do(
            format!("{} for the server", wait(n)),
            format!("leave Magvault open until {} sent", if n == 1 { "it is" } else { "they are" }),
        ),
    }
}

fn room(snap: &Snapshot) -> Check {
    let free = snap.staging_usage.1;
    let says = format!("{} free", human(free));
    match free / snap.busiest_day.max(A_CARD) {
        _ if snap.catalogue_unread.is_some() => {
            unknown("Room for cards is not compared", format!("{says} · the copy of the catalogue cannot be read"))
        }
        0 => to_do("Little room left for cards", format!("{says} · mags leave once the server has them")),
        // How many days that is, only this computer's own past can say.
        _ if snap.busiest_day == 0 => good("Room for cards on this computer", says),
        1 => good("Room for cards on this computer", format!("{says}, about a day of cards")),
        n => good("Room for cards on this computer", format!("{says}, about {n} days of cards")),
    }
}

fn clock(snap: &Snapshot, now: i64) -> Check {
    let here = crate::time::when(now);
    match snap.clock_off {
        None => unknown("The clock is not compared", format!("{here} on this computer")),
        Some(off) if off.abs() <= CLOCK_OFF => good("The clock is right", format!("{here}, the server agrees")),
        Some(off) => {
            let by = match off.unsigned_abs() / 60 {
                m if m < 120 => many(m as usize, "minute", "minutes"),
                m => many(m as usize / 60, "hour", "hours"),
            };
            to_do(format!("The clock is {by} off the server's"), "tell the admin")
        }
    }
}

fn drives(s: &FieldSet) -> Check {
    let (label, size) = (&s.label, human(s.set_size));
    match &s.status {
        _ if s.not_read().is_some() => to_do(
            format!("{label} was filled under another login and cannot be read from here yet"),
            "i, then Enter on it in Targets",
        ),
        SetStatus::Incomplete(why) | SetStatus::Inconsistent(why) => {
            to_do(format!("{label} is not ready: {why}"), "see Targets on Ingest (i)")
        }
        SetStatus::Valid if s.mags.is_empty() && s.access.other_login => to_do(
            format!("{label} was prepared under another login"),
            "it can be read and sent from here, not added to",
        ),
        SetStatus::Valid if s.mags.is_empty() => {
            good("The field drives are in and good", format!("{label} · 2 drives · {size} each"))
        }
        SetStatus::Valid if s.pending().is_empty() && !s.access.sent_here.is_empty() => good(
            format!("{label}: {} on the server", mags(s.mags.len())),
            "connect it once under the login that filled it, to empty it".to_string(),
        ),
        SetStatus::Valid if s.pending().is_empty() => to_do(
            format!("{label} still holds {}", mags(s.mags.len())),
            "all safe on the server · c empties both drives",
        ),
        SetStatus::Valid => to_do(
            format!("{label} holds {} not yet on the server", mags(s.pending().len())),
            "leave Magvault open until they are sent",
        ),
    }
}

fn many(n: usize, one: &str, more: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { more })
}

fn mags(n: usize) -> String {
    many(n, "mag", "mags")
}

fn wait(n: usize) -> String {
    format!("{} {}", mags(n), if n == 1 { "waits" } else { "wait" })
}

impl App {
    /// The first field set whose mags are all on the server: it may be emptied.
    pub fn clean_due(&self) -> Option<&FieldSet> {
        self.snap.sets.iter().find(|s| fieldset::clean_allowed(s).is_ok())
    }

    /// What waits on this computer, the first thing first, each with its key.
    pub fn waiting(&self) -> Vec<String> {
        let mut out = Vec::new();
        let cards = self.snap.cards.iter().zip(&self.snap.dump);
        if let Some((c, _)) = cards.into_iter().find(|(_, d)| **d == DumpStatus::NotDumped) {
            let camera = c.camera.as_ref().map_or("camera not recognised", |(_, name)| name);
            out.push(format!("A card is in the reader: {camera}, {}, not dumped yet.   i ingests it.", human(c.bytes)));
        }
        if let Some(line) = self.unsent() {
            out.push(line);
        }
        if let Some(s) = self.clean_due() {
            out.push(format!("{} can be emptied: {} safe on the server.   c", s.label, mags(s.mags.len())));
        }
        if self.snap.to_log > 0 {
            out.push(format!("{} to be logged.   g", wait(self.snap.to_log)));
        }
        out
    }

    /// The mags the server does not have yet, and what becomes of them.
    fn unsent(&self) -> Option<String> {
        let n = self.pending_total();
        match (&self.snap.server, n) {
            (ServerState::CommitterDown(..), _) => {
                Some("The server is not taking mags right now. They wait here, safely. Tell the admin.".into())
            }
            (_, 0) => None,
            (ServerState::Ready(_), n) => Some(format!("{} for the server; sending starts by itself.", wait(n))),
            (ServerState::NotConfigured, n) => Some(format!("{} here: no server is set up.", wait(n))),
            (_, n) => Some(format!("{} for the server, safely: sent when it answers.", wait(n))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fieldset::MagState;
    use crate::tui::client::tests::*;

    const NOW: i64 = 1_800_000_000;

    fn ready() -> App {
        let mut s = snapshot();
        s.lists_at = Some(NOW - 240);
        s.clock_off = Some(2);
        s.staging_usage = (0, 700 * GB);
        s.busiest_day = 200 * GB;
        s.sets = vec![set("FIELD-A", None)];
        let mut app = App::new(s, Vec::new());
        app.clock = Some(NOW);
        app
    }

    /// The one line that starts so, with how it stands.
    fn line(app: &App, what: &str) -> (Stand, String) {
        let all = checks(app);
        let c = all.iter().find(|c| c.what.starts_with(what)).unwrap_or_else(|| panic!("{what}: {all:?}"));
        (c.stand, c.says.clone())
    }

    #[test]
    fn a_computer_that_is_ready_has_every_tick() {
        let app = ready();
        assert!(checks(&app).iter().all(|c| c.stand == Stand::Good), "{:?}", checks(&app));
        let s = screen(&app, 120, 36, "ready");
        assert!(s.contains("about 3 days of cards") && s.contains("fetched 4 minutes ago"), "{s}");
        assert!(s.contains("Ready for the field."), "{s}");
    }

    #[test]
    fn a_line_without_its_tick_says_what_is_so_and_what_to_do() {
        use Stand::{ToDo, Unknown};
        let mut app = ready();
        app.snap.lists_at = Some(NOW - 2 * 86_400);
        assert_eq!(line(&app, "Projects, places and people are 2 days old").0, ToDo);
        app.snap.lists_at = None;
        assert_eq!(line(&app, "Projects, places and people are missing").0, ToDo);
        app.snap.clock_off = Some(-14 * 60);
        assert_eq!(line(&app, "The clock is 14 minutes off the server's"), (ToDo, "tell the admin".into()));
        app.snap.staging_usage = (0, 150 * GB);
        assert!(line(&app, "Little room left for cards").1.starts_with("150.0 GB free"));
        app.snap.staging_usage = (0, 700 * GB);
        app.snap.staging_pending = vec![F1.into()];
        assert_eq!(line(&app, "1 mag waits for the server").1, "leave Magvault open until it is sent");
        app.snap.server = ServerState::Offline("h".into(), "gone".into());
        assert_eq!(line(&app, "The server is not reached").0, ToDo);
        app.snap.server = ServerState::NoAccess("h".into());
        assert_eq!(line(&app, "The server does not let this").1, "ask for a code, then s, c");
        app.snap.sets.clear();
        assert!(line(&app, "No field drives").1.contains("prepare a pair"));
        let s = screen(&app, 120, 36, "not-ready");
        assert!(s.contains("5 things to do before this computer is ready for the field."), "{s}");
        // What this computer cannot tell is not a thing to do.
        let mut app = ready();
        app.snap.clock_off = None;
        assert_eq!(line(&app, "The clock is not compared").0, Unknown);
        assert_eq!(verdict(&checks(&app)), "Ready, as far as this computer can tell without the server.");
        app.snap.catalogue_unread = Some("database disk image is malformed".into());
        assert_eq!(line(&app, "Room for cards is not compared").0, Unknown, "room for a card is not room for a day");
    }

    #[test]
    fn a_set_that_is_safe_is_offered_for_emptying_and_one_that_is_not_is_not() {
        let mut app = ready();
        app.snap.sets = vec![set("FIELD-A", Some(MagState::Pending))];
        assert!(app.clean_due().is_none());
        assert!(!app.waiting().iter().any(|l| l.contains("can be emptied")));
        app.snap.sets.push(set("FIELD-B", Some(MagState::Synced)));
        assert_eq!(app.clean_due().unwrap().label, "FIELD-B");
        assert!(app.waiting().contains(&"FIELD-B can be emptied: 1 mag safe on the server.   c".to_string()));
    }

    #[test]
    fn a_loggers_computer_shows_what_waits_to_be_logged_and_no_field_checks() {
        let mut s = snapshot();
        (s.cards, s.dump, s.drives) = (Vec::new(), Vec::new(), Vec::new());
        s.to_log = 3;
        let app = App::new(s, Vec::new());
        assert!(!shown(&app.snap));
        assert_eq!(app.waiting(), ["3 mags wait to be logged.   g"]);
        let d = screen(&app, 120, 36, "dashboard-logger");
        assert!(d.contains("3 mags wait to be logged.   g") && !d.contains("Ready for the field"), "{d}");
    }
}
