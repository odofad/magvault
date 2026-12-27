//! What the Logging screen's tests share: a screen on a mag of four clips, and the requests its
//! keys send.

pub(in crate::tui) use super::*;
pub(in crate::tui) use crate::cliplog::{ClipLog, ClipType, Movement, Size, Value};
pub(in crate::tui) use crate::mag::store::{LogMag, ProxyStatus};
pub(in crate::tui) use crate::projects::{Request, RequestAction};
pub(in crate::tui) use crate::testkit::{animal, lists, ANA, JOHN};
pub(in crate::tui) use crate::tui::server::tests::{app, ch, key, press, screen};
pub(in crate::tui) use crate::tui::server::Screen;
pub(in crate::tui) use crate::tui::server::{Action, App};
pub(in crate::tui) use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

pub(in crate::tui) const MAG: &str = "cce28b9f-0000-4000-8000-0000000000a1";
pub(in crate::tui) const OTHER: &str = "cce28b9f-0000-4000-8000-0000000000a2";

pub(in crate::tui) fn clip_id(n: i64) -> String {
    format!("cce28b9f-0000-4000-8000-0000000000c{n}")
}

pub(in crate::tui) fn clip_row(n: i64, saved: ClipLog) -> ClipRow {
    ClipRow {
        id: clip_id(n),
        number: n,
        rel: format!("A001/A001_C00{n}.MP4"),
        proxy: ProxyStatus::Ready,
        info: "1920x1080 · 25 fps · 0:41".into(),
        rates: (Some("100".into()), Some("25".into())),
        slowed: Some(n == 2),
        saved,
        notes: Vec::new(),
        photo: None,
    }
}

pub(in crate::tui) fn mag_row(id: &str, name: &str, clips: i64) -> MagRow {
    let mag = LogMag {
        id: id.into(),
        folder: "20261201_a3f9c2".into(),
        shoot_date: "2026-12-01".into(),
        location: "Mana-Pools".into(),
        camera_operator: ANA.into(),
        clips,
        ..LogMag::default()
    };
    MagRow { mag, name: name.into(), project: "ACME".into(), camera: "FX6".into(), primary: "ACME".into(), claim: None }
}

pub(in crate::tui) fn lion() -> String {
    animal(&lists(), "Lion")
}

pub(in crate::tui) fn lion_wide() -> ClipLog {
    ClipLog {
        kind: Some(ClipType::Wildlife),
        size: Some(Size::Wide),
        movements: vec![Movement::Pan],
        animals: vec![lion()],
        rating: Some(4),
        ..ClipLog::default()
    }
}

/// The screen on the clips of a mag, clip 001 logged, clip 001 selected.
pub(in crate::tui) fn logging() -> App {
    let mut a = app();
    press(&mut a, &[ch('g')]);
    a.log.set_data(LogData {
        mags: vec![mag_row(MAG, "2026_12_01_ACME_FX6_Mag01", 4), mag_row(OTHER, "2026_11_30_ACME_FX6_Mag02", 1)],
        lists: lists(),
        error: None,
    });
    let clips = (1..=4).map(|n| clip_row(n, if n == 1 { lion_wide() } else { ClipLog::default() })).collect();
    a.log.set_clips(MAG, MagClips { clips, animals: vec![lion()], ..MagClips::default() }, Fresh::Current);
    press(&mut a, &[key(KeyCode::Enter)]);
    assert_eq!(a.log.pane, Pane::Clips);
    a
}

pub(in crate::tui) fn photo_row(n: i64, burst: Option<i64>, saved: ClipLog) -> ClipRow {
    let taken_at = format!("2026-11-27T06:41:{n:02}");
    let photo = crate::mag::store::Photo { files: "RAW + JPEG".into(), taken_at, burst, ..Default::default() };
    ClipRow {
        rel: format!("DCIM/100MSDCF/DSC_{n:04}.JPG"),
        info: "RAW + JPEG · 200 mm · 1/2000 s · f/4 · ISO 800".into(),
        rates: (None, None),
        slowed: None,
        photo: Some(photo),
        ..clip_row(n, saved)
    }
}

/// The screen on a mag of two clips (1 and 9) and seven photos, 4 to 7 one burst. Clip 1 and
/// photo 2 are logged; photo 2 is selected.
pub(in crate::tui) fn photos() -> App {
    let mut a = logging();
    let photo = ClipLog { movements: Vec::new(), ..lion_wide() };
    let mut clips = vec![clip_row(1, lion_wide()), photo_row(2, None, photo)];
    clips.extend((3..=8).map(|n| photo_row(n, (4..=7).contains(&n).then_some(4), ClipLog::default())));
    clips.push(clip_row(9, ClipLog::default()));
    a.log.data.mags[0].mag.clips = 9;
    a.log.data.mags[0].mag.photos = 7;
    a.log.set_clips(MAG, MagClips { clips, ..MagClips::default() }, Fresh::Current);
    press(&mut a, &[key(KeyCode::Down)]);
    assert_eq!(a.log.csel, 1);
    a
}

pub(in crate::tui) fn with(code: KeyCode, m: KeyModifiers) -> KeyEvent {
    KeyEvent::new(code, m)
}

pub(in crate::tui) fn ctrl_z() -> KeyEvent {
    with(KeyCode::Char('z'), KeyModifiers::CONTROL)
}

pub(in crate::tui) fn typed(text: &str) -> Vec<KeyEvent> {
    text.chars().map(ch).collect()
}

/// The requests of the `LogSend`s the keys gave.
pub(in crate::tui) fn sent(acts: &[Action]) -> Vec<Request> {
    acts.iter()
        .flat_map(|a| match a {
            Action::LogSend(r, _) => r.clone(),
            other => panic!("not a LogSend: {other:?}"),
        })
        .collect()
}

/// The clips (by number) and values of the one `log-items` the keys gave.
pub(in crate::tui) fn items(acts: &[Action]) -> (Vec<i64>, Vec<Value>) {
    let reqs: Vec<Request> = sent(acts).into_iter().filter(|r| r.action == RequestAction::LogItems).collect();
    let [r] = reqs.as_slice() else { panic!("not one log-items: {reqs:?}") };
    let b = r.logging().unwrap();
    (b.items.iter().map(|i| (1..=9).find(|n| clip_id(*n) == *i).unwrap()).collect(), b.values.clone())
}

pub(in crate::tui) fn actions(reqs: &[Request]) -> Vec<RequestAction> {
    reqs.iter().map(|r| r.action).collect()
}

#[test]
fn a_mag_says_who_logs_it_and_only_its_logger_lets_it_go() {
    let mut a = logging();
    let mut claim = crate::claims::Claim::other("20261201_a3f9c2", "dit-b", "2026-12-25T16:00:00Z");
    a.log.data.mags[0].claim = Some(claim.clone());
    assert!(press(&mut a, &[ch('u')]).is_empty(), "nor while a client does not know its name");
    a.log.me = "key:dit-a".into();
    assert!(press(&mut a, &[ch('u')]).is_empty());
    for s in both(&a) {
        assert!(s.contains("● being logged by dit-b, until 25 Dec 2026"), "{s}");
        assert!(!["u lets it go", "picks", "z ", "Interview", "1 Extreme"].iter().any(|k| s.contains(k)), "{s}");
        assert!(s.contains("Only dit-b can let it go. It is free again by itself in the end"), "{s}");
    }
    claim.holder = crate::claims::Holder::key("dit-a");
    a.log.data.mags[0].claim = Some(claim);
    assert!(both(&a).iter().all(|s| s.contains("being logged by you · u lets it go")));
    assert_eq!(actions(&sent(&press(&mut a, &[ch('u')]))), [RequestAction::LogRelease]);
}

#[test]
fn a_mag_is_let_go_while_its_first_value_is_still_on_its_way() {
    let mut a = logging();
    assert!(press(&mut a, &[ch('u')]).is_empty());
    assert!(both(&a)[1].contains("Nobody is logging this mag"));
    press(&mut a, &[ch('b')]);
    a.log.save = SaveState::Saving;
    let asked = actions(&sent(&press(&mut a, &[ch('u')])));
    assert_eq!(asked.last(), Some(&RequestAction::LogRelease), "after what it logged: {asked:?}");
    a.log.save = SaveState::Saved;
    assert!(press(&mut a, &[ch('u')]).is_empty(), "free since");
}

#[test]
fn the_whole_reason_of_a_refusal_shows() {
    let mut a = logging();
    let why = "not saved: the mag is being logged by magvault, until 26 Dec 2026 03:33 at the latest; a note can \
               be added all the same (20261127_Olduvai-Gorge_FS7_video_3cc5b09f-126b-4339-a10d-83a1eb7a0970)";
    a.log.save = SaveState::Failed(why.into());
    for s in both(&a) {
        assert!(
            s.contains("until 26 Dec 2026 ")
                && s.contains(" 03:33 at the latest")
                && s.contains("added all the same")
                && s.contains("Player"),
            "{s}"
        );
        assert!(!s.contains("↓ to this"), "{s}");
    }
}

pub(in crate::tui) fn both(a: &App) -> [String; 2] {
    [screen(a, 120, 36), screen(a, 150, 42)]
}
