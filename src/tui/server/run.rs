//! The server TUI's terminal loop: draw, read keys, send requests to serve and wait for its
//! answers, refresh.

use super::*;

pub fn run(cfg: &Config) -> Result<()> {
    let uid = projects::own_uid().unwrap_or(u32::MAX);
    let user = projects::user_name(uid);
    // Not the admin (the account serve runs as): the Project manager only, as the producer.
    let mut app = App::new(&user, !projects::is_admin(uid, projects::serve_uid(cfg)));
    app.set_data(gather(cfg));
    let mut terminal = ratatui::init();
    let mut last_refresh = Instant::now();
    let res = (|| -> Result<()> {
        loop {
            // Answers from serve for what was sent.
            if let Some(p) = &app.pending {
                let answers: Vec<Option<Outcome>> = p.reqs.iter().map(|r| projects::result(cfg, &r.id)).collect();
                if answers.iter().all(Option::is_some) {
                    let a = app.answered(answers.into_iter().flatten().collect());
                    if a == Action::Refresh {
                        app.set_data(gather(cfg));
                    }
                } else if p.since.elapsed() > ANSWER_WAIT {
                    app.not_sent(format!("no answer from serve within {} s; the request stays queued and is applied when serve gets to it", ANSWER_WAIT.as_secs()));
                }
            }
            let every = if app.screen == Screen::Encoder { 2 } else { 5 };
            if last_refresh.elapsed() > Duration::from_secs(every) && app.popup.is_none() {
                app.set_data(gather(cfg));
                last_refresh = Instant::now();
            }
            terminal.draw(|f| draw(f, &app)).map_err(|e| crate::error::Error::new(format!("terminal: {e}")))?;
            if !event::poll(Duration::from_millis(250))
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
                    app.set_data(gather(cfg));
                    last_refresh = Instant::now();
                }
                Action::LoadClips(mag) => app.set_clips(mag_clips(cfg, &mag)),
                Action::Submit(reqs) => {
                    app.status = None;
                    // Send in order; stop at the first that cannot be sent.
                    let mut sent = Vec::new();
                    let mut err = None;
                    for r in &reqs {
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
                        _ => app.pending = Some(Pending { reqs: sent, since: Instant::now() }),
                    }
                }
            }
        }
    })();
    ratatui::restore();
    res
}
