//! The server TUI's terminal loop: draw, read keys, send requests to serve and wait for its
//! answers, refresh. Which request waits, and for how long, is the tracker's
//! ([`Requests`]); this loop only asks it.

use super::requests::{BatchEnd, UnwaitedEnd};
use super::{
    bins, clientkeys, draw, gather, library, logs, profiles, settings, zmag, Action, App, Screen, ANSWER_WAIT, WAITING,
};
use crate::cliplog::recent::Recent;
use crate::config::Config;
use crate::error::Result;
use crate::projects;
use crate::projects::Request;
use crate::tui::picture::Over;
use crate::tui::splash::Splash;
use crate::tui::widgets::Note;
use crate::tui::{logging, look, restore};
use ratatui::crossterm::event;
use ratatui::crossterm::event::{Event, KeyEventKind};
use std::time::{Duration, Instant};

pub fn run(cfg: &Config) -> Result<()> {
    let user = projects::person();
    // Not the admin (the account serve runs as): the Project manager only, as the producer.
    let mut app = App::new(&user, !projects::running_as_admin(cfg));
    app.recent_file = crate::cliplog::recent::on_server();
    app.closed_file = crate::cliplog::closed::on_server();
    crate::interrupt::install();
    let mut terminal = ratatui::init();
    let mut last_refresh = Instant::now();
    let mut last_readers = Instant::now();
    let res = (|| -> Result<()> {
        let gone = |e: std::io::Error| crate::error::Error::new(format!("terminal: {e}"));
        let splash = Splash::at_start(crate::tui::splash::opened());
        if let Some(s) = &splash {
            terminal.draw(|f| look::frame(f, |f| s.draw(f))).map_err(gone)?;
        }
        let mut lost = restore::is_needed(cfg);
        app.set_data(gather(cfg));
        splash.map_or(Ok(()), |s| s.hold(&mut terminal)).map_err(gone)?;
        while !crate::interrupt::closed() {
            // Nothing works without the database, and this brings it back.
            if let Some(l) = lost.take() {
                if restore::show(cfg, &mut terminal, l, &app.user)? == restore::End::Leave {
                    return Ok(());
                }
                app.set_data(gather(cfg));
                last_refresh = Instant::now();
            }
            take_answers(cfg, &mut app);
            log_answers(cfg, &mut app);
            app.access_news();
            let every = if matches!(app.screen, Screen::Encoder | Screen::Logs | Screen::Zmag) { 2 } else { 5 };
            if last_refresh.elapsed() > Duration::from_secs(every) && app.popup.is_none() {
                app.set_data(gather(cfg));
                lost = restore::is_needed(cfg);
                last_refresh = Instant::now();
                // New lines (follow mode); the files are read only when they changed.
                if app.screen == Screen::Logs {
                    logs::load(cfg, &mut app.logs);
                }
                // Copy progress, pools coming and going (not while a question is open).
                // A copy sent from here gets its "done" line then, not at the next key.
                if app.screen == Screen::Zmag && app.zmag.ask.is_none() {
                    zmag::perform(cfg, &mut app, zmag::ZAct::Load);
                }
                // Exports' states follow, and exports made in another TUI show, without `r`.
                if app.screen == Screen::Library && app.lib.rereads() {
                    library::load(cfg, &mut app.lib);
                }
            }
            if last_readers.elapsed() > Duration::from_secs(5) {
                super::readers::follow(cfg, &mut app);
                last_readers = Instant::now();
            }
            show(cfg, &mut terminal, &mut app)?;
            if !crate::tui::event_within(Duration::from_millis(250))
                .map_err(|e| crate::error::Error::new(format!("terminal: {e}")))?
            {
                continue;
            }
            let Event::Key(k) = event::read().map_err(|e| crate::error::Error::new(format!("terminal: {e}")))? else {
                continue;
            };
            if k.kind != KeyEventKind::Press {
                continue;
            }
            let Some(action) = app.on_key(k) else { continue };
            match action {
                Action::Quit => return Ok(()),
                Action::Refresh => {
                    reload(cfg, &mut app);
                    last_refresh = Instant::now();
                }
                other => act(cfg, &mut terminal, &mut app, other)?,
            }
        }
        Ok(())
    })();
    if res.is_err() || crate::interrupt::closed() {
        keep_typed(cfg, &mut app);
    }
    crate::tui::leave(terminal, res)
}

/// What a key asked for, but for leaving and reading everything again.
fn act(cfg: &Config, terminal: &mut ratatui::DefaultTerminal, app: &mut App, action: Action) -> Result<()> {
    match action {
        // The loop's own.
        Action::Quit | Action::Refresh => {}
        Action::LibLoad => library::load(cfg, &mut app.lib),
        Action::LibNeeds(mags, name) => library::ask_back(cfg, app, mags, name),
        Action::BinsLoad => bins::load(cfg, &mut app.bins),
        Action::BinsRefresh => bins::refresh(cfg, app),
        Action::SetLoad => settings::load(cfg, &mut app.settings),
        Action::Profiles(act) => profiles::perform(cfg, app, act),
        Action::LogsLoad => logs::load(cfg, &mut app.logs),
        Action::LogLoad | Action::LogSend(..) => log_action(cfg, app, action),
        Action::Submit(reqs) => submit(cfg, app, &reqs),
        Action::ProjectLog(id) => super::project_manager::log::open(cfg, app, &id),
        Action::Zmag(z) => {
            // A root action can take a while (zpool create): "running" shows first.
            if matches!(z, zmag::ZAct::Helper(..)) {
                show(cfg, terminal, app)?;
            }
            zmag::perform(cfg, app, z);
        }
        Action::Readers(r) => {
            if matches!(r, super::readers::ReadAct::Helper(..)) {
                show(cfg, terminal, app)?;
            }
            super::readers::perform(cfg, app, r);
        }
        Action::Snapshots(s) => {
            // The first look, or an action, can take a while: what is on show comes first.
            show(cfg, terminal, app)?;
            super::snapshots::perform(cfg, app, s);
        }
        Action::Start(pw) => {
            show(cfg, terminal, app)?;
            super::dashboard::perform(cfg, app, pw);
        }
        Action::Keys(k) => {
            if let Some(reqs) = clientkeys::perform(cfg, app, k) {
                submit(cfg, app, &reqs);
            }
        }
        Action::Access(a) => {
            show(cfg, terminal, app)?;
            super::access::perform(cfg, app, a);
        }
    }
    Ok(())
}

fn show(cfg: &Config, terminal: &mut ratatui::DefaultTerminal, app: &mut App) -> Result<()> {
    if app.screen == Screen::Logging {
        log_picture(cfg, app);
    }
    loop {
        let drawn = terminal.draw(|f| look::frame(f, |f| draw(f, app)));
        drawn.map_err(|e| crate::error::Error::new(format!("terminal: {e}")))?;
        if !app.log.picture.make() {
            return Ok(());
        }
    }
}

/// Logging: the selected photo's preview, from the server's own proxies.
fn log_picture(cfg: &Config, app: &mut App) {
    let over = if app.popup.is_some() { Over::Something } else { Over::Nothing };
    let photo = app.log.mag().zip(app.log.clip()).filter(|(_, c)| c.kind() == crate::cliplog::Kind::Photo);
    // It shows as soon as it is made: what the screen has read of the photo can be older.
    let file = photo.and_then(|(m, c)| {
        let dir = cfg.paths.proxies.join("db").join(&m.mag.folder);
        match crate::library::rows::proxy_ext(&dir, &c.rel) {
            Ok(ext) => ext.map(|ext| dir.join(format!("{}.{ext}", c.rel))),
            Err(e) => {
                crate::log::dbg("logging", &format!("the preview of {} is not shown: {e}", c.rel));
                None
            }
        }
    });
    app.log.show_picture(file, over);
}

/// Read the data again, and the open screen's own lists (after serve answered, or `r`).
fn reload(cfg: &Config, app: &mut App) {
    app.set_data(gather(cfg));
    match app.screen {
        Screen::Logging => log_load(cfg, app),
        Screen::Library => library::load(cfg, &mut app.lib),
        Screen::Settings => settings::load(cfg, &mut app.settings),
        Screen::Access => super::access::load(cfg, app),
        Screen::Zmag => zmag::perform(cfg, app, zmag::ZAct::Load),
        _ => {}
    }
}

/// serve's answer to a request, if it is there, with the mags in it as a screen names them.
fn result(cfg: &Config, id: &str) -> Option<projects::Outcome> {
    let mut o = projects::result(cfg, id)?;
    o.message = crate::mag::names::in_answer(cfg, &o.message, crate::mag::shown::on_screen);
    Some(o)
}

/// serve's answers to the batch that waits: shown once all are in, then what was kept
/// while waiting is sent, in order; or no answer in time.
fn take_answers(cfg: &Config, app: &mut App) {
    let answer = |id: &str| result(cfg, id);
    if let Some(end) = app.requests.batch_end(answer, Instant::now(), ANSWER_WAIT) {
        batch_ended(cfg, app, end);
    }
}

fn batch_ended(cfg: &Config, app: &mut App, end: BatchEnd) {
    match end {
        BatchEnd::Answered { answers, before } => {
            match app.answered(answers, before) {
                // A profile was saved or deleted: the file as serve wrote it is opened.
                Action::Profiles(p) => super::profiles::perform(cfg, app, p),
                _ => reload(cfg, app),
            }
            // What was kept while waiting goes now, in order; a refusal just shown
            // stays on the line until that batch is answered too.
            let kept = app.requests.take_kept();
            if !kept.is_empty() {
                let before = app.status.clone().filter(|n| !n.ok()).map(|n| n.text);
                send(cfg, app, &kept, before);
            }
        }
        BatchEnd::TimedOut => {
            app.not_sent("the server has not answered yet; your change is kept and is done when it does".into())
        }
    }
}

/// Send requests to serve in order, stopping at the first that cannot be sent; serve's
/// answers are waited for in the loop. Refused while a batch waits for its answer: one
/// batch at a time, never written over.
fn submit(cfg: &Config, app: &mut App, reqs: &[Request]) {
    if app.requests.waiting() {
        app.status = Some(Note::warn(WAITING.into()));
        return;
    }
    app.status = None;
    send(cfg, app, reqs, None);
}

fn send(cfg: &Config, app: &mut App, reqs: &[Request], before: Option<String>) {
    let mut sent = Vec::new();
    let mut err = None;
    for r in reqs {
        match projects::submit(cfg, r) {
            Ok(()) => sent.push(r.clone()),
            Err(e) => {
                err = Some(e.into_msg());
                break;
            }
        }
    }
    match err {
        Some(e) if sent.is_empty() => app.not_sent(e),
        _ => app.requests.sent(sent, before),
    }
}

/// A Logging action: read the mags or a mag's clips, or send without waiting.
fn log_action(cfg: &Config, app: &mut App, action: Action) {
    match action {
        Action::LogLoad => log_load(cfg, app),
        Action::LogSend(reqs, load) => {
            log_send(cfg, app, &reqs);
            if load.is_some() {
                log_clips(cfg, app, logging::Fresh::Current);
            }
        }
        _ => {}
    }
}

/// Logging: the mag list, then the selected mag's clips.
fn log_load(cfg: &Config, app: &mut App) {
    if let Some(Err(e)) = app.recent_file.as_deref().map(|p| Recent::read(p).map(|r| app.log.recent = r)) {
        crate::log::dbg("logging", e.msg());
    }
    app.log.set_data(logging::load(cfg));
    app.log.me = crate::projects::own_uid().map(crate::claims::Holder::account_id).unwrap_or_default();
    let fresh = if app.requests.unwaited_open() { logging::Fresh::Behind } else { logging::Fresh::Current };
    log_clips(cfg, app, fresh);
}

/// The selected mag's clips.
fn log_clips(cfg: &Config, app: &mut App, fresh: logging::Fresh) {
    let Some(mag) = app.log.mag().map(|m| m.mag.clone()) else { return };
    match logging::load_clips(cfg, &mag) {
        Ok(open) => {
            app.log.set_clips(&mag.id, open, fresh);
            app.closed_file.as_deref().into_iter().for_each(|f| app.log.take_closed(f));
        }
        Err(e) => app.log.data.error = Some(e.into_msg()),
    }
}

/// The window was closed: what was still being typed goes to serve, which applies it with or
/// without a screen (PLAN.md D67).
fn keep_typed(cfg: &Config, app: &mut App) {
    let (reqs, closed) = app.log.closing();
    log_send(cfg, app, &reqs);
    if let logging::SaveState::Failed(why) = &app.log.save {
        crate::log::Log::new(&cfg.paths.logs).warn("logging", why);
    }
    if let Some(Err(e)) = closed.zip(app.closed_file.as_deref()).map(|(c, f)| c.write(f)) {
        crate::log::dbg("logging", e.msg());
    }
}

/// Logging: send in order without waiting; serve's answers are picked up by `log_answers`.
fn log_send(cfg: &Config, app: &mut App, reqs: &[Request]) {
    if let Some(Err(e)) = app.recent_file.as_deref().map(|p| app.log.recent.keep(p)) {
        crate::log::dbg("logging", e.msg());
    }
    let mut ids = Vec::new();
    for r in reqs {
        match projects::submit(cfg, r) {
            Ok(()) => ids.push(r.id.clone()),
            Err(e) => {
                app.log.save = logging::SaveState::Failed(format!("not saved: {}", e.msg()));
                app.log.leaving = false;
                break;
            }
        }
    }
    let all = ids.len() == reqs.len();
    app.log_sent(ids);
    if !all {
        // What was not sent is not logged: the screen shows what the database has.
        app.log.set_data(logging::load(cfg));
        log_clips(cfg, app, logging::Fresh::Current);
    }
}

/// Logging: serve's answers to what was sent, as they arrive.
fn log_answers(cfg: &Config, app: &mut App) {
    let answer = |id: &str| result(cfg, id);
    let action = match app.requests.unwaited_end(answer, Instant::now(), ANSWER_WAIT) {
        None => return,
        Some(UnwaitedEnd::TimedOut) => return app.log_timed_out(),
        Some(UnwaitedEnd::Answers(answers)) => app.log_answers(answers),
    };
    match action {
        Some(Action::Refresh) => app.set_data(gather(cfg)),
        Some(_) => log_load(cfg, app),
        None => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::projects::Kind;
    use crate::projects::Outcome;
    use crate::projects::RequestAction;
    use crate::testkit;
    use ratatui::crossterm::event::KeyCode;
    use ratatui::crossterm::event::KeyEvent;
    use ratatui::crossterm::event::KeyModifiers;

    const P: &str = "cce28b9f-0000-4000-8000-0000000000e1";
    const M: &str = "cce28b9f-0000-4000-8000-0000000000e2";

    fn press(app: &mut App, c: KeyCode) -> Action {
        app.on_key(KeyEvent::new(c, KeyModifiers::NONE)).unwrap()
    }

    /// serve's turn: what the screen sent is applied, its answers come back.
    fn serve(s: &testkit::Server, app: &mut App) {
        projects::apply_spool(&s.cfg, &s.db, &crate::log::Log::new(&s.cfg.paths.logs));
        log_answers(&s.cfg, app);
    }

    #[test]
    fn one_batch_at_a_time_and_a_refusal_is_not_wiped_by_the_next_batch() {
        let s = testkit::server("tui-one-batch");
        let results = crate::layout::PRODUCER_ANSWERS.at(&s.cfg);
        for d in [crate::layout::PRODUCER_SPOOL.at(&s.cfg), crate::layout::ADMIN_SPOOL.at(&s.cfg), results.clone()] {
            std::fs::create_dir_all(d).unwrap();
        }
        let now = crate::time::now_secs();
        std::fs::write(results.join(crate::layout::ALIVE_FILE), format!("alive {now} 1 idle\n")).unwrap();
        let mut app = App::new("op", true);
        let first = vec![Request::new(RequestAction::Close).unwrap()];
        submit(&s.cfg, &mut app, &first);
        let waiting = app.requests.batch.as_ref().map(|p| p.reqs[0].id.clone());
        assert!(waiting.is_some(), "sent");
        // A second batch while the first waits is refused, and the first is kept.
        submit(&s.cfg, &mut app, &[Request::new(RequestAction::Close).unwrap()]);
        assert_eq!(app.requests.batch.as_ref().map(|p| p.reqs[0].id.clone()), waiting, "not written over");
        assert_eq!(app.status, Some(Note::warn(WAITING.into())));
        // A batch sent from what was kept after a refusal: the refusal stays with its answer.
        let ok = Outcome::done("zmag-02 forgotten".into(), String::new());
        app.answered(vec![ok], Some("project x: refused".into()));
        let n = app.status.clone().unwrap();
        let (good, text) = (n.ok(), n.text);
        assert!(!good && text.starts_with("project x: refused; then "), "{text}");
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn a_saved_profile_is_open_as_serve_wrote_it_and_no_longer_unsaved() {
        use crate::tui::server::profiles;
        let s = testkit::server("tui-prof-saved");
        for d in [crate::layout::PRODUCER_ANSWERS, crate::layout::PRODUCER_SPOOL, crate::layout::ADMIN_SPOOL] {
            std::fs::create_dir_all(d.at(&s.cfg)).unwrap();
        }
        let mut app = App::new("op", true);
        app.open_profiles(crate::profile_edit::ProfileKind::Encoder);
        profiles::perform(&s.cfg, &mut app, profiles::ProfAct::Load);
        app.profiles.draft.as_mut().unwrap().set("audio_bitrate", "96k").unwrap();
        assert!(app.profiles.dirty());
        let save = Request::profile_save(app.profiles.draft.as_ref().unwrap()).unwrap();
        app.profiles.pending = app.profiles.draft.as_ref().map(crate::profile_edit::Draft::id);
        // As if serve had answered: the profile is written, and the loop takes the answer.
        let (said, project) = projects::apply(&s.cfg, &s.db, &s.log, &save, "magvault").unwrap();
        app.requests.sent(vec![save.clone()], None);
        let answer = Outcome::done(said, project);
        let end = app.requests.batch_end(|_| Some(answer.clone()), Instant::now(), ANSWER_WAIT);
        batch_ended(&s.cfg, &mut app, end.unwrap());
        assert!(!app.profiles.dirty() && app.profiles.pending.is_none(), "nothing is unsaved after the save");
        assert_eq!(app.profiles.draft.as_ref().unwrap().value("audio_bitrate"), "96k");
        assert!(app.status.as_ref().is_some_and(Note::ok), "{:?}", app.status);
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn an_autosave_and_the_card_write_go_through_serve_and_back_to_the_screen() {
        let s = testkit::server("tui-log-run");
        testkit::project(&s.db, P, "Night", Kind::Real, Some(25));
        let dir = testkit::mag_on_disk(&s, M, P, &[("A/C1.MP4", b"one"), ("A/C2.MP4", b"two")]);
        let results = crate::layout::PRODUCER_ANSWERS.at(&s.cfg);
        std::fs::create_dir_all(crate::layout::PRODUCER_SPOOL.at(&s.cfg)).unwrap();
        std::fs::create_dir_all(crate::layout::ADMIN_SPOOL.at(&s.cfg)).unwrap();
        std::fs::create_dir_all(&results).unwrap();
        let now = crate::time::now_secs();
        std::fs::write(results.join(crate::layout::ALIVE_FILE), format!("alive {now} 1 idle\n")).unwrap();
        let mut app = App::new("op", true);
        app.screen = Screen::Logging;
        log_load(&s.cfg, &mut app);
        assert_eq!((app.log.data.mags.len(), app.log.open.clips.len()), (1, 2));
        app.log.pane = logging::Pane::Clips;
        // The type and the size go to serve; the screen goes on, then hears back.
        for k in ['b', '3'] {
            let a = press(&mut app, KeyCode::Char(k));
            log_action(&s.cfg, &mut app, a);
        }
        assert_eq!(app.log.save, logging::SaveState::Saving);
        serve(&s, &mut app);
        assert_eq!(app.log.save, logging::SaveState::Saved);
        let clip = testkit::clip_id(M, 0);
        assert_eq!(
            crate::mag::store::clip_log(&s.db, &clip).unwrap().unwrap().size,
            Some(crate::cliplog::Size::Medium)
        );
        assert_eq!(app.log.data.mags[0].mag.logged, 1, "read again from the database");
        // Esc to the mag list: the mag card is written. Esc again: the dashboard, once serve
        // has answered.
        for _ in 0..2 {
            if let Some(a) = app.on_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE)) {
                log_action(&s.cfg, &mut app, a);
            }
        }
        assert_eq!(app.screen, Screen::Logging, "waits for serve");
        serve(&s, &mut app);
        assert_eq!(app.screen, Screen::Dashboard);
        let card = std::fs::read_to_string(dir.join(crate::magcard::FILE_NAME)).unwrap();
        assert!(card.contains("A/C1.MP4 | Broll_Medium_001 | b-roll | medium |"), "{card}");
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn a_description_still_typed_when_the_window_closes_is_applied_and_can_be_taken_back() {
        let s = testkit::server("tui-log-closed");
        testkit::project(&s.db, P, "Night", Kind::Real, Some(25));
        testkit::mag_on_disk(&s, M, P, &[("A/C1.MP4", b"one")]);
        for d in [crate::layout::PRODUCER_ANSWERS, crate::layout::PRODUCER_SPOOL, crate::layout::ADMIN_SPOOL] {
            std::fs::create_dir_all(d.at(&s.cfg)).unwrap();
        }
        let alive = crate::layout::PRODUCER_ANSWERS.at(&s.cfg).join(crate::layout::ALIVE_FILE);
        std::fs::write(alive, format!("alive {} 1 idle\n", crate::time::now_secs())).unwrap();
        let file = s.root.join("closed.txt");
        let open = || {
            let mut app = App::new("op", true);
            (app.screen, app.closed_file) = (Screen::Logging, Some(file.clone()));
            log_load(&s.cfg, &mut app);
            app.log.pane = logging::Pane::Clips;
            app
        };
        let mut app = open();
        for c in "dSun".chars() {
            app.on_key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
        }
        // The screen is gone when serve applies it.
        keep_typed(&s.cfg, &mut app);
        projects::apply_spool(&s.cfg, &s.db, &s.log);
        let saved = || crate::mag::store::clip_log(&s.db, &testkit::clip_id(M, 0)).unwrap().unwrap().description;
        assert_eq!(saved(), "Sun");
        let mut app = open();
        let back = app.on_key(KeyEvent::new(KeyCode::Char('z'), KeyModifiers::CONTROL)).unwrap();
        log_action(&s.cfg, &mut app, back);
        serve(&s, &mut app);
        assert_eq!(saved(), "");
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
