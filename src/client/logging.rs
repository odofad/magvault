//! What Logging on a client reads (PLAN.md D41, D60): the client's copy of the server's
//! catalogue with its own changes from the outbox laid over it, so the screens show what was
//! logged here before serve has applied it, and without a server at all.

use super::outbox::{Entry, Outbox, State};
use super::{state, with_server_short_names, Transport};
use crate::catalogue::copy;
use crate::claims::Claim;
use crate::cliplog::view::{self, LogData, MagClips, MagRow};
use crate::cliplog::Note;
use crate::config::{ClientConfig, Fetch};
use crate::db::Db;
use crate::error::Result;
use crate::mag::store::LogMag;
use crate::projects::RequestAction;
use crate::time::{iso_utc, now_secs};

/// How a note made here is signed until the copy has it.
const HERE: &str = "here";

/// Fetch the server's catalogue; the changes that are in it leave the outbox.
///
/// # Errors
/// The server cannot be reached, or publishes none: the copy stays as it was.
pub fn fetch(cc: &ClientConfig, t: &Transport) -> Result<()> {
    let path = state::CATALOGUE.at(cc);
    t.catalogue(&path)?;
    let built = copy::built_at(&copy::open(&path)?)?;
    Outbox::of(cc).settled(built)
}

/// No copy of the catalogue was fetched yet.
pub fn none_yet(cc: &ClientConfig) -> bool {
    !state::CATALOGUE.at(cc).exists()
}

/// The mags and lists of the copy, with the changes made here.
pub fn load(cc: &ClientConfig) -> LogData {
    let read = || -> Result<LogData> {
        // The outbox first: a change that settles meanwhile is then in both, never in neither.
        let mine = applying(cc)?;
        let db = copy::open(&state::CATALOGUE.at(cc))?;
        let mut cams = crate::profiles::load_cameras(&cc.cameras).profiles;
        with_server_short_names(cc, &mut cams);
        let shorts = crate::mag::names::short_names(&cams);
        let mut d = view::read(&db, &shorts, copy::lists(&db)?)?.with_claims(copy::claims(&db)?, now_secs());
        for m in &mut d.mags {
            lay_over_mag(&db, m, &mine)?;
        }
        Ok(d)
    };
    read().unwrap_or_else(LogData::failed)
}

/// A mag's clips and notes from the copy, with the changes made here.
///
/// # Errors
/// No copy of the catalogue yet, or it or the outbox cannot be read.
pub fn load_clips(cc: &ClientConfig, mag: &LogMag) -> Result<MagClips> {
    let mine = applying(cc)?;
    let db = copy::open(&state::CATALOGUE.at(cc))?;
    Ok(MagClips { proxies: copy::proxies(&db, &mag.id)?, ..clips_with(&db, mag, &mine)? })
}

/// The proxies `mirror` keeps here, by the copy; none for another way to fetch.
///
/// # Errors
/// The copy is there and cannot be read.
pub fn mirrored(cc: &ClientConfig) -> Result<Vec<String>> {
    if cc.playing.fetch != Fetch::Mirror || none_yet(cc) {
        return Ok(Vec::new());
    }
    copy::proxies_of_projects(&copy::open(&state::CATALOGUE.at(cc))?, &cc.playing.mirror)
}

/// A change serve refused.
#[derive(Debug, Clone)]
pub struct Refused {
    pub entry: Entry,
    /// The mag, the clip and what was changed, in words.
    pub what: String,
    pub why: String,
}

/// The changes serve refused, the oldest first.
///
/// # Errors
/// The outbox cannot be read.
pub fn refused(cc: &ClientConfig, mags: &[MagRow]) -> Result<Vec<Refused>> {
    let one = |e: Entry| match e.state.clone() {
        State::Refused(why) => Some(Refused { what: said(cc, mags, &e), why, entry: e }),
        _ => None,
    };
    Ok(Outbox::of(cc).entries()?.into_iter().filter_map(one).collect())
}

/// A change in words: `<mag>  clip 3: type`. The mag has the name people see.
pub fn said(cc: &ClientConfig, mags: &[MagRow], e: &Entry) -> String {
    let Some(m) = mags.iter().find(|m| m.mag.id == e.mag) else { return words(&e.folder, &[], e) };
    let items = e.request.logging().map(|b| b.items.as_slice()).unwrap_or_default();
    // A copy that cannot be read costs the numbers, not the words.
    let clips = load_clips(cc, &m.mag).map(|o| o.clips).unwrap_or_default();
    let numbers: Vec<i64> = clips.iter().filter(|c| items.contains(&c.id)).map(|c| c.number).collect();
    words(&m.name, &numbers, e)
}

pub(crate) fn words(mag: &str, clips: &[i64], e: &Entry) -> String {
    let body = e.request.logging().ok();
    let what = match e.request.action {
        RequestAction::LogItems => {
            let fields: Vec<&str> = body.iter().flat_map(|b| &b.values).map(|v| v.field().as_str()).collect();
            fields.join(", ")
        }
        RequestAction::NoteAdd => format!("note {:?}", body.map(|b| b.text.as_str()).unwrap_or_default()),
        RequestAction::ProxyFault => "report that its proxy does not play".into(),
        RequestAction::LogMag => "camera operator".into(),
        RequestAction::LogCard => "write the mag card".into(),
        RequestAction::LogComplete => "mark complete".into(),
        RequestAction::LogReopen => "open again".into(),
        RequestAction::LogRelease => "let the mag go".into(),
        other => other.to_string(),
    };
    let numbers: Vec<String> = clips.iter().map(i64::to_string).collect();
    match numbers.as_slice() {
        [] => format!("{mag}  {what}"),
        n => format!("{mag}  clip {}: {what}", n.join(", ")),
    }
}

/// The outbox without what serve refused: that is not logged.
fn applying(cc: &ClientConfig) -> Result<Vec<Entry>> {
    let mut v = Outbox::of(cc).entries()?;
    v.retain(|e| !matches!(e.state, State::Refused(_)));
    Ok(v)
}

fn clips_with(db: &Db, mag: &LogMag, mine: &[Entry]) -> Result<MagClips> {
    let mut open = view::read_clips(db, mag)?;
    for e in mine.iter().filter(|e| e.mag == mag.id) {
        let b = e.request.logging()?;
        match e.request.action {
            RequestAction::LogItems => {
                for c in open.clips.iter_mut().filter(|c| b.items.contains(&c.id)) {
                    b.values.iter().for_each(|v| c.saved.set(v.clone()));
                }
            }
            RequestAction::NoteAdd => {
                let at = match e.state {
                    State::Done(at) => iso_utc(at),
                    _ => String::new(),
                };
                let note = Note { at, by: HERE.into(), text: b.text.clone() };
                match b.items.first().and_then(|id| open.clips.iter_mut().find(|c| c.id == *id)) {
                    Some(c) => c.notes.push(note),
                    None => open.notes.push(note),
                }
            }
            _ => {}
        }
    }
    Ok(open)
}

/// The mag's own facts, and its count of logged clips.
fn lay_over_mag(db: &Db, m: &mut MagRow, mine: &[Entry]) -> Result<()> {
    let mut values = false;
    // With the first value it applied, serve reserved the mag; the copy says so later.
    let claims = |e: &Entry| matches!(e.state, State::Done(_));
    for e in mine.iter().filter(|e| e.mag == m.mag.id) {
        match e.request.action {
            RequestAction::LogItems => {
                values = true;
                m.mag.edited = m.mag.complete;
                m.claim = m.claim.take().or_else(|| claims(e).then(|| Claim::here(&m.mag.folder)));
            }
            RequestAction::LogMag => {
                m.mag.camera_operator = e.request.logging()?.operator.clone();
                m.mag.edited = m.mag.complete;
                m.claim = m.claim.take().or_else(|| claims(e).then(|| Claim::here(&m.mag.folder)));
            }
            RequestAction::LogComplete => (m.mag.complete, m.mag.edited, m.claim) = (true, false, None),
            RequestAction::LogReopen => (m.mag.complete, m.mag.edited) = (false, false),
            RequestAction::LogRelease => m.claim = None,
            _ => {}
        }
    }
    if values {
        let open = clips_with(db, &m.mag, mine)?;
        m.mag.logged = open.clips.iter().filter(|c| c.saved.is_logged()).count() as i64;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cliplog::{ClipType, Size, Value};
    use crate::projects::Request;
    use crate::testkit;

    const P: &str = "cce28b9f-0000-4000-8000-000000000001";
    const M: &str = "4f1c9a2e-0000-4000-8000-000000000001";

    #[test]
    fn what_was_logged_here_shows_over_the_copy_until_it_is_refused() {
        let s = testkit::server("client-logging");
        testkit::project(&s.db, P, "Night", crate::projects::Kind::Real, Some(25));
        testkit::mag_on_disk(&s, M, P, &[("C1.MP4", b"one"), ("C2.MP4", b"two")]);
        crate::catalogue::once(&s.cfg, &s.log);
        let cc = ClientConfig::for_tests(&s.root.join("client"));
        assert!(load(&cc).error.unwrap().contains("connect to the server once"));
        std::fs::create_dir_all(&cc.dir).unwrap();
        let published = crate::catalogue::places(&s.cfg).unwrap().clients.join(crate::catalogue::build::FILE);
        std::fs::copy(published, state::CATALOGUE.at(&cc)).unwrap();
        let mag = load(&cc).mags[0].mag.clone();
        assert_eq!((mag.logged, mag.clips, mag.complete), (0, 2, false));
        let clip = testkit::clip_id(M, 0);
        let outbox = Outbox::of(&cc);
        let set = |v: Value| Request::log_items(vec![clip.clone()], vec![v]).unwrap();
        for r in [
            set(Value::Type(Some(ClipType::BRoll))),
            set(Value::Size(Some(Size::Wide))),
            set(Value::Size(Some(Size::Tight))),
            Request::note_on_clip(&clip, "windy").unwrap(),
            Request::note_on_mag(M, "rain").unwrap(),
            Request::log_mag(M, testkit::ANA).unwrap(),
            Request::on_mag(RequestAction::LogComplete, M).unwrap(),
        ] {
            outbox.add(&mag, &r).unwrap();
        }
        let row = load(&cc).mags[0].clone();
        assert_eq!((row.mag.logged, row.mag.complete, row.mag.camera_operator.as_str()), (1, true, testkit::ANA));
        let open = load_clips(&cc, &mag).unwrap();
        assert_eq!(open.clips[0].saved.size, Some(Size::Tight), "the last one counts");
        assert_eq!((open.clips[0].notes[0].text.as_str(), open.notes[0].by.as_str()), ("windy", HERE));
        // Only what serve applied reserved the mag; letting it go ends that.
        let applied = |r: Request| {
            outbox.add(&mag, &r).unwrap();
            let e = outbox.entries().unwrap().pop().unwrap();
            outbox.put(&Entry { state: State::Done(1), ..e }).unwrap();
            load(&cc).mags[0].claim.clone()
        };
        assert_eq!(load(&cc).mags[0].claim, None);
        assert_eq!(applied(set(Value::Rating(Some(4)))), Some(Claim::here(&mag.folder)));
        assert_eq!(applied(Request::on_mag(RequestAction::LogRelease, M).unwrap()), None);
        // Refused: it is not logged, and the screen does not say it is.
        for e in outbox.entries().unwrap() {
            outbox.put(&Entry { state: State::Refused("no".into()), ..e }).unwrap();
        }
        assert_eq!(load(&cc).mags[0].mag, mag);
        assert_eq!(load_clips(&cc, &mag).unwrap().notes.len(), 0);
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
