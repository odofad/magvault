//! `magvault init`: create a config directory (path.conf, magvault.conf, starter
//! profiles), the data roots and the database. Existing files are never overwritten.

use crate::config;
use crate::db::{self, Db};
use crate::error::{Context, Result};
use crate::textfile::atomic_write;
use std::path::{Path, PathBuf};

/// Every camera profile in `share/cameras`, listed by build.rs at build time (a unit test
/// checks the list against the folder). `magvault init` copies them into an empty
/// cameras folder.
const STARTER_CAMERAS: &[(&str, &str)] = include!(concat!(env!("OUT_DIR"), "/starter_cameras.rs"));
const STARTER_ENCODERS: &[(&str, &str)] = &[
    ("default-320p.enc", include_str!("../share/encoders/default-320p.enc")),
    ("default-320p-gpu.enc", include_str!("../share/encoders/default-320p-gpu.enc")),
    ("default-hq.enc", include_str!("../share/encoders/default-hq.enc")),
];

pub struct Done {
    pub created: Vec<PathBuf>,
    pub pointer: Option<PathBuf>,
    /// Shipped profiles that were not written because a different local file exists.
    pub notes: Vec<String>,
}

/// Install shipped profiles (PLAN.md "Profile updates"): every missing file is written;
/// an existing file is never overwritten. A local file that differs from the shipped one
/// is reported, so the operator can replace it by hand.
fn install_shipped(
    folder: &Path,
    files: &[(&str, &str)],
    created: &mut Vec<PathBuf>,
    notes: &mut Vec<String>,
) -> Result<()> {
    std::fs::create_dir_all(folder).ctx(format!("cannot create {}", folder.display()))?;
    for (name, text) in files {
        let p = folder.join(name);
        match std::fs::read_to_string(&p) {
            Err(_) if !p.exists() => {
                atomic_write(&p, text.as_bytes())?;
                created.push(p);
            }
            Ok(local) if local == *text => {}
            Ok(local) => notes.push(format!(
                "kept {} (differs from the shipped {name} in {}; replace it by hand to take the new one)",
                p.display(),
                differing_keys(&local, text)
            )),
            Err(e) => notes.push(format!("kept {} (cannot be read: {e}; not compared)", p.display())),
        }
    }
    Ok(())
}

/// Which `key:` lines differ between a local profile and the shipped one, so a stale
/// profile is not taken for the shipped one: `short_name, gammas` (at most four, then "…").
fn differing_keys(local: &str, shipped: &str) -> String {
    let keyed = |t: &str| -> std::collections::BTreeMap<String, Vec<String>> {
        let mut m = std::collections::BTreeMap::<String, Vec<String>>::new();
        for l in t.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
            let key = l.split_once(':').map_or(l, |(k, _)| k).trim().to_string();
            m.entry(key).or_default().push(l.to_string());
        }
        m
    };
    let (a, b) = (keyed(local), keyed(shipped));
    let mut keys: Vec<&String> = a.keys().chain(b.keys()).collect();
    keys.sort();
    keys.dedup();
    let differ: Vec<&str> = keys.into_iter().filter(|k| a.get(*k) != b.get(*k)).map(String::as_str).collect();
    match differ.len() {
        0 => "comments or spacing only".into(),
        1..=4 => differ.join(", "),
        _ => format!("{}, …", differ[..4].join(", ")),
    }
}

/// The shipped encoder profile of file name `file`.
pub fn starter_encoder(file: &str) -> Option<&'static str> {
    STARTER_ENCODERS.iter().find(|(name, _)| *name == file).map(|(_, text)| *text)
}

/// The folders of a new server as its setup makes them (MagStudio's server layout): the
/// exports beside Magvault's own tree, and the profiles in datasets of their own.
fn server_layout(root: &Path) -> String {
    let own = |key: &str| format!("{key}: {}", root.join(key).display());
    path_conf(root)
        .replace(&own("bins"), &format!("bins: {}", crate::shared::setup_rules::EXPORTS))
        .replace("cameras: cameras", &own("cameras"))
        .replace("encoders: encoders", &own("encoders"))
}

fn path_conf(root: &Path) -> String {
    let r = |p: &str| root.join(p).display().to_string();
    format!(
        "format: magvault-path/1\n\
         # All roots used by Magvault. Relative paths resolve against this config directory.\n\
         mags: {}\n\
         # Ingest copies land in `incoming` and are renamed into `mags` once verified.\n\
         # It lives inside the mags dataset (same filesystem, atomic rename). Never /tmp.\n\
         incoming: {}\n\
         proxies: {}\n\
         custom_encode: {}\n\
         bins: {}\n\
         db: {}\n\
         logs: {}\n\
         cameras: cameras\n\
         encoders: encoders\n\
         # The one folder for messages to and from Magvault (PLAN.md D42): events for outside\n\
         # scripts, requests (inbox) and their answers.\n\
         event_folder: {}\n",
        r("mags"),
        r("mags/.incoming"),
        r("proxies"),
        r("custom_encode"),
        r("bins"),
        r("db"),
        r("logs"),
        r("event_folder"),
    )
}

const MAGVAULT_CONF: &str = "format: magvault/1\n\
# Non-path settings.\n\
log_retention_days: 30\n\
default_profile_320p: default-320p\n\
# Encoder (Phase 2): gpu (AMD VAAPI, falls back to the CPU profile) or cpu.\n\
encoder: gpu\n\
default_profile_320p_gpu: default-320p-gpu\n\
vaapi_device: /dev/dri/renderD128\n\
# DEBUG lines in the daily logs (yes|no); --verbose / --debug turn it on for one run.\n\
debug: no\n\
# ffprobe when it is not on PATH (non-interactive sessions, services):\n\
# ffprobe: /usr/bin/ffprobe\n\
# ffmpeg when it is not on PATH:\n\
# ffmpeg: /usr/bin/ffmpeg\n\
# Hours a mag stays reserved for its logger after the last value set.\n\
claim_hours: 4\n";

const CLIENT_MAGVAULT_CONF: &str = "format: magvault/1\n\
# Client settings.\n\
# DEBUG lines in the daily logs (yes|no); --verbose / --debug turn it on for one run.\n\
debug: no\n\
# Seconds ingest and sync wait for a server whose committer (magvault serve) is down.\n\
committer_wait: 120\n\
# Proxies for Logging: as-you-play, whole-mag or mirror (of the projects named).\n\
# logging_autoplay_seconds: play a clip once selected this long (0: off).\n\
proxy_fetch: as-you-play\n\
# How many GB of them are kept at most; left out, Magvault goes by the room on the disk.\n\
# proxy_cache_gb: 50\n\
# mirror_projects: Project-A, Project-B\n\
logging_autoplay_seconds: 0\n\
# ffprobe when it is not on PATH (non-interactive sessions, services):\n\
# ffprobe: /usr/bin/ffprobe\n";

/// The config folder and its two files, each written only when it is missing: `path.conf`
/// from `path_conf(<root>)` (which needs `--root`), `magvault.conf` as `conf`. Returns the
/// folder, made absolute, and what was written.
fn config_files(
    dir: &Path,
    root: Option<&Path>,
    path_conf: &dyn Fn(&Path) -> String,
    conf: &str,
) -> Result<(std::path::PathBuf, Vec<std::path::PathBuf>)> {
    let dir = if dir.is_absolute() { dir.to_path_buf() } else { std::env::current_dir()?.join(dir) };
    std::fs::create_dir_all(&dir).ctx(format!("cannot create {}", dir.display()))?;
    let mut created = Vec::new();
    let pc = dir.join("path.conf");
    if !pc.exists() {
        let Some(root) = root else {
            crate::bail!("{} does not exist yet; pass --root <data directory> so init can write it", pc.display());
        };
        let root = if root.is_absolute() { root.to_path_buf() } else { std::env::current_dir()?.join(root) };
        atomic_write(&pc, path_conf(&root).as_bytes())?;
        created.push(pc);
    }
    let mc = dir.join(config::CONF_FILE);
    if !mc.exists() {
        atomic_write(&mc, conf.as_bytes())?;
        created.push(mc);
    }
    Ok((dir, created))
}

/// Write `~/.config/magvault/config-dir`, naming `dir`. Returns its path.
fn pointer_to(dir: &Path) -> Result<std::path::PathBuf> {
    let p = config::home_pointer().ok_or_else(|| crate::error::Error::new("HOME is not set".into()))?;
    if let Some(parent) = p.parent() {
        std::fs::create_dir_all(parent)?;
    }
    atomic_write(&p, format!("{}\n", dir.display()).as_bytes())?;
    Ok(p)
}

/// The shipped camera profile with this file name (`sony-ilme-fx6.cam`), as text.
pub fn starter_camera(file: &str) -> Option<&'static str> {
    STARTER_CAMERAS.iter().find(|(n, _)| *n == file).map(|(_, t)| *t)
}

/// Where a new server's folders go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Folders {
    /// All below the root.
    BelowRoot,
    /// As the setup makes them ([`server_layout`]).
    ServerLayout,
}

pub fn run(dir: &Path, root: Option<&Path>, folders: Folders, write_pointer: bool) -> Result<Done> {
    let paths = match folders {
        Folders::BelowRoot => path_conf,
        Folders::ServerLayout => server_layout,
    };
    let (dir, mut created) = config_files(dir, root, &paths, MAGVAULT_CONF)?;

    let cfg = config::load(&dir)?;
    config::ensure_roots(&cfg.paths)?;
    let mut notes = Vec::new();
    for (folder, files) in [(&cfg.paths.cameras, STARTER_CAMERAS), (&cfg.paths.encoders, STARTER_ENCODERS)] {
        install_shipped(folder, files, &mut created, &mut notes)?;
    }
    let db_file = cfg.paths.db_file();
    let fresh = !db_file.exists();
    let db = Db::open(&db_file)?;
    db::ensure_schema_logged(&db, &crate::log::Log::new(&cfg.paths.logs))?;
    if fresh {
        created.push(db_file);
    }

    Ok(Done { created, pointer: if write_pointer { Some(pointer_to(&dir)?) } else { None }, notes })
}

fn client_path_conf(root: &Path, server: Option<&str>) -> String {
    let r = |p: &str| root.join(p).display().to_string();
    format!(
        "format: magvault-client-path/1\n\
         mode: client\n\
         # Local staging: card → staging → server. Mags here are pending until the server\n\
         # confirms, then removed. Never /tmp.\n\
         staging: {}\n\
         logs: {}\n\
         # Starter camera profiles; the server's own list is fetched and cached by the client.\n\
         cameras: cameras\n\
         # The Library's local copies of the server's 320p proxies (`p` pulls them).\n\
         proxy_cache: {}\n\
         # Server reached over SSH as server_user; the server forces `magvault gate` for this key.\n\
         server_host: {}\n\
         server_user: magvaultclient\n\
         server_key:\n\
         # Root helper for field USB prepare / clean (sudo, password every time).\n\
         usb_helper: {}\n",
        r("staging"),
        r("logs"),
        r(crate::config::DEFAULT_PROXY_CACHE),
        server.unwrap_or(""),
        crate::config::DEFAULT_HELPER
    )
}

/// A client by its package that opens Magvault for the first time: its folders are made in
/// the person's home. The admin joins it to the server then, which has the list of places that
/// a card needs.
///
/// # Errors
/// There is no home folder, or it cannot be written.
pub fn new_client() -> Result<std::path::PathBuf> {
    let home = std::env::var_os("HOME").ok_or_else(|| crate::error::Error::new("HOME is not set".into()))?;
    let dir = new_client_in(Path::new(&home))?;
    pointer_to(&dir)?;
    Ok(dir)
}

fn new_client_in(home: &Path) -> Result<std::path::PathBuf> {
    let root = home.join("magvault");
    let dir = root.join("config");
    run_client(&dir, Some(&root), None, false)?;
    Ok(dir)
}

/// `magvault init --mode client`: client config directory, staging, logs, starter profiles.
pub fn run_client(dir: &Path, root: Option<&Path>, server: Option<&str>, write_pointer: bool) -> Result<Done> {
    let (dir, mut created) = config_files(dir, root, &|r| client_path_conf(r, server), CLIENT_MAGVAULT_CONF)?;
    let cc = crate::config::load_client(&dir)?;
    crate::config::check_not_tmp("staging", &cc.staging)?;
    std::fs::create_dir_all(&cc.logs).ctx(format!("cannot create {}", cc.logs.display()))?;
    std::fs::create_dir_all(&cc.cameras).ctx(format!("cannot create {}", cc.cameras.display()))?;
    let mut notes = Vec::new();
    install_shipped(&cc.cameras, STARTER_CAMERAS, &mut created, &mut notes)?;
    Ok(Done { created, pointer: if write_pointer { Some(pointer_to(&dir)?) } else { None }, notes })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kept_profile_says_which_keys_differ_from_the_shipped_one() {
        let shipped = "# Sony FX6\nid: sony-fx6\nshort_name: FX6\ngammas: S-Log3\n";
        assert_eq!(differing_keys(shipped, shipped), "comments or spacing only");
        assert_eq!(
            differing_keys("id: sony-fx6\nshort_name: FX6\ngammas: S-Log3\n", shipped),
            "comments or spacing only"
        );
        assert_eq!(differing_keys("id: sony-fx6\ngammas: S-Log2\n", shipped), "gammas, short_name");
        let many = "id: x\na: 1\nb: 2\nc: 3\n";
        assert_eq!(differing_keys(many, shipped), "a, b, c, gammas, …");
        let dir = crate::testkit::scratch("init-kept");
        std::fs::write(dir.join("sony-fx6.txt"), "id: sony-fx6\ngammas: S-Log2\n").unwrap();
        let (mut created, mut notes) = (Vec::new(), Vec::new());
        install_shipped(&dir, &[("sony-fx6.txt", shipped)], &mut created, &mut notes).unwrap();
        assert!(
            created.is_empty() && notes[0].contains("differs from the shipped sony-fx6.txt in gammas, short_name;"),
            "{notes:?}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_new_client_has_its_folders_and_no_server_yet() {
        let home = crate::testkit::scratch("init-new-client");
        let dir = new_client_in(&home).unwrap();
        assert_eq!(dir, home.join("magvault/config").canonicalize().unwrap());
        let cc = config::load_client(&dir).unwrap();
        assert_eq!(cc.staging, home.join("magvault/staging"));
        assert!(cc.server.is_none() && cc.logs.is_dir());
        assert!(std::fs::read_dir(&cc.cameras).unwrap().count() > 5, "it knows the cameras");
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn the_files_init_writes_hold_only_known_keys() {
        // E3: a fresh install must not warn about its own config files.
        let none = |text: &str, known: &[&str]| {
            let w = config::unknown_keys(Path::new("f"), text, known);
            assert!(w.is_empty(), "{w:?}");
        };
        none(&path_conf(Path::new("/srv/magvault")), config::SERVER_PATH_KEYS);
        let layout = server_layout(Path::new("/srv/magvault"));
        none(&layout, config::SERVER_PATH_KEYS);
        for line in ["bins: /srv/exports/magvault\n", "cameras: /srv/magvault/cameras\n", "db: /srv/magvault/db\n"] {
            assert!(layout.contains(line), "{layout}");
        }
        none(MAGVAULT_CONF, config::SERVER_SETTINGS_KEYS);
        none(&client_path_conf(Path::new("/home/op/mv"), Some("server")), config::CLIENT_PATH_KEYS);
        none(CLIENT_MAGVAULT_CONF, config::CLIENT_SETTINGS_KEYS);
        // The commented-out keys in the templates are known too, once uncommented.
        none(
            &MAGVAULT_CONF.replace("# ffprobe:", "ffprobe:").replace("# ffmpeg:", "ffmpeg:"),
            config::SERVER_SETTINGS_KEYS,
        );
        none(&CLIENT_MAGVAULT_CONF.replace("# ffprobe:", "ffprobe:"), config::CLIENT_SETTINGS_KEYS);
    }

    #[test]
    fn starter_cameras_are_every_profile_in_share() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("share/cameras");
        let mut in_share: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.ends_with(".cam"))
            .collect();
        in_share.sort();
        let mut shipped: Vec<String> = STARTER_CAMERAS.iter().map(|(n, _)| n.to_string()).collect();
        shipped.sort();
        assert_eq!(shipped, in_share, "build.rs lists share/cameras/*.cam into STARTER_CAMERAS");
        for (name, text) in STARTER_CAMERAS {
            assert_eq!(&std::fs::read_to_string(dir.join(name)).unwrap(), text);
            crate::profiles::parse_camera(Path::new(name), text).unwrap_or_else(|e| panic!("{name}: {e}"));
        }
    }
}
