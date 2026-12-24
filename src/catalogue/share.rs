//! `share.txt` (`magvault-share/1`): where a reading program finds the catalogue, the mags,
//! the proxies, the exports and the events. serve writes it at start, as path.conf is read
//! at start.

use super::build;
use crate::config::Config;
use crate::error::Result;
use crate::layout::SHARED_FILE;
use crate::textfile::{atomic_write_mode, version_line};
use std::path::Path;

pub const FORMAT: &str = "magvault-share/1";
pub const FILE: &str = "share.txt";

/// The text for the readers of `dir`: it names the catalogue beside it.
pub fn render(cfg: &Config, dir: &Path) -> String {
    let p = &cfg.paths;
    let mut out = version_line(FORMAT);
    let catalogue = dir.join(build::FILE);
    let health = crate::health::path();
    let mut line = |k: &str, v: &Path| out.push_str(&format!("{k}: {}\n", v.display()));
    line("catalogue", &catalogue);
    line("mags", &p.mags);
    line("proxies", &p.proxies);
    line("bins", &p.bins);
    if let Some(events) = &p.events {
        line("events", events);
    }
    // Where a program that may ask for cold mags (D36) has its own folder, and its answers.
    if let Some(root) = &p.event_folder {
        line("inbox", &root.join(crate::layout::INBOX));
        line("answers", &crate::layout::CLIENT_ANSWERS.at(cfg));
    }
    line("health", &health);
    out
}

/// Each folder's own, and the general one's copy beside the health file: a well-known place,
/// there while serve runs. That copy is open to everyone, as the health file is; it holds
/// paths only.
///
/// # Errors
/// A file cannot be written.
pub fn write(cfg: &Config, readers: &Path, library: &Path) -> Result<()> {
    for dir in [readers, library] {
        atomic_write_mode(&dir.join(FILE), render(cfg, dir).as_bytes(), SHARED_FILE)?;
    }
    match crate::health::path().parent().filter(|d| d.is_dir()) {
        Some(run) => atomic_write_mode(&run.join(FILE), render(cfg, readers).as_bytes(), crate::layout::HEALTH_FILE),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn share_txt_names_the_catalogue_beside_it_and_every_root_a_reader_reads() {
        let s = crate::testkit::server("cat-share");
        let to = super::super::places(&s.cfg).unwrap();
        let text = render(&s.cfg, &to.library);
        let kv = crate::textfile::parse_config(&text);
        let keys: Vec<&str> = kv.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(keys, ["format", "catalogue", "mags", "proxies", "bins", "events", "inbox", "answers", "health"]);
        assert_eq!(kv[1].1, to.library.join("catalogue-1.sqlite").display().to_string());
        assert!(!text.contains("db_dir") && !text.contains(&s.cfg.dir.display().to_string()), "{text}");
    }
}
