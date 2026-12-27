//! Drawing the Encoder screen: the queue (active, waiting, failed, finished) and the
//! selected job with the encoder's backend.

use super::super::view::Panel;
use super::super::view::{footer, header};
use super::super::*;
use crate::tui::look;
use crate::tui::widgets::{bad, bar, bold, dim, next_keys, pane, sel, show_keys};
use ratatui::text::Span;

pub(in crate::tui::server) fn encoder_screen(f: &mut Frame, area: Rect, app: &App) {
    let [left, right] = Layout::horizontal([Constraint::Fill(1), Constraint::Length(42)]).areas(area);
    let mut l = Vec::new();
    let mut last = "";
    let mut sel_line = 0;
    for (i, j) in app.data.jobs.iter().enumerate() {
        let g = match j.status {
            JobStatus::Running => "Active",
            JobStatus::Queued => "Waiting",
            JobStatus::Failed => "Failed",
            _ => "Finished (latest)",
        };
        if g != last {
            if !l.is_empty() {
                l.push(Line::raw(""));
            }
            l.push(Line::styled(format!(" {g}"), bold()));
            last = g;
        }
        if i == app.jsel {
            sel_line = l.len();
        }
        let mark = sel(i == app.jsel);
        // The line fits the pane, so the status at its end is never cut: the name gives way
        // (its `MagNN` end kept), and the project is left out (the name has it; the details
        // pane shows it).
        let name_w = (left.width as usize).saturating_sub(2 + 10 + 2 + j.profile.chars().count() + 26).max(12);
        let head = format!(" {mark}{:<6} {}  {}", j.kind, crate::mag::shown::fitted(&j.name, name_w), j.profile);
        match j.status {
            JobStatus::Running => {
                l.push(Line::raw(head));
                let says = format!(
                    " {:>3}%  {}/{clips}{}",
                    j.progress,
                    j.clips_done,
                    if j.cancel_requested { " · cancelling" } else { "" },
                    clips = crate::util::count(j.clips_total, "clip")
                );
                let [done, to_do] = bar(j.progress, 40);
                l.push(Line::from(vec![Span::raw("     "), done, to_do, Span::raw(says)]));
            }
            JobStatus::Queued => l.push(Line::raw(format!(
                "{head}  · prio {:+} · {clips}",
                j.priority,
                clips = crate::util::count(j.clips_total, "clip")
            ))),
            JobStatus::Failed => {
                l.push(Line::from(vec![Span::raw(format!("{head}  ")), Span::styled(look::FAILED, bad())]));
                l.push(Line::raw(format!("     {}", j.error.chars().take(100).collect::<String>())));
            }
            st => l.push(Line::styled(format!("{head}  · {st} {}", when_done(&j.finished_at)), dim())),
        }
    }
    if app.data.jobs.is_empty() {
        l.push(Line::styled(
            "  No encoder jobs. A mag assigned to a real project queues its 320p job by itself.",
            dim(),
        ));
    }
    let h = left.height.saturating_sub(2) as usize;
    let skip = sel_line.saturating_sub(h.saturating_sub(3));
    let title = format!(
        "Queue · {} · depth {}",
        // §14 allowed: the queue's on-screen word (not paused), not a job state.
        if app.data.paused { "PAUSED" } else { "running" },
        app.data.jobs.iter().filter(|j| j.status == JobStatus::Queued).count()
    );
    f.render_widget(Paragraph::new(l.into_iter().skip(skip).collect::<Vec<_>>()).block(pane(&title, true)), left);

    let mut d = vec![Line::raw("")];
    d.extend(job_details(app, right.width.saturating_sub(13) as usize));
    d.push(Line::raw(""));
    d.push(Line::styled("  Encoder", bold()));
    // Cut like the job lines above.
    let w = right.width.saturating_sub(4) as usize;
    d.push(Line::raw(format!("  {}", crate::tui::widgets::cut(&app.data.backend, w))));
    for def in &app.data.defaults {
        d.push(Line::raw(format!("  {}", crate::tui::widgets::cut(def, w))));
    }
    d.push(Line::styled("  Rules: aspect kept, exact fps,", dim()));
    d.push(Line::styled("  no audio downmix.", dim()));
    f.render_widget(Paragraph::new(d).wrap(Wrap { trim: false }).block(pane("Selected job", false)), right);
}

/// The selected job's details, each line cut at `w` with … rather than wrapped mid-UUID.
fn job_details(app: &App, w: usize) -> Vec<Line<'static>> {
    let mut d = Vec::new();
    let Some(j) = app.selected_job() else { return d };
    d.push(Line::styled(format!("  {} job {}", j.kind, crate::encoder::short(&j.id)), bold()));
    d.push(Line::raw(format!("  Mag      {}", crate::mag::shown::fitted(&j.name, w))));
    d.push(Line::styled(format!("  Folder   {}", crate::tui::widgets::cut(&j.folder, w)), dim()));
    d.push(Line::raw(format!("  Project  {}", crate::tui::widgets::cut(&j.project, w))));
    d.push(Line::raw(format!("  Profile  {}", crate::tui::widgets::cut(&j.profile, w))));
    d.push(Line::raw(format!("  Clips    {} of {}", j.clips_done, j.clips_total)));
    d.push(Line::raw(format!("  Status   {}", j.status)));
    d.push(Line::raw(format!("  Priority {:+}", j.priority)));
    d.push(Line::raw(format!("  Output   {}", crate::tui::widgets::cut_left(&format!("{}/", j.output_root), w))));
    if j.attempts > 1 {
        d.push(Line::raw(format!("  Runs     {}", j.attempts)));
    }
    if j.kind == JobType::Custom {
        d.push(Line::styled("  Not a Magvault proxy; not logged", dim()));
        d.push(Line::styled("  as an asset.", dim()));
    }
    if app.show_tech {
        d.push(Line::styled(format!("  {}", j.id), dim()));
    }
    d
}

/// When a job finished, local time: `16:31` today, else `12 Dec 2026 16:31`.
fn when_done(iso: &str) -> String {
    let Some(secs) = crate::time::parse_iso(iso) else { return iso.to_string() };
    let (.., h, mi, _) = crate::time::local(secs);
    let today = crate::time::local_date(crate::time::now_secs());
    if crate::time::local_date(secs) == today {
        format!("{h:02}:{mi:02}")
    } else {
        crate::time::when(secs)
    }
}

/// The Encoder with its header, keys line and footer.
pub(in crate::tui::server) fn screen(f: &mut Frame, [head, body, keys, foot]: [Rect; 4], app: &App) {
    header(f, head, "Encoder", app);
    encoder_screen(f, body, app);
    let failed = app.selected_job().is_some_and(|j| j.status == JobStatus::Failed);
    let again = if failed { "Enter try this job again" } else { "" };
    let pause = if app.data.paused { "p resume the queue" } else { "p pause the queue" };
    show_keys(f, keys, &next_keys(&[again, pause, "↑↓ job"], "Esc dashboard"));
    footer(f, foot, app);
}

pub(in crate::tui::server) fn help() -> Panel {
    let lines = [
        "",
        "  serve runs one job at a time: highest priority first, then oldest.",
        "  320p proxies: height 320, aspect kept, exact fps, a keyframe every second,",
        "  every audio channel a stream of its own. A frame is repeated only where the",
        "  source has a gap (WARN in the log). GPU (VAAPI) when the device works, else",
        "  CPU; a GPU failure is redone on CPU (WARN).",
        "  Every key is a request to serve.",
        "",
        "  Every mag's 320p proxies are queued and made by themselves.",
        "",
        "  p      pause / resume the queue (a running clip finishes first)",
        "  Enter  try a failed job again (asks first; clips already done are kept)",
        "  d details · r refresh · Esc dashboard (the queue refreshes every 2 s)",
        "",
        "  Jobs of your own, priorities and cancelling: magvault encoder --help",
        "",
    ];
    ("Help · Encoder".into(), lines.iter().map(|s| Line::raw(s.to_string())).collect(), 80)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_line_of_the_help_touches_the_border() {
        let (_, lines, width) = help();
        for l in lines {
            assert!(l.width() < width as usize - 2, "{l}");
        }
    }

    #[test]
    fn a_long_path_keeps_its_end_and_a_finish_time_is_short() {
        let tail = crate::tui::widgets::cut_left;
        assert_eq!(tail("/srv/magvault/proxies/db/20261127_f695/", 20), "…s/db/20261127_f695/", "20 wide");
        assert_eq!(tail("short/", 20), "short/");
        let now = crate::time::now_secs();
        let (_, _, _, h, mi, _) = crate::time::local(now);
        assert_eq!(when_done(&crate::time::iso_utc(now)), format!("{h:02}:{mi:02}"));
        assert_eq!(when_done(&crate::time::iso_utc(now - 3 * 86_400)), crate::time::when(now - 3 * 86_400));
    }

    #[test]
    fn a_long_name_keeps_its_mag_number_and_the_status_is_never_cut() {
        let mut a = crate::tui::server::tests::admin();
        let long = "2011_05_01_A_Very_Long_Project_Name_Indeed_sony-ilce-7m3_Mag06";
        for j in &mut a.data.jobs {
            j.name = long.into();
        }
        a.screen = crate::tui::server::Screen::Encoder;
        for (w, h) in [(150, 42), (120, 36)] {
            let s = crate::tui::testing::render(w, h, "encoder-long-name", |f| crate::tui::server::view::draw(f, &a));
            let done = s.lines().find(|l| l.contains("A001") || l.contains("done")).unwrap_or_default().to_string();
            assert!(s.contains("· done "), "{w}x{h}: the status of a finished job\n{s}");
            assert!(s.contains("Mag 06"), "{w}x{h}: the mag number in the list and the details\n{s}{done}");
            let mag_line = s.lines().find(|l| l.contains("Mag      ")).unwrap();
            assert!(mag_line.contains("Mag 06"), "{w}x{h}: {mag_line}");
        }
    }
}
