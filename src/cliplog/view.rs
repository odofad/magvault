//! What Logging reads (database opened read-only), for the server TUI's Logging screen and
//! `magvault logging`: the mags with their logged counts and the facts their clips inherit,
//! the shared lists, and a mag's clips with their logging and notes. Kept out of the TUI so
//! the command line does not depend on it.

use super::{clip_name, ClipLog, Kind, Lists, Note};
use crate::claims::Claim;
use crate::config::Config;
use crate::db::Db;
use crate::error::Result;
use crate::imports::Import;
use crate::mag::store::{self, Clip, LogMag, ProxyStatus};
use std::collections::BTreeMap;

/// A mag in the list, with the names of what it points to.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MagRow {
    pub mag: LogMag,
    /// Its display name (PLAN.md D2), in its first project.
    pub name: String,
    pub project: String,
    /// Its camera's short name, or `Mixed`.
    pub camera: String,
    /// Its primary project's label.
    pub primary: String,
    /// Who is logging it now (PLAN.md D41).
    pub claim: Option<Claim>,
}

/// A clip in the list: its number, path, proxy, media line and logging as serve has it (or
/// as sent, before serve answers).
#[derive(Debug, Clone, PartialEq)]
pub struct ClipRow {
    pub id: String,
    pub number: i64,
    pub rel: String,
    pub proxy: ProxyStatus,
    /// Its media in one line ([`media_line`]).
    pub info: String,
    /// The recorded and the playback frame rate, as people say them.
    pub rates: (Option<String>, Option<String>),
    /// Whether the two say slow motion; `None` when one is not known.
    pub slowed: Option<bool>,
    pub saved: ClipLog,
    pub notes: Vec<Note>,
    /// What only a photo has; `None` for a clip.
    pub photo: Option<store::Photo>,
}

impl ClipRow {
    pub fn kind(&self) -> Kind {
        self.photo.as_ref().map_or(Kind::Video, |_| Kind::Photo)
    }

    /// The number of the first photo of its burst.
    pub fn burst(&self) -> Option<i64> {
        self.photo.as_ref()?.burst
    }

    pub fn is_slow(&self) -> bool {
        self.saved.slow_motion.is_slow(self.slowed)
    }

    /// Its readable name in this mag (PLAN.md D39).
    pub fn name(&self, mag: &LogMag, lists: &Lists) -> String {
        clip_name(&self.saved, self.kind(), self.number, &mag.location, lists)
    }
}

/// A mag opened for logging.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MagClips {
    /// By clip number.
    pub clips: Vec<ClipRow>,
    /// The notes on the mag itself.
    pub notes: Vec<Note>,
    /// The animals of its project, the most used first (the picker's short list).
    pub animals: Vec<String>,
    /// On a client: each clip's proxy, by the clip's id, where the server has one: its path
    /// below the server's `proxies/` and in the client's cache.
    pub proxies: BTreeMap<String, String>,
    /// What outside tools offer for its clips (PLAN.md D31).
    pub imports: Vec<Import>,
}

/// What the screen reads when it opens (and after serve answers).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LogData {
    pub mags: Vec<MagRow>,
    pub lists: Lists,
    pub error: Option<String>,
}

impl LogData {
    /// Nothing could be read, and why.
    pub fn failed(e: crate::error::Error) -> LogData {
        LogData { error: Some(e.into_msg()), ..LogData::default() }
    }

    /// Each mag with the claim that holds on it at `now`.
    pub fn with_claims(mut self, claims: Vec<Claim>, now: i64) -> LogData {
        for c in claims.into_iter().filter(|c| !c.is_void(now)) {
            if let Some(m) = self.mags.iter_mut().find(|m| m.mag.folder == c.mag) {
                m.claim = Some(c);
            }
        }
        self
    }
}

/// The mag list and the shared lists.
pub fn load(cfg: &Config) -> LogData {
    let from_db = || -> Result<LogData> {
        let db = Db::open_readonly(&cfg.paths.db_file())?;
        let cams = crate::profiles::load_cameras(&cfg.paths.cameras).profiles;
        let now = crate::time::now_secs();
        let claims = crate::claims::folder(cfg).map(|d| crate::claims::current(&d, now)).unwrap_or_default();
        Ok(read(&db, &crate::mag::names::short_names(&cams), Lists::load(cfg)?)?.with_claims(claims, now))
    };
    from_db().unwrap_or_else(LogData::failed)
}

/// The mag list from `db`, the live database or a client's copy ([`crate::catalogue::copy`]).
/// `shorts`: the cameras' short names.
///
/// # Errors
/// A database error.
pub fn read(db: &Db, shorts: &BTreeMap<String, String>, lists: Lists) -> Result<LogData> {
    let projects = crate::projects::store::list(db)?;
    let label = |id: &str| projects.iter().find(|p| p.id == id).map(|p| p.name.clone()).unwrap_or_default();
    let names = crate::mag::names::Names::with_cameras(db, shorts)?;
    let mut mags: Vec<MagRow> = store::log_mags(db)?
        .into_iter()
        .map(|m| MagRow {
            project: label(&m.project_id),
            primary: label(&m.primary_project),
            name: names.or_folder(&m.id, &m.folder, None).to_string(),
            camera: crate::mag::names::camera_part(camera_of(&m), shorts),
            claim: None,
            mag: m,
        })
        .collect();
    // By display name, as the Library and `magvault mags` list them.
    mags.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(LogData { mags, lists, error: None })
}

fn camera_of(m: &LogMag) -> crate::mag::names::Camera<'_> {
    use crate::mag::names::Camera;
    match m.camera_profile_id.as_str() {
        _ if m.mixed_cameras => Camera::Mixed,
        "" => Camera::Unknown,
        id => Camera::Profile(id),
    }
}

/// A mag's clips, by number, with their logging and notes.
///
/// # Errors
/// A database error.
pub fn load_clips(cfg: &Config, mag: &LogMag) -> Result<MagClips> {
    read_clips(&Db::open_readonly(&cfg.paths.db_file())?, mag)
}

/// [`load_clips`] from `db`, as [`read`] takes it.
///
/// # Errors
/// A database error.
pub fn read_clips(db: &Db, mag: &LogMag) -> Result<MagClips> {
    let mut out = MagClips {
        animals: store::project_animals(db, &mag.project_id)?,
        imports: crate::imports::store::of_mag(db, &mag.id)?,
        ..MagClips::default()
    };
    for (c, saved) in store::mag_logs(db, &mag.id)? {
        let label = |r: &Option<String>| r.as_deref().and_then(fps_label);
        out.clips.push(ClipRow {
            info: media_line(&c),
            rates: (label(&c.recorded_fps), label(&c.fps)),
            slowed: crate::probe::slowed(c.recorded_fps.as_deref(), c.fps.as_deref()),
            id: c.id,
            number: c.number,
            rel: c.relative_path,
            proxy: c.proxy_status,
            saved,
            notes: Vec::new(),
            photo: c.photo,
        });
    }
    for n in store::notes_of(db, &mag.id)? {
        match n.clip.and_then(|id| out.clips.iter_mut().find(|c| c.id == id)) {
            Some(c) => c.notes.push(n.note),
            None => out.notes.push(n.note),
        }
    }
    Ok(out)
}

/// `1920x1080 · 25 fps · 0:41` (the parts known); of a photo its files and the camera's
/// settings: `RAW + JPEG · 200 mm · 1/2000 s · f/4 · ISO 800`.
pub fn media_line(c: &Clip) -> String {
    if let Some(p) = &c.photo {
        return [&p.files, &p.settings].into_iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join(" · ");
    }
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
            number: 1,
            recorded_fps: None,
            duration_ms: Some(2_470_000),
            fps: Some("24000/1001".into()),
            width: Some(1920),
            height: Some(1080),
            proxy_status: store::ProxyStatus::Ready,
            photo: None,
        };
        assert_eq!(media_line(&c), "1920x1080 · 23.976 fps · 41:10");
        assert_eq!(media_line(&Clip { width: None, fps: None, ..c.clone() }), "41:10");
        let photo = store::Photo { files: "RAW + JPEG".into(), settings: "200 mm · f/4".into(), ..Default::default() };
        assert_eq!(media_line(&Clip { photo: Some(photo), ..c }), "RAW + JPEG · 200 mm · f/4");
    }
}
