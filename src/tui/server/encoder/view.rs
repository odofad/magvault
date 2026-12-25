//! Drawing the Encoder screen: the queue (active, waiting, failed, finished) and the
//! selected job with the encoder's backend; and the new-job popup.

use super::super::view::Panel;
use super::super::view::{footer, header};
use super::super::*;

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
            l.push(Line::styled(format!(" {g}"), Style::default().add_modifier(Modifier::BOLD)));
            last = g;
        }
        if i == app.jsel {
            sel_line = l.len();
        }
        let mark = if i == app.jsel { "▶ " } else { "  " };
        // The line fits the pane, so the status at its end is never cut: the name gives way
        // (its `MagNN` end kept), and the project is left out (the name has it; the details
        // pane shows it).
        let name_w = (left.width as usize).saturating_sub(2 + 10 + 2 + j.profile.chars().count() + 26).max(12);
        let head = format!(" {mark}{:<6} {}  {}", j.kind, crate::util::cut_name(&j.name, name_w), j.profile);
        match j.status {
            JobStatus::Running => {
                l.push(Line::raw(head));
                l.push(Line::raw(format!(
                    "     {} {:>3}%  {}/{} clip(s){}",
                    bar(j.progress, 40),
                    j.progress,
                    j.clips_done,
                    j.clips_total,
                    if j.cancel_requested { " · cancelling" } else { "" }
                )));
            }
            JobStatus::Queued => {
                l.push(Line::raw(format!("{head}  · prio {:+} · {} clip(s)", j.priority, j.clips_total)))
            }
            JobStatus::Failed => {
                l.push(Line::styled(format!("{head}  ✖"), warn()));
                l.push(Line::styled(format!("     {}", j.error.chars().take(100).collect::<String>()), warn()));
            }
            st => l.push(Line::styled(format!("{head}  · {st} {}", when_done(&j.finished_at)), dim())),
        }
    }
    if app.data.jobs.is_empty() {
        l.push(Line::styled(
            "  No encoder jobs. A mag assigned to a real project queues its 320p job; n starts an ad-hoc job.",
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
    d.push(Line::styled("  Encoder", Style::default().add_modifier(Modifier::BOLD)));
    // Cut like the job lines above (serval close-out a6e31e8, finding 6).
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
    d.push(Line::styled(
        format!("  {} job {}", j.kind, crate::encoder::short(&j.id)),
        Style::default().add_modifier(Modifier::BOLD),
    ));
    d.push(Line::raw(format!("  Mag      {}", crate::util::cut_name(&j.name, w))));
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

/// When a job finished, local time: `16:31` today, else `12/12 16:31`.
fn when_done(iso: &str) -> String {
    let Some(secs) = crate::time::parse_iso(iso) else { return iso.to_string() };
    let (_, m, d, h, mi, _) = crate::time::local(secs);
    let today = crate::time::local_date(crate::time::now_secs());
    if crate::time::local_date(secs) == today {
        format!("{h:02}:{mi:02}")
    } else {
        format!("{d:02}/{m:02} {h:02}:{mi:02}")
    }
}

/// The ad-hoc job's three steps: the mag, the files, the profile.
pub(in crate::tui::server) fn new_job_panel(app: &App, nj: &NewJob) -> Panel {
    let mut l = vec![Line::raw("")];
    let (title, rows): (&str, Vec<String>) = match nj.step {
        0 => (
            "New job · 1 of 3 · mag",
            app.data
                .mags
                .iter()
                .enumerate()
                .map(|(i, m)| format!("{}{}  {}  · {} clip(s)", sel(i == nj.msel), m.name, m.project, m.clips))
                .collect(),
        ),
        1 => {
            let mut v = vec![format!(
                "{}[{}] whole mag ({} clip(s))",
                sel(nj.csel == 0),
                if nj.whole { "x" } else { " " },
                nj.clips.len()
            )];
            v.extend(nj.clips.iter().zip(&nj.picked).enumerate().map(|(i, (c, p))| {
                format!("{}[{}] {c}", sel(nj.csel == i + 1), if nj.whole || *p { "x" } else { " " })
            }));
            ("New job · 2 of 3 · files", v)
        }
        _ => (
            "New job · 3 of 3 · profile",
            app.data
                .profiles
                .iter()
                .enumerate()
                .map(|(i, p)| format!("{}{}  ({})  {}", sel(i == nj.psel), p.0, p.1, p.2))
                .collect(),
        ),
    };
    let cur = match nj.step {
        0 => nj.msel,
        1 => nj.csel,
        _ => nj.psel,
    };
    let skip = cur.saturating_sub(14);
    l.extend(rows.into_iter().skip(skip).take(16).map(|r| Line::raw(format!("  {r}"))));
    l.push(Line::raw(""));
    if nj.step == 0 {
        // Said, so a missing mag is not a puzzle: a temp project's mags wait for the producer.
        l.push(Line::styled(
            "  Online mags with clips, of real projects: a temp project's mags wait for approval.",
            dim(),
        ));
    }
    l.push(Line::styled(
        match nj.step {
            0 => "  ↑↓ pick a mag · Enter next · Esc cancel",
            1 => "  ↑↓ move · Space toggle · a all · x none · Enter next · Esc back",
            _ => "  ↑↓ pick a profile · Enter confirm · Esc back · output: custom_encode/<mag>/<profile>/",
        },
        dim(),
    ));
    (title.to_string(), l, 110)
}

/// The Encoder with its header, keys line and footer.
pub(in crate::tui::server) fn screen(f: &mut Frame, [head, body, keys, foot]: [Rect; 4], app: &App) {
    header(f, head, "Encoder", app);
    encoder_screen(f, body, app);
    f.render_widget(
        Paragraph::new(Line::styled(
            " ↑↓ job · n new job · p pause · R retry · c cancel · u re-queue · U all 320p · +/- priority · e profiles · r · Esc",
            dim(),
        )),
        keys,
    );
    footer(f, foot, app, "");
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
        "  p   pause / resume the queue (a running clip finishes first)",
        "  R   retry a failed or cancelled job (asks first; clips already done",
        "      are kept) · r refresh",
        "  c   cancel a waiting or running job",
        "  u   re-queue a finished job: every clip is encoded again",
        "  U   every mag's 320p proxies again, after every other job (asks first)",
        "  +/- priority of a waiting or running job (-9 … 9)",
        "  n   new ad-hoc job: mag → whole or files → profile; the output goes",
        "      to custom_encode/<mag>/<profile>/ and is not a proxy",
        "  e   Profile Editor (the encoder profiles) · d details · Esc dashboard",
        "      (the queue refreshes every 2 s)",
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
        assert_eq!(when_done(&crate::time::iso_utc(now - 3 * 86_400)).len(), "12/12 16:31".len());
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
            assert!(s.contains("Mag06"), "{w}x{h}: the mag number in the list and the details\n{s}{done}");
            let mag_line = s.lines().find(|l| l.contains("Mag      ")).unwrap();
            assert!(mag_line.contains("Mag06"), "{w}x{h}: {mag_line}");
        }
    }
}
