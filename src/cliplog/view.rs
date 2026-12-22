//! What Logging reads (database opened read-only), for the server TUI's Logging screen and
//! `magvault logging`: the mags with their logged counts and project labels, the type-ahead
//! lists, and a mag's clips with their logging. Kept out of the TUI so the command line does
//! not depend on it.

use super::ClipLog;
use crate::config::Config;
use crate::db::Db;
use crate::error::Result;
use crate::mag::store::{self, Clip, LogMag, ProxyStatus};

/// A mag in the list, with its display name and its project's label.
#[derive(Debug, Clone, PartialEq)]
pub struct MagRow {
    pub mag: LogMag,
    /// Its display name (PLAN.md D2), in its first project.
    pub name: String,
    pub project: String,
}

/// A clip in the list: its path, proxy, media line and logging as serve has it (or as
/// sent, before serve answers).
#[derive(Debug, Clone, PartialEq)]
pub struct ClipRow {
    pub id: String,
    pub rel: String,
    pub proxy: ProxyStatus,
    /// `1920x1080 · 25 fps · 0:41`.
    pub info: String,
    pub saved: ClipLog,
}

/// What the screen reads when it opens (and after serve answers).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LogData {
    pub mags: Vec<MagRow>,
    /// The type-ahead lists: every tag; every camera operator and director / producer.
    pub tags: Vec<String>,
    pub people: Vec<String>,
    pub error: Option<String>,
}

/// The mag list and the type-ahead lists.
pub fn load(cfg: &Config) -> LogData {
    let read = || -> Result<LogData> {
        let db = Db::open_readonly(&cfg.paths.db_file())?;
        let projects = crate::projects::store::list(&db)?;
        let label = |id: &str| projects.iter().find(|p| p.id == id).map(|p| p.label()).unwrap_or_default();
        let names = crate::mag::names::Names::load(&db, &crate::profiles::load_cameras(&cfg.paths.cameras).profiles)?;
        let mut mags: Vec<MagRow> = store::log_mags(&db)?
            .into_iter()
            .map(|m| MagRow {
                project: label(&m.project_id),
                name: names.or_folder(&m.id, &m.folder, None).to_string(),
                mag: m,
            })
            .collect();
        // By display name, as the Library and `magvault mags` list them.
        mags.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(LogData { mags, tags: store::tag_names(&db)?, people: store::person_names(&db)?, error: None })
    };
    read().unwrap_or_else(|e| LogData { error: Some(e.into_msg()), ..Default::default() })
}

/// A mag's clips, by path, with their logging.
pub fn load_clips(cfg: &Config, mag: &str) -> Result<Vec<ClipRow>> {
    let db = Db::open_readonly(&cfg.paths.db_file())?;
    Ok(store::mag_logs(&db, mag)?
        .into_iter()
        .map(|(c, saved)| ClipRow {
            info: media_line(&c),
            id: c.id,
            rel: c.relative_path,
            proxy: c.proxy_status,
            saved,
        })
        .collect())
}

/// `1920x1080 · 25 fps · 0:41` (the parts known).
pub fn media_line(c: &Clip) -> String {
    let mut parts = Vec::new();
    if let (Some(w), Some(h)) = (c.width, c.height) {
        parts.push(format!("{w}x{h}"));
    }
    if let Some(f) = c.fps.as_deref().and_then(fps_label) {
        // Interlaced: `25i` (frames a second), never the field rate.
        parts.push(if f.ends_with('i') { f } else { format!("{f} fps") });
    }
    if let Some(ms) = c.duration_ms {
        let s = ms / 1000;
        parts.push(format!("{}:{:02}", s / 60, s % 60));
    }
    parts.join(" · ")
}

/// A frame rate as stored (`25`, `25/1`, `30000/1001`, interlaced `25/1i`), as people say
/// it (`25`, `29.97`, `25i`).
pub fn fps_label(raw: &str) -> Option<String> {
    let (fps, interlaced) = rate(raw)?;
    let s = format!("{fps:.3}");
    let i = if interlaced { "i" } else { "" };
    Some(format!("{}{i}", s.trim_end_matches('0').trim_end_matches('.')))
}

/// A stored rate (`25/1`, `30000/1001`, `25/1i`): frames a second, and whether it is
/// interlaced.
fn rate(raw: &str) -> Option<(f64, bool)> {
    let (raw, interlaced) = match raw.trim().strip_suffix('i') {
        Some(r) => (r, true),
        None => (raw.trim(), false),
    };
    let (n, d) = raw.split_once('/').unwrap_or((raw, "1"));
    let (n, d): (f64, f64) = (n.trim().parse().ok()?, d.trim().parse().ok()?);
    if d == 0.0 {
        return None;
    }
    Some((n / d, interlaced))
}

/// Frame rates as labels, each once, in one order everywhere (the Library, `mags show`):
/// the slowest first, progressive before interlaced at the same rate. Unreadable ones are
/// left out.
pub fn rate_labels<'a>(raws: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    let mut rates: Vec<(f64, bool, String)> = Vec::new();
    for raw in raws {
        let (Some((value, interlaced)), Some(label)) = (rate(raw), fps_label(raw)) else { continue };
        if !rates.iter().any(|(_, _, l)| *l == label) {
            rates.push((value, interlaced, label));
        }
    }
    rates.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    rates.into_iter().map(|(_, _, l)| l).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rates_are_listed_once_slowest_first_progressive_before_interlaced() {
        assert_eq!(rate_labels(["50/1", "25/1i", "25/1", "50/1", "x"]), ["25", "25i", "50"]);
        assert_eq!(rate_labels(["30000/1001", "24000/1001"]), ["23.976", "29.97"]);
    }

    #[test]
    fn the_media_line_says_size_rate_and_length() {
        assert_eq!(fps_label("25/1").as_deref(), Some("25"));
        assert_eq!(fps_label("25/1i").as_deref(), Some("25i"));
        assert_eq!(fps_label("30000/1001").as_deref(), Some("29.97"));
        assert_eq!(fps_label("50").as_deref(), Some("50"));
        assert_eq!(fps_label("1/0"), None);
        let c = Clip {
            id: "c".into(),
            relative_path: "A".into(),
            duration_ms: Some(2_470_000),
            fps: Some("24000/1001".into()),
            width: Some(1920),
            height: Some(1080),
            rating: None,
            slow_motion: false,
            shot_type: String::new(),
            description: String::new(),
            technical_note: String::new(),
            proxy_status: store::ProxyStatus::Ready,
        };
        assert_eq!(media_line(&c), "1920x1080 · 23.976 fps · 41:10");
        assert_eq!(media_line(&Clip { width: None, fps: None, ..c }), "41:10");
    }
}
