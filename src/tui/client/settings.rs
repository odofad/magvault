//! The client's Settings screen (PLAN.md "Settings module", client;
//! docs/mockups/settings.md): the shared rows (`tui::settings`) for what the client may
//! change in its own files: the proxy cache, how it fills and plays, and the server host and
//! user (a name only). No server paths, no admin settings. A save writes the client's files directly (it
//! is the client's own; nothing goes to the server) and is logged in the client's log.

use super::app::{Action, App, Popup, Screen};
use crate::config::{self, ClientConfig, PROXY_CACHE, SERVER_HOST, SERVER_USER};
use crate::config::{AUTOPLAY, MIRROR_PROJECTS, PROXY_CACHE_GB, PROXY_FETCH};
use crate::tui::settings::{Edit, Step};
use crate::tui::widgets::Note;
use ratatui::crossterm::event::KeyEvent;

/// Read the client's settings from its files (read again, so a save shows at once).
pub fn load(cc: &ClientConfig, s: &mut crate::tui::settings::Settings) {
    s.config = cc.dir.clone();
    let fresh = config::load_client(&cc.dir);
    let cc = match &fresh {
        Ok(c) => c,
        Err(e) => {
            s.error = Some(e.msg().to_string());
            cc
        }
    };
    let how = |key| if matches!(key, SERVER_HOST | SERVER_USER) { Edit::Limited } else { Edit::Free };
    s.set_rows(config::editable(cc).into_iter().map(|(k, v)| (k.to_string(), v, how(k))).collect());
    s.error = fresh.err().map(|e| e.into_msg());
}

/// The words a row's key is shown with.
pub fn label(key: &str) -> &str {
    match key {
        PROXY_CACHE => "proxy cache",
        PROXY_FETCH => "fetch",
        PROXY_CACHE_GB => "cache size",
        MIRROR_PROJECTS => "mirror",
        AUTOPLAY => "autoplay",
        SERVER_HOST => "server host",
        SERVER_USER => "server user",
        other => other,
    }
}

impl App {
    /// `s` on the dashboard: read the client's settings.
    pub fn open_settings(&mut self) -> Option<Action> {
        self.screen = Screen::Settings;
        let saved = self.settings.saved.take();
        self.settings = crate::tui::settings::Settings { saved, ..Default::default() };
        Some(Action::SetLoad)
    }

    /// A key on the Settings screen (no popup open).
    pub fn settings_key(&mut self, k: KeyEvent) -> Option<Action> {
        let step = self.settings.key(k);
        if step != Step::Stay {
            self.settings.note = None;
        }
        match step {
            Step::Stay => None,
            Step::Save(changes) => Some(Action::SetSave(changes)),
            Step::Refused(why) => {
                self.settings.note = Some(Note::warn(why));
                None
            }
            Step::Unchanged => {
                self.settings.note = Some(Note::good(crate::tui::settings::UNCHANGED.into()));
                None
            }
            Step::Reload => Some(Action::SetLoad),
            Step::Leave => {
                self.screen = Screen::Dashboard;
                None
            }
            Step::Help => {
                self.popup = Some(Popup::Help(Screen::Settings));
                None
            }
            Step::Details => {
                self.show_tech = !self.show_tech;
                None
            }
        }
    }

    /// A save ended: say so (the rows are read again by the caller).
    pub fn settings_saved(&mut self, r: Result<Vec<String>, String>) {
        self.settings.note = Some(match r {
            Ok(said) => {
                let said = said.join("; ");
                let note = Note::good(format!("saved ({said}); used once the step that runs now is done"));
                self.settings.saved = Some(said);
                note
            }
            Err(e) => Note::warn(e),
        });
    }

    /// Settings were saved and nothing runs or is asked: the screens can start again on them.
    pub(super) fn settings_due(&mut self) -> Option<String> {
        let typing = self.screen == Screen::Settings && (self.settings.dirty() || self.settings.editing.is_some());
        let at_rest = matches!(self.screen, Screen::Settings | Screen::Dashboard) && !typing;
        let free = self.job.is_none() && self.popup.is_none();
        (free && at_rest).then(|| self.settings.saved.take()).flatten()
    }

    pub(super) fn settings_in_use(&mut self, said: &str) {
        self.settings.note = Some(Note::good(format!("saved and in use ({said})")));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tui::client::tests::{ch, key, press, screen, snapshot};
    use ratatui::crossterm::event::{KeyCode, KeyModifiers};

    fn client(name: &str) -> ClientConfig {
        let dir = crate::testkit::scratch(name).join("config");
        std::fs::create_dir_all(&dir).unwrap();
        let conf = "format: magvault-client-path/1\nmode: client\n# kept\nstaging: ../staging\nlogs: ../logs\ncameras: cameras\nserver_host: archive\n";
        std::fs::write(dir.join("path.conf"), conf).unwrap();
        config::load_client(&dir).unwrap()
    }

    #[test]
    fn the_client_shows_its_proxy_cache_and_server_and_saves_its_own_file() {
        let cc = client("tui-client-settings");
        let mut a = App::new(snapshot(), Vec::new());
        assert!(matches!(press(&mut a, &[ch('s')]).as_slice(), [Action::SetLoad]));
        load(&cc, &mut a.settings);
        let rows: Vec<(&str, Edit)> = a.settings.rows.iter().map(|r| (r.key.as_str(), r.edit)).collect();
        assert_eq!((rows[0], rows[5]), ((PROXY_CACHE, Edit::Free), (SERVER_HOST, Edit::Limited)));
        assert_eq!((a.settings.rows[5].value.as_str(), rows.len()), ("archive", 7));
        // The path is cut on screen when the test's folder path is long: read it from the row.
        assert!(a.settings.rows[0].value.ends_with("client-proxies"), "{}", a.settings.rows[0].value);
        for want in [
            "Settings  ·  CLIENT VIEW",
            "1 Client settings",
            "proxy cache",
            "fetch        as-you-play",
            "cache size   50",
            "server host  archive",
            "server user  magvaultclient",
            "limited edit",
            "Not shown on the client",
            "server paths, admin settings",
            "file      client path.conf",
        ] {
            let s = screen(&a, 120, 36, "client-settings");
            assert!(crate::tui::testing::row_has(&s, want), "{want}\n{s}");
        }
        press(&mut a, &[key(KeyCode::Down), key(KeyCode::Enter)]);
        a.settings.editing.as_mut().unwrap().set("everything");
        press(&mut a, &[key(KeyCode::Enter)]);
        assert!(screen(&a, 120, 36, "client-settings-fetch").contains("✖ must be as-you-play, whole-mag or mirror"));
        press(&mut a, &[key(KeyCode::Enter)]);
        a.settings.editing.as_mut().unwrap().set("whole-mag");
        press(&mut a, &[key(KeyCode::Enter)]);
        press(&mut a, &[KeyCode::Down; 4].map(key));
        press(&mut a, &[key(KeyCode::Enter)]);
        a.settings.editing.as_mut().unwrap().set("-oProxyCommand=x");
        press(&mut a, &[key(KeyCode::Enter)]);
        assert!(!a.settings.rows[5].check.ok(), "never an ssh option");
        press(&mut a, &[key(KeyCode::Enter)]);
        a.settings.editing.as_mut().unwrap().set("archive.local");
        press(&mut a, &[key(KeyCode::Enter)]);
        let acts = press(&mut a, &[KeyEvent::new(KeyCode::Char('s'), KeyModifiers::CONTROL)]);
        let [Action::SetSave(changes)] = acts.as_slice() else { panic!("{acts:?}") };
        let said = config::save_settings(&cc, changes).map_err(|e| e.into_msg());
        a.settings_saved(said);
        load(&cc, &mut a.settings);
        let link = config::load_client(&cc.dir).unwrap().server.map(|l| format!("{l:?}")).unwrap_or_default();
        assert!(link.contains("archive.local"), "{link}");
        assert_eq!(config::load_client(&cc.dir).unwrap().playing.fetch, config::Fetch::WholeMag);
        assert!(std::fs::read_to_string(cc.dir.join("path.conf")).unwrap().contains("# kept\n"), "the rest kept");
        assert!(!a.settings.dirty(), "read again after the save");
        let s = screen(&a, 120, 36, "client-settings-saved");
        assert!(s.contains("saved (proxy_fetch:") && s.contains("✓ a valid name"), "{s}");
        // In use at once, but never under a step that runs.
        a.start_job("Sync pending mags");
        assert_eq!(a.settings_due(), None);
        a.job = None;
        a.screen = Screen::Ingest;
        assert_eq!(a.settings_due(), None, "a card may be chosen there");
        a.screen = Screen::Dashboard;
        press(&mut a, &[ch('s')]);
        let said = a.settings_due().expect("free now, and not forgotten on the way");
        assert_eq!(a.settings_due(), None, "once");
        a.settings_in_use(&said);
        assert!(screen(&a, 120, 36, "client-settings-in-use").contains("saved and in use (proxy_fetch:"));
        let _ = std::fs::remove_dir_all(cc.dir.parent().unwrap());
    }
}
