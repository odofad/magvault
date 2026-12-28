//! A description saved because the window was closed while it was typed (PLAN.md D67): what
//! its clips had before, so that `Ctrl+Z` takes it back when that mag is next opened. A small
//! file (`magvault-logging-closed/1`): the mag, then a line for each clip with its old
//! description. It only helps: the description itself is saved like any other.

use crate::error::{Context, Error, Result};
use crate::textfile::{atomic_write, version_line, versioned};
use std::path::{Path, PathBuf};

const FORMAT: &str = "magvault-logging-closed/1";
/// Its name in an account's `~/.config/magvault/`, on the server.
const FILE: &str = "logging-closed.txt";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Closed {
    pub mag: String,
    /// Each clip's id, and its description before.
    pub was: Vec<(String, String)>,
}

/// The file on the server, one for each account; none without a home.
pub fn on_server() -> Option<PathBuf> {
    Some(crate::config::home_pointer()?.with_file_name(FILE))
}

impl Closed {
    /// # Errors
    /// It cannot be written.
    pub fn write(&self, path: &Path) -> Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).ctx(format!("cannot create {}", dir.display()))?;
        }
        // A description holds no `|` and no line break: `check_text`.
        let was: String = self.was.iter().map(|(id, text)| format!("{id} | {text}\n")).collect();
        atomic_write(path, format!("{}{}\n{was}", version_line(FORMAT), self.mag).as_bytes())
    }

    /// What is there of `mag`, taken: the file goes. `None` when it is of another mag.
    ///
    /// # Errors
    /// The file is there and cannot be read or removed.
    pub fn take(path: &Path, mag: &str) -> Result<Option<Closed>> {
        let what = || format!("cannot read {}", path.display());
        let text = match std::fs::read_to_string(path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e).ctx(what()),
        };
        let mut lines = versioned(&text, FORMAT).map_err(Error::new).ctx(what())?.lines();
        if lines.next().map(str::trim) != Some(mag) {
            return Ok(None);
        }
        let was = lines.filter_map(|l| l.split_once('|')).map(|(id, t)| (id.trim().into(), t.trim().into())).collect();
        std::fs::remove_file(path).ctx(format!("cannot remove {}", path.display()))?;
        Ok(Some(Closed { mag: mag.into(), was }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_there_before_is_given_back_once_and_to_its_own_mag() {
        let dir = crate::testkit::scratch("logging-closed");
        let path = dir.join("new/logging-closed.txt");
        assert_eq!(Closed::take(&path, "m1").unwrap(), None, "nothing was closed");
        let c = Closed { mag: "m1".into(), was: vec![("a".into(), String::new()), ("b".into(), "Sun set".into())] };
        c.write(&path).unwrap();
        assert_eq!(Closed::take(&path, "m2").unwrap(), None);
        assert_eq!(Closed::take(&path, "m1").unwrap(), Some(c));
        assert_eq!(Closed::take(&path, "m1").unwrap(), None, "once");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
