//! The health file's lines in plain words (issue 52, point 11): what is so, and under it what
//! to do, with its key where there is one. The table is `docs/sop/server-health.md`.

/// One line of the Health block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shown {
    /// Footage is at risk: these stand first.
    pub risk: bool,
    pub says: String,
    pub todo: String,
}

const LOG: &str = "v, the log, says why";
const DRIVE: &str = "put a new drive in its place: z, then p";

/// The health file's line as a person reads it.
pub fn explain(line: &str) -> Shown {
    let (says, todo) = at_risk(line)
        .or_else(|| unprotected(line))
        .or_else(|| not_working(line))
        .unwrap_or_else(|| (line.to_string(), LOG.to_string()));
    Shown { risk: at_risk(line).is_some(), says, todo }
}

/// What it says, and what to do about it.
type Words = (String, String);

/// `line` between `start` and `end`.
fn within<'a>(line: &'a str, start: &str, end: &str) -> Option<&'a str> {
    line.strip_prefix(start)?.strip_suffix(end)
}

fn at_risk(line: &str) -> Option<Words> {
    if let Some(mag) = line.strip_prefix(crate::health::IN_MAG) {
        let says = format!("{mag} has files that are not as they came from the card");
        return Some((says, "h shows which copies are good and puts them back; delete nothing".into()));
    }
    if let Some(serial) = within(line, "drive ", " failing") {
        return Some((format!("the drive with serial number {serial} is failing"), DRIVE.into()));
    }
    if let Some((_, state)) = line.strip_prefix("server pool ").and_then(|l| l.split_once(' ')) {
        return Some(match state {
            "DEGRADED" => ("a drive of this server failed or is missing; nothing is lost yet".into(), DRIVE.into()),
            _ => (format!("the server's own drives do not work ({state})"), "z, then p shows which".into()),
        });
    }
    if let Some((zmag, state)) = line.split_once(" pool ") {
        return Some(match state {
            "DEGRADED" => (format!("a drive of {zmag} failed or is missing; nothing is lost yet"), DRIVE.into()),
            _ => (format!("{zmag} cannot be used ({state})"), "z, then p shows which drives".into()),
        });
    }
    if let Some((mag, zmag)) = within(line, "copy of ", " suspect").and_then(|l| l.rsplit_once(" on ")) {
        let todo = format!("dock {zmag}: the mag is copied there again by itself");
        return Some((format!("the copy of {mag} on {zmag} is not good"), todo));
    }
    let (mag, zmag) = within(line, "copy of ", " failed")?.rsplit_once(" to ")?;
    Some((format!("{mag} could not be copied to {zmag}"), format!("it is tried again every day; {LOG}")))
}

fn unprotected(line: &str) -> Option<Words> {
    if let Some((part, how)) = line.split_once(" dataset shared over ") {
        let part = if part == "db" { "database" } else { part };
        let todo = "stop sharing it: only exports may be shared";
        return Some((format!("other computers can reach the {part} over the network ({how})"), todo.into()));
    }
    let (says, todo) = match line {
        "mags without two zmag copies" => (
            "some mags have been without two cold copies for more than a week",
            "dock a primary and a backup zmag: the copies are made by themselves",
        ),
        "database not copied for 3 days" => ("the database was not copied for three days", LOG),
        crate::health::DATABASE_SNAPSHOT_OLD => {
            ("no snapshot of the database was taken for a day", "f, then s sets the snapshots up again")
        }
        _ => return None,
    };
    Some((says.into(), todo.into()))
}

fn not_working(line: &str) -> Option<Words> {
    if let Some(root) = within(line, "root ", " missing") {
        let name = super::settings::name_of(root).to_lowercase();
        return Some((
            format!("the folder of the {name} is not here"),
            "o opens the server's drives and starts it again".into(),
        ));
    }
    if let Some(why) = line.strip_prefix("database not read: ") {
        return Some((format!("the database cannot be read: {why}"), "o opens the server's drives again".into()));
    }
    if let Some(mag) = within(line, "encode of ", " failed") {
        let says = format!("the proxies of {mag} could not be made; the footage is fine");
        return Some((says, "t, then Enter on it, tries it again".into()));
    }
    if let Some(program) = within(line, "inbox of ", " closed to serve") {
        let says = format!("the program {program} closed its folder, so its requests cannot be read");
        return Some((says, "k, then s opens it again".into()));
    }
    if line == crate::health::NOT_RUNNING {
        let says = "the server is not running: nothing is taken in, copied or encoded";
        return Some((says.into(), "o starts it again; what clients dump waits there safely".into()));
    }
    if line == "catalogue not updating" {
        return Some(("other programs see old information".into(), LOG.into()));
    }
    let what = line.strip_suffix(" not read")?;
    Some((format!("Magvault could not look at the {what}, so it may not be well"), LOG.into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_line_of_the_health_file_says_what_is_so_and_what_to_do() {
        let of = |line: &str| {
            let s = explain(line);
            (s.risk, format!("{} > {}", s.says, s.todo))
        };
        for (line, risk, want) in [
            ("integrity problem in mag A", true, "A has files that are not as they came from the card > h shows"),
            ("drive Z1 failing", true, "the drive with serial number Z1 is failing > put a new drive"),
            ("server pool vault DEGRADED", true, "a drive of this server failed or is missing; nothing is lost yet >"),
            ("zmag-02 pool DEGRADED", true, "a drive of zmag-02 failed"),
            ("zmag-02 pool SUSPENDED", true, "zmag-02 cannot be used (SUSPENDED) >"),
            ("copy of A on B on zmag-02 suspect", true, "the copy of A on B on zmag-02 is not good > dock zmag-02:"),
            ("copy of A to zmag-02 failed", true, "A could not be copied to zmag-02 > it is tried again every day"),
            ("mags without two zmag copies", false, "some mags have been without two cold copies"),
            ("database not copied for 3 days", false, "the database was not copied for three days > v,"),
            ("db snapshot too old", false, "no snapshot of the database was taken for a day > f, then s"),
            ("db dataset shared over NFS", false, "other computers can reach the database over the network (NFS) >"),
            ("serve not running", false, "the server is not running: nothing is taken in, copied or encoded > o"),
            ("root mags missing", false, "the folder of the mags is not here > o opens"),
            ("database not read: broken", false, "the database cannot be read: broken >"),
            ("encode of A failed", false, "the proxies of A could not be made; the footage is fine > t, then Enter"),
            ("inbox of stix closed to serve", false, "the program stix closed its folder"),
            ("zfs pools not read", false, "Magvault could not look at the zfs pools, so it may not be well >"),
            ("catalogue not updating", false, "other programs see old information >"),
            ("something new", false, "something new > v, the log, says why"),
        ] {
            let (r, said) = of(line);
            assert!(said.starts_with(want), "{line}: {said}");
            assert_eq!(r, risk, "{line}");
        }
    }
}
