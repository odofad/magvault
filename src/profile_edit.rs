//! The Profile editor's work (PLAN.md "Profile Editor module", "`.cam` file schema
//! (locked)", "Encoder profiles"; docs/mockups/profile-editor.md), shared by the screen and
//! `magvault profiles`: the profile files of a type, a draft with one value per schema
//! field, the text it would write, the checks (the same parse `serve` and ingest use, so a
//! file saved here is a file they load), and save and delete, logged under `profiles`.
//!
//! Files on disk stay the source of truth. A save changes only the keys whose value
//! changed, in place (`textfile::set_keys`): comments, unknown keys and the order are kept.
//! A profile's id is its file name, fixed once made; `c` duplicates under a new id. The
//! encoder rules enforced at encode time (frame rate, aspect, audio channels) are shown as
//! "source (locked)" and never written. An encoder profile makes proxies or files for people
//! (its `type`; PLAN.md D82): of a proxy's, the format is shown as facts.

use crate::config::Config;
use crate::error::{Error, Result};
use crate::profiles::{self, valid_id};
use crate::textfile::{atomic_write, parse_config, set_keys};
use std::path::{Path, PathBuf};

crate::text_enum! {
    /// A profile type: the Type pane's rows ("future types appear here").
    pub enum ProfileKind {
        Camera = "camera",
        Encoder = "encoder",
    }
}

impl Default for ProfileKind {
    /// The Type pane's first row.
    fn default() -> Self {
        ProfileKind::Camera
    }
}

/// A row of the edit pane: a schema key, or a rule shown as locked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Row {
    Key(&'static str),
    /// Shown as "source (locked)": enforced at encode time, not stored (label).
    Locked(&'static str),
    /// What every proxy is (label, value): shown, not edited (PLAN.md D82).
    Fact(&'static str, &'static str),
}

const CAMERA_ROWS: &[Row] = &[
    Row::Key("name"),
    Row::Key("id"),
    Row::Key("short_name"),
    Row::Key("vendor"),
    Row::Key("model"),
    Row::Key("card_layout"),
    Row::Key("filename_pattern"),
    Row::Key("file_formats"),
    Row::Key("default_format"),
    Row::Key("gamma"),
    Row::Key("default_gamma"),
    Row::Key("gamut"),
    Row::Key("default_gamut"),
    Row::Key("typical_resolutions"),
    Row::Key("typical_fps"),
    Row::Key("audio_channels"),
    Row::Key("notes"),
];

const ENCODER_ROWS: &[Row] = &[
    Row::Key("name"),
    Row::Key("id"),
    Row::Key("type"),
    Row::Key("codec"),
    Row::Key("height"),
    Row::Key("rate_control"),
    Row::Key("crf"),
    Row::Key("bitrate"),
    Row::Key("qp"),
    Row::Key("preset"),
    Row::Key("audio_codec"),
    Row::Key("audio_bitrate"),
    Row::Key("container"),
    Row::Locked("frame rate"),
    Row::Locked("aspect"),
    Row::Locked("audio channels"),
    Row::Key("notes"),
];

/// A proxy's profile: the same, with its format as facts.
const PROXY_ROWS: &[Row] = &[
    Row::Key("name"),
    Row::Key("id"),
    Row::Key("type"),
    Row::Key("codec"),
    Row::Fact("codec family", "H.264"),
    Row::Fact("bit depth", "8-bit"),
    Row::Fact("colour sampling", "4:2:0"),
    Row::Key("height"),
    Row::Key("rate_control"),
    Row::Key("crf"),
    Row::Key("bitrate"),
    Row::Key("qp"),
    Row::Key("preset"),
    Row::Fact("audio_codec", "aac"),
    Row::Key("audio_bitrate"),
    Row::Fact("container", "mp4"),
    Row::Locked("frame rate"),
    Row::Locked("aspect"),
    Row::Locked("audio channels"),
    Row::Key("notes"),
];

/// What a locked row shows.
pub const LOCKED: &str = "source (locked)";

impl ProfileKind {
    pub fn ext(self) -> &'static str {
        match self {
            ProfileKind::Camera => "cam",
            ProfileKind::Encoder => "enc",
        }
    }

    /// Its folder (path.conf `cameras` / `encoders`).
    pub fn dir(self, cfg: &Config) -> PathBuf {
        match self {
            ProfileKind::Camera => cfg.paths.cameras.clone(),
            ProfileKind::Encoder => cfg.paths.encoders.clone(),
        }
    }

    pub fn rows(self) -> &'static [Row] {
        match self {
            ProfileKind::Camera => CAMERA_ROWS,
            ProfileKind::Encoder => ENCODER_ROWS,
        }
    }

    /// The schema keys, in the edit pane's order.
    pub fn keys(self) -> Vec<&'static str> {
        self.rows()
            .iter()
            .filter_map(|r| match r {
                Row::Key(k) => Some(*k),
                Row::Locked(_) | Row::Fact(..) => None,
            })
            .collect()
    }

    /// The file a new profile starts from (the shipped files' layout).
    fn template(self, id: &str) -> String {
        match self {
            ProfileKind::Camera => format!(
                "format: {}\n# Magvault camera profile\nname: {id}\nid: {id}\nshort_name:\n\n# Detection\nvendor:\nmodel:\ncard_layout:\nfilename_pattern:\n\n# Media\nfile_formats:\ndefault_format:\n\ngamma:\ndefault_gamma:\n\ngamut:\ndefault_gamut:\n\n# Optional technical hints\ntypical_resolutions:\ntypical_fps:\naudio_channels:\n\nnotes:\n",
                profiles::CAMERA_FORMAT
            ),
            ProfileKind::Encoder => format!(
                "format: {}\n# Magvault encoder profile\nname: {id}\nid: {id}\ntype: custom          # 320p | hq (proxies) | custom (a file for people)\n\n# Video\ncodec: libx264\nheight: 320           # \"source\" = no resize; width keeps the aspect\nrate_control: crf     # crf | bitrate (qp: VAAPI only); a file for people may leave it out\ncrf: 23\npreset: veryfast\n\n# Audio\naudio_codec: aac\naudio_bitrate: 128k\n# every channel kept, one mono stream per channel; frame rate and aspect are always source:\n# not stored, not editable\n\n# Container\ncontainer: mp4\n\nnotes:\n",
                profiles::ENCODER_FORMAT
            ),
        }
    }

    fn parse(self, path: &Path, text: &str) -> std::result::Result<(), String> {
        match self {
            ProfileKind::Camera => profiles::parse_camera(path, text).map(|_| ()),
            ProfileKind::Encoder => profiles::parse_encoder(path, text).map(|_| ()),
        }
    }
}

/// What the files of a profile are for: the list's headings (PLAN.md D82).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Group {
    Proxies,
    People,
}

impl Group {
    /// By an encoder profile's `type:`; one of no known type is nobody's proxy.
    fn of(kind: ProfileKind, type_: &str) -> Option<Group> {
        let group = if profiles::is_proxy(type_) { Group::Proxies } else { Group::People };
        (kind == ProfileKind::Encoder).then_some(group)
    }

    pub fn heading(self) -> &'static str {
        match self {
            Group::Proxies => "Proxies",
            Group::People => "Files for people",
        }
    }

    /// The line under a profile's name.
    pub fn about(self) -> &'static str {
        match self {
            Group::Proxies => "Proxy · played in Magvault · H.264, 8-bit",
            Group::People => "File for people · not played in Magvault",
        }
    }
}

/// A profile file in the list: its id (the file name) and, when it does not load, why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub id: String,
    /// Of an encoder profile.
    pub group: Option<Group>,
    pub path: PathBuf,
    pub problem: Option<String>,
}

/// The profile files of `kind` in `dir`, by name (encoders: the proxies first), each with
/// whether it loads.
pub fn list(kind: ProfileKind, dir: &Path) -> Vec<Entry> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|rd| rd.flatten().map(|e| e.path()).filter(|p| p.is_file()).collect())
        .unwrap_or_default();
    v.retain(|p| p.extension().is_some_and(|e| e == kind.ext()));
    let mut found: Vec<Entry> = v
        .into_iter()
        .map(|path| {
            let id = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            let (problem, group) = match std::fs::read_to_string(&path) {
                Ok(t) => {
                    let of = Draft::from_text(kind, &path, t.clone()).group();
                    (kind.parse(&path, &t).err(), of)
                }
                Err(e) => (Some(e.to_string()), Group::of(kind, "")),
            };
            Entry { id, group, path, problem }
        })
        .collect();
    found.sort_by(|a, b| (a.group, &a.id).cmp(&(b.group, &b.id)));
    found
}

/// How a check came out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    Ok,
    /// Blocks the save.
    Bad,
    /// Said, does not block.
    Warn,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Check {
    pub mark: Mark,
    pub text: String,
}

/// A profile being edited: the file as it is on disk (empty for a new one) and the values.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Draft {
    pub kind: ProfileKind,
    pub path: PathBuf,
    /// The file's text as read; a new profile's template until it is saved.
    pub original: String,
    pub new: bool,
    /// A new profile copied from another: that profile's id.
    pub from: Option<String>,
    /// One value per schema key, in [`ProfileKind::keys`] order.
    pub values: Vec<(String, String)>,
}

impl Draft {
    /// Open a profile file.
    ///
    /// # Errors
    /// It cannot be read.
    pub fn open(kind: ProfileKind, path: &Path) -> Result<Draft> {
        let text =
            std::fs::read_to_string(path).map_err(|e| Error::new(format!("cannot read {}: {e}", path.display())))?;
        Ok(Draft::from_text(kind, path, text))
    }

    fn from_text(kind: ProfileKind, path: &Path, text: String) -> Draft {
        let kv = parse_config(&text);
        let get = |k: &str| kv.iter().rev().find(|(x, _)| x == k).map(|(_, v)| v.clone()).unwrap_or_default();
        let values = kind.keys().into_iter().map(|k| (k.to_string(), get(k))).collect();
        Draft { kind, path: path.to_path_buf(), original: text, new: false, from: None, values }
    }

    /// A new profile `id` in `dir`, from the template; or a duplicate of `from` under it.
    ///
    /// # Errors
    /// Not a profile id, or a file with that name is there already.
    pub fn create(kind: ProfileKind, dir: &Path, id: &str, from: Option<&Draft>) -> Result<Draft> {
        if !valid_id(id) {
            crate::bail!("an id is lower-case letters, digits and -, at most 64 (it is the file name)");
        }
        let path = dir.join(format!("{id}.{}", kind.ext()));
        if path.exists() {
            crate::bail!("{} exists already", path.display());
        }
        // A copy keeps the source's comments, keys and unsaved values, under the new id.
        let original = match from {
            None => kind.template(id),
            Some(src) => set_keys(&src.text(), &[("id".to_string(), id.to_string())]),
        };
        Ok(Draft { new: true, from: from.map(Draft::id), ..Draft::from_text(kind, &path, original) })
    }

    pub fn id(&self) -> String {
        self.path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
    }

    /// What its files are for, of an encoder profile; by the `type` as it stands.
    pub fn group(&self) -> Option<Group> {
        Group::of(self.kind, self.value("type"))
    }

    /// A new profile from the template, as one that makes proxies.
    pub fn make_proxy(&mut self) {
        for (key, value) in &mut self.values {
            match key.as_str() {
                "type" => *value = "320p".into(),
                // For each channel, as the shipped ones have it.
                "audio_bitrate" => *value = "48k".into(),
                _ => {}
            }
        }
    }

    /// The edit pane's rows.
    pub fn rows(&self) -> &'static [Row] {
        match self.group() {
            Some(Group::Proxies) => PROXY_ROWS,
            _ => self.kind.rows(),
        }
    }

    pub fn value(&self, key: &str) -> &str {
        self.values.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str()).unwrap_or("")
    }

    /// Set one value as typed. The id is the file name (fixed: duplicate to change it); one
    /// line, no control character.
    ///
    /// # Errors
    /// Not a key of this type, the id, or a value a file line cannot hold.
    pub fn set(&mut self, key: &str, value: &str) -> std::result::Result<(), String> {
        if key == "id" {
            return Err("the id is the file name: duplicate (c) to give it another".into());
        }
        if value.chars().any(char::is_control) {
            return Err(format!("{key}: one line, no control characters"));
        }
        let Some(slot) = self.values.iter_mut().find(|(k, _)| k == key) else {
            return Err(format!("{key:?} is not a {} profile field ({})", self.kind, self.kind.keys().join(", ")));
        };
        slot.1 = value.trim().to_string();
        Ok(())
    }

    /// The keys whose value differs from the file's.
    pub fn changed(&self) -> Vec<String> {
        let base = Draft::from_text(self.kind, &self.path, self.original.clone());
        self.values.iter().zip(&base.values).filter(|(a, b)| a.1 != b.1).map(|(a, _)| a.0.clone()).collect()
    }

    /// The text a save writes: the file with the changed keys set in place.
    pub fn text(&self) -> String {
        let changes: Vec<(String, String)> =
            self.changed().into_iter().map(|k| (k.clone(), self.value(&k).to_string())).collect();
        if changes.is_empty() {
            self.original.clone()
        } else {
            set_keys(&self.original, &changes)
        }
    }

    /// Unsaved: changed values, or a new profile not written yet.
    pub fn dirty(&self) -> bool {
        self.new || !self.changed().is_empty()
    }

    /// The checks pane: required fields, the id, each default in its list (camera), and the
    /// parse every reader uses. A ✖ blocks the save.
    pub fn checks(&self) -> Vec<Check> {
        let mut out = Vec::new();
        let ok = |t: &str| Check { mark: Mark::Ok, text: t.to_string() };
        let bad = |t: String| Check { mark: Mark::Bad, text: t };
        let required: &[&str] = match self.kind {
            ProfileKind::Camera => {
                &["name", "id", "file_formats", "default_format", "gamma", "default_gamma", "gamut", "default_gamut"]
            }
            ProfileKind::Encoder if self.group() == Some(Group::People) => {
                &["name", "id", "type", "codec", "height", "audio_codec"]
            }
            ProfileKind::Encoder => &["name", "id", "type", "codec", "height", "rate_control", "audio_codec"],
        };
        let missing: Vec<&str> = required.iter().copied().filter(|k| self.value(k).is_empty()).collect();
        out.push(if missing.is_empty() {
            ok("required fields present")
        } else {
            bad(format!("missing: {}", missing.join(", ")))
        });
        out.push(if self.value("id") == self.id() {
            ok("id matches filename")
        } else {
            bad("id must match the file name".into())
        });
        if self.kind == ProfileKind::Camera {
            for (list, def) in
                [("file_formats", "default_format"), ("gamma", "default_gamma"), ("gamut", "default_gamut")]
            {
                let items = crate::textfile::split_list(self.value(list));
                if !self.value(def).is_empty() && !items.iter().any(|i| i == self.value(def)) {
                    out.push(bad(format!("{def} must be one of {list}: {}", items.join(", "))));
                }
            }
        }
        if let Err(e) = self.kind.parse(&self.path, &self.text()) {
            if !out.iter().any(|c| c.mark == Mark::Bad) {
                out.push(bad(e));
            }
        }
        out
    }

    pub fn valid(&self) -> bool {
        self.checks().iter().all(|c| c.mark != Mark::Bad)
    }
}

/// Warnings for a profile in use: an encoder profile named by queued or running jobs, or as
/// the 320p profile in magvault.conf. Saved or deleted, those jobs use the file as it then is.
pub fn in_use(cfg: &Config, kind: ProfileKind, id: &str) -> Vec<Check> {
    let mut out = Vec::new();
    if kind != ProfileKind::Encoder {
        return out;
    }
    let warn = |t: String| Check { mark: Mark::Warn, text: t };
    // The queue that cannot be read is a warning of its own: never "not in use".
    match crate::db::Db::open_readonly(&cfg.paths.db_file()).and_then(|db| crate::encoder::queue::jobs(&db, 1000)) {
        Ok(jobs) => {
            use crate::encoder::queue::JobStatus;
            let n = jobs
                .iter()
                .filter(|j| j.profile == id && matches!(j.status, JobStatus::Queued | JobStatus::Running))
                .count();
            if n > 0 {
                out.push(warn(format!(
                    "used by {jobs}, with the file as saved",
                    jobs = crate::util::count(n, "queued or running job")
                )));
            }
        }
        Err(e) => {
            out.push(warn(format!("the encoder queue could not be read, so jobs using it are not known: {}", e.msg())))
        }
    }
    if let Some(use_of) = use_for_320p(cfg, id) {
        out.push(warn(use_of.into()));
    }
    out
}

/// What magvault.conf (or its default) uses the encoder profile `id` for, when it is one of
/// the two 320p profiles.
fn use_for_320p(cfg: &Config, id: &str) -> Option<&'static str> {
    let s = &cfg.settings;
    let on_card = s.encoder == crate::config::Encoder::Gpu;
    if id == s.default_profile_320p_gpu.as_deref().unwrap_or("default-320p-gpu") {
        return Some(match on_card {
            true => "the 320p profile of the graphics card: every new mag's proxies use it while the card works",
            false => "the 320p profile of the graphics card: not in use, as this server is set to the CPU",
        });
    }
    (s.default_profile_320p.as_deref() == Some(id)).then_some(match on_card {
        true => "the 320p profile of the CPU: new proxies use it when the graphics card cannot make them",
        false => "the 320p profile of the CPU: every new mag's proxies use it",
    })
}

/// Write the draft, if its checks pass; logged (INFO `profiles`). Returns what is said.
///
/// # Errors
/// A check fails, or the file cannot be written.
pub(crate) fn save(cfg: &Config, d: &Draft, by: &str) -> Result<String> {
    if let Some(c) = d.checks().iter().find(|c| c.mark == Mark::Bad) {
        crate::bail!("not saved: {}", c.text);
    }
    if !d.dirty() {
        crate::bail!("nothing to save: no value changed");
    }
    if d.new && d.path.exists() {
        crate::bail!("{} exists already", d.path.display());
    }
    let before = match std::fs::metadata(&d.path) {
        Ok(m) => Some(m),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => crate::bail!("cannot read {}: {e}", d.path.display()),
    };
    atomic_write(&d.path, d.text().as_bytes())?;
    // The new file keeps the old one's group and mode (a producer group may read profiles).
    // The save is done either way; a group or mode that could not be kept is said in the log.
    if let Some(m) = &before {
        if let Err(e) = keep_owner_and_mode(&d.path, m) {
            crate::log::Log::new(&cfg.paths.logs).warn("profiles", &e.into_msg());
        }
    }
    let what = if d.new { "created".to_string() } else { format!("saved ({})", d.changed().join(", ")) };
    let line = format!("{} profile {} {what} by {by}: {}", d.kind, d.id(), d.path.display());
    crate::log::Log::new(&cfg.paths.logs).info("profiles", &line);
    Ok(line)
}

/// Give `path` the group and mode of the file it replaced.
fn keep_owner_and_mode(path: &Path, old: &std::fs::Metadata) -> Result<()> {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    let failed = |e: std::io::Error| Error::new(format!("{}: group or mode not kept: {e}", path.display()));
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(old.mode() & 0o7777)).map_err(failed)?;
    if std::fs::metadata(path).map_err(failed)?.gid() != old.gid() {
        std::os::unix::fs::chown(path, None, Some(old.gid())).map_err(failed)?;
    }
    Ok(())
}

/// Delete a profile file; logged (INFO `profiles`).
///
/// # Errors
/// It cannot be removed.
fn delete(cfg: &Config, kind: ProfileKind, path: &Path, by: &str) -> Result<String> {
    std::fs::remove_file(path).map_err(|e| Error::new(format!("cannot delete {}: {e}", path.display())))?;
    let id = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let line = format!("{kind} profile {id} deleted by {by}: {}", path.display());
    crate::log::Log::new(&cfg.paths.logs).info("profiles", &line);
    Ok(line)
}

/// serve at start: an installed camera profile with no `short_name:` line gets the shipped
/// profile's, when one of the same file ships with this build (PLAN.md D2, the owner's choice
/// of 20 December 2026: the server's names win, so its profiles need their short names). A
/// profile the admin made, or one with a short name already, is left alone. Each change is
/// a normal save, logged under `profiles`. Returns the log lines.
pub fn add_shipped_short_names(cfg: &Config) -> Vec<String> {
    let mut out = Vec::new();
    for e in list(ProfileKind::Camera, &cfg.paths.cameras) {
        let Some(file) = e.path.file_name().map(|n| n.to_string_lossy().into_owned()) else { continue };
        let Some(shipped) = crate::init::starter_camera(&file) else { continue };
        let Ok(mut d) = Draft::open(ProfileKind::Camera, &e.path) else { continue };
        // A profile whose time cannot be read is left for the admin, as one that does not load.
        let Ok(when) = std::fs::metadata(&e.path).and_then(|m| m.modified()) else { continue };
        let has_line = parse_config(&d.original).iter().any(|(k, _)| k == "short_name");
        let short = crate::profiles::parse_camera(&e.path, shipped).map(|c| c.short_name).unwrap_or_default();
        if has_line || short.is_empty() || short == d.id() || d.set("short_name", &short).is_err() {
            continue;
        }
        match save(cfg, &d, "serve (shipped short name)") {
            Ok(line) => {
                // The file's time keeps saying when a person last changed it.
                if let Err(err) = std::fs::File::options().write(true).open(&e.path).and_then(|f| f.set_modified(when))
                {
                    out.push(format!("camera profile {}: its time not kept: {err}", d.id()));
                }
                out.push(line)
            }
            Err(e) => out.push(format!("camera profile {}: short_name not added: {}", d.id(), e.msg())),
        }
    }
    out
}

/// Why another account may not change a profile.
pub const NOT_ADMIN: &str =
    "camera and encoder profiles are the admin's (the account serve runs as); this account cannot change them";

/// serve applies a `profile-save` or `profile-delete` (PLAN.md D51): the one writer of the
/// profile files. A save starts from the file on disk (a new profile: from the profile it
/// copies, or the template), sets the request's fields and writes it when every check
/// passes, as the editor's Ctrl+S did; logged under `profiles` with who asked.
///
/// # Errors
/// No such profile, a new one that is there already, a check that fails, or a file that
/// cannot be read, written or removed.
pub fn apply_tx(cx: &crate::projects::ApplyCtx, r: &crate::projects::Request) -> Result<crate::projects::Applied> {
    use crate::projects::{Applied, RequestAction};
    let b = r.profile()?;
    let dir = b.kind.dir(cx.cfg);
    let path = dir.join(format!("{}.{}", b.id, b.kind.ext()));
    let said = match r.action {
        RequestAction::ProfileDelete if !path.is_file() => crate::bail!("no {} profile {}", b.kind, b.id),
        RequestAction::ProfileDelete => delete(cx.cfg, b.kind, &path, cx.by)?,
        _ => {
            let mut d = if b.new {
                let from = match b.from.as_str() {
                    "" => None,
                    id => Some(Draft::open(b.kind, &dir.join(format!("{id}.{}", b.kind.ext())))?),
                };
                Draft::create(b.kind, &dir, &b.id, from.as_ref())?
            } else if path.is_file() {
                Draft::open(b.kind, &path)?
            } else {
                crate::bail!("no {} profile {}", b.kind, b.id)
            };
            // The id is the file name: carried as it is, never changed by a save.
            for (k, v) in b.values.iter().filter(|(k, v)| !(k == "id" && *v == b.id)) {
                d.set(k, v).map_err(Error::new)?;
            }
            save(cx.cfg, &d, cx.by)?
        }
    };
    Ok(Applied::said(said))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shipped_profile_without_a_short_name_gets_the_shipped_one() {
        let s = crate::testkit::server("prof-short-names");
        let fx6 = s.cfg.paths.cameras.join("sony-ilme-fx6.cam");
        let text = std::fs::read_to_string(&fx6).unwrap();
        let old: String = text.lines().filter(|l| !l.starts_with("short_name:")).map(|l| format!("{l}\n")).collect();
        std::fs::write(&fx6, &old).unwrap();
        // The admin's own profile, with no short name: left alone.
        let own = s.cfg.paths.cameras.join("my-cam.cam");
        std::fs::write(&own, old.replace("id: sony-ilme-fx6", "id: my-cam")).unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&fx6, std::fs::Permissions::from_mode(0o640)).unwrap();
        let old_time = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_765_000_000);
        std::fs::File::options().write(true).open(&fx6).unwrap().set_modified(old_time).unwrap();
        let said = add_shipped_short_names(&s.cfg);
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(said[0].contains("camera profile sony-ilme-fx6 saved (short_name) by serve"), "{said:?}");
        let now = crate::profiles::parse_camera(&fx6, &std::fs::read_to_string(&fx6).unwrap()).unwrap();
        assert_eq!(now.short_name, "FX6");
        let m = std::fs::metadata(&fx6).unwrap();
        assert_eq!((m.permissions().mode() & 0o777, m.modified().unwrap()), (0o640, old_time), "mode and time kept");
        assert!(!std::fs::read_to_string(&own).unwrap().contains("short_name:"));
        assert!(add_shipped_short_names(&s.cfg).is_empty(), "nothing the second time");
        let _ = std::fs::remove_dir_all(&s.root);
    }

    const CAM: &str = "format: magvault-camera/1\n# a comment\nname: Sony A7S III\nid: sony-a7siii\nvendor: Sony\nfile_formats: XAVC S\ndefault_format: XAVC S\ngamma: S-Log3, Rec.709  # the gammas\ndefault_gamma: S-Log3\ngamut: S-Gamut3\ndefault_gamut: S-Gamut3\nmystery: kept\n";

    #[test]
    fn a_camera_edit_changes_only_its_keys_and_checks_the_defaults() {
        let dir = crate::testkit::scratch("profile-edit-cam");
        let p = dir.join("sony-a7siii.cam");
        std::fs::write(&p, CAM).unwrap();
        let mut d = Draft::open(ProfileKind::Camera, &p).unwrap();
        assert_eq!((d.value("gamma"), d.dirty()), ("S-Log3, Rec.709", false));
        d.set("default_gamma", "HLG").unwrap();
        let checks = d.checks();
        assert!(checks
            .iter()
            .any(|c| c.mark == Mark::Bad && c.text == "default_gamma must be one of gamma: S-Log3, Rec.709"));
        assert!(!d.valid() && d.dirty());
        d.set("default_gamma", "Rec.709").unwrap();
        assert!(d.valid(), "{:?}", d.checks());
        let text = d.text();
        assert!(
            text.contains("# a comment\n")
                && text.contains("mystery: kept\n")
                && text.contains("default_gamma: Rec.709\n")
        );
        assert!(d.set("id", "other").is_err() && d.set("colour", "x").is_err() && d.set("notes", "a\nb").is_err());
        assert_eq!(d.changed(), ["default_gamma"]);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn new_and_duplicate_profiles_take_a_free_id_and_save_and_delete_are_logged() {
        let s = crate::testkit::server("profile-edit-new");
        let dir = ProfileKind::Encoder.dir(&s.cfg);
        let d = Draft::create(ProfileKind::Encoder, &dir, "review-540", None).unwrap();
        assert!(d.dirty() && d.valid(), "{:?}", d.checks());
        let said = save(&s.cfg, &d, "op").unwrap();
        assert!(said.starts_with("encoder profile review-540 created by op: "), "{said}");
        assert!(
            profiles::load_encoders(&dir).profiles.iter().any(|p| p.id == "review-540"),
            "a file every reader loads"
        );
        assert!(Draft::create(ProfileKind::Encoder, &dir, "review-540", None).is_err(), "taken");
        assert!(Draft::create(ProfileKind::Encoder, &dir, "Review", None).is_err(), "not an id");
        let src = Draft::open(ProfileKind::Encoder, &dir.join("review-540.enc")).unwrap();
        let mut dup = Draft::create(ProfileKind::Encoder, &dir, "review-720", Some(&src)).unwrap();
        assert_eq!((dup.value("id"), dup.value("codec")), ("review-720", "libx264"));
        dup.set("height", "720").unwrap();
        save(&s.cfg, &dup, "op").unwrap();
        let mut gpu = Draft::open(ProfileKind::Encoder, &dir.join("review-720.enc")).unwrap();
        gpu.set("codec", "h264_vaapi").unwrap();
        assert!(!gpu.valid(), "crf on a VAAPI encoder is refused as the loader refuses it");
        assert!(save(&s.cfg, &gpu, "op").unwrap_err().msg().starts_with("not saved: "));
        assert_eq!(in_use(&s.cfg, ProfileKind::Encoder, "default-320p-gpu").len(), 1, "the 320p GPU default");
        let mut cfg = s.cfg.clone();
        cfg.settings.default_profile_320p = Some("default-320p".into());
        let used = |cfg: &Config, id: &str| use_for_320p(cfg, id).unwrap_or("no");
        cfg.settings.encoder = crate::config::Encoder::Gpu;
        assert!(used(&cfg, "default-320p-gpu").ends_with("while the card works"));
        assert!(used(&cfg, "default-320p").ends_with("when the graphics card cannot make them"));
        cfg.settings.encoder = crate::config::Encoder::Cpu;
        assert!(used(&cfg, "default-320p-gpu").contains("not in use"));
        assert!(used(&cfg, "default-320p").ends_with("every new mag's proxies use it"));
        assert_eq!(used(&cfg, "default-hq"), "no");
        // A queue that cannot be read is said, never "not in use".
        let mut gone = s.cfg.clone();
        gone.paths.db_dir = s.root.join("no-such-db-folder");
        let w = in_use(&gone, ProfileKind::Encoder, "review-720");
        assert!(w.iter().any(|c| c.text.starts_with("the encoder queue could not be read")), "{:?}", w.len());
        delete(&s.cfg, ProfileKind::Encoder, &dir.join("review-720.enc"), "op").unwrap();
        let log = crate::testkit::log_text(&s.cfg.paths.logs);
        assert!(
            log.contains("INFO   profiles  encoder profile review-720 saved (height) by op")
                || log.contains("encoder profile review-720 created by op"),
            "{log}"
        );
        assert!(log.contains("encoder profile review-720 deleted by op"), "{log}");
        let entries = list(ProfileKind::Encoder, &dir);
        assert!(entries.iter().any(|e| e.id == "review-540" && e.problem.is_none()));
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn serve_applies_profile_requests_from_the_file_on_disk() {
        // PLAN.md D51: the editor and the CLI send requests; serve writes the files.
        use crate::projects::{apply, Request};
        let s = crate::testkit::server("profile-edit-requests");
        let dir = ProfileKind::Encoder.dir(&s.cfg);
        let send = |r: &Request| apply(&s.cfg, &s.db, &s.log, r, "anna").map(|(said, _)| said);
        // A copy: from the source file, with the request's fields.
        let src = Draft::open(ProfileKind::Encoder, &dir.join("default-320p.enc")).unwrap();
        let mut d = Draft::create(ProfileKind::Encoder, &dir, "review-540", Some(&src)).unwrap();
        d.set("height", "540").unwrap();
        let said = send(&Request::profile_save(&d).unwrap()).unwrap();
        assert!(said.starts_with("encoder profile review-540 created by anna"), "{said}");
        let text = std::fs::read_to_string(dir.join("review-540.enc")).unwrap();
        assert!(text.contains("height: 540") && text.contains("id: review-540"), "{text}");
        // New again: refused, never written over.
        assert!(send(&Request::profile_save(&d).unwrap()).unwrap_err().msg().contains("exists already"));
        // An edit: from the file as it is now; a check that fails is refused.
        let mut e = Draft::open(ProfileKind::Encoder, &dir.join("review-540.enc")).unwrap();
        e.set("height", "720").unwrap();
        assert!(send(&Request::profile_save(&e).unwrap()).unwrap().contains("saved (height)"));
        e.set("codec", "h264_vaapi").unwrap();
        assert!(send(&Request::profile_save(&e).unwrap()).unwrap_err().msg().starts_with("not saved: "));
        // Delete; a missing one is said.
        assert!(send(&Request::profile_delete(ProfileKind::Encoder, "review-540").unwrap())
            .unwrap()
            .contains("deleted"));
        assert!(!dir.join("review-540.enc").exists());
        let gone = send(&Request::profile_delete(ProfileKind::Encoder, "review-540").unwrap()).unwrap_err();
        assert_eq!(gone.msg(), "no encoder profile review-540");
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
