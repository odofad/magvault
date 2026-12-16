//! Drawing the Encoder screen: the queue (active, waiting, failed, finished) and the
//! selected job with the encoder's backend.

use super::*;

pub(super) fn encoder_screen(f: &mut Frame, area: Rect, app: &App) {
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
        let head = format!(" {mark}{:<6} {}  {}  {}", j.kind, j.folder, j.project, j.profile);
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
    if let Some(j) = app.selected_job() {
        d.push(Line::styled(
            format!("  {} job {}", j.kind, crate::encoder::short(&j.id)),
            Style::default().add_modifier(Modifier::BOLD),
        ));
        // One line each, cut with … rather than wrapped mid-UUID (serval retest 5a74744).
        let w = right.width.saturating_sub(13) as usize;
        d.push(Line::raw(format!("  Mag      {}", crate::tui::widgets::cut(&j.folder, w))));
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
    }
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

#[cfg(test)]
mod tests {
    use super::*;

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
}
