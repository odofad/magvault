//! The animals last picked in Logging on this computer, by this account (PLAN.md D60): the
//! picker shows them first. A small file of ids (`magvault-recent-animals/1`), the last one
//! picked first. It only helps: nothing else depends on it.

use crate::error::{Context, Error, Result};
use crate::textfile::{atomic_write, version_line, versioned};
use std::path::{Path, PathBuf};

const FORMAT: &str = "magvault-recent-animals/1";
/// As many as the picker shows before the project's own.
const MOST: usize = 8;
/// Its name in an account's `~/.config/magvault/`, on the server.
const FILE: &str = "recent-animals.txt";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Recent {
    ids: Vec<String>,
    changed: Option<Changed>,
}

/// Something was picked since the file was written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Changed;

/// The file on the server, one for each account; none without a home.
pub fn on_server() -> Option<PathBuf> {
    Some(crate::config::home_pointer()?.with_file_name(FILE))
}

impl Recent {
    /// # Errors
    /// The file is there and cannot be read.
    pub fn read(path: &Path) -> Result<Recent> {
        let what = || format!("cannot read {}", path.display());
        let text = match std::fs::read_to_string(path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Recent::default()),
            Err(e) => return Err(e).ctx(what()),
        };
        let ids = versioned(&text, FORMAT).map_err(Error::new).ctx(what())?;
        let ids = ids.lines().map(str::trim).filter(|l| !l.is_empty()).take(MOST).map(String::from).collect();
        Ok(Recent { ids, changed: None })
    }

    pub fn ids(&self) -> &[String] {
        &self.ids
    }

    /// This one was picked now.
    pub fn picked(&mut self, id: &str) {
        self.ids.retain(|x| x != id);
        self.ids.insert(0, id.to_string());
        self.ids.truncate(MOST);
        self.changed = Some(Changed);
    }

    /// Write it, when something was picked since.
    ///
    /// # Errors
    /// It cannot be written.
    pub fn keep(&mut self, path: &Path) -> Result<()> {
        if self.changed.take().is_none() {
            return Ok(());
        }
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).ctx(format!("cannot create {}", dir.display()))?;
        }
        let ids: String = self.ids.iter().map(|id| format!("{id}\n")).collect();
        atomic_write(path, format!("{}{ids}", version_line(FORMAT)).as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_ones_picked_are_kept_the_newest_first() {
        let dir = crate::testkit::scratch("recent-animals");
        let file = dir.join("magvault").join(FILE);
        let mut r = Recent::read(&file).unwrap();
        r.keep(&file).unwrap();
        assert!(!file.exists(), "nothing was picked");
        for n in 0..10 {
            r.picked(&format!("id{n}"));
        }
        r.picked("id7");
        r.keep(&file).unwrap();
        let again = Recent::read(&file).unwrap();
        assert_eq!(again.ids(), ["id7", "id9", "id8", "id6", "id5", "id4", "id3", "id2"]);
        std::fs::write(&file, "format: magvault-recent-animals/9\nx\n").unwrap();
        assert!(Recent::read(&file).is_err(), "a newer one is not taken for this");
        let _ = std::fs::remove_dir_all(dir);
    }
}
