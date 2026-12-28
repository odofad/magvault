//! A request's fields, held by the group its action belongs to ([`Body`]), each named for
//! what it means: a request about a key has a `label`, a Zmag manager request a `zmag`, an
//! `auto` switch or a drive `serial`, where the flat request had one `name` for all of them.
//!
//! Each body writes and reads the lines its actions carried in `magvault-request/1`, in the
//! same order; Logging's own are `magvault-request/2` ([`RequestAction::format`]).
//! `testdata/request.txt` pins every action.

use super::action::{Group, RequestAction};
use crate::cardinfo::Requirements;
use crate::cliplog::{Field, Value};
use crate::error::{Error, Result};
use crate::imports::apply::Shown;
use crate::shared::access_rules::{self, User};
use crate::textfile::check_card_field;

/// The Project manager (and a Job card).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ProjectBody {
    /// The project acted on (every action but `create`).
    pub project: String,
    /// `merge`: the real project the temp goes into.
    pub target: String,
    /// `create`, `rename`; `approve` (empty keeps the temp's name).
    pub name: String,
    /// `create`, `requirements`.
    pub requirements: Option<Requirements>,
    /// `create`.
    pub notes: String,
}

/// The Encoder (admin only).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EncoderBody {
    /// `job-retry`, `job-cancel`, `job-requeue`, `job-priority`.
    pub job: String,
    pub priority: Option<i64>,
    /// `job-new`: the mag (its folder or its id), the profile, the files (none: the whole mag).
    pub mag: String,
    pub profile: String,
    pub files: Vec<String>,
}

/// Logging (PLAN.md "Logging module").
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LogBody {
    /// The mag's id: every action but `log-items`; empty in a `note-add` for a clip.
    pub mag: String,
    /// `log-items`: the clips' ids, all saved or none; `note-add`: the clip, none for the mag;
    /// `proxy-fault`: the clip.
    pub items: Vec<String>,
    /// `log-items`: the fields that change. The others stay as they are (PLAN.md D42).
    pub values: Vec<Value>,
    /// `note-add`; `proxy-fault`: what the player said.
    pub text: String,
    /// `log-mag`: the camera operator, a person's id; empty for none.
    pub operator: String,
    /// `log-import`: which import, as it was shown. `items`: the clips it is taken for.
    pub import: Option<Shown>,
}

/// The Library (PLAN.md "Library module"): an export and its card.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LibraryBody {
    pub export: String,
    /// `export-create`: the export's project and name.
    pub project: String,
    pub name: String,
    /// `export-add`: the mag's id (a whole mag, PLAN.md D35); `mag-move`, `mag-copy`,
    /// `mag-remove`: the mag sorted (D7).
    pub mag: String,
    /// `export-add`, `mag-move`, `mag-copy`, `mag-remove`: the other mags with it, all or none
    /// (file: a `mag:` line each).
    pub also: Vec<String>,
    /// `mag-move`, `mag-copy`: the project it goes to (`project`: the one it leaves).
    pub target: String,
}

impl LibraryBody {
    /// Every mag it is about.
    pub fn mags(&self) -> impl Iterator<Item = &String> {
        std::iter::once(&self.mag).chain(&self.also)
    }
}

/// Settings (admin only): the changed `path.conf` roots as (key, value).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SettingsBody {
    pub roots: Vec<(String, String)>,
}

/// The keys, and who has access (admin only).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct KeyBody {
    /// The client's label (file: `name:`).
    pub label: String,
    /// `key-add`, `reader-key-add`: the public key line, `<type> <base64>`. Never a private
    /// key.
    pub public_key: String,
    /// `reader-key-add`, `reader-key-set`: what the key may read (file: `folders:`, `kbps:`,
    /// `pulls:`).
    pub reads: Option<crate::keys::reader::Reads>,
    /// `computer-add`, `access-end`: whose.
    pub account: String,
    /// `access-keep`: who has access (file: `user:`).
    pub user: Option<User>,
}

impl KeyBody {
    /// Its lines in the file; an empty one is left out.
    fn fields(&self) -> [(&'static str, String); 7] {
        let reads = self.reads.as_ref();
        let (folders, kbps, pulls) = reads.map(|r| (r.folders(), r.limit(), r.pulls_word())).unwrap_or_default();
        [
            ("name", self.label.clone()),
            ("public_key", self.public_key.clone()),
            ("account", self.account.clone()),
            ("user", self.user.as_ref().map(access_rules::line).unwrap_or_default()),
            ("folders", folders),
            ("kbps", kbps),
            ("pulls", pulls),
        ]
    }
}

/// The Zmag manager (admin only).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ZmagBody {
    /// `zmag-copy`, `mag-evict`, `mag-unevict`, `mag-purge`, `mag-look`, `mag-mend`: the mag's id; `mag-pull`: its
    /// folder or its id.
    pub mag: String,
    /// `zmag-copy`: the other mags copied with it, all queued or none (file: a `mag:` line
    /// each).
    pub also: Vec<String>,
    /// `mag-pull`: why the program asks.
    pub reason: String,
    /// `pull-cancel`: the waiting pull's id.
    pub pull: String,
    /// `zmag-copy`, `zmag-forget`: the zmag (file: `name:`). `mag-mend`: the copy the good files
    /// come from, a zmag or a snapshot.
    pub zmag: String,
    /// `drive-failing`: the drive's serial (file: `name:`) and what the helper said
    /// (file: `notes:`).
    pub serial: String,
    pub said: String,
}

impl ZmagBody {
    /// What the file's one `name:` line holds for `action`: a zmag or a serial.
    pub fn name(&self, action: RequestAction) -> &str {
        match action {
            RequestAction::DriveFailing => &self.serial,
            _ => &self.zmag,
        }
    }
}

/// The Profile editor (admin only, PLAN.md D51): a camera or encoder profile.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ProfileBody {
    /// `camera` or `encoder` (file: `kind:`).
    pub kind: crate::profile_edit::ProfileKind,
    /// The profile's id, its file name (file: `profile:`).
    pub id: String,
    /// `profile-save`: the profile is made, never written over one that is there.
    pub new: bool,
    /// `profile-save` of a new profile: the profile it is a copy of; empty: the template.
    pub from: String,
    /// `profile-save`: every field as the editor has it, (key, value), in the type's order.
    pub values: Vec<(String, String)>,
}

/// The shared lists (PLAN.md D37, D39): the entry a request adds, renames or retires.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ListBody {
    /// The person's id (file: `person:`), for `person-rename`.
    pub person: String,
    /// The location or person's name (file: `name:`), as typed for `location-add` and
    /// `person-add`; the new name for `person-rename`.
    pub name: String,
    /// The location another one is merged into (file: `target:`), for `location-merge`.
    pub into: String,
}

/// A request's fields, by its action's group.
#[derive(Debug, Clone, PartialEq)]
pub enum Body {
    Project(ProjectBody),
    Encoder(EncoderBody),
    Logging(LogBody),
    Library(LibraryBody),
    Settings(SettingsBody),
    Keys(KeyBody),
    Zmag(ZmagBody),
    Profiles(ProfileBody),
    Lists(ListBody),
}

impl Default for Body {
    fn default() -> Body {
        Body::Project(ProjectBody::default())
    }
}

impl Body {
    /// An empty body of the group's kind.
    pub fn empty(g: Group) -> Body {
        match g {
            Group::Project => Body::Project(ProjectBody::default()),
            Group::Encoder => Body::Encoder(EncoderBody::default()),
            Group::Logging => Body::Logging(LogBody::default()),
            Group::Library => Body::Library(LibraryBody::default()),
            Group::Settings => Body::Settings(SettingsBody::default()),
            Group::Keys => Body::Keys(KeyBody::default()),
            Group::Zmag => Body::Zmag(ZmagBody::default()),
            Group::Profiles => Body::Profiles(ProfileBody::default()),
            Group::Lists => Body::Lists(ListBody::default()),
        }
    }

    /// The lines after `action:`.
    pub fn render(&self, action: RequestAction, s: &mut String) {
        let mut line = |k: &str, v: &str| {
            if !v.is_empty() {
                s.push_str(&format!("{k}: {v}\n"));
            }
        };
        match self {
            Body::Project(b) => {
                line("project", &b.project);
                line("target", &b.target);
                line("name", &b.name);
                line("notes", &b.notes);
                if let Some(r) = &b.requirements {
                    // §14 allowed: the request file's `requirements:` key, not the action.
                    line("requirements", &r.render());
                }
            }
            Body::Encoder(b) => {
                line("job", &b.job);
                line("mag", &b.mag);
                line("profile", &b.profile);
                line("priority", &b.priority.map(|p| p.to_string()).unwrap_or_default());
                for f in &b.files {
                    line("file", f);
                }
            }
            Body::Logging(b) => {
                line("mag", &b.mag);
                b.items.iter().for_each(|i| line("item", i));
                line("text", &b.text);
                line("import", &b.import.as_ref().map(Shown::render).unwrap_or_default());
                if action == RequestAction::LogMag {
                    // Sent empty too: no operator.
                    s.push_str(&format!("operator: {}\n", b.operator));
                }
                s.push_str(&render_values(&b.values));
            }
            Body::Library(b) => {
                line("project", &b.project);
                line("target", &b.target);
                line("name", &b.name);
                line("export", &b.export);
                b.mags().for_each(|m| line("mag", m));
            }
            Body::Settings(b) => {
                for (k, v) in &b.roots {
                    s.push_str(&format!("setting: {k} {v}\n"));
                }
            }
            Body::Keys(b) => b.fields().iter().for_each(|(k, v)| line(k, v)),
            Body::Zmag(b) => {
                line("name", b.name(action));
                line("notes", &b.said);
                line("mag", &b.mag);
                b.also.iter().for_each(|m| line("mag", m));
                line("reason", &b.reason);
                line("pull", &b.pull);
            }
            Body::Profiles(b) => s.push_str(&render_profile(b)),
            Body::Lists(b) => [("person", &b.person), ("name", &b.name), ("target", &b.into)]
                .into_iter()
                .for_each(|(k, v)| line(k, v)),
        }
    }

    /// The fields of a file of `action` (its lines already checked to be the
    /// action's own).
    pub fn parse(action: RequestAction, kv: &[(String, String)]) -> Result<Body> {
        let get = |k: &str| value(kv, k);
        Ok(match action.group() {
            Group::Project => Body::Project(parse_project(kv)?),
            Group::Encoder => Body::Encoder(parse_encoder(kv)?),
            Group::Logging => Body::Logging(LogBody {
                mag: get("mag"),
                items: all(kv, "item"),
                values: parse_values(kv)?,
                text: get("text"),
                operator: get("operator"),
                import: Some(get("import")).filter(|s| !s.is_empty()).map(|s| Shown::parse(&s)).transpose()?,
            }),
            Group::Library => {
                let b = LibraryBody {
                    export: get("export"),
                    project: get("project"),
                    name: get("name"),
                    mag: get("mag"),
                    also: more_mags(kv),
                    target: get("target"),
                };
                check_card_field("project name", &b.name)?;
                Body::Library(b)
            }
            Group::Settings => Body::Settings(SettingsBody { roots: parse_settings(kv) }),
            Group::Keys => {
                let reads = if action.keys().contains(&super::Slot::Folders) {
                    Some(crate::keys::reader::Reads::parse(&get("folders"), &get("kbps"))?.with_pulls(&get("pulls"))?)
                } else {
                    None
                };
                let user = Some(get("user")).filter(|u| !u.is_empty()).map(|u| access_rules::user(&u)).transpose();
                let b = KeyBody {
                    label: get("name"),
                    public_key: get("public_key"),
                    reads,
                    account: get("account"),
                    user: user.map_err(|why| Error::new(format!("user: {why}")))?,
                };
                check_card_field("project name", &b.label)?;
                Body::Keys(b)
            }
            Group::Zmag => Body::Zmag(parse_zmag(action, kv)?),
            Group::Profiles => Body::Profiles(parse_profile(kv)?),
            Group::Lists => {
                let b = ListBody { person: get("person"), name: get("name"), into: get("target") };
                check_card_field("list entry", &b.name)?;
                check_card_field("list entry", &b.into)?;
                Body::Lists(b)
            }
        })
    }
}

/// The first `key:` line's value; empty when there is none.
fn value(kv: &[(String, String)], k: &str) -> String {
    kv.iter().find(|(a, _)| a == k).map(|(_, v)| v.clone()).unwrap_or_default()
}

fn parse_project(kv: &[(String, String)]) -> Result<ProjectBody> {
    let b = ProjectBody {
        project: value(kv, "project"),
        target: value(kv, "target"),
        name: value(kv, "name"),
        // §14 allowed: the request file's `requirements:` key, not the action.
        requirements: kv.iter().find(|(k, _)| k == "requirements").map(|(_, v)| Requirements::parse(v)),
        notes: value(kv, "notes"),
    };
    for (what, v) in [("project", &b.project), ("target", &b.target)] {
        if !v.is_empty() && !crate::util::uuid_ok(v) {
            crate::bail!("{what} is not a project UUID");
        }
    }
    check_card_field("project name", &b.name)?;
    check_card_field("project notes", &b.notes)?;
    Ok(b)
}

fn parse_encoder(kv: &[(String, String)]) -> Result<EncoderBody> {
    let b = EncoderBody {
        job: value(kv, "job"),
        priority: match value(kv, "priority").as_str() {
            "" => None,
            p => Some(p.parse::<i64>().map_err(|_| Error::new(format!("priority {p:?} is not a number")))?),
        },
        mag: value(kv, "mag"),
        profile: value(kv, "profile"),
        files: kv.iter().filter(|(k, _)| k == "file").map(|(_, v)| v.clone()).collect(),
    };
    if !b.job.is_empty() && !crate::util::uuid_ok(&b.job) {
        crate::bail!("job is not a job UUID");
    }
    for f in &b.files {
        crate::catalog::safe_rel(f)?;
    }
    check_card_field("mag", &b.mag)?;
    check_card_field("profile", &b.profile)?;
    Ok(b)
}

/// The `mag:` lines after the first: a request about several mags.
fn more_mags(kv: &[(String, String)]) -> Vec<String> {
    kv.iter().filter(|(k, _)| k == "mag").skip(1).map(|(_, v)| v.clone()).collect()
}

/// The Zmag manager's one `name:` line is a zmag or a serial, by the action.
fn parse_zmag(action: RequestAction, kv: &[(String, String)]) -> Result<ZmagBody> {
    let name = value(kv, "name");
    check_card_field("project name", &name)?;
    let said = value(kv, "notes");
    check_card_field("project notes", &said)?;
    let (reason, pull) = (value(kv, "reason"), value(kv, "pull"));
    check_card_field("reason", &reason)?;
    let mut b = ZmagBody { mag: value(kv, "mag"), also: more_mags(kv), said, reason, pull, ..ZmagBody::default() };
    match action {
        RequestAction::DriveFailing => b.serial = name,
        _ => b.zmag = name,
    }
    Ok(b)
}

/// A Profile editor request's lines after `action:`.
fn render_profile(b: &ProfileBody) -> String {
    let mut s = format!("kind: {}\nprofile: {}\n", b.kind, b.id);
    if b.new {
        s.push_str("new: yes\n");
    }
    if !b.from.is_empty() {
        s.push_str(&format!("from: {}\n", b.from));
    }
    for (k, v) in &b.values {
        s.push_str(&format!("value: {k} {v}\n"));
    }
    s
}

/// A Profile editor request's lines; `value:` lines as `setting:` lines are split.
fn parse_profile(kv: &[(String, String)]) -> Result<ProfileBody> {
    let kind = value(kv, "kind");
    let new = match value(kv, "new").as_str() {
        "" => false,
        "yes" => true,
        other => crate::bail!("new must be yes, not {other:?}"),
    };
    Ok(ProfileBody {
        kind: kind.parse().map_err(|_| Error::new(format!("kind {kind:?}: camera or encoder")))?,
        id: value(kv, "profile"),
        new,
        from: value(kv, "from"),
        values: kv
            .iter()
            .filter(|(k, _)| k == "value")
            .map(|(_, v)| {
                let (k, v) = v.split_once(' ').unwrap_or((v, ""));
                (k.to_string(), v.trim().to_string())
            })
            .collect(),
    })
}

/// `setting: <key> <value>` lines.
fn parse_settings(kv: &[(String, String)]) -> Vec<(String, String)> {
    kv.iter()
        .filter(|(k, _)| k == "setting")
        .map(|(_, v)| {
            let (k, v) = v.split_once(' ').unwrap_or((v, ""));
            (k.to_string(), v.to_string())
        })
        .collect()
}

/// Every line of `key`, in order.
fn all(kv: &[(String, String)], key: &str) -> Vec<String> {
    kv.iter().filter(|(k, _)| k == key).map(|(_, v)| v.clone()).collect()
}

/// The values of a `log-items`: a line each; a field that is cleared has one empty line.
fn render_values(values: &[Value]) -> String {
    let mut s = String::new();
    for v in values {
        let mut words = v.words();
        if words.is_empty() {
            words.push(String::new());
        }
        for w in words {
            s.push_str(&format!("{}: {w}\n", v.field().word()));
        }
    }
    s
}

/// The fields a `log-items` names, in the fields' order.
fn parse_values(kv: &[(String, String)]) -> Result<Vec<Value>> {
    let mut out = Vec::new();
    for &f in Field::ALL {
        let words = all(kv, f.word());
        if !words.is_empty() {
            out.push(Value::from_words(f, &words).map_err(Error::new)?);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_zmag_bodys_one_name_line_is_its_actions_own_meaning() {
        let kv = |name: &str| vec![("name".to_string(), name.to_string())];
        let Body::Zmag(b) = Body::parse(RequestAction::DriveFailing, &kv("Z1Z91EMK")).unwrap() else { panic!() };
        assert_eq!((b.serial.as_str(), b.zmag.as_str()), ("Z1Z91EMK", ""));
        let Body::Zmag(b) = Body::parse(RequestAction::ZmagForget, &kv("zmag-01")).unwrap() else { panic!() };
        assert_eq!(b.zmag, "zmag-01");
    }
}
