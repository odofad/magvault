//! `magvault.conf` settings of a server and of a client, and the unknown-key warning (E3)
//! for both config files.

use crate::error::{Error, Result};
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
    "zmag_auto_backup",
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

/// The server's `magvault.conf`, one field per key of [`SERVER_SETTINGS_KEYS`] (`format`
/// aside). A value is kept as written and checked where it is used, as before: a bad
/// `encoder:` stops serve and `encoder status`, a bad `debug:` every server command, but
/// neither `magvault init` nor `magvault cards`. An empty value is unset; a key given twice
/// takes its last value.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Settings {
    /// Days of daily logs to keep (default 30; serve removes older day files, `logretention`).
    pub log_retention_days: Option<String>,
    /// The CPU 320p profile (default: the only 320p profile there is).
    pub default_profile_320p: Option<String>,
    /// `gpu` (default) or `cpu`.
    pub encoder: Option<String>,
    /// The VAAPI 320p profile (default `default-320p-gpu`).
    pub default_profile_320p_gpu: Option<String>,
    /// The VAAPI render device (default `/dev/dri/renderD128`).
    pub vaapi_device: Option<String>,
    /// `yes` or `no` (default); see [`debug_setting`].
    pub debug: Option<String>,
    /// Where ffprobe is, when it is not on PATH.
    pub ffprobe: Option<String>,
    /// Where ffmpeg is, when it is not on PATH.
    pub ffmpeg: Option<String>,
    /// Client keys that are producer keys. Job cards read the file again each time (no
    /// restart), so this field is what was set when the config was loaded.
    pub producer_keys: Option<String>,
    /// Zmag auto-backup, `on` or `off` (default). serve reads the file again on each pass
    /// (`zmag::auto_backup`), so this field is what was set when the config was loaded.
    pub zmag_auto_backup: Option<String>,
}

impl Settings {
    /// The settings in `text` (a `magvault.conf`); unknown keys are left to [`unknown_keys`].
    pub fn parse(text: &str) -> Settings {
        let mut s = Settings::default();
        for (key, value) in textfile::parse_config(text) {
            let value = (!value.is_empty()).then_some(value);
            let field = match key.as_str() {
                "log_retention_days" => &mut s.log_retention_days,
                "default_profile_320p" => &mut s.default_profile_320p,
                "encoder" => &mut s.encoder,
                "default_profile_320p_gpu" => &mut s.default_profile_320p_gpu,
                "vaapi_device" => &mut s.vaapi_device,
                "debug" => &mut s.debug,
                "ffprobe" => &mut s.ffprobe,
                "ffmpeg" => &mut s.ffmpeg,
                "producer_keys" => &mut s.producer_keys,
                "zmag_auto_backup" => &mut s.zmag_auto_backup,
                _ => continue,
            };
            *field = value;
        }
        s
    }
}

/// How long ingest and sync wait for a server committer that is down, by default (seconds).
pub const DEFAULT_COMMITTER_WAIT: u64 = 120;

/// The client's `magvault.conf`, checked at load: a bad value stops every client command.
#[derive(Debug, Clone)]
pub struct ClientSettings {
    /// `debug: yes|no` (default no).
    pub debug: bool,
    /// `committer_wait` seconds (default [`DEFAULT_COMMITTER_WAIT`]).
    pub committer_wait: u64,
    /// `staging_autoclean: yes|no` (default yes).
    pub staging_autoclean: bool,
    /// `date_format` / `time_format` (PLAN.md "Time display").
    pub display: crate::time::DisplayStyle,
    /// Where ffprobe is, when it is not on PATH.
    pub ffprobe: Option<String>,
    /// Where ffmpeg is, when it is not on PATH.
    pub ffmpeg: Option<String>,
}

impl ClientSettings {
    /// The settings in `text` (the client's `magvault.conf`, `file`; empty: every default).
    /// The checks run in the order the keys are listed above; the first bad value is the error.
    pub fn parse(text: &str, file: &Path) -> Result<ClientSettings> {
        let settings: BTreeMap<String, String> = textfile::parse_config(text).into_iter().collect();
        let debug = debug_setting(settings.get("debug").map(String::as_str), file)?;
        let committer_wait = match settings.get("committer_wait").map(|s| s.trim()).filter(|s| !s.is_empty()) {
            None => DEFAULT_COMMITTER_WAIT,
            Some(v) => v.parse().map_err(|_| {
                Error::new(format!("{}: committer_wait must be a number of seconds, not {v:?}", file.display()))
            })?,
        };
        let staging_autoclean = match settings.get("staging_autoclean").map(|s| s.trim()) {
            None | Some("") | Some("yes") => true,
            Some("no") => false,
            Some(other) => crate::bail!("{}: staging_autoclean must be yes or no, not {other:?}", file.display()),
        };
        let display = crate::time::DisplayStyle::parse(
            settings.get("date_format").map(String::as_str),
            settings.get("time_format").map(String::as_str),
        )
        .map_err(|e| Error::new(format!("{}: {e}", file.display())))?;
        Ok(ClientSettings {
            debug,
            committer_wait,
            staging_autoclean,
            display,
            ffprobe: settings.get("ffprobe").cloned(),
            ffmpeg: settings.get("ffmpeg").cloned(),
        })
    }
}

/// `debug: yes|no` (default no; `value` is the setting as written).
pub fn debug_setting(value: Option<&str>, file: &Path) -> Result<bool> {
    match value.map(|s| s.trim()) {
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

    #[test]
    fn every_server_settings_key_is_a_field_and_an_empty_value_is_unset() {
        let text: String = SERVER_SETTINGS_KEYS.iter().map(|k| format!("{k}: v-{k}\n")).collect();
        let s = Settings::parse(&text);
        let fields = [
            &s.log_retention_days,
            &s.default_profile_320p,
            &s.encoder,
            &s.default_profile_320p_gpu,
            &s.vaapi_device,
            &s.debug,
            &s.ffprobe,
            &s.ffmpeg,
            &s.producer_keys,
            &s.zmag_auto_backup,
        ];
        assert_eq!(fields.len(), SERVER_SETTINGS_KEYS.len() - 1, "every key but format");
        assert!(fields.iter().all(|f| f.as_deref().is_some_and(|v| v.starts_with("v-"))));
        assert_eq!(Settings::parse("encoder: cpu\nencoder:\n").encoder, None, "the last value, empty: unset");
        assert_eq!(Settings::parse("encoder: gpu\nencoder: cpu\n").encoder.as_deref(), Some("cpu"));
    }

    #[test]
    fn debug_is_yes_or_no() {
        let f = Path::new("magvault.conf");
        assert!(!debug_setting(None, f).unwrap());
        assert!(!debug_setting(Some(""), f).unwrap());
        assert!(debug_setting(Some(" yes "), f).unwrap());
        assert!(!debug_setting(Some("no"), f).unwrap());
        assert!(debug_setting(Some("maybe"), f).is_err());
    }

    #[test]
    fn a_client_without_settings_has_every_default() {
        let s = ClientSettings::parse("", Path::new("magvault.conf")).unwrap();
        assert_eq!((s.debug, s.committer_wait, s.staging_autoclean), (false, DEFAULT_COMMITTER_WAIT, true));
        assert_eq!((s.ffprobe, s.ffmpeg), (None, None));
    }
}
