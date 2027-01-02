//! The setup's terminal loop, and the thread that runs the steps meanwhile.

use super::{view, Act, App, At, By};
use crate::error::Result;
use crate::fieldset::Secret;
use crate::setup::moved::{self, Moved};
use crate::setup::steps::{self, State, Step, Stopped};
use crate::setup::{End, Found};
use crate::tui::{event_within, look};
use ratatui::crossterm::event::{self, Event, KeyEventKind};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::time::Duration;

/// What the steps' thread says.
enum News {
    At(Step, State),
    /// What the closed pool holds.
    Seen(Result<Moved>),
    /// What is where the archive goes, seen as root.
    Within(Result<Found>),
    Ended(std::result::Result<(), Stopped>),
}

struct Work {
    news: Receiver<News>,
    stop: Arc<AtomicBool>,
    thread: std::thread::JoinHandle<()>,
}

fn work(app: &App, from: Step, password: Option<Secret>) -> Work {
    let (tx, news) = channel();
    let stop = Arc::new(AtomicBool::new(false));
    let (way, plan, asked) = (app.way, app.plan.clone(), stop.clone());
    let thread = std::thread::spawn(move || {
        // ignore (both): the screen that listened has gone, and the steps end all the same
        let mut tell = |s, st| drop(tx.send(News::At(s, st)));
        let left = || asked.load(Ordering::SeqCst) || crate::interrupt::closed();
        let ended = steps::run(way, from, &plan, password.as_ref(), &mut tell, &left);
        drop(tx.send(News::Ended(ended)));
    });
    Work { news, stop, thread }
}

/// Look as root, meanwhile.
fn look_into(at: At, password: Option<Secret>) -> Work {
    let (tx, news) = channel();
    let look = move || match at {
        At::Pool => News::Seen(moved::look(password)),
        At::Places => News::Within(crate::setup::look_inside(password)),
    };
    // ignore: the screen that asked has gone
    let thread = std::thread::spawn(move || drop(tx.send(look())));
    Work { news, stop: Arc::default(), thread }
}

/// Set this server up on the screen.
///
/// # Errors
/// The terminal cannot be drawn on or read.
pub fn run(user: &str) -> Result<End> {
    let mut app = App::new(user, if crate::fieldset::is_root() { By::Root } else { By::Password });
    app.found(crate::setup::look());
    crate::interrupt::install();
    let mut terminal = ratatui::init();
    let mut end = End::Left;
    let mut at_work: Option<Work> = None;
    let mut leaving = false;
    let res = (|| -> std::io::Result<()> {
        while !(crate::interrupt::closed() || leaving && at_work.is_none()) {
            at_work = at_work.take().and_then(|w| listen(&mut app, w));
            terminal.draw(|f| look::frame(f, |f| view::draw(f, &app)))?;
            if !event_within(Duration::from_millis(200))? {
                continue;
            }
            let Event::Key(k) = event::read()? else { continue };
            if k.kind != KeyEventKind::Press {
                continue;
            }
            match app.on_key(k) {
                Some(Act::Look) => app.found(crate::setup::look()),
                Some(Act::Beside) => {
                    let raw = app.plan.drives.iter().map(|c| c.drive.clone()).collect();
                    app.found(crate::setup::new_on(raw));
                }
                Some(Act::Looks(at, pw)) => at_work = Some(look_into(at, pw.map(super::Pw::secret))),
                Some(Act::Run(from, pw)) => at_work = Some(work(&app, from, pw.map(super::Pw::secret))),
                Some(Act::Leave) => {
                    leaving = true;
                    at_work.iter().for_each(|w| w.stop.store(true, Ordering::SeqCst));
                }
                Some(Act::Open) => {
                    end = End::Ready(app.known.take());
                    leaving = true;
                }
                None => {}
            }
        }
        Ok(())
    })();
    // The window was closed: the step that runs ends first, as it cannot be left half done.
    if let Some(w) = at_work {
        if w.thread.join().is_err() {
            crate::log::dbg("setup", "the steps' thread ended early");
        }
    }
    crate::tui::leave(terminal, res.map_err(crate::tui::terminal_error))?;
    Ok(end)
}

/// The news so far; the work while it goes on.
fn listen(app: &mut App, w: Work) -> Option<Work> {
    while let Ok(news) = w.news.try_recv() {
        match news {
            News::At(step, state) => app.told(step, state),
            News::Seen(seen) => {
                app.seen(seen);
                return None;
            }
            News::Within(found) => {
                app.within(found);
                return None;
            }
            News::Ended(ended) => {
                if let Err(s) = &ended {
                    match s.early() {
                        Some(why) => app.overtaken(why, crate::setup::look()),
                        None => app.stopped(s),
                    }
                }
                return None;
            }
        }
    }
    Some(w)
}

#[cfg(test)]
mod tests {
    use super::super::testkit::new;
    use super::*;

    #[test]
    fn the_steps_news_reaches_the_screen_and_their_end_ends_the_work() {
        let mut app = new();
        let (tx, news) = channel();
        let w = Work { news, stop: Arc::default(), thread: std::thread::spawn(|| {}) };
        tx.send(News::At(Step::Pool, State::Running)).unwrap();
        let w = listen(&mut app, w).expect("it goes on");
        assert!(app.running());
        let why = crate::error::Error::new("sdb is mounted".into());
        tx.send(News::At(Step::Pool, State::Failed(why.msg().to_string()))).unwrap();
        tx.send(News::Ended(Err(Stopped { at: Step::Pool, why }))).unwrap();
        assert!(listen(&mut app, w).is_none());
        assert_eq!((app.running(), app.next()), (false, Some(Step::Pool)));
    }
}
