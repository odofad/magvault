//! What happened to this computer's mags, for the dashboard's "Lately" (PLAN.md D65): the
//! last things, newest last, in a file of their own. The log has all of it and more; no
//! screen reads a log line's words to know what happened.

use super::state;
use crate::config::ClientConfig;
use crate::error::{Context, Result};
use crate::textfile;
use std::path::Path;

const FORMAT: &str = "magvault-lately/1";
/// More than the pane shows; what is older is in the log.
const KEPT: usize = 30;

/// One kind of thing that happens to a mag here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum What {
    /// Copied from the card to this computer and checked.
    Dumped,
    /// Copied from the card to both field drives and checked.
    DumpedToSet,
    /// Copied from this computer to both field drives as well.
    OnSet,
    /// The server has committed it.
    OnServer,
    /// It could not be sent now.
    Waits,
    /// Its copy on this computer went, two backups being there.
    Left,
    /// Its footage is not what the project asks (`detail`: how).
    NotAsAsked,
    /// A card was not dumped (`about`: the card, not a mag).
    NotDumped,
}

const WORDS: [(What, &str); 8] = [
    (What::Dumped, "dumped"),
    (What::DumpedToSet, "dumped-to-set"),
    (What::OnSet, "on-set"),
    (What::OnServer, "on-server"),
    (What::Waits, "waits"),
    (What::Left, "left"),
    (What::NotAsAsked, "not-as-asked"),
    (What::NotDumped, "not-dumped"),
];

impl What {
    fn word(self) -> &'static str {
        WORDS.iter().find(|(w, _)| *w == self).map_or("", |(_, word)| word)
    }
}

/// One line of the file: `<time> | <what> | <mag folder or card> | <detail>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub at: i64,
    pub what: What,
    pub about: String,
    pub detail: String,
}

fn parse(text: &str) -> Vec<Entry> {
    let entry = |l: &str| {
        let mut f = l.splitn(4, " | ");
        let at = crate::time::parse_iso(f.next()?)?;
        let word = f.next()?;
        let what = WORDS.iter().find(|(_, w)| *w == word)?.0;
        Some(Entry { at, what, about: f.next()?.into(), detail: f.next().unwrap_or("").into() })
    };
    text.lines().filter_map(entry).collect()
}

/// The things that happened, oldest first; none when there is no file yet.
///
/// # Errors
/// The file cannot be read, or a newer build wrote it.
pub fn read(cc: &ClientConfig) -> Result<Vec<Entry>> {
    let path = state::LATELY.at(cc);
    if !path.exists() {
        return Ok(Vec::new());
    }
    let text = std::fs::read_to_string(&path).ctx(format!("cannot read {}", path.display()))?;
    Ok(parse(textfile::versioned(&text, FORMAT).map_err(crate::error::Error::new)?))
}

/// Remember that `what` happened to `about`. A mag that waits is tried again and again: the
/// same thing said again replaces the line before. Best effort: the mag comes first, so a
/// failure is a line in the log.
pub fn note(cc: &ClientConfig, what: What, about: &str, detail: &str) {
    if let Err(e) = keep(&state::LATELY.at(cc), what, about, detail) {
        crate::log::Log::new(&cc.logs).warn("system", &format!("the dashboard's list was not written: {}", e.msg()));
    }
}

/// The card at `src` was not dumped.
pub fn card_not_dumped(cc: &ClientConfig, src: &Path) {
    note(cc, What::NotDumped, &src.file_name().unwrap_or(src.as_os_str()).to_string_lossy(), "");
}

fn keep(path: &Path, what: What, about: &str, detail: &str) -> Result<()> {
    textfile::rewrite(path, FORMAT, |text| {
        let body = textfile::versioned(text.unwrap_or(""), FORMAT).map_err(crate::error::Error::new)?;
        let one_line = |s: &str| crate::util::esc(s).replace(" | ", " / ");
        let (about, detail) = (one_line(about), one_line(detail));
        let mut all = parse(body);
        all.retain(|e| !(e.what == what && e.about == about));
        all.push(Entry { at: crate::time::now_secs(), what, about, detail });
        let lines = all
            .iter()
            .skip(all.len().saturating_sub(KEPT))
            .map(|e| format!("{} | {} | {} | {}\n", crate::time::iso_utc(e.at), e.what.word(), e.about, e.detail));
        let text: String = std::iter::once(textfile::version_line(FORMAT)).chain(lines).collect();
        textfile::atomic_write(path, text.as_bytes())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_things_are_kept_and_the_same_thing_said_again_once() {
        let dir = crate::testkit::scratch("lately");
        let cc = ClientConfig::for_tests(&dir);
        assert_eq!(read(&cc).unwrap(), [], "no file yet");
        note(&cc, What::Dumped, "mag-a", "");
        note(&cc, What::Waits, "mag-a", "");
        note(&cc, What::NotAsAsked, "mag-a", "50 fps | not 25");
        note(&cc, What::Waits, "mag-a", "");
        let said: Vec<(What, String)> = read(&cc).unwrap().into_iter().map(|e| (e.what, e.detail)).collect();
        assert_eq!(
            said,
            [(What::Dumped, String::new()), (What::NotAsAsked, "50 fps / not 25".into()), (What::Waits, String::new())]
        );
        for n in 0..40 {
            note(&cc, What::OnServer, &format!("mag-{n}"), "");
        }
        let all = read(&cc).unwrap();
        assert_eq!((all.len(), all[KEPT - 1].about.as_str()), (KEPT, "mag-39"));
    }

    #[test]
    fn a_newer_builds_file_is_an_error_and_is_not_written_over() {
        let dir = crate::testkit::scratch("lately-newer");
        let cc = ClientConfig::for_tests(&dir);
        let path = state::LATELY.at(&cc);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "format: magvault-lately/9\nx\n").unwrap();
        assert!(read(&cc).is_err());
        note(&cc, What::Dumped, "mag-a", "");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "format: magvault-lately/9\nx\n");
    }
}
