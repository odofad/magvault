//! The player beside the client's Logging screen (PLAN.md D39, D56): it starts with the
//! screen and ends with it, shows the selected clip from the proxy cache, and does what the
//! playing keys ask. The screen never waits for it: [`PlayLink::tick`] runs at every turn of
//! the screen's loop, and takes what the player and the fetching thread said meanwhile.

mod again;

use self::again::Again;
use super::app::{App, Screen};
use super::fetchlink::{self, Heard};
use crate::client::proxies::{Cache, Step, Want};
use crate::cliplog::Kind;
use crate::config::{ClientConfig, Playing};
use crate::log::Log;
use crate::player::{Command, Event, Fault, Key, Keys, News, Player, PROTOCOL};
use crate::projects::Request;
use crate::tui::logging::player::{Deck, Press, Proxy, Running};
use crate::tui::logging::Pane;
use crate::tui::picture::Over;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use std::collections::BTreeMap;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant};

/// How long a player may take to say hello.
const HELLO: Duration = Duration::from_secs(15);
/// How long the mag list must rest on a mag before its proxies are fetched.
const REST: Duration = Duration::from_millis(700);
const SILENT: &str = "it does not answer";

/// What the screen's loop has to do for the player.
#[derive(Debug, Clone, PartialEq)]
pub enum Out {
    /// A key pressed in the player's window: as if pressed here.
    Key(KeyEvent),
    /// Tell serve (a proxy that does not play).
    Tell(Box<Request>),
}

/// A proxy that did not play.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Trouble {
    /// It is being fetched again.
    Fetching,
    Fetched,
    Reported,
}

pub(super) struct PlayLink {
    how: Playing,
    cache: Cache,
    log: Log,
    /// To the fetching thread; none without a server.
    fetch: Option<Sender<fetchlink::Ask>>,
    fetched: Receiver<Heard>,
    player: Option<Player>,
    /// Which player: what an earlier one still says is not heard.
    run: u64,
    tell: Sender<(u64, News)>,
    news: Receiver<(u64, News)>,
    /// When it was started; none before the first try on this visit of the screen.
    started: Option<Instant>,
    /// The proxy the player was asked to show, and the number of that command until it is
    /// answered.
    shows: Option<String>,
    opening: Option<u64>,
    keys: Keys,
    /// The selected clip, since when, and whether it has played.
    clip: String,
    since: Instant,
    played: bool,
    /// The mag the list is on, and since when.
    mag: (String, Instant),
    want: Want,
    /// What did not come, and why; the last by proxy.
    missing: BTreeMap<String, String>,
    stuck: Option<String>,
    trouble: BTreeMap<String, Trouble>,
    again: Again,
}

impl PlayLink {
    pub(super) fn new(cc: &ClientConfig, log: Log) -> PlayLink {
        let (tell, news) = channel();
        let (heard, fetched) = channel();
        let fetch = fetchlink::Link::new(cc).map(|link| {
            let (ask, asks) = channel();
            std::thread::spawn(move || {
                link.run(&asks, &|h| {
                    // The TUI has quit: nobody is waiting for this.
                    let _ = heard.send(h);
                })
            });
            ask
        });
        PlayLink {
            how: cc.playing.clone(),
            cache: Cache::of(cc),
            log,
            fetch,
            fetched,
            player: None,
            run: 0,
            tell,
            news,
            started: None,
            shows: None,
            opening: None,
            keys: Keys::Playing,
            clip: String::new(),
            since: Instant::now(),
            played: false,
            mag: (String::new(), Instant::now()),
            want: Want::default(),
            missing: BTreeMap::new(),
            stuck: None,
            trouble: BTreeMap::new(),
            again: Again::default(),
        }
    }

    /// The catalogue's copy is new.
    pub(super) fn new_catalogue(&self) {
        self.ask_fetch(fetchlink::Ask::Catalogue);
    }

    fn ask_fetch(&self, a: fetchlink::Ask) {
        // The thread ends only with the TUI.
        let _ = self.fetch.as_ref().map(|f| f.send(a));
    }

    /// One turn: hear, then follow the selection.
    pub(super) fn tick(&mut self, app: &mut App) -> Vec<Out> {
        let mut out = Vec::new();
        while let Ok((run, n)) = self.news.try_recv() {
            if run == self.run {
                out.extend(self.heard(app, n));
            }
        }
        while let Ok(h) = self.fetched.try_recv() {
            self.came(&mut app.logbook.deck, h);
        }
        match (app.screen, app.window) {
            (Screen::Logging, _) => {}
            (_, None) => {
                self.close();
                return out;
            }
            (_, Some(_)) => {
                self.rest(&mut app.logbook.deck);
                return out;
            }
        }
        self.follow(app);
        out
    }

    /// The Logging screen is left: the player goes, and only what is mirrored is fetched.
    fn close(&mut self) {
        if let Some(mut p) = self.player.take() {
            // It also goes when it only sees its input close.
            let _ = p.ask(&Command::Quit);
        }
        self.run += 1;
        self.started = None;
        (self.shows, self.opening) = (None, None);
        self.clip.clear();
        self.wants(Want::default());
    }

    /// In the one window the player keeps its place on every screen, with nothing in it.
    fn rest(&mut self, d: &mut Deck) {
        if self.started.is_none() {
            self.start(d);
        }
        if self.shows.take().is_some() {
            self.opening = None;
            (d.open, d.at) = (None, Default::default());
            self.ask(d, &Command::Close);
        }
        self.clip.clear();
        self.wants(Want::default());
    }

    fn wants(&mut self, w: Want) {
        if w != self.want {
            self.ask_fetch(fetchlink::Ask::Want(w.clone()));
            self.want = w;
        }
    }

    fn start(&mut self, d: &mut Deck) {
        self.run += 1;
        self.started = Some(Instant::now());
        (self.shows, self.opening, self.keys) = (None, None, Keys::Playing);
        let (tell, run) = (self.tell.clone(), self.run);
        // The TUI has quit: nobody is waiting for what it says.
        let started = Player::start(&self.how.program, move |n| drop(tell.send((run, n))));
        match started {
            Ok(p) => {
                self.player = Some(p);
                (d.running, d.note) = (Running::Starting, None);
            }
            Err(e) => self.no(d, e.into_msg()),
        }
    }

    /// There is no player any more, and why.
    fn no(&mut self, d: &mut Deck, why: String) {
        self.log.warn("magplay", &format!("no player: {why}"));
        self.player = None;
        (self.shows, self.opening) = (None, None);
        (d.running, d.open, d.at) = (Running::No(why), None, Default::default());
    }

    /// Ask the player; the command's number.
    fn ask(&mut self, d: &mut Deck, c: &Command) -> Option<u64> {
        let p = self.player.as_mut()?;
        let n = p.ask(c);
        // One that has gone says so itself.
        if n.is_none() && p.silent() {
            self.no(d, SILENT.into());
        }
        n
    }

    fn follow(&mut self, app: &mut App) {
        let popup = app.popup.is_some();
        let l = &mut app.logbook;
        let clip = l.clip().map(|c| c.id.clone()).unwrap_or_default();
        let rel = l.open.proxies.get(&clip).cloned();
        let title = l.mag().zip(l.clip()).map(|(m, c)| c.name(&m.mag, &l.data.lists)).unwrap_or_default();
        let photo = l.kind() == Kind::Photo;
        // A photo is not played: the window is empty, and its keys all come here.
        let keys = match app.window {
            _ if !l.at_rest() || popup || photo => Keys::None,
            Some(_) => Keys::InWindow,
            None => Keys::Playing,
        };
        let picture = rel.as_ref().filter(|r| photo && self.cache.has(r)).map(|r| self.cache.file(r));
        l.show_picture(picture, if popup { Over::Something } else { Over::Nothing });
        if clip != self.clip {
            (self.clip, self.since, self.played) = (clip, Instant::now(), false);
            l.deck.note = None;
            self.another(&mut l.deck);
        }
        if l.open_of != self.mag.0 {
            self.mag = (l.open_of.clone(), Instant::now());
        }
        if l.pane != Pane::Mags || self.mag.1.elapsed() >= REST {
            self.wants(self.wanted(l));
        }
        let d = &mut l.deck;
        d.in_window = app.window.is_some();
        d.proxy = self.proxy(rel.as_deref());
        match self.started {
            None => self.start(d),
            Some(at) if d.running == Running::Starting && at.elapsed() > HELLO => self.no(d, SILENT.into()),
            _ => {}
        }
        if d.running != Running::Ready {
            return;
        }
        if keys != self.keys {
            self.keys = keys;
            self.ask(d, &Command::Keys(keys));
        }
        self.show(d, rel.filter(|_| !photo), title);
        self.autoplay(d);
    }

    /// The open mag's proxies from the selected clip on and round the end, and the mags this
    /// client logs.
    fn wanted(&self, l: &crate::tui::logging::Logbook) -> Want {
        let clips = &l.open.clips;
        let (before, from) = clips.split_at(l.csel.min(clips.len()));
        let mag = from.iter().chain(before).filter_map(|c| l.open.proxies.get(&c.id).cloned()).collect();
        let mine = l.data.mags.iter().filter(|m| m.claim.as_ref().is_some_and(|c| l.is_mine(c) == Some(true)));
        Want { mag, logging: mine.map(|m| m.mag.folder.clone()).collect() }
    }

    fn proxy(&self, rel: Option<&str>) -> Proxy {
        let Some(rel) = rel else { return Proxy::None };
        if matches!(self.trouble.get(rel), Some(Trouble::Fetching)) {
            return Proxy::Coming;
        }
        if self.cache.has(rel) {
            return Proxy::Here;
        }
        match (self.missing.get(rel), &self.stuck, &self.fetch) {
            (Some(why), ..) | (None, Some(why), _) => Proxy::Stuck(why.clone()),
            (None, None, None) => Proxy::Stuck("no server configured".into()),
            _ => Proxy::Coming,
        }
    }

    /// The selected clip in the player, paused on its first frame; none while its proxy is not
    /// here. One command at a time: running through a list opens only the clips it rests on.
    fn show(&mut self, d: &mut Deck, rel: Option<String>, title: String) {
        if self.opening.is_some() {
            return;
        }
        // One that is fetched again stays as it is until it is here.
        let same = rel.is_some() && rel == self.shows;
        let next = rel.filter(|_| d.proxy == Proxy::Here || same);
        if next == self.shows {
            return;
        }
        (d.open, d.at, d.ended) = (None, Default::default(), false);
        self.shows = next.clone();
        let Some(rel) = next else {
            self.ask(d, &Command::Close);
            return;
        };
        let frame = self.again.back_to(&rel);
        self.opening = self.ask(d, &Command::Open { path: self.cache.file(&rel), title, frame });
    }

    fn autoplay(&mut self, d: &mut Deck) {
        let Some(secs) = self.how.autoplay else { return };
        let ready = d.open.is_some() && self.opening.is_none() && d.at.rate == 0;
        if ready && !self.played && !self.again.used && self.since.elapsed() >= Duration::from_secs(secs) {
            self.played = true;
            self.ask(d, &Command::Play);
        }
    }

    /// A playing key.
    pub(super) fn press(&mut self, d: &mut Deck, p: Press) {
        if matches!(d.running, Running::No(_) | Running::Stops) {
            if p == Press::Toggle && d.running != Running::Stops {
                self.start(d);
            }
            return;
        }
        if p == Press::Sound {
            d.sound = d.sound.next();
        }
        let Some((channels, end)) = d.open.as_ref().map(|o| (o.channels, o.seconds)) else { return };
        self.played = true;
        let rate = d.at.rate;
        let c = match p {
            Press::Toggle => Command::Toggle,
            Press::Stop => Command::Rate(0),
            Press::Back => Command::Rate(if rate < 0 { -2 } else { -1 }),
            Press::Forward => Command::Rate(if rate < 1 { 1 } else { (rate * 2).min(8) }),
            Press::Step(n) => Command::Step(n),
            Press::Jump(n) => {
                // Pressed again before the player says where it is, it goes on from there.
                d.at.seconds = (d.at.seconds + n as f64).clamp(0.0, end);
                Command::Seek(d.at.seconds)
            }
            Press::Sound if channels == 0 => return,
            Press::Sound => Command::Hear(d.sound.channels(channels)),
        };
        self.ask(d, &c);
    }

    fn heard(&mut self, app: &mut App, n: News) -> Option<Out> {
        let (id, event) = match n {
            News::Said(id, event) => (id, event),
            News::Gone(code) => return self.ended(app, code),
        };
        if let (Some(id), Some(p)) = (id, self.player.as_mut()) {
            p.answered(id);
        }
        if id.is_some() && id == self.opening {
            self.opening = None;
        }
        let d = &mut app.logbook.deck;
        match event {
            Event::Hello { protocol, software } if protocol == PROTOCOL => {
                (d.running, d.software) = (Running::Ready, software);
            }
            Event::Hello { protocol, .. } => self.no(d, format!("it speaks {protocol:?}, not {PROTOCOL}")),
            Event::Opened(o) => {
                let heard = d.sound.channels(o.channels);
                (d.open, d.at, d.ended) = (Some(o), Default::default(), false);
                if !heard.is_empty() {
                    self.ask(d, &Command::Hear(heard));
                }
            }
            Event::Position(p) => (d.ended, d.at) = (d.ended && p.rate == 0, p),
            Event::Ended => (d.ended, d.at.rate) = (true, 0),
            Event::Key(k) => return pressed(&k).map(Out::Key),
            Event::Error(f) => return self.fault(app, &f),
            Event::Other => {}
        }
        None
    }

    /// Something the player could not do.
    fn fault(&mut self, app: &mut App, f: &Fault) -> Option<Out> {
        self.log.warn("magplay", &format!("{}: {}", f.code, f.message));
        let l = &mut app.logbook;
        match f.code.as_str() {
            "no_display" => self.no(&mut l.deck, "no display to show it on".into()),
            "no_gpu" => self.no(&mut l.deck, "nothing here can draw its picture".into()),
            "no_device" => l.deck.silent = true,
            _ if f.of_the_file() => {
                let here = f.path.as_ref().and_then(|p| self.want.mag.iter().find(|r| self.cache.file(r) == *p));
                let rel = here.cloned().or_else(|| self.shows.clone())?;
                let clip = l.open.proxies.iter().find(|(_, r)| **r == rel).map(|(c, _)| c.clone());
                return self.does_not_play(&mut l.deck, &rel, clip, f);
            }
            _ if l.deck.open.is_none() => l.deck.note = Some(format!("It does not open: {}", f.message)),
            _ => {}
        }
        None
    }

    /// A proxy that does not play may only be damaged here: it is fetched again first. When that
    /// one does not play either, the admin is told (D56).
    fn does_not_play(&mut self, d: &mut Deck, rel: &str, clip: Option<String>, f: &Fault) -> Option<Out> {
        let (next, note, out) = match self.trouble.get(rel) {
            None if self.fetch.is_none() => {
                d.note = Some("This proxy does not play, and there is no server to fetch it from".into());
                return None;
            }
            None => {
                self.ask_fetch(fetchlink::Ask::Again(rel.to_string()));
                (Trouble::Fetching, "This proxy does not play: it is fetched again", None)
            }
            Some(Trouble::Fetching) => return None,
            // The new file is still being opened: this is about the old one.
            Some(Trouble::Fetched) if self.opening.is_some() => return None,
            Some(Trouble::Fetched) => {
                let why = crate::util::cut(&format!("frame {}: {} ({})", f.frame, f.message, f.code), 200);
                let told = clip.and_then(|c| Request::proxy_fault(&c, &why.replace(char::is_control, " ")).ok());
                (Trouble::Reported, "This proxy is damaged on the server too: the admin is told", told)
            }
            Some(Trouble::Reported) => {
                (Trouble::Reported, "This proxy is damaged on the server too: the admin was told", None)
            }
        };
        self.trouble.insert(rel.to_string(), next);
        d.note = Some(note.into());
        out.map(|r| Out::Tell(Box::new(r)))
    }

    /// News from the fetching thread.
    fn came(&mut self, d: &mut Deck, h: Heard) {
        let step = match h {
            Heard::Step(s) => s,
            Heard::Stuck(why) => {
                let why = why.lines().next().unwrap_or_default().to_string();
                crate::log::dbg("logging", &format!("proxies: {why}"));
                self.stuck = Some(why);
                return;
            }
        };
        self.stuck = None;
        match step {
            Step::Idle => {}
            Step::Went(room) => {
                (d.bytes, d.limit, d.full) = (room.bytes, room.limit, room.full);
                for mag in room.gone {
                    self.log.info("logging", &format!("proxy cache full: the proxies of {mag} went"));
                }
            }
            Step::Fresh(rel) => {
                self.trouble.insert(rel.clone(), Trouble::Fetched);
                if self.shows.as_ref() == Some(&rel) {
                    // Opened again at the next turn.
                    (self.shows, d.note) = (None, None);
                }
            }
            Step::Missing { rel, why } => {
                if self.trouble.remove(&rel).is_some() {
                    d.note = Some(format!("It could not be fetched again: {why}"));
                }
                if self.missing.insert(rel.clone(), why.clone()).is_none() {
                    self.log.warn("logging", &format!("proxy {rel} not fetched: {why}"));
                }
            }
        }
    }
}

/// A key of the player's window as this screen's own. `Ctrl` goes with `z` only: `Ctrl+C`
/// there does not close Magvault here.
fn pressed(k: &Key) -> Option<KeyEvent> {
    let mut chars = k.name.chars();
    let code = match (chars.next(), chars.next()) {
        (Some(c), None) => KeyCode::Char(c),
        _ => match k.name.as_str() {
            "Space" => KeyCode::Char(' '),
            "Up" => KeyCode::Up,
            "Down" => KeyCode::Down,
            "Left" => KeyCode::Left,
            "Right" => KeyCode::Right,
            "PageUp" => KeyCode::PageUp,
            "PageDown" => KeyCode::PageDown,
            "Home" => KeyCode::Home,
            "End" => KeyCode::End,
            "Enter" => KeyCode::Enter,
            "Esc" => KeyCode::Esc,
            "Tab" if k.shift => KeyCode::BackTab,
            "Tab" => KeyCode::Tab,
            "Backspace" => KeyCode::Backspace,
            "Delete" => KeyCode::Delete,
            "Insert" => KeyCode::Insert,
            f => KeyCode::F(f.strip_prefix('F')?.parse().ok()?),
        },
    };
    let mut mods = KeyModifiers::NONE;
    mods.set(KeyModifiers::SHIFT, k.shift);
    mods.set(KeyModifiers::ALT, k.alt);
    mods.set(KeyModifiers::CONTROL, k.ctrl);
    (!k.ctrl || code == KeyCode::Char('z')).then(|| KeyEvent::new(code, mods))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tui::client::tests::{ch, key, logging, press as type_};
    use crate::tui::logging::player::Sound;
    use crate::tui::logging::tests::clip_id;
    use std::path::PathBuf;

    const DOUBLE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fake-bin/magplay");

    fn rel(n: i64) -> String {
        format!("db/20261201_a3f9c2/A001/A001_C00{n}.mp4")
    }

    /// The Logging screen with the player's test double beside it, a proxy for each of its two
    /// clips, and a fetching thread that is only listened to.
    pub(super) struct Bench {
        pub(super) cc: ClientConfig,
        pub(super) app: App,
        pub(super) link: PlayLink,
        asks: Receiver<fetchlink::Ask>,
    }

    impl Bench {
        pub(super) fn new(name: &str, autoplay: Option<u64>) -> Bench {
            let mut cc = ClientConfig::for_tests(&crate::testkit::scratch(name));
            let program = cc.dir.join("magplay");
            std::os::unix::fs::symlink(DOUBLE, &program).unwrap();
            std::fs::write(cc.dir.join("commands"), "").unwrap();
            cc.playing.program = program.to_string_lossy().into_owned();
            cc.playing.autoplay = autoplay;
            let mut app = logging();
            app.logbook.open.proxies = (1..=2).map(|n| (clip_id(n), rel(n))).collect();
            let mut link = PlayLink::new(&cc, Log::new(&cc.logs));
            let (ask, asks) = channel();
            link.fetch = Some(ask);
            Bench { cc, app, link, asks }
        }

        fn file(&self, n: i64) -> PathBuf {
            self.cc.proxy_cache.join(rel(n))
        }

        /// A proxy comes into the cache.
        pub(super) fn proxy(&self, n: i64, text: &str) {
            std::fs::create_dir_all(self.file(n).parent().unwrap()).unwrap();
            std::fs::write(self.file(n), text).unwrap();
        }

        pub(super) fn deck(&self) -> &Deck {
            &self.app.logbook.deck
        }

        /// Turns of the screen's loop until `done`; what they gave.
        pub(super) fn until(&mut self, what: &str, done: impl Fn(&Bench) -> bool) -> Vec<Out> {
            let end = Instant::now() + Duration::from_secs(20);
            let mut out = Vec::new();
            while !done(self) {
                assert!(Instant::now() < end, "{what}: {:?}", self.deck());
                out.extend(self.link.tick(&mut self.app));
                std::thread::sleep(Duration::from_millis(5));
            }
            out
        }

        pub(super) fn shows(&mut self, n: i64) {
            let path = self.file(n);
            self.until("the clip is open", |b| b.deck().open.as_ref().is_some_and(|o| o.path == path));
        }

        pub(super) fn press(&mut self, p: Press) {
            self.link.press(&mut self.app.logbook.deck, p);
        }

        /// The player has been sent this.
        fn asked(&mut self, part: &str) {
            let file = self.cc.dir.join("commands");
            self.until(part, |_| std::fs::read_to_string(&file).unwrap().contains(part));
        }

        fn note(&self) -> &str {
            self.deck().note.as_deref().unwrap_or_default()
        }

        pub(super) fn end(self) {
            drop(self.link);
            let _ = std::fs::remove_dir_all(&self.cc.dir);
        }
    }

    #[test]
    fn it_follows_the_selection_and_does_what_the_keys_ask() {
        let mut b = Bench::new("tui-play-follow", None);
        b.until("it says hello", |b| b.deck().running == Running::Ready);
        assert_eq!((&b.deck().proxy, b.deck().open.is_none()), (&Proxy::Coming, true));
        let fetchlink::Ask::Want(w) = b.asks.try_recv().unwrap() else { panic!("its proxies are wanted") };
        assert_eq!(w.mag, [rel(1), rel(2)]);
        b.proxy(1, "");
        b.proxy(2, "MONO");
        b.shows(1);
        assert_eq!((b.deck().at.rate, b.deck().sound), (0, Sound::Both), "paused on its first frame");
        b.asked(r#""cmd":"audio","channels":[0,1]"#);
        b.press(Press::Jump(5));
        b.press(Press::Jump(5));
        b.asked(r#""seconds":10.000"#);
        b.press(Press::Toggle);
        b.until("it plays", |b| b.deck().at.rate == 1);
        b.press(Press::Forward);
        b.until("twice as fast", |b| b.deck().at.rate == 2);
        b.press(Press::Step(-1));
        b.until("one frame back", |b| b.deck().at.frame == 249 && b.deck().at.rate == 0);
        b.press(Press::Sound);
        b.press(Press::Sound);
        b.asked(r#""channels":[1]"#);
        // The next clip, with the same choice of sound as far as it has it.
        type_(&mut b.app, &[key(KeyCode::Down)]);
        b.shows(2);
        assert_eq!((b.deck().open.as_ref().unwrap().channels, b.deck().sound), (1, Sound::Two));
        // While a text is typed, the window's keys all come here.
        type_(&mut b.app, &[ch('d')]);
        assert!(!b.app.logbook.at_rest());
        b.asked(r#""own":[]"#);
        type_(&mut b.app, &[key(KeyCode::Esc)]);
        b.asked(r#""own":["Space""#);
        b.app.screen = Screen::Dashboard;
        b.link.tick(&mut b.app);
        assert!(b.link.player.is_none(), "it ends with the screen");
        assert_eq!(b.asks.try_iter().last(), Some(fetchlink::Ask::Want(Want::default())));
        b.app.screen = Screen::Logging;
        b.shows(2);
        b.end();
    }

    #[test]
    fn in_the_one_window_it_keeps_its_place_on_every_screen() {
        let mut b = Bench::new("tui-play-window", None);
        b.app.window = Some(crate::window::Kind::Desktop);
        b.app.screen = Screen::Dashboard;
        b.until("it is there from the first screen", |b| b.deck().running == Running::Ready);
        b.proxy(1, "");
        b.app.screen = Screen::Logging;
        b.shows(1);
        b.asked(r#""own":["Space","Left","Right","j""#);
        b.app.screen = Screen::Dashboard;
        b.asked(r#""cmd":"close""#);
        assert!(b.link.player.is_some() && b.deck().open.is_none(), "it stays, with nothing in it");
        b.app.screen = Screen::Logging;
        b.shows(1);
        b.end();
    }

    #[test]
    fn a_mag_only_passed_in_the_list_is_not_fetched() {
        let mut b = Bench::new("tui-play-rest", None);
        b.app.logbook.pane = Pane::Mags;
        b.link.tick(&mut b.app);
        assert!(b.asks.try_recv().is_err(), "the list has just come to it");
        b.link.mag.1 = Instant::now() - REST;
        b.link.tick(&mut b.app);
        assert!(matches!(b.asks.try_recv(), Ok(fetchlink::Ask::Want(w)) if w.mag == [rel(1), rel(2)]));
        b.end();
    }

    #[test]
    fn it_plays_by_itself_when_asked_to_and_a_key_in_its_window_comes_here() {
        let mut b = Bench::new("tui-play-auto", Some(1));
        b.proxy(1, "PRESS b");
        let out = b.until("it plays by itself", |b| b.deck().at.rate == 1);
        assert_eq!(out, [Out::Key(ch('b'))]);
        b.press(Press::Stop);
        b.until("it is stopped", |b| b.deck().at.rate == 0);
        b.link.tick(&mut b.app);
        assert!(b.link.played, "it stays as it was left");
        b.end();
    }

    #[test]
    fn a_proxy_that_does_not_play_is_fetched_again_then_reported() {
        let mut b = Bench::new("tui-play-broken", None);
        b.proxy(1, "CUT");
        b.shows(1);
        b.press(Press::Toggle);
        b.until("it fails", |b| b.note().contains("fetched again"));
        assert_eq!(b.asks.try_iter().last(), Some(fetchlink::Ask::Again(rel(1))));
        assert_eq!(b.link.proxy(Some(&rel(1))), Proxy::Coming);
        b.link.came(&mut b.app.logbook.deck, Heard::Step(Step::Fresh(rel(1))));
        assert_eq!(b.note(), "");
        // What the old file still gives is not held against the new one.
        assert_eq!(b.link.tick(&mut b.app), []);
        assert!(b.link.opening.is_some());
        let path = Some(b.file(1));
        let late = Fault { code: "decode_failed".into(), message: "late".into(), path, frame: 90 };
        assert_eq!(b.link.fault(&mut b.app, &late), None);
        assert_eq!(b.note(), "");
        b.shows(1);
        b.press(Press::Toggle);
        let out = b.until("it fails again", |b| b.note().contains("the admin is told"));
        let [Out::Tell(r)] = out.as_slice() else { panic!("{out:?}") };
        let body = r.logging().unwrap();
        assert_eq!(body.items, [clip_id(1)]);
        assert_eq!(body.text, "frame 90: no more frames (decode_failed)");
        // Not told twice.
        b.press(Press::Toggle);
        assert_eq!(b.until("and again", |b| b.note().contains("was told")), []);
        // Another that cannot be opened at all, and does not come again.
        b.proxy(2, "BROKEN");
        type_(&mut b.app, &[key(KeyCode::Down)]);
        b.until("it does not open", |b| b.note().contains("fetched again"));
        let why = "the server has no such file".to_string();
        b.link.came(&mut b.app.logbook.deck, Heard::Step(Step::Missing { rel: rel(2), why }));
        assert!(b.note().contains("could not be fetched again: the server has"), "{}", b.note());
        b.end();
    }

    #[test]
    fn without_a_player_the_screen_says_why_and_space_starts_it() {
        let mut b = Bench::new("tui-play-none", None);
        let program = std::mem::replace(&mut b.link.how.program, "/no/such/magplay".into());
        b.link.tick(&mut b.app);
        assert_eq!(b.deck().running, Running::No("/no/such/magplay is not installed".into()));
        b.press(Press::Forward);
        assert!(b.link.player.is_none());
        b.link.how.program = program;
        b.press(Press::Toggle);
        b.until("it is there now", |b| b.deck().running == Running::Ready);
        let gone = News::Gone(Some(3));
        b.link.tell.send((b.link.run, gone.clone())).unwrap();
        b.link.tick(&mut b.app);
        b.until("it is started again once", |b| b.deck().running == Running::Ready);
        assert!(!b.deck().again, "no clip was open");
        b.link.tell.send((b.link.run, gone.clone())).unwrap();
        b.link.tick(&mut b.app);
        assert_eq!(b.deck().running, Running::No("it ended (exit 3)".into()));
        // What an earlier one still says is not heard.
        b.press(Press::Toggle);
        b.link.tell.send((b.link.run - 1, gone)).unwrap();
        b.until("the new one runs", |b| b.deck().running == Running::Ready);
        b.link.came(&mut b.app.logbook.deck, Heard::Stuck("cannot reach the server\nmore".into()));
        assert_eq!(b.link.proxy(Some(&rel(1))), Proxy::Stuck("cannot reach the server".into()));
        assert_eq!(b.link.proxy(None), Proxy::None);
        b.end();
    }

    #[test]
    fn keys_of_the_window_are_keys_of_the_screen() {
        let k = |name: &str| Key { name: name.into(), ..Key::default() };
        assert_eq!(pressed(&k("b")), Some(ch('b')));
        assert_eq!(pressed(&k("PageDown")), Some(key(KeyCode::PageDown)));
        assert_eq!(pressed(&k("F1")), Some(key(KeyCode::F(1))));
        let back = pressed(&Key { shift: true, ..k("Tab") }).unwrap();
        assert_eq!(back.code, KeyCode::BackTab);
        assert!(pressed(&Key { ctrl: true, ..k("z") }).is_some());
        assert_eq!(pressed(&Key { ctrl: true, ..k("c") }), None, "Ctrl+C there does not end Magvault");
        assert_eq!((pressed(&k("Hyper")), pressed(&k(""))), (None, None));
    }
}
