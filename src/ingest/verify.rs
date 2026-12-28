//! The hash and verify stages: SHA-256 and C4 of every file in the first read of the card,
//! the manifest entries, and the copy checked file by file against them (Magvault's own
//! files allowed beside it).

use super::*;

/// Two copies are not the same: what a person does, then what differs, one line each.
pub fn not_the_same(what: &str) -> Error {
    let says = "A file did not copy the same everywhere; nothing was saved. Keep the card.";
    Error::with(ErrorKind::Integrity, format!("{says}\n  {what}"))
}

/// First read of the card: SHA-256 (and C4) of every file (PLAN.md "Hashing").
pub fn hash_source(probe: &Probe, ui: &dyn Ui) -> Result<Vec<Hashed>> {
    crate::log::dbg(
        "hash",
        &format!(
            "start SHA-256 + C4 of {files}, {}",
            human(probe.total_bytes),
            files = crate::util::count(probe.files.len(), "file")
        ),
    );
    let mut prog = Progress::new(ui, "hashing ", probe.total_bytes);
    let mut hashes: Vec<Hashed> = Vec::with_capacity(probe.files.len());
    for f in &probe.files {
        let h = hash::hash_file(&f.abs, true, &mut |n| {
            prog.add(n);
            !interrupt::requested()
        });
        interrupt::check()?;
        let h = h.ctx(format!("cannot read {}", esc(&f.rel)))?;
        if h.bytes != f.size {
            crate::bail!(
                "{} changed while it was being read ({} → {} bytes). Keep the card; nothing was saved. Is the camera still writing to it?",
                esc(&f.rel),
                f.size,
                h.bytes
            );
        }
        hashes.push(Hashed { sha256: h.sha256, c4: h.c4.unwrap_or_default() });
    }
    prog.finish();
    crate::log::dbg("hash", &format!("end {files} hashed", files = crate::util::count(hashes.len(), "file")));
    Ok(hashes)
}

pub fn file_entries(probe: &Probe, hashes: &[Hashed]) -> Vec<FileEntry> {
    probe
        .files
        .iter()
        .zip(hashes)
        .map(|(f, h)| FileEntry {
            rel: f.rel.clone(),
            size: f.size,
            mtime: f.mtime,
            sha256: h.sha256.clone(),
            role: f.role,
            clip: f.clip,
        })
        .collect()
}

fn internal(rel: &str) -> bool {
    rel == magcard::FILE_NAME
        || rel == mhl::DIR
        || rel.starts_with(&format!("{}/", mhl::DIR))
        || rel.starts_with(".magvault/")
}

/// Every later copy is verified against the hashes stored at ingest (PLAN.md "Hashing"):
/// exactly the expected files (Magvault's own `magcard.txt`, `ascmhl/`, `.magvault/` are
/// allowed alongside), each with the expected size and SHA-256. The copy is written out to its
/// drive first and read back from there: what is verified survives a power cut, or a drive
/// pulled out.
pub fn verify_tree(dir: &Path, expected: &[(&str, u64, &str)], label: &str, ui: &dyn Ui) -> Result<()> {
    crate::log::dbg(
        "verify",
        &format!(
            "start {} {files} in {}",
            label.trim(),
            esc(&dir.display().to_string()),
            files = crate::util::count(expected.len(), "file")
        ),
    );
    let r = verify_tree_inner(dir, expected, label, ui);
    crate::log::dbg(
        "verify",
        &format!(
            "end {} {}: {}",
            label.trim(),
            esc(&dir.display().to_string()),
            if r.is_ok() { "ok" } else { "MISMATCH" }
        ),
    );
    r
}

fn verify_tree_inner(dir: &Path, expected: &[(&str, u64, &str)], label: &str, ui: &dyn Ui) -> Result<()> {
    crate::sys::flush_file_system(dir).ctx("cannot write the copy out to its drive")?;
    let copied = probe::walk(dir).ctx("cannot list the copied files")?;
    let copied: Vec<_> = copied.into_iter().filter(|f| !internal(&f.rel)).collect();
    let want: BTreeMap<&str, (u64, &str)> = expected.iter().map(|(r, s, h)| (*r, (*s, *h))).collect();
    let got: BTreeSet<&str> = copied.iter().map(|f| f.rel.as_str()).collect();
    let mut problems = Vec::new();
    for rel in want.keys().filter(|r| !got.contains(*r)) {
        problems.push(format!("missing after copy: {}", esc(rel)));
    }
    for rel in got.iter().filter(|r| !want.contains_key(*r)) {
        problems.push(format!("unexpected file after copy: {}", esc(rel)));
    }
    let total: u64 = expected.iter().map(|e| e.1).sum();
    let mut prog = Progress::new(ui, label, total);
    for f in &copied {
        let Some(&(size, sha)) = want.get(f.rel.as_str()) else {
            continue;
        };
        if f.size != size {
            problems.push(format!("size differs: {} ({} vs {} bytes)", esc(&f.rel), f.size, size));
            continue;
        }
        let h = hash::hash_file(&f.abs, false, &mut |n| {
            prog.add(n);
            !interrupt::requested() && !ui.stopped()
        });
        interrupt::check()?;
        if ui.stopped() {
            crate::bail!("stopped: the rest is not read");
        }
        let h = h.ctx(format!("cannot read copied {}", esc(&f.rel)))?;
        if h.sha256 != sha {
            problems.push(format!("SHA-256 mismatch: {} (expected {}, copy {})", esc(&f.rel), sha, h.sha256));
        }
    }
    prog.finish();
    if !problems.is_empty() {
        return Err(not_the_same(&problems.join("\n  ")));
    }
    Ok(())
}

pub fn expected_of(entries: &[FileEntry]) -> Vec<(&str, u64, &str)> {
    entries.iter().map(|e| (e.rel.as_str(), e.size, e.sha256.as_str())).collect()
}

#[cfg(test)]
mod tests {
    use super::super::tests::card;
    use super::*;
    use crate::testkit;
    use crate::ui::tests::Recorder;

    #[test]
    fn a_copy_is_verified_file_by_file_and_magvault_files_beside_it_are_allowed() {
        let dir = testkit::scratch("ingest-verify");
        let put = |rel: &str, bytes: &[u8]| {
            let p = dir.join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, bytes).unwrap();
        };
        put("A/C1.MP4", b"one");
        put("B.XML", b"two");
        let (one, two) = (hash::sha256_hex(b"one"), hash::sha256_hex(b"two"));
        let expected = [("A/C1.MP4", 3, one.as_str()), ("B.XML", 3, two.as_str())];
        let ui = Recorder::default();
        verify_tree(&dir, &expected, "verifying", &ui).unwrap();
        assert_eq!(
            *ui.ended.lock().unwrap(),
            [("verifying".to_string(), 6, 6)],
            "progress over every byte, then ended"
        );
        assert!(ui.lines.lock().unwrap().is_empty() && ui.questions.lock().unwrap().is_empty());
        put(magcard::FILE_NAME, b"card");
        put("ascmhl/0001_x.mhl", b"mhl");
        put(".magvault/magcard.20261201-100000.backup", b"old card");
        verify_tree(&dir, &expected, "verifying", &Recorder::default()).expect("Magvault's own files are allowed");
        put("C.TXT", b"extra");
        assert!(verify_tree(&dir, &expected, "verifying", &Recorder::default()).is_err(), "an unexpected file");
        std::fs::remove_file(dir.join("C.TXT")).unwrap();
        put("B.XML", b"TWO");
        assert!(verify_tree(&dir, &expected, "verifying", &Recorder::default()).is_err(), "same size, other content");
        put("B.XML", b"two!");
        assert!(verify_tree(&dir, &expected, "verifying", &Recorder::default()).is_err(), "other size");
        put("B.XML", b"two");
        std::fs::remove_file(dir.join("A/C1.MP4")).unwrap();
        assert!(verify_tree(&dir, &expected, "verifying", &Recorder::default()).is_err(), "a missing file");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn file_entries_pair_each_probed_file_with_its_hash_in_order() {
        let dir = testkit::scratch("ingest-entries");
        let card = card(&dir);
        let probe = probe::probe(&card, false).unwrap();
        let hashes: Vec<Hashed> =
            probe.files.iter().map(|f| Hashed { sha256: format!("sha of {}", f.rel), c4: String::new() }).collect();
        let entries = file_entries(&probe, &hashes);
        assert_eq!(entries.len(), 3);
        for (e, f) in entries.iter().zip(&probe.files) {
            assert_eq!((&e.rel, e.size, e.role, e.clip), (&f.rel, f.size, f.role, f.clip));
            assert_eq!(e.sha256, format!("sha of {}", f.rel));
        }
        let expected = expected_of(&entries);
        assert_eq!(expected[0], (entries[0].rel.as_str(), entries[0].size, entries[0].sha256.as_str()));
        assert_eq!(entries.iter().filter(|e| e.role == Role::Media).count(), probe.clips.len());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
