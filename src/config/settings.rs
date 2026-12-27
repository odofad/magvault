//! `magvault.conf` settings of a server and of a client, and the unknown-key warning (E3)
//! for both config files.

use crate::error::{Error, Result};
use crate::textfile;
use std::path::{Path, PathBuf};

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
    "claim_hours",
];
/// Every key the client's `magvault.conf` may hold.
pub const CLIENT_SETTINGS_KEYS: &[&str] = &[
    "format",
    "debug",
    "committer_wait",
    "ffprobe",
    "ffmpeg",
    super::PROXY_FETCH,
    super::PROXY_CACHE_GB,
    super::MIRROR_PROJECTS,
    super::AUTOPLAY,
    super::playing::PLAYER,
];

/// One warning per key of `text` that `known` does not list, each key once, in file order
/// (E3: a misspelled key used to fall back to the default without a word).
pub fn unknown_keys(file: &Path, text: &str, known: &[&str]) -> Vec<String> {
    let mut seen: Vec<String> = Vec::new();
    let mut said = Vec::new();
    for (k, v) in textfile::parse_config(text) {
        if known.contains(&k.as_str()) || seen.contains(&k) {
            continue;
        }
        if let Some((.., now)) = GONE.iter().find(|(key, asked, _)| *key == k && *asked == v) {
            said.push(format!("{}: {k} is not used any more: {now}", file.display()));
        } else if !GONE.iter().any(|(key, ..)| *key == k) {
            said.push(format!("{}: unknown key {k:?} ignored (check the spelling)", file.display()));
        }
        seen.push(k);
    }
    said
}

/// The settings of before (PLAN.md D63, D64), still in the files made then: the key, a value
/// that asked for something else, and what Magvault does now. Said only to who had set that.
const GONE: &[(&str, &str, &str)] = &[
    ("staging_autoclean", "no", "staging is cleaned once two backups exist, never when it is the only copy"),
    ("zmag_auto_backup", "off", "every mounted zmag receives the mags its role still needs"),
    ("date_format", "YYYY-MM-DD", "every date is shown as 27 Nov 2026"),
    ("date_format", "MM/DD/YYYY", "every date is shown as 27 Nov 2026"),
    ("time_format", "12h", "every time is shown as 17:22"),
];

/// One `key: value` line of a `magvault.conf`, with its line number, for the checks.
struct Line<'a> {
    file: &'a Path,
    n: usize,
    key: String,
    value: String,
}

impl Line<'_> {
    /// `<file> line <n>: <key> <why>, not "<value>"`: the error that stops every command.
    fn bad(&self, why: &str) -> Error {
        Error::new(format!("{} line {}: {} {why}, not {:?}", self.file.display(), self.n, self.key, self.value))
    }

    /// `yes` / `no`; empty is unset (`None`).
    fn yes_no(&self) -> Result<Option<bool>> {
        match self.value.as_str() {
            "" => Ok(None),
            "yes" => Ok(Some(true)),
            "no" => Ok(Some(false)),
            _ => Err(self.bad("must be yes or no")),
        }
    }

    /// A whole number of at least 1; empty is unset.
    fn at_least_one(&self, unit: &str) -> Result<Option<u64>> {
        match self.value.parse::<u64>() {
            _ if self.value.is_empty() => Ok(None),
            Ok(n) if n >= 1 => Ok(Some(n)),
            _ => Err(self.bad(&format!("must be a whole number of {unit}, 1 or more"))),
        }
    }

    /// The value as text; empty is unset.
    fn text(&self) -> Option<String> {
        (!self.value.is_empty()).then(|| self.value.clone())
    }
}

/// The lines of `text` (the file `file`), in order.
fn lines<'a>(text: &str, file: &'a Path) -> Vec<Line<'a>> {
    textfile::parse_config_numbered(text).into_iter().map(|(n, key, value)| Line { file, n, key, value }).collect()
}

crate::text_enum! {
    /// `encoder:`: the 320p backend asked for (the GPU falls back to the CPU when it cannot run).
    #[derive(Default)]
    pub enum Encoder {
        #[default]
        Gpu = "gpu",
        Cpu = "cpu",
    }
}

/// The server's `magvault.conf`, checked whole when it is loaded (PLAN.md D50): a bad value
/// on any line stops every command, naming the file, the line and the key. Each line is
/// checked, so a bad value is refused even when a later line sets the key again; the last
/// value is the one used, and an empty value is unset. Encoder profile names are checked
/// against the profiles where they are used, since those files change apart from this one.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Settings {
    /// Days of daily logs to keep (default 30; serve removes older day files, `logretention`).
    pub log_retention_days: Option<u64>,
    /// The CPU 320p profile (default: the only 320p profile there is).
    pub default_profile_320p: Option<String>,
    /// `gpu` (default) or `cpu`.
    pub encoder: Encoder,
    /// The VAAPI 320p profile (default `default-320p-gpu`).
    pub default_profile_320p_gpu: Option<String>,
    /// The VAAPI render device, an absolute path (default `/dev/dri/renderD128`).
    pub vaapi_device: Option<PathBuf>,
    /// `debug: yes|no` (default no).
    pub debug: bool,
    /// Where ffprobe is, when it is not on PATH.
    pub ffprobe: Option<String>,
    /// Where ffmpeg is, when it is not on PATH.
    pub ffmpeg: Option<String>,
    /// `producer_keys: <label>, <label>`: client keys that may edit the Job card (every line
    /// adds). Read fresh where it is used, without a restart: [`read_settings`].
    pub producer_keys: Vec<String>,
    /// Hours a mag stays claimed after its logger last set a value (default
    /// [`DEFAULT_CLAIM_HOURS`], PLAN.md D41). Read fresh where it is used: [`read_settings`].
    pub claim_hours: Option<u64>,
}

pub const DEFAULT_CLAIM_HOURS: u64 = 4;

impl Settings {
    /// The settings in `text`, the server's `magvault.conf` at `file`; unknown keys are left
    /// to [`unknown_keys`].
    pub fn parse(text: &str, file: &Path) -> Result<Settings> {
        let mut s = Settings::default();
        for l in lines(text, file) {
            s.set(&l)?;
        }
        Ok(s)
    }

    fn set(&mut self, l: &Line) -> Result<()> {
        let v = l.value.as_str();
        match l.key.as_str() {
            "log_retention_days" => self.log_retention_days = l.at_least_one("days")?,
            "default_profile_320p" => self.default_profile_320p = l.text(),
            "encoder" if v.is_empty() => self.encoder = Encoder::default(),
            "encoder" => self.encoder = v.parse().map_err(|_| l.bad("must be gpu or cpu"))?,
            "default_profile_320p_gpu" => self.default_profile_320p_gpu = l.text(),
            "vaapi_device" if v.is_empty() || v.starts_with('/') => self.vaapi_device = l.text().map(PathBuf::from),
            "vaapi_device" => return Err(l.bad("must be an absolute path")),
            "claim_hours" => self.claim_hours = l.at_least_one("hours")?,
            "debug" => self.debug = l.yes_no()?.unwrap_or(false),
            "ffprobe" => self.ffprobe = l.text(),
            "ffmpeg" => self.ffmpeg = l.text(),
            "producer_keys" => {
                for label in textfile::split_list(v) {
                    if !crate::gate::valid_client(&label) {
                        return Err(l.bad("must list client key labels (lowercase letters, digits and -)"));
                    }
                    self.producer_keys.push(label);
                }
            }
            _ => {}
        }
        Ok(())
    }
}

/// How long a claim holds: `claim_hours` as magvault.conf has it now.
///
/// # Errors
/// As [`read_settings`].
pub fn claim_hours(dir: &Path) -> Result<u64> {
    Ok(read_settings(dir)?.claim_hours.unwrap_or(DEFAULT_CLAIM_HOURS))
}

/// The server's settings as `<dir>/magvault.conf` has them now, checked as at load: for the
/// settings read fresh without a restart (`producer_keys`). No file:
/// every default.
///
/// # Errors
/// The file cannot be read, or a value is bad: never taken as "unset", which would quietly
/// turn a setting off.
pub fn read_settings(dir: &Path) -> Result<Settings> {
    Settings::parse(&super::read_conf(dir)?, &dir.join(super::CONF_FILE))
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
    /// The proxies and the player.
    pub playing: super::Playing,
    /// Where ffprobe is, when it is not on PATH.
    pub ffprobe: Option<String>,
    /// Where ffmpeg is, when it is not on PATH.
    pub ffmpeg: Option<String>,
}

impl ClientSettings {
    /// The settings in `text` (the client's `magvault.conf`, `file`; empty: every default),
    /// checked line by line as the server's are; the first bad line is the error.
    pub fn parse(text: &str, file: &Path) -> Result<ClientSettings> {
        let mut s = ClientSettings {
            debug: false,
            committer_wait: DEFAULT_COMMITTER_WAIT,
            playing: super::Playing::default(),
            ffprobe: None,
            ffmpeg: None,
        };
        for l in lines(text, file) {
            match l.key.as_str() {
                "debug" => s.debug = l.yes_no()?.unwrap_or(false),
                "committer_wait" if l.value.is_empty() => s.committer_wait = DEFAULT_COMMITTER_WAIT,
                "committer_wait" => {
                    s.committer_wait = l.value.parse().map_err(|_| l.bad("must be a number of seconds"))?
                }
                "ffprobe" => s.ffprobe = l.text(),
                "ffmpeg" => s.ffmpeg = l.text(),
                key => {
                    // An unknown key has its warning already.
                    s.playing.set(key, &l.value).map_err(|why| l.bad(why))?;
                }
            }
        }
        Ok(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_switch_of_before_is_said_only_to_who_had_turned_it_off() {
        let said = |text: &str| unknown_keys(Path::new("magvault.conf"), text, CLIENT_SETTINGS_KEYS);
        assert!(said("debug: no\nstaging_autoclean: yes\n").is_empty());
        let no = said("staging_autoclean: no\n");
        assert!(no.len() == 1 && no[0].contains("not used any more"), "{no:?}");
        let server = |text: &str| unknown_keys(Path::new("magvault.conf"), text, SERVER_SETTINGS_KEYS);
        assert!(server("zmag_auto_backup: on\n").is_empty());
        assert!(server("zmag_auto_backup: off\n")[0].contains("not used any more: every mounted zmag"));
        assert!(said("date_format: DD/MM/YYYY\ntime_format: 24h\n").is_empty(), "what the first file had");
        assert!(said("date_format: MM/DD/YYYY\n")[0].contains("every date is shown as 27 Nov 2026"));
        assert!(ClientSettings::parse("staging_autoclean: no\n", Path::new("magvault.conf")).is_ok());
    }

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
    fn every_server_key_is_read_typed_and_an_empty_value_is_unset() {
        let f = Path::new("magvault.conf");
        let text = "format: magvault/1\nlog_retention_days: 7\ndefault_profile_320p: a\nencoder: cpu\n\
                    default_profile_320p_gpu: b\nvaapi_device: /dev/dri/renderD129\ndebug: yes\nffprobe: /x/ffprobe\n\
                    ffmpeg: /x/ffmpeg\nproducer_keys: dit-a, cart-b\nproducer_keys: c3\n";
        let s = Settings::parse(text, f).unwrap();
        assert_eq!(s.log_retention_days, Some(7));
        assert_eq!((s.default_profile_320p.as_deref(), s.default_profile_320p_gpu.as_deref()), (Some("a"), Some("b")));
        assert_eq!((s.encoder, s.vaapi_device.as_deref()), (Encoder::Cpu, Some(Path::new("/dev/dri/renderD129"))));
        assert!(s.debug);
        assert_eq!((s.ffprobe.as_deref(), s.ffmpeg.as_deref()), (Some("/x/ffprobe"), Some("/x/ffmpeg")));
        assert_eq!(s.producer_keys, ["dit-a", "cart-b", "c3"], "every line adds");
        assert_eq!(Settings::parse("", f).unwrap(), Settings::default());
        assert_eq!(Settings::parse("encoder: cpu\nencoder:\n", f).unwrap().encoder, Encoder::Gpu, "empty: unset");
        assert_eq!(Settings::parse("encoder: gpu\nencoder: cpu\n", f).unwrap().encoder, Encoder::Cpu, "the last");
        assert!(!Settings::parse("debug: no\n", f).unwrap().debug);
    }

    #[test]
    fn a_bad_server_value_names_the_file_line_and_key() {
        // PLAN.md D50: checked whole at load, every line, even one a later line overrides.
        let f = Path::new("/srv/magvault/config/magvault.conf");
        for (text, said) in [
            ("format: magvault/1\nencoder: fast\n", "line 2: encoder must be gpu or cpu, not \"fast\""),
            ("encoder: fast\nencoder: cpu\n", "line 1: encoder must be gpu or cpu"),
            ("log_retention_days: 0\n", "log_retention_days must be a whole number of days, 1 or more"),
            ("log_retention_days: thirty\n", "log_retention_days must be a whole number of days"),
            ("vaapi_device: renderD128\n", "vaapi_device must be an absolute path"),
            ("debug: maybe\n", "debug must be yes or no, not \"maybe\""),
            ("producer_keys: dit-a, Bad Key\n", "producer_keys must list client key labels"),
        ] {
            let e = Settings::parse(text, f).unwrap_err();
            assert!(e.msg().starts_with("/srv/magvault/config/magvault.conf line "), "{}", e.msg());
            assert!(e.msg().contains(said), "{text:?}: {}", e.msg());
        }
    }

    #[test]
    fn a_bad_client_value_names_its_line() {
        let f = Path::new("magvault.conf");
        for (text, said) in [
            ("debug: maybe\n", "magvault.conf line 1: debug must be yes or no"),
            ("format: magvault/1\ncommitter_wait: soon\n", "line 2: committer_wait must be a number of seconds"),
            ("proxy_fetch: all\n", "line 1: proxy_fetch must be as-you-play, whole-mag or mirror, not \"all\""),
        ] {
            let e = ClientSettings::parse(text, f).unwrap_err();
            assert!(e.msg().contains(said), "{text:?}: {}", e.msg());
        }
        let s = ClientSettings::parse("committer_wait: 0\ndebug: yes\n", f).unwrap();
        assert_eq!((s.committer_wait, s.debug), (0, true));
    }

    #[test]
    fn a_client_without_settings_has_every_default() {
        let s = ClientSettings::parse("", Path::new("magvault.conf")).unwrap();
        assert_eq!((s.debug, s.committer_wait), (false, DEFAULT_COMMITTER_WAIT));
        assert_eq!((s.ffprobe, s.ffmpeg), (None, None));
    }
}
