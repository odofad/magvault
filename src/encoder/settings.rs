//! The encoder's settings and backend (`magvault.conf`: `encoder`, the 320p profiles,
//! `vaapi_device`), and what the running serve uses as `encoder status` and the TUI show it.

use super::{ffmpeg_path, logged};
use crate::config::Config;
use crate::db::Db;
use crate::error::{Error, Result};
use crate::log::Log;
use crate::profiles::EncoderProfile;
use std::path::{Path, PathBuf};

pub const DEFAULT_DEVICE: &str = "/dev/dri/renderD128";

#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    pub gpu: bool,
    pub cpu_profile: String,
    pub gpu_profile: String,
    pub device: PathBuf,
}

pub fn settings(cfg: &Config) -> Result<Settings> {
    let gpu = match cfg.setting("encoder").unwrap_or("gpu") {
        "gpu" => true,
        "cpu" => false,
        other => crate::bail!("encoder: {other:?} in magvault.conf must be gpu or cpu"),
    };
    Ok(Settings {
        gpu,
        cpu_profile: crate::ingest::proxy_profile_id(cfg)?,
        gpu_profile: cfg.setting("default_profile_320p_gpu").unwrap_or("default-320p-gpu").to_string(),
        device: PathBuf::from(cfg.setting("vaapi_device").unwrap_or(DEFAULT_DEVICE)),
    })
}

/// The render device can be opened for reading and writing (the `render` group).
pub fn device_usable(dev: &Path) -> std::result::Result<(), String> {
    std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(dev)
        .map(|_| ())
        .map_err(|e| format!("{}: {e} (is magvault in group render? check with vainfo)", dev.display()))
}

/// What 320p jobs run with: the GPU profile when `encoder: gpu` and the device and profile
/// are usable, else the CPU profile (`why_cpu` says why, logged once).
#[derive(Debug, Clone)]
pub struct Backend {
    pub cpu: EncoderProfile,
    pub gpu: Option<EncoderProfile>,
    pub device: PathBuf,
    pub why_cpu: Option<String>,
}

pub fn backend(cfg: &Config) -> Result<Backend> {
    let s = settings(cfg)?;
    let encs = crate::profiles::load_encoders(&cfg.paths.encoders).profiles;
    let find = |id: &str| encs.iter().find(|e| e.id == id).cloned();
    let cpu = find(&s.cpu_profile).ok_or_else(|| {
        Error::new(format!("CPU profile {} not found in {}", s.cpu_profile, cfg.paths.encoders.display()))
    })?;
    if cpu.vaapi() {
        crate::bail!("default_profile_320p {} is a VAAPI profile; it must be the CPU profile (libx264)", cpu.id);
    }
    if !s.gpu {
        return Ok(Backend { cpu, gpu: None, device: s.device, why_cpu: None });
    }
    let why = match find(&s.gpu_profile) {
        None => Some(format!("GPU profile {} not found in {}", s.gpu_profile, cfg.paths.encoders.display())),
        Some(g) if !g.vaapi() => Some(format!("default_profile_320p_gpu {} is not a VAAPI profile", g.id)),
        Some(_) => device_usable(&s.device).err(),
    };
    match why {
        Some(w) => Ok(Backend { cpu, gpu: None, device: s.device, why_cpu: Some(w) }),
        None => Ok(Backend { gpu: find(&s.gpu_profile), cpu, device: s.device, why_cpu: None }),
    }
}

/// One line for a backend: "GPU · <profile> · <device>" or "CPU · <profile> (GPU not usable: …)".
pub fn backend_line(b: &Backend) -> String {
    match (&b.gpu, &b.why_cpu) {
        (Some(g), _) => format!("GPU · {} · {}", g.id, b.device.display()),
        (None, Some(why)) => format!("CPU · {} (GPU not usable: {why})", b.cpu.id),
        (None, None) => format!("CPU · {}", b.cpu.id),
    }
}

fn settings_key(cfg: &Config) -> String {
    match settings(cfg) {
        Ok(s) => format!(
            "encoder: {} · CPU {} · GPU {} · {}",
            if s.gpu { "gpu" } else { "cpu" },
            s.cpu_profile,
            s.gpu_profile,
            s.device.display()
        ),
        Err(e) => e.into_msg(),
    }
}

/// The encoder as `encoder status` and the TUI show it.
/// Record what this serve uses (before its heartbeat says it is alive, so `encoder status`
/// never shows the previous serve's backend).
pub fn record_live(cfg: &Config, db: &Db, log: &Log) {
    logged(log, "the encoder settings", db.record_encoder_settings(&settings_key(cfg)));
    let line = match backend(cfg) {
        Ok(b) => backend_line(&b),
        Err(e) => format!("not usable: {}", e.msg()),
    };
    logged(log, "the encoder backend", db.record_encoder_backend(&line));
    logged(log, "whether ffmpeg is found", db.record_encoder_ffmpeg(ffmpeg_path().as_deref()));
}

pub struct Live {
    /// The backend line: serve's own while serve runs, else worked out from the config.
    pub backend: String,
    /// serve is running and reported its backend.
    pub from_serve: bool,
    pub ffmpeg_missing: bool,
    /// magvault.conf changed since serve started: what it says now (a restart applies it).
    pub config_changed: Option<String>,
}

pub fn live(cfg: &Config, db: &Db) -> Live {
    let from_config = || match backend(cfg) {
        Ok(b) => backend_line(&b),
        Err(e) => format!("not usable: {}", e.msg()),
    };
    let alive = crate::gate::serve_state(&crate::projects::results_dir(cfg)) == "serve alive";
    let rec = db.encoder_live().unwrap_or_default();
    match (alive, rec.backend) {
        (true, Some(line)) => {
            let now = settings_key(cfg);
            let then = rec.settings.unwrap_or_default();
            Live {
                backend: line,
                from_serve: true,
                ffmpeg_missing: rec.ffmpeg_found == Some(false),
                config_changed: (now != then).then_some(now),
            }
        }
        _ => Live {
            backend: from_config(),
            from_serve: false,
            ffmpeg_missing: ffmpeg_path().is_none(),
            config_changed: None,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_backend_is_the_gpu_profile_only_when_usable_and_its_line_says_why_not() {
        // D6: serve's start-up line is backend_line, with the reason on the same line.
        let mut s = crate::testkit::server("enc-backend");
        s.cfg.settings.insert("encoder".into(), "cpu".into());
        let b = backend(&s.cfg).unwrap();
        assert_eq!((b.gpu.is_none(), b.why_cpu.is_none()), (true, true), "encoder: cpu is not a fallback");
        assert_eq!(backend_line(&b), "CPU · default-320p");
        s.cfg.settings.insert("encoder".into(), "gpu".into());
        s.cfg.settings.insert("vaapi_device".into(), s.root.join("no-such-device").display().to_string());
        let b = backend(&s.cfg).unwrap();
        let why = b.why_cpu.clone().expect("a device that cannot be opened");
        assert_eq!(backend_line(&b), format!("CPU · default-320p (GPU not usable: {why})"));
        s.cfg.settings.insert("default_profile_320p_gpu".into(), "default-320p".into());
        assert!(backend(&s.cfg).unwrap().why_cpu.is_some(), "a GPU profile that is not VAAPI");
        s.cfg.settings.insert("default_profile_320p".into(), "default-320p-gpu".into());
        assert!(backend(&s.cfg).is_err(), "the CPU profile must not be a VAAPI profile");
        s.cfg.settings.insert("encoder".into(), "fast".into());
        assert!(backend(&s.cfg).is_err());
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn encoder_status_shows_what_the_running_serve_uses_and_a_config_change_since() {
        // Hardware test of 5d6f535: `encoder status` worked the backend out from the config
        // file as the caller read it, so it could differ from what serve used.
        let mut s = crate::testkit::server("enc-live");
        s.cfg.settings.insert("encoder".into(), "cpu".into());
        record_live(&s.cfg, &s.db, &Log::new(&s.cfg.paths.logs));
        let alive = crate::projects::results_dir(&s.cfg).join(crate::gate::ALIVE_FILE);
        std::fs::create_dir_all(alive.parent().unwrap()).unwrap();
        std::fs::write(&alive, format!("alive {} 42 idle\n", crate::time::now_secs())).unwrap();
        let l = live(&s.cfg, &s.db);
        assert_eq!((l.backend.as_str(), l.from_serve, l.config_changed.is_none()), ("CPU · default-320p", true, true));
        s.cfg.settings.insert("encoder".into(), "gpu".into());
        let l = live(&s.cfg, &s.db);
        assert_eq!(l.backend, "CPU · default-320p", "serve's own line until it restarts");
        assert!(l.config_changed.is_some(), "magvault.conf changed since serve started");
        std::fs::write(&alive, format!("stopped {}\n", crate::time::now_secs())).unwrap();
        let l = live(&s.cfg, &s.db);
        assert!(!l.from_serve, "serve is not running: worked out from the config");
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
