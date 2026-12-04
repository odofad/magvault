//! `magvault.conf` settings of a server and of a client, and the unknown-key warning (E3)
//! for both config files.

use crate::error::Result;
use crate::textfile;
use std::collections::BTreeMap;
use std::path::Path;

/// Every key the server's `magvault.conf` may hold.
pub const SERVER_SETTINGS_KEYS: &[&str] = &[
    "format",
    "log_retention_days",
    "default_profile_320p",
    "encoder",
    "default_profile_320p_gpu",
    "vaapi_device",
    "debug",
    "ffprobe",
    "ffmpeg",
    "producer_keys",
];
/// Every key the client's `magvault.conf` may hold.
pub const CLIENT_SETTINGS_KEYS: &[&str] =
    &["format", "debug", "committer_wait", "staging_autoclean", "date_format", "time_format", "ffprobe", "ffmpeg"];

/// One warning per key of `text` that `known` does not list, each key once, in file order
/// (E3: a misspelled key used to fall back to the default without a word).
pub fn unknown_keys(file: &Path, text: &str, known: &[&str]) -> Vec<String> {
    let mut seen: Vec<String> = Vec::new();
    for (k, _) in textfile::parse_config(text) {
        if !known.contains(&k.as_str()) && !seen.contains(&k) {
            seen.push(k);
        }
    }
    seen.into_iter().map(|k| format!("{}: unknown key {k:?} ignored (check the spelling)", file.display())).collect()
}

/// `debug: yes|no` (default no).
pub fn debug_setting(settings: &BTreeMap<String, String>, file: &Path) -> Result<bool> {
    match settings.get("debug").map(|s| s.trim()) {
        None | Some("") | Some("no") => Ok(false),
        Some("yes") => Ok(true),
        Some(other) => crate::bail!("{}: debug must be yes or no, not {other:?}", file.display()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_keys_are_reported_once_each_and_known_ones_not() {
        // Regression (E3): a misspelled key fell back to the default without a word.
        let f = Path::new("/srv/magvault/config/magvault.conf");
        let text = "format: magvault/1\nvaapi_devcie: /dev/dri/renderD129\n# ffmpeg: /x\nencoder: gpu\nvaapi_devcie: again\nautoclean_trehsold = 3\n";
        assert_eq!(
            unknown_keys(f, text, SERVER_SETTINGS_KEYS),
            vec![
                "/srv/magvault/config/magvault.conf: unknown key \"vaapi_devcie\" ignored (check the spelling)"
                    .to_string(),
                "/srv/magvault/config/magvault.conf: unknown key \"autoclean_trehsold\" ignored (check the spelling)"
                    .to_string(),
            ]
        );
        assert!(unknown_keys(f, "format: magvault/1\nencoder: cpu\nproducer_keys: dit-a\n", SERVER_SETTINGS_KEYS)
            .is_empty());
        // The test-only client transport keys are known keys.
        let local = "mode: client\nserver_transport: local\nlocal_spool: s\nlocal_results: r\nlocal_label: dit-a\n";
        assert!(unknown_keys(f, local, super::super::CLIENT_PATH_KEYS).is_empty());
    }
}
