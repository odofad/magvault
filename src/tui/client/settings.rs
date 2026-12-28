//! "This computer" (`s`; PLAN.md "Settings module", client; docs/mockups/settings.md): which
//! server it works with, what it keeps and where, as facts, and the one thing a person picks:
//! whether a clip plays by itself. The pick is saved at once in the client's own file, and
//! logged in its log. `c` connects to another server with a code. The files hold more, for
//! `magvault settings set`.

use super::app::{Action, App, Screen};
use crate::client::proxies::Cache;
use crate::config::{ClientConfig, ServerLink, AUTOPLAY};
use crate::tui::widgets::Note;
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use std::path::PathBuf;

/// What a clip waits before it plays by itself, in seconds; 0: it never does.
const WAITS: [u64; 3] = [0, 1, 3];

/// The server this computer works with.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Server {
    #[default]
    None,
    /// The test transport: on this computer.
    Here,
    Named {
        host: String,
        account: String,
    },
}

#[derive(Debug, Clone, Default)]
pub struct Settings {
    pub server: Server,
    /// Where cards are copied to first.
    pub cards: PathBuf,
    /// Where the proxies are kept.
    pub proxies: PathBuf,
    /// What they take, and what they may.
    pub held: u64,
    pub limit: u64,
    pub autoplay: u64,
    pub error: Option<String>,
    pub note: Option<Note>,
    /// What was saved and is not in use yet.
    pub saved: Option<String>,
    /// This computer is to be let in with a code.
    pub joining: bool,
}

/// Read them from the client's files (read again, so a save shows at once).
pub fn load(cc: &ClientConfig, s: &mut Settings) {
    let fresh = crate::config::load_client(&cc.dir);
    let cc = fresh.as_ref().unwrap_or(cc);
    s.server = match &cc.server {
        None => Server::None,
        Some(ServerLink::Local { .. }) => Server::Here,
        Some(ServerLink::Ssh { user, host, .. }) => Server::Named { host: host.clone(), account: user.clone() },
    };
    (s.cards, s.proxies) = (cc.staging.clone(), cc.proxy_cache.clone());
    s.autoplay = cc.playing.autoplay.unwrap_or_default();
    let cache = Cache::of(cc);
    let held = cache.held().map(|h| h.iter().map(|h| h.bytes).sum());
    s.error = fresh.as_ref().err().or(held.as_ref().err()).map(|e| e.msg().to_string());
    s.held = held.unwrap_or(0);
    s.limit = cache.limit(s.held);
}

/// The next wait to the right or left of `now`, which the file may have set to another one.
fn next_wait(now: u64, k: KeyCode) -> u64 {
    let at = WAITS.iter().position(|w| *w >= now).unwrap_or(WAITS.len() - 1);
    let by = if k == KeyCode::Left { WAITS.len() - 1 } else { 1 };
    WAITS[(at + by) % WAITS.len()]
}

impl App {
    /// `s` on the dashboard.
    pub fn open_settings(&mut self) -> Option<Action> {
        self.screen = Screen::Settings;
        let saved = self.settings.saved.take();
        self.settings = Settings { saved, ..Default::default() };
        Some(Action::SetLoad)
    }

    /// A key on the screen (no popup open).
    pub fn settings_key(&mut self, k: KeyEvent) -> Option<Action> {
        self.settings.note = None;
        match k.code {
            KeyCode::Left | KeyCode::Right => {
                let wait = next_wait(self.settings.autoplay, k.code);
                return Some(Action::SetSave(vec![(AUTOPLAY.into(), wait.to_string())]));
            }
            KeyCode::Char('c') => {
                // A step that runs ends on the server it began with.
                self.settings.joining = self.job.is_none();
                self.settings.note =
                    self.job.is_some().then(|| Note::warn("a step is still running; c again when it is done".into()));
            }
            KeyCode::Char('r') => return Some(Action::SetLoad),
            KeyCode::Esc => self.screen = Screen::Dashboard,
            _ => {}
        }
        None
    }

    /// A save ended: say so (the facts are read again by the caller).
    pub fn settings_saved(&mut self, r: Result<Vec<String>, String>) {
        self.settings.note = Some(match r {
            Ok(said) => {
                self.settings.saved = Some(said.join("; "));
                Note::good("saved; used once the step that runs now is done".into())
            }
            Err(e) => Note::warn(e),
        });
    }

    /// Settings were saved and nothing runs or is asked: the screens can start again on them.
    pub(super) fn settings_due(&mut self) -> Option<String> {
        let at_rest = matches!(self.screen, Screen::Settings | Screen::Dashboard);
        let free = self.job.is_none() && self.popup.is_none();
        (free && at_rest).then(|| self.settings.saved.take()).flatten()
    }

    pub(super) fn settings_in_use(&mut self) {
        self.settings.note = Some(Note::good("saved".into()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tui::client::tests::{ch, key, press, screen, snapshot};

    fn client(name: &str) -> ClientConfig {
        let dir = crate::testkit::scratch(name).join("config");
        std::fs::create_dir_all(&dir).unwrap();
        let conf = "format: magvault-client-path/1\nmode: client\n# kept\nstaging: ../staging\nlogs: ../logs\ncameras: cameras\nserver_host: archive\nserver_user: mg_thabo\n";
        std::fs::write(dir.join("path.conf"), conf).unwrap();
        crate::config::load_client(&dir).unwrap()
    }

    #[test]
    fn the_facts_are_read_and_the_one_pick_is_saved_at_once() {
        let cc = client("tui-client-settings");
        let mut a = App::new(snapshot(), Vec::new());
        assert!(matches!(press(&mut a, &[ch('s')]).as_slice(), [Action::SetLoad]));
        load(&cc, &mut a.settings);
        for (w, h) in [(120, 36), (150, 42)] {
            let s = screen(&a, w, h, "client-settings");
            for want in
                ["This computer", "Server", "archive", "Proxies kept", "◀ Off ▶", "c   connect to another server"]
            {
                assert!(crate::tui::testing::row_has(&s, want), "{w}x{h}: {want}\n{s}");
            }
            assert!(!s.contains("mg_thabo"), "behind d\n{s}");
        }
        press(&mut a, &[ch('d')]);
        assert!(screen(&a, 120, 36, "client-settings-details").contains("mg_thabo"));
        let acts = press(&mut a, &[key(KeyCode::Right)]);
        let [Action::SetSave(changes)] = acts.as_slice() else { panic!("{acts:?}") };
        assert_eq!(changes.as_slice(), [(AUTOPLAY.to_string(), "1".to_string())]);
        a.settings_saved(crate::config::save_settings(&cc, changes).map_err(|e| e.into_msg()));
        load(&cc, &mut a.settings);
        assert!(screen(&a, 120, 36, "client-settings-pick").contains("◀ After 1 second ▶"));
        // In use at once, but never under a step that runs.
        a.start_job("Sync pending mags");
        assert_eq!(a.settings_due(), None);
        press(&mut a, &[ch('c')]);
        assert!(!a.settings.joining, "a step runs");
        a.job = None;
        a.screen = Screen::Ingest;
        assert_eq!(a.settings_due(), None, "a card may be chosen there");
        a.screen = Screen::Dashboard;
        press(&mut a, &[ch('s')]);
        assert!(a.settings_due().is_some() && a.settings_due().is_none(), "not forgotten on the way, and once");
        press(&mut a, &[ch('c')]);
        assert!(a.settings.joining);
        let _ = std::fs::remove_dir_all(cc.dir.parent().unwrap());
    }

    #[test]
    fn the_pick_goes_round_and_takes_in_what_the_file_says() {
        let right = |n| next_wait(n, KeyCode::Right);
        assert_eq!((right(0), right(1), right(3)), (1, 3, 0));
        assert_eq!((next_wait(0, KeyCode::Left), next_wait(3, KeyCode::Left)), (3, 1));
        assert_eq!((right(2), right(60)), (0, 0), "one that only the file has");
    }
}
