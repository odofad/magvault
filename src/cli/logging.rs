//! `magvault logging …` (PLAN.md "Logging module", D39, D41, D60): the mags with
//! their logged counts, a mag's clips with their logging, a search in the species catalogue,
//! and the Logging screen's requests to serve: a clip's fields (`log-items`, then `log-card`
//! so the mag card has them), a note, the camera operator, complete and open again. serve
//! applies and logs them. Any account that may send requests may log. On a client the same on
//! its copy of the catalogue, the requests through its outbox (`outbox`).

use super::args::{confirmed, Cli, Yes};
use crate::cliplog::names::field_named;
use crate::cliplog::view::{self, ClipRow, LogData, MagClips, MagRow};
use crate::cliplog::{Field, Lists, Note, SlowMotion, Value};
use crate::error::{Error, Result};
use crate::lists::{find_person, species};
use crate::mag::store::LogMag;
use crate::projects::{Request, RequestAction};
use crate::{client, config, util};

/// Where the command runs: what it reads.
pub(super) enum Side<'a> {
    Server(&'a config::Config),
    Client(&'a config::ClientConfig),
}

impl Side<'_> {
    pub(super) fn load(&self) -> LogData {
        match self {
            Side::Server(cfg) => view::load(cfg),
            Side::Client(cc) => client::logging::load(cc),
        }
    }

    pub(super) fn clips(&self, m: &MagRow) -> Result<MagClips> {
        match self {
            Side::Server(cfg) => view::load_clips(cfg, &m.mag),
            Side::Client(cc) => client::logging::load_clips(cc, &m.mag),
        }
    }
}

/// Server `magvault logging …`.
pub(super) fn server_logging(cfg: &config::Config, cli: &mut Cli) -> Result<()> {
    if cli.positional.first().is_some_and(|s| s == "import") {
        return super::logimports::apply(cfg, cli);
    }
    let wait = cli.wait()?;
    let yes = cli.yes();
    cli.reject_unknown(&["--yes", "-y"])?;
    match run(&Side::Server(cfg), &cli.positional, yes)? {
        Some((_, reqs)) => send(cfg, &reqs, wait),
        None => Ok(()),
    }
}

/// Print what was asked for, or give the requests of a change and the mag they are about.
pub(super) fn run(side: &Side, pos: &[String], yes: Yes) -> Result<Option<(LogMag, Vec<Request>)>> {
    let sub = pos.first().map(String::as_str).unwrap_or("list");
    let args = &pos[pos.len().min(1)..];
    let data = side.load();
    if let Some(e) = &data.error {
        bail!("{e}");
    }
    match (sub, args) {
        ("list", []) => print(list_lines(&data.mags))?,
        ("species", [_, ..]) => print(species_lines(&data.lists, &args.join(" ")))?,
        ("show", [m]) => {
            let m = mag(&data.mags, m)?;
            print(show_lines(m, &side.clips(m)?, &data.lists))?;
        }
        ("imports", []) => print(super::logimports::all_lines(side, &data.mags)?)?,
        ("imports", [m]) => print(super::logimports::mag_lines(&side.clips(mag(&data.mags, m)?)?, &data.lists))?,
        ("import", _) => bail!("a whole import is applied on the server"),
        _ => {
            let reqs = requests(side, &data, sub, args, yes)?;
            // Every change names its mag first.
            return Ok(Some((mag(&data.mags, &args[0])?.mag.clone(), reqs)));
        }
    }
    Ok(None)
}

/// What a changing subcommand asks serve.
fn requests(side: &Side, data: &LogData, sub: &str, args: &[String], yes: Yes) -> Result<Vec<Request>> {
    let of = |key: &str| mag(&data.mags, key);
    match (sub, args) {
        ("set", [m, clip, fields @ ..]) if !fields.is_empty() => {
            let m = of(m)?;
            set_requests(m, &side.clips(m)?.clips, clip, fields, &data.lists)
        }
        ("note", [m, text]) => Ok(vec![Request::note_on_mag(&of(m)?.mag.id, text.trim())?]),
        ("note", [m, clip, text]) => {
            let m = of(m)?;
            let clips = side.clips(m)?.clips;
            Ok(vec![Request::note_on_clip(&find_clip(m, &clips, clip)?.id, text.trim())?])
        }
        ("operator", [m, name]) => {
            let person = match name.trim() {
                "" => "",
                n => {
                    &find_person(&data.lists.people, n)
                        .ok_or_else(|| Error::new(format!("{n:?} is not on the people list")))?
                        .id
                }
            };
            Ok(vec![Request::log_mag(&of(m)?.mag.id, person)?])
        }
        ("complete", [m]) => complete_requests(of(m)?),
        ("open", [m]) => {
            let m = of(m)?;
            if !m.mag.complete {
                bail!("the logging of {} is not marked complete", m.mag.folder);
            }
            confirmed(yes, &format!("open the logging of {} again", m.mag.folder))?;
            Ok(vec![Request::on_mag(RequestAction::LogReopen, &m.mag.id)?])
        }
        ("release", [m]) => Ok(vec![Request::on_mag(RequestAction::LogRelease, &of(m)?.mag.id)?]),
        (
            "list" | "species" | "show" | "imports" | "set" | "note" | "operator" | "complete" | "open" | "release",
            _,
        ) => {
            bail!("logging {sub}: wrong arguments (see `magvault logging --help`)")
        }
        (other, _) => {
            bail!(
                "unknown logging action {other:?} (list, show, species, set, note, operator, complete, open, release, imports, import)"
            )
        }
    }
}

use super::common::{print_lines as print, send_all as send};

/// A mag by its folder, UUID or display name (PLAN.md D3: any of its names).
pub(super) fn mag<'a>(mags: &'a [MagRow], key: &str) -> Result<&'a MagRow> {
    super::common::find_mag(mags, key, |m| (&m.mag.folder, &m.mag.id))
        .or_else(|| mags.iter().find(|m| m.name == key))
        .ok_or_else(|| Error::new(format!("no mag {:?} to log (see `magvault logging`)", util::esc(key))))
}

/// The mag list: name, project, logged / clips, complete.
fn list_lines(mags: &[MagRow]) -> Vec<String> {
    let mut out = vec![format!("{:<46}{:<26}{:<10}complete", "mag", "project", "logged")];
    for m in mags {
        let done = match (m.mag.complete, m.mag.edited) {
            (true, true) => "yes, edited after",
            (true, false) => "yes",
            (false, _) => "",
        };
        let project = util::esc(&util::cut(&m.project, 25));
        out.push(format!("{:<46}{project:<26}{:<10}{done}", m.name, format!("{}/{}", m.mag.logged, m.mag.clips)));
    }
    if mags.is_empty() {
        out.push("no mags to log yet".into());
    }
    out
}

/// The animals that answer what was typed, with their other names.
fn species_lines(lists: &Lists, typed: &str) -> Vec<String> {
    const MOST: usize = 30;
    let mut found = species::search(&lists.species, &[], typed);
    let mut out = Vec::new();
    if found.is_empty() {
        out.push(format!("no animal answers {:?}", util::esc(typed)));
        found = species::near(&lists.species, typed);
        if !found.is_empty() {
            out.push("near it:".to_string());
        }
    }
    let lines = found
        .iter()
        .take(MOST)
        .map(|s| format!("{:<34}{:<34}{}", s.name, s.scientific, s.others.join(", ")).trim_end().to_string());
    out.extend(lines);
    if found.len() > MOST {
        out.push(format!("and {} more; type more of the name", found.len() - MOST));
    }
    out
}

fn note_line(n: &Note) -> String {
    format!("  {:<18}{}", "note", util::esc(&format!("{} {}: {}", n.at, n.by, n.text)))
}

/// A mag's facts and clips: name, path, media line, proxy, then each field that is set.
fn show_lines(m: &MagRow, of: &MagClips, lists: &Lists) -> Vec<String> {
    let operator = lists.person(&m.mag.camera_operator).unwrap_or("none");
    let mut out = vec![
        format!("mag      {}", m.name),
        format!("folder   {}", m.mag.folder),
        format!("project  {}", util::esc(&m.project)),
        format!("location {}", util::esc(&m.mag.location)),
        format!("operator {}", util::esc(operator)),
        format!(
            "logged   {} of {} {}{}",
            m.mag.logged,
            m.mag.clips,
            m.mag.held().name(),
            match (m.mag.complete, m.mag.edited) {
                (true, true) => " · complete, edited after",
                (true, false) => " · complete",
                (false, _) => "",
            }
        ),
    ];
    out.extend(m.claim.iter().map(|c| format!("claim    {}", util::esc(&c.said()))));
    out.extend(of.notes.iter().map(note_line));
    for c in &of.clips {
        out.push(String::new());
        out.push(format!("{}  ({} · proxy {})", util::esc(&c.rel), c.info, c.proxy));
        out.push(format!("  {:<18}{}", "name", c.name(&m.mag, lists)));
        for &f in Field::ALL {
            let v = c.saved.value(f);
            let shown = match &v {
                Value::SlowMotion(SlowMotion::Auto) if c.is_slow() => "yes (automatic)".to_string(),
                Value::SlowMotion(SlowMotion::Auto) => String::new(),
                v => lists.shown(v).join("; "),
            };
            if !shown.is_empty() {
                out.push(format!("  {:<18}{}", f.as_str(), util::esc(&shown)));
            }
        }
        out.extend(c.notes.iter().map(note_line));
    }
    out
}

/// A clip by its path in the mag, its number, its readable name or its id.
pub(super) fn find_clip<'a>(m: &MagRow, clips: &'a [ClipRow], key: &str) -> Result<&'a ClipRow> {
    clips
        .iter()
        .find(|c| c.rel == key || c.id == key || key.parse() == Ok(c.number))
        .ok_or_else(|| Error::new(format!("no clip {:?} in {} (see `logging show`)", util::esc(key), m.mag.folder)))
}

/// `set`: the fields named, then the mag card written (the screen does it on leaving the
/// clip). The other fields of the clip stay.
fn set_requests(m: &MagRow, clips: &[ClipRow], clip: &str, fields: &[String], lists: &Lists) -> Result<Vec<Request>> {
    let c = find_clip(m, clips, clip)?;
    let mut values = Vec::new();
    for f in fields {
        let (name, value) =
            f.split_once('=').ok_or_else(|| Error::new(format!("{:?}: give <field>=<value>", util::esc(f))))?;
        values.push(lists.typed(field_named(name.trim())?, value).map_err(Error::new)?);
    }
    Ok(vec![Request::log_items(vec![c.id.clone()], values)?, Request::on_mag(RequestAction::LogCard, &m.mag.id)?])
}

/// `complete`: only when every clip is logged, as serve holds to (D39).
fn complete_requests(m: &MagRow) -> Result<Vec<Request>> {
    if m.mag.complete && !m.mag.edited {
        bail!("the logging of {} is marked complete already (`logging open` opens it again)", m.mag.folder);
    }
    if m.mag.logged < m.mag.clips {
        bail!(
            "{} of {} {} of {} are logged: each needs its type, size and subject first (see `logging show`)",
            m.mag.logged,
            m.mag.clips,
            m.mag.held().name(),
            m.mag.folder
        );
    }
    Ok(vec![Request::on_mag(RequestAction::LogComplete, &m.mag.id)?])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cliplog::{ClipLog, ClipType, Size};
    use crate::mag::store::ProxyStatus;
    use crate::testkit::{lists, JOHN};

    fn row(logged: i64, complete: bool) -> MagRow {
        MagRow {
            mag: LogMag {
                id: "cce28b9f-0000-4000-8000-0000000000b1".into(),
                folder: "20261201_a".into(),
                location: "Mana-Pools".into(),
                camera_operator: JOHN.into(),
                logged,
                clips: 2,
                complete,
                ..LogMag::default()
            },
            name: "2026_12_01_Bamba_FX6_Mag01".into(),
            project: "Bamba".into(),
            ..MagRow::default()
        }
    }

    fn clips() -> Vec<ClipRow> {
        vec![ClipRow {
            id: "cce28b9f-0000-4000-8000-0000000000c1".into(),
            number: 7,
            rel: "A/C1.MP4".into(),
            proxy: ProxyStatus::Ready,
            info: "1920x1080 · 25 fps · 0:41".into(),
            rates: (Some("100".into()), Some("25".into())),
            slowed: Some(true),
            saved: ClipLog {
                kind: Some(ClipType::Interview),
                size: Some(Size::Tight),
                people: vec![JOHN.into()],
                ..ClipLog::default()
            },
            notes: vec![Note { at: "t".into(), by: "op".into(), text: "who?".into() }],
            photo: None,
        }]
    }

    #[test]
    fn set_sends_the_named_fields_then_the_card() {
        let (m, l) = (row(1, false), lists());
        let set = |clip: &str, v: &[&str]| {
            set_requests(&m, &clips(), clip, &v.iter().map(|x| x.to_string()).collect::<Vec<_>>(), &l)
        };
        let r = set("A/C1.MP4", &["rating=4", "movements=Zoom; pan", "animals="]).unwrap();
        assert_eq!((r[0].action, r[1].action), (RequestAction::LogItems, RequestAction::LogCard));
        let words: Vec<_> = r[0].logging().unwrap().values.iter().map(|v| (v.field(), v.words())).collect();
        let two = vec!["zoom".to_string(), "pan".to_string()];
        assert_eq!(
            words,
            [(Field::Rating, vec!["4".into()]), (Field::Movements, two), (Field::Animals, Vec::new())],
            "only these; the animals cleared"
        );
        assert!(set("7", &["rating=4"]).is_ok(), "by its number");
        assert!(set("A/C9.MP4", &["rating=4"]).unwrap_err().msg().contains("no clip"));
        assert!(set("7", &["rating"]).is_err());
        assert!(set("7", &["rating=7"]).is_err());
        assert!(set("7", &["mood=calm"]).unwrap_err().msg().contains("not a logging field"));
        assert!(set("7", &["people=Nobody"]).unwrap_err().msg().contains("not on the people list"));
    }

    #[test]
    fn complete_needs_every_clip_logged_and_the_views_read() {
        assert!(complete_requests(&row(1, false)).unwrap_err().msg().contains("1 of 2 clips"));
        assert_eq!(complete_requests(&row(2, false)).unwrap()[0].action, RequestAction::LogComplete);
        assert!(complete_requests(&row(2, true)).is_err());
        let l = list_lines(&[row(1, true)]);
        assert!(
            l[1].starts_with("2026_12_01_Bamba_FX6_Mag01")
                && l[1].contains("Bamba")
                && l[1].contains("1/2")
                && l[1].ends_with("yes")
        );
        let of = MagClips { clips: clips(), ..MagClips::default() };
        let s = show_lines(&row(1, false), &of, &lists()).join("\n");
        for want in [
            "mag      2026_12_01_Bamba_FX6_Mag01",
            "folder   20261201_a",
            "operator John Smith",
            "A/C1.MP4  (1920x1080 · 25 fps · 0:41 · proxy ready)",
            "  name              Interview_John-Smith_Tight_007",
            "  people            John Smith",
            "  slow_motion       yes (automatic)",
            "  note              t op: who?",
        ] {
            assert!(s.contains(want), "{want}\n{s}");
        }
        assert!(mag(&[row(1, false)], "20261201_a/").is_ok() && mag(&[row(1, false)], "x").is_err());
        assert!(mag(&[row(1, false)], "2026_12_01_Bamba_FX6_Mag01").is_ok(), "by its name too (D3)");
    }

    #[test]
    fn the_catalogue_is_searched_by_any_name() {
        let l = species_lines(&lists(), "painted dog");
        assert!(l[0].starts_with("African_Wild_Dog") && l[0].contains("Lycaon pictus"), "{l:?}");
        assert!(species_lines(&lists(), "xyzzy")[0].contains("no animal answers"));
    }
}
