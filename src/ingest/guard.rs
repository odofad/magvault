//! The staging guard: a staging folder in `incoming/` is locked (flock on its `.lock`
//! file) for the whole ingest and removed with its file list when the ingest fails, so a
//! folder left by a killed ingest can be told from a live one and is reported, never
//! removed.

use super::*;

/// One ingest's footprint in an `incoming/` folder: the staging folder, its rsync list and
/// its lock. The lock file is created and flock-ed before the folder exists and held until
/// the end, so `warn_stale_incoming` never reports a folder whose ingest is still running.
pub struct Staged {
    pub dir: PathBuf,
    pub list: PathBuf,
    lock_path: PathBuf,
    lock: File,
}

impl Staged {
    pub fn create(incoming: &Path, folder: &str) -> Result<Staged> {
        std::fs::create_dir_all(incoming).ctx(format!("cannot create {}", incoming.display()))?;
        let dir = incoming.join(folder);
        let list = incoming.join(format!(".{folder}.files"));
        let lock_path = incoming.join(format!(".{folder}.lock"));
        if dir.exists() || list.exists() || lock_path.exists() {
            crate::bail!("{folder} already exists in incoming/ (UUID collision?); nothing was written");
        }
        let lock = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&lock_path)
            .ctx(format!("cannot create {}", lock_path.display()))?;
        lock.lock().ctx(format!("cannot lock {}", lock_path.display()))?;
        Ok(Staged { dir, list, lock_path, lock })
    }

    /// Remove what is left in `incoming/`. On success the folder has already been renamed
    /// out; on failure it is deleted. The lock file goes last.
    pub fn finish(self, committed: bool) {
        if !committed && self.dir.exists() {
            // Cleanup; a leftover is reported by warn_stale_incoming on the next ingest.
            let _ = std::fs::remove_dir_all(&self.dir);
        }
        // Cleanup of the rsync file list; a leftover is harmless.
        let _ = std::fs::remove_file(&self.list);
        // Cleanup; an unheld lock file is not reported as a running ingest.
        let _ = std::fs::remove_file(&self.lock_path);
        // Closing the file releases the lock anyway.
        let _ = self.lock.unlock();
    }
}

/// Report staging folders left by an ingest that was killed (SIGKILL, power loss): a folder
/// in `incoming/` whose `.lock` is not held by a running ingest. Printed and logged as WARN;
/// cleanup is manual. Folders of ingests still running are skipped.
pub fn warn_stale_incoming(incoming: &Path, log: &Log, ui: &dyn Ui) {
    let Ok(rd) = std::fs::read_dir(incoming) else {
        return;
    };
    let mut entries: Vec<_> = rd.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    let mut items = Vec::new();
    for e in entries {
        let name = e.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') || !e.file_type().map(|t| t.is_dir()).unwrap_or(false) {
            continue;
        }
        let lock = incoming.join(format!(".{name}.lock"));
        let live = match File::open(&lock) {
            Ok(f) => matches!(f.try_lock(), Err(TryLockError::WouldBlock)),
            Err(_) => false,
        };
        // Re-check: a live ingest may have just finished and moved its folder away.
        if live || !e.path().is_dir() {
            continue;
        }
        let mut item = format!("{}/", incoming.join(&name).display());
        for extra in [format!(".{name}.files"), format!(".{name}.lock")] {
            let p = incoming.join(&extra);
            if p.exists() {
                item.push_str(&format!(" + {}", p.display()));
            }
        }
        items.push(item);
    }
    if items.is_empty() {
        return;
    }
    let msg = format!(
        "{} holds {folders} from an interrupted ingest (not in mags/, not in the database; remove by hand)",
        incoming.display(),
        folders = crate::util::count(items.len(), "folder")
    );
    ui.say(&format!("warning: {}", esc(&msg)));
    for i in &items {
        ui.say(&format!("  {}", esc(i)));
    }
    log.write(Level::Warn, "ingest", &msg, &items);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit;
    use crate::ui::tests::Recorder;

    #[test]
    fn a_staging_folder_is_locked_while_its_ingest_runs_and_removed_when_it_fails() {
        let dir = testkit::scratch("ingest-staged");
        let (incoming, logs) = (dir.join("incoming"), dir.join("logs"));
        let st = Staged::create(&incoming, "20261201_a").unwrap();
        std::fs::create_dir(&st.dir).unwrap();
        std::fs::write(&st.list, "A/C1.MP4\0").unwrap();
        assert!(Staged::create(&incoming, "20261201_a").is_err(), "the same folder twice");
        warn_stale_incoming(&incoming, &Log::new(&logs), &Recorder::default());
        assert_eq!(testkit::log_text(&logs), "", "a running ingest is not reported");
        st.finish(false);
        assert_eq!(std::fs::read_dir(&incoming).unwrap().count(), 0, "folder, file list and lock removed");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_committed_staging_folder_leaves_nothing_behind_in_incoming() {
        let dir = testkit::scratch("ingest-committed");
        let incoming = dir.join("incoming");
        let st = Staged::create(&incoming, "20261201_b").unwrap();
        std::fs::create_dir(&st.dir).unwrap();
        std::fs::rename(&st.dir, dir.join("20261201_b")).unwrap();
        st.finish(true);
        assert_eq!(std::fs::read_dir(&incoming).unwrap().count(), 0);
        assert!(dir.join("20261201_b").is_dir(), "the committed folder is not touched");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_folder_left_by_a_killed_ingest_is_reported_as_one_warning_and_kept() {
        let dir = testkit::scratch("ingest-stale");
        let (incoming, logs) = (dir.join("incoming"), dir.join("logs"));
        std::fs::create_dir_all(incoming.join("20261201_c")).unwrap();
        std::fs::create_dir_all(incoming.join(".producer")).unwrap();
        std::fs::write(incoming.join(".20261201_c.files"), "").unwrap();
        std::fs::write(incoming.join(".20261201_c.lock"), "").unwrap();
        warn_stale_incoming(&incoming, &Log::new(&logs), &Recorder::default());
        let text = testkit::log_text(&logs);
        let warnings: Vec<&str> = text.lines().filter(|l| l.contains("  WARN ")).collect();
        assert_eq!(warnings.len(), 1, "{text}");
        let item = text.lines().find(|l| l.starts_with("  ")).unwrap_or_default();
        assert!(item.contains("20261201_c/") && item.contains(".20261201_c.files"), "{text}");
        assert!(!text.contains(".producer"), "hidden folders are not staging folders");
        assert!(incoming.join("20261201_c").is_dir(), "reported, never removed");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
