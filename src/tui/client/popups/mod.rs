//! The client TUI's popups: their keys (popup_key) and their drawing (draw). A popup
//! takes the keys while it is open; Esc closes it (and logs what was cancelled).

mod confirm;
mod project;

use super::app::*;
use super::data::DriveRow;
use super::view::*;
use crate::cardinfo::{Gop, Res, FPS_LIST};
use crate::tui::widgets::{dim, popup_frame, sel, warn};
use crate::util::human;
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::Line;
use ratatui::Frame;

/// A popup's title, lines and width.
type Panel = (String, Vec<Line<'static>>, u16);

impl App {
    #[expect(clippy::too_many_lines, reason = "rework: wave 5, split it (rulebook §18)")]
    pub(in crate::tui::client) fn popup_key(&mut self, k: KeyEvent) -> Option<Action> {
        let popup = self.popup.take().expect("popup");
        match popup {
            Popup::Message(_) | Popup::Help(_) | Popup::Log => None, // any key closes
            Popup::Password { .. } => None,                          // handled in password_key
            Popup::Redump { args, text } => self.redump_key(args, text, k),
            Popup::Mixed { args, models } => self.mixed_key(args, models, k),
            Popup::ProjectForm(f) => self.project_form_key(f, k),
            Popup::JobCard { project, mut req, mut row, .. } => {
                let mut error = None;
                match k.code {
                    KeyCode::Esc => return None,
                    KeyCode::Up | KeyCode::BackTab => row = row.saturating_sub(1),
                    KeyCode::Down | KeyCode::Tab => row = (row + 1).min(2),
                    KeyCode::Left | KeyCode::Right => {
                        let fwd = k.code == KeyCode::Right;
                        match row {
                            0 => req.fps = cycle_some(&FPS_LIST, req.fps, fwd),
                            1 => req.res = cycle(&Res::ALL, req.res, fwd),
                            _ => req.gop = cycle(&Gop::ALL, req.gop, fwd),
                        }
                    }
                    KeyCode::Enter => {
                        let cur = self.snap.requirements.get(&project.id).copied().unwrap_or_default();
                        if req.fps.is_none() {
                            error = Some("a frame rate is required (24, 25, 30, 50 or 60)".to_string());
                        } else if req == cur {
                            error = Some("nothing changed".to_string());
                        } else {
                            self.jc_sending = true;
                            self.log(format!(
                                "job card        {} → {} (sent to the server)",
                                project.label(),
                                req.display()
                            ));
                            return Some(Action::JobCard { project: project.id.clone(), label: project.label(), req });
                        }
                    }
                    _ => {}
                }
                self.popup = Some(Popup::JobCard { project, req, row, error });
                None
            }
            Popup::DeleteTemp { id, label } => self.delete_temp_key(id, &label, k),
            Popup::Input { kind, mut text } => {
                match k.code {
                    KeyCode::Esc => {}
                    KeyCode::Enter => return self.input_done(kind, text.trim().to_string()),
                    KeyCode::Backspace => {
                        text.pop();
                        self.popup = Some(Popup::Input { kind, text });
                    }
                    KeyCode::Char(c) if !c.is_control() => {
                        text.push(c);
                        self.popup = Some(Popup::Input { kind, text });
                    }
                    _ => self.popup = Some(Popup::Input { kind, text }),
                }
                None
            }
            Popup::Picker { field, items, mut sel } => {
                match k.code {
                    KeyCode::Esc => {}
                    KeyCode::Up => {
                        sel = sel.saturating_sub(1);
                        self.popup = Some(Popup::Picker { field, items, sel });
                    }
                    KeyCode::Down => {
                        sel = (sel + 1).min(items.len().saturating_sub(1));
                        self.popup = Some(Popup::Picker { field, items, sel });
                    }
                    KeyCode::Enter if field == Field::Project => {
                        let list = self.projects();
                        match list.get(sel).cloned() {
                            Some(p) => {
                                self.project = Some(p);
                                self.project_sel = sel;
                            }
                            None => self.popup = Some(Popup::ProjectForm(ProjectForm::new())),
                        }
                    }
                    KeyCode::Char('e') if field == Field::Project => {
                        let p = self.projects().get(sel).cloned();
                        match p {
                            Some(p) => self.edit_project(Some(p)),
                            None => self.popup = Some(Popup::Picker { field, items, sel }),
                        }
                    }
                    KeyCode::Delete if field == Field::Project => {
                        let p = self.projects().get(sel).cloned();
                        match p {
                            Some(p) => self.delete_project(Some(p)),
                            None => self.popup = Some(Popup::Picker { field, items, sel }),
                        }
                    }
                    KeyCode::Enter => {
                        let v = items[sel].clone();
                        match field {
                            Field::Camera => self.set_camera(&v),
                            Field::Format => self.details.format = v,
                            Field::Gamma => self.details.gamma = v,
                            Field::Gamut => self.details.gamut = v,
                            _ => {}
                        }
                    }
                    _ => self.popup = Some(Popup::Picker { field, items, sel }),
                }
                None
            }
            Popup::Clean { label, mags } => match k.code {
                KeyCode::Esc => {
                    self.log(format!("clean cancelled {label}; nothing deleted"));
                    None
                }
                KeyCode::Enter => self.sudo_step(SudoOp::Clean { label }),
                _ => {
                    self.popup = Some(Popup::Clean { label, mags });
                    None
                }
            },
            Popup::Prepare(mut p) => {
                let rows = prepare_rows(&self.snap, &p.step);
                match k.code {
                    KeyCode::Esc => {
                        // Logged at both steps (hardware test 2026-12-02: Esc on the slave
                        // confirmation, after the master was written, left no log line).
                        let what = match (&p.step, p.confirm) {
                            (PrepStep::Master, true) => "prepare master cancelled at the confirmation; nothing written".to_string(),
                            (PrepStep::Master, false) => "prepare cancelled; nothing written".to_string(),
                            (PrepStep::Slave { label, .. }, true) => format!(
                                "prepare slave of {label} cancelled at the confirmation; master already prepared, slave not written"
                            ),
                            (PrepStep::Slave { label, .. }, false) => format!(
                                "slave step cancelled; master of {label} already prepared, set not usable until a slave is prepared"
                            ),
                        };
                        self.log(what.clone());
                        if p.confirm {
                            p.confirm = false;
                            self.popup = Some(Popup::Prepare(p));
                        }
                        return Some(Action::PrepareCancelled(what));
                    }
                    KeyCode::Up if !p.confirm => {
                        p.sel = p.sel.saturating_sub(1);
                        self.popup = Some(Popup::Prepare(p));
                        self.update_prepare_note();
                    }
                    KeyCode::Down if !p.confirm => {
                        p.sel = (p.sel + 1).min(rows.len().saturating_sub(1));
                        self.popup = Some(Popup::Prepare(p));
                        self.update_prepare_note();
                    }
                    KeyCode::Char('d') => {
                        self.show_tech = !self.show_tech;
                        self.popup = Some(Popup::Prepare(p));
                    }
                    KeyCode::Char('e') if p.confirm && p.step == PrepStep::Master => {
                        let text = p.label.clone();
                        self.popup = Some(Popup::Prepare(p));
                        // Label editing returns to this popup (see input_done).
                        self.prepare_stash = self.popup.take();
                        self.popup = Some(Popup::Input { kind: InputKind::SetLabel, text });
                    }
                    KeyCode::Enter => {
                        let disk = rows.get(p.sel).and_then(|&i| match &self.snap.drives[i] {
                            DriveRow::Disk(c) => c.disk.clone().ok(),
                            DriveRow::Folder(_) => None,
                        });
                        self.popup = Some(Popup::Prepare(p.clone()));
                        self.update_prepare_note();
                        let note = match &self.popup {
                            Some(Popup::Prepare(q)) => q.note.clone(),
                            _ => None,
                        };
                        let Some(disk) = disk else {
                            return None; // nothing to pick, or a refused drive (note shows why)
                        };
                        let refused = note.as_deref().is_some_and(|n| n.starts_with("Refused"));
                        if refused {
                            return None;
                        }
                        if !p.confirm {
                            if let Some(Popup::Prepare(q)) = &mut self.popup {
                                q.confirm = true;
                            }
                            return None;
                        }
                        // Confirmed: the sudo password next (in the TUI), then the step runs.
                        let op = match &p.step {
                            PrepStep::Master => SudoOp::PrepareMaster { disk, label: p.label.clone() },
                            PrepStep::Slave { label, .. } => SudoOp::PrepareSlave { disk, label: label.clone() },
                        };
                        return self.sudo_step(op);
                    }
                    _ => self.popup = Some(Popup::Prepare(p)),
                }
                None
            }
        }
    }
}

#[expect(clippy::too_many_lines, reason = "rework: wave 5, split it (rulebook §18)")]
pub(in crate::tui::client) fn draw(f: &mut Frame, area: Rect, app: &App, p: &Popup) {
    let tech = app.show_tech;
    let (title, lines, w): (String, Vec<Line>, u16) = match p {
        Popup::Help(screen) => {
            let (t, h) = help_lines(*screen);
            let mut l: Vec<Line> = vec![Line::raw("")];
            l.extend(h.into_iter().map(Line::raw));
            l.push(Line::raw(""));
            l.push(Line::styled("  any key closes", dim()));
            (t, l, 96)
        }
        Popup::Log => {
            let mut l: Vec<Line> = vec![Line::raw("")];
            if app.log.is_empty() {
                l.push(Line::styled("  nothing logged yet", dim()));
            }
            l.extend(app.log.iter().rev().take(24).rev().map(|s| Line::raw(format!("  {}", scrub(s, tech)))));
            l.push(Line::raw(""));
            l.push(Line::styled("  any key closes", dim()));
            ("Ingest log".into(), l, 110)
        }
        Popup::ProjectForm(fm) => project::form_panel(fm),
        Popup::JobCard { project, req, row, error } => {
            let v = |o: Option<String>, none: &str| o.unwrap_or_else(|| none.into());
            let rows = [
                ("Frame rate", v(req.fps.map(|f| format!("◀ {f} fps ▶")), "◀ required ▶")),
                ("Resolution", v(req.res.map(|r| format!("◀ {} ▶", r.as_str())), "◀ any ▶")),
                ("GOP", v(req.gop.map(|g| format!("◀ {} ▶", g.as_str())), "◀ any ▶")),
            ];
            let mut l = vec![
                Line::raw(""),
                Line::raw(format!("  Job card of {} (producer key)", project.label())),
                Line::raw(""),
            ];
            for (i, (label, val)) in rows.iter().enumerate() {
                l.push(Line::raw(format!("  {}{label:<11} {val}", sel(i == *row))));
            }
            l.push(Line::raw(""));
            if let Some(e) = error {
                l.push(Line::styled(format!("  {e}"), warn()));
                l.push(Line::raw(""));
            }
            l.push(Line::styled("  Later ingests are checked against it; mags already in are not rewritten.", dim()));
            l.push(Line::styled("  ↑↓ row · ←→ change · Enter send to the server · Esc cancel", dim()));
            ("Change the Job card".into(), l, 84)
        }
        Popup::DeleteTemp { label, .. } => project::delete_panel(label),
        Popup::Redump { text, .. } => confirm::redump_panel(text),
        Popup::Mixed { models, args } => confirm::mixed_panel(models, args),
        Popup::Message(m) => {
            let mut l: Vec<Line> = vec![Line::raw("")];
            l.extend(m.iter().map(|s| Line::raw(format!("  {}", scrub(s, tech)))));
            l.push(Line::raw(""));
            l.push(Line::styled("  any key closes", dim()));
            ("Magvault".into(), l, 84)
        }
        Popup::Password { op, text } => {
            let what = match op {
                SudoOp::PrepareMaster { label, .. } => format!("Prepare the master of {label}"),
                SudoOp::PrepareSlave { label, .. } => format!("Prepare the slave of {label}"),
                SudoOp::Clean { label } => format!("Clean {label}"),
            };
            let l = vec![
                Line::raw(""),
                Line::raw(format!("  {what} needs your sudo password.")),
                Line::raw(""),
                Line::raw(format!("  Password  {}▏", "•".repeat(text.chars().count()))),
                Line::raw(""),
                Line::styled("  Enter run · Esc or Ctrl-C cancel (nothing is written)", dim()),
                Line::styled("  The password goes to sudo only; it is never logged.", dim()),
            ];
            ("sudo".into(), l, 70)
        }
        Popup::Input { kind, text } => {
            let what = match kind {
                InputKind::ManualPath => "Card path (a mounted card or a folder)",
                InputKind::ShootDate => "Shoot day (DD/MM/YYYY or YYYY-MM-DD)",
                InputKind::Notes => "Mag notes (optional)",
                InputKind::SetLabel => "Set label (A-Z, 0-9, '-', up to 12)",
                InputKind::Model => "Camera model as you name it (empty = keep what the card says)",
            };
            let l = vec![
                Line::raw(""),
                Line::raw(format!("  {what}")),
                Line::raw(""),
                Line::raw(format!("  > {text}▏")),
                Line::raw(""),
                Line::styled("  Enter accept · Esc cancel", dim()),
            ];
            ("Input".into(), l, 80)
        }
        Popup::Picker { field, items, sel: s } => {
            let name = match field {
                Field::Project => "Project",
                Field::Camera => "Camera profile",
                Field::Format => "File format",
                Field::Gamma => "Gamma",
                Field::Gamut => "Gamut",
                _ => "",
            };
            let mut l = vec![Line::raw("")];
            for (i, it) in items.iter().enumerate() {
                l.push(Line::raw(format!("  {}{it}", sel(i == *s))));
            }
            l.push(Line::raw(""));
            l.push(Line::styled(
                if *field == Field::Project {
                    "  open projects only · (T) temp · Enter pick · e edit · Del delete · Esc cancel"
                } else {
                    "  values from existing profiles only · Enter pick · Esc cancel"
                },
                dim(),
            ));
            (name.into(), l, 70)
        }
        Popup::Clean { label, mags } => {
            let l = vec![
                Line::raw(""),
                Line::raw(format!("  All mags on {label} are on the server. Wipe master and slave?")),
                Line::raw(""),
                Line::raw(format!("  Deletes the {mags} mag folder(s) on both drives.")),
                Line::raw("  Keeps the set: magvault-backup.txt, set id, size limit, and"),
                Line::raw("  the master / slave roles. No re-prepare."),
                Line::raw("  After clean the set is empty, still valid, ready for new mags."),
                Line::raw("  This action is logged."),
                Line::raw(""),
                Line::raw("  [ Enter  Wipe master and slave ]   then the sudo password"),
                Line::raw(""),
                Line::styled("  Esc  Cancel · nothing is deleted until sudo is accepted", dim()),
            ];
            (format!("Clean field backup set · {label}"), l, 78)
        }
        Popup::Prepare(ps) => {
            let rows = app.prepare_rows();
            let (title, intro) = match &ps.step {
                PrepStep::Master => (
                    "Prepare USB drive · step 1 of 2 · master".to_string(),
                    "Mount the smaller drive first and prepare it as master.".to_string(),
                ),
                PrepStep::Slave { label, set_size, .. } => (
                    format!("Prepare USB drive · step 2 of 2 · slave of {label}"),
                    format!("The slave must be the same size or larger than the master ({}).", human(*set_size)),
                ),
            };
            let mut l = vec![
                Line::raw(""),
                Line::styled(format!("  {intro}"), warn()),
                Line::raw(""),
                Line::raw("  Connected drives"),
            ];
            if rows.is_empty() {
                l.push(Line::styled("    no USB drive found (camera cards are never prepared)", dim()));
            }
            for (pos, &i) in rows.iter().enumerate() {
                l.push(Line::raw(format!("  {}{}", sel(pos == ps.sel), drive_text(&app.snap.drives[i], tech))));
            }
            l.push(Line::raw(""));
            let cur = rows.get(ps.sel).map(|&i| &app.snap.drives[i]);
            let disk = cur.and_then(|d| match d {
                DriveRow::Disk(c) => c.disk.as_ref().ok(),
                _ => None,
            });
            if let Some(n) = &ps.note {
                let path = match cur {
                    Some(DriveRow::Disk(c)) => c.path.clone(),
                    _ => String::new(),
                };
                let n = scrub(&refusal(&path, n, tech), tech);
                let st = if n.starts_with("Will use") { Style::default() } else { warn() };
                l.push(Line::styled(format!("  {n}"), st));
            }
            match (&ps.step, disk, ps.confirm) {
                (PrepStep::Master, Some(d), true) => {
                    l.push(Line::raw(format!("  Master   {}", disk_name(d, tech))));
                    l.push(Line::raw(format!(
                        "  Set size {}   label {}  (e edit)",
                        human(d.size / 4096 * 4096),
                        ps.label
                    )));
                    l.push(Line::styled(
                        format!("  ALL DATA ON THIS DRIVE ({}) WILL BE DESTROYED.", disk_name(d, tech)),
                        warn(),
                    ));
                    l.push(Line::raw("  [ Enter  Confirm size ]  then the sudo password;"));
                    l.push(Line::raw("  then: format ext4, write magvault-backup.txt (master)."));
                }
                (PrepStep::Slave { .. }, Some(d), true) => {
                    l.push(Line::raw(format!("  Slave    {}", disk_name(d, tech))));
                    l.push(Line::styled(
                        format!("  ALL DATA ON THIS DRIVE ({}) WILL BE DESTROYED.", disk_name(d, tech)),
                        warn(),
                    ));
                    l.push(Line::raw("  [ Enter  Confirm ]  then the sudo password;"));
                    l.push(Line::raw("  then: limit to the set size, write magvault-backup.txt (slave)."));
                }
                (PrepStep::Master, _, _) => {
                    l.push(Line::raw("  Enter  pick as master"));
                    l.push(Line::raw("  Pick the master first. Its size becomes the set size."));
                }
                (PrepStep::Slave { .. }, _, _) => {
                    l.push(Line::raw("  Enter  pick as slave · a smaller drive is refused"))
                }
            }
            l.push(Line::raw("  Nothing is written until the sudo password is accepted."));
            if !tech {
                l.push(Line::styled("  d shows device names", dim()));
            }
            l.push(Line::raw(""));
            l.push(Line::styled("  Esc  Cancel · nothing is written until sudo is accepted", dim()));
            (title, l, 96)
        }
    };
    popup_frame(f, area, &title, lines, w);
}

/// Next / previous value of a fixed list with no "none" (FPS is required).
fn cycle_some<T: Copy + PartialEq>(list: &[T], cur: Option<T>, fwd: bool) -> Option<T> {
    match cur.and_then(|c| list.iter().position(|x| *x == c)) {
        None => Some(if fwd { list[0] } else { list[list.len() - 1] }),
        Some(i) => Some(list[if fwd { (i + 1) % list.len() } else { (i + list.len() - 1) % list.len() }]),
    }
}

/// Next / previous value of a fixed list, with "none" before the first.
fn cycle<T: Copy + PartialEq>(list: &[T], cur: Option<T>, fwd: bool) -> Option<T> {
    let pos = cur.and_then(|c| list.iter().position(|x| *x == c));
    let n = list.len() + 1; // slot 0 = none
    let i = pos.map(|p| p + 1).unwrap_or(0);
    let j = if fwd { (i + 1) % n } else { (i + n - 1) % n };
    if j == 0 {
        None
    } else {
        Some(list[j - 1])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cardinfo::Requirements;
    use crate::client::temps::{Known, Lock};
    use crate::fieldset::{MagState, SetStatus};
    use crate::ingest::Kind;
    use crate::tui::client::data::ServerState;
    use crate::tui::client::tests::*;

    use std::path::PathBuf;

    #[test]
    fn prepare_popup_opens_and_esc_returns_to_ingest() {
        let mut app = in_ingest_with_card();
        to_targets_row(&mut app, 2); // first not-valid drive (NEW_64)
        press(&mut app, &[ch('o')]);
        let s = screen(&app, 150, 42, "prepare-master");
        for want in [
            "Prepare USB drive · step 1 of 2 · master",
            "Mount the smaller drive first and prepare it as master.",
            "ST500LM021 · 64.0 GB · NEW_64",
            "ST500LM021 · 128.0 GB · NEW_128",
            "this drive has an existing ZFS signature",
            "Esc  Cancel · nothing is written until sudo is accepted",
        ] {
            assert!(s.contains(want), "prepare popup misses {want:?}\n{s}");
        }
        assert!(!s.contains("/dev/sd"), "device nodes only with d\n{s}");
        press(&mut app, &[ch('d')]);
        let t = screen(&app, 150, 42, "prepare-master-details");
        assert!(t.contains("ST500LM021 · 64.0 GB · NEW_64 · /dev/sdb · /media/op/NEW_64"), "{t}");
        press(&mut app, &[ch('d')]);
        // Esc closes the popup and stays on Ingest; the runtime only logs it.
        let acts = press(&mut app, &[key(KeyCode::Esc)]);
        assert!(
            matches!(acts.as_slice(), [Action::PrepareCancelled(w)] if w == "prepare cancelled; nothing written"),
            "{acts:?}"
        );
        assert!(app.popup.is_none());
        assert_eq!(app.screen, Screen::Ingest);

        // Enter picks and shows the confirmation; Esc goes back to the list; Enter twice confirms.
        press(&mut app, &[ch('o'), key(KeyCode::Enter)]);
        let s = screen(&app, 120, 36, "prepare-master-confirm");
        assert!(s.contains("ALL DATA ON THIS DRIVE (ST500LM021 · 64.0 GB · NEW_64) WILL BE DESTROYED."), "{s}");
        assert!(s.contains("label FIELD-A"), "{s}");
        press(&mut app, &[key(KeyCode::Esc)]);
        assert!(matches!(&app.popup, Some(Popup::Prepare(p)) if !p.confirm));
        // Confirm → the sudo password, in the TUI; Esc cancels (reported), Enter runs.
        assert!(press(&mut app, &[key(KeyCode::Enter), key(KeyCode::Enter)]).is_empty());
        assert!(matches!(&app.popup, Some(Popup::Password { .. })));
        for c in "s3cret".chars() {
            press(&mut app, &[ch(c)]);
        }
        let s = screen(&app, 150, 42, "sudo-prompt");
        assert!(s.contains("Prepare the master of FIELD-A needs your sudo password."), "{s}");
        assert!(s.contains("Password  ••••••"), "{s}");
        assert!(!s.contains("s3cret"), "the password is never shown");
        let acts = press(&mut app, &[key(KeyCode::Esc)]);
        assert!(matches!(acts.as_slice(), [Action::SudoCancelled(w)] if w == "Prepare master of FIELD-A"), "{acts:?}");
        assert!(app.popup.is_none());
        press(&mut app, &[ch('o'), key(KeyCode::Enter), key(KeyCode::Enter)]);
        for c in "s3cret".chars() {
            press(&mut app, &[ch(c)]);
        }
        let acts = press(&mut app, &[key(KeyCode::Enter)]);
        let [Action::PrepareMaster { disk, label, password: Some(pw) }] = acts.as_slice() else { panic!("{acts:?}") };
        assert_eq!((disk.path.as_str(), label.as_str(), pw.0.as_str()), ("/dev/sdb", "FIELD-A", "s3cret"));
        assert_eq!(format!("{pw:?}"), "Secret(***)", "Debug never prints the password");
    }

    #[test]
    fn prepare_refuses_signature_disk_and_smaller_slave() {
        let mut app = in_ingest_with_card();
        app.needs_sudo = false; // as root: no password prompt
        to_targets_row(&mut app, 0);
        press(&mut app, &[ch('o'), key(KeyCode::Down), key(KeyCode::Down), key(KeyCode::Down)]);
        let s = screen(&app, 150, 42, "prepare-zfs");
        assert!(s.contains("has an existing ZFS signature; wipe it first (wipefs), then Prepare"), "{s}");
        assert!(
            press(&mut app, &[key(KeyCode::Enter), key(KeyCode::Enter)]).is_empty(),
            "a refused disk is never prepared"
        );

        // The runtime prepared the master on /dev/sdb (64 GB): the popup moves to the slave step.
        let mut s = snapshot();
        let mut m = set("FIELD-A", None);
        m.set_size = 64 * GB;
        m.master = Some(PathBuf::from("/media/op/NEW_64"));
        m.slave = None;
        m.status = SetStatus::Incomplete("slave not mounted".into());
        s.sets = vec![m];
        app.set_snapshot(s);
        app.master_prepared("FIELD-A");
        let shown = screen(&app, 150, 42, "prepare-slave");
        assert!(shown.contains("step 2 of 2 · slave of FIELD-A"), "{shown}");
        assert_eq!(app.prepare_rows(), vec![1, 2, 3], "the master (/dev/sdb) is not offered as its own slave");
        assert!(shown.contains("▶ ST500LM021 · 128.0 GB · NEW_128"), "{shown}");
        // Rows: NEW_128, NEW_32, ZFS disk. The larger one: "Will use …".
        let p = |app: &App| match &app.popup {
            Some(Popup::Prepare(p)) => p.note.clone().unwrap_or_default(),
            _ => String::new(),
        };
        assert_eq!(p(&app), "Will use 64.0 GB to match master. Rest unused.");
        // Esc on the slave confirmation (the master is already written): back to the list, and
        // logged (hardware test 2026-12-02: nothing was logged).
        let acts = press(&mut app, &[key(KeyCode::Enter), key(KeyCode::Esc)]);
        assert!(
            matches!(acts.as_slice(), [Action::PrepareCancelled(w)] if w == "prepare slave of FIELD-A cancelled at the confirmation; master already prepared, slave not written"),
            "{acts:?}"
        );
        assert!(matches!(&app.popup, Some(Popup::Prepare(p)) if !p.confirm));
        assert!(app.log.iter().any(|l| l.contains("slave not written")));
        press(&mut app, &[key(KeyCode::Down)]);
        assert!(
            p(&app).starts_with("Refused: the slave (32.0 GB) is smaller than the master (64.0 GB)"),
            "{}",
            p(&app)
        );
        assert!(press(&mut app, &[key(KeyCode::Enter), key(KeyCode::Enter)]).is_empty(), "a smaller slave is refused");
        press(&mut app, &[key(KeyCode::Up)]);
        let acts = press(&mut app, &[key(KeyCode::Enter), key(KeyCode::Enter)]);
        assert!(
            matches!(acts.as_slice(), [Action::PrepareSlave { disk, label, password: None }] if disk.path == "/dev/sdc" && label == "FIELD-A"),
            "{acts:?}"
        );
    }

    #[test]
    fn clean_not_offered_while_pending_offered_when_synced() {
        let mut s = snapshot();
        s.sets = vec![set("TESTSET1", Some(MagState::Pending))];
        let mut app = App::new(s, Vec::new());
        app.needs_sudo = false;
        press(&mut app, &[ch('i')]);
        let shown = screen(&app, 150, 42, "clean-pending");
        assert!(
            shown.contains("USB set         TESTSET1  master + slave 320.0 GB · valid · 1 pending sync"),
            "{shown}"
        );
        assert!(!shown.contains("c Clean ]"), "{shown}");
        to_targets_row(&mut app, 2);
        // The refusal is shown and handed to the runtime for the log (Wave 1 retest).
        let acts = press(&mut app, &[ch('c')]);
        assert!(
            matches!(acts.as_slice(), [Action::Refused(l)] if l == "Clean of TESTSET1 refused: 1 mag(s) on TESTSET1 are pending server sync; Clean is only offered when every mag is synced"),
            "{acts:?}"
        );
        assert!(
            matches!(&app.popup, Some(Popup::Message(m)) if m[0].contains("pending server sync; Clean is only offered when every mag is synced"))
        );
        press(&mut app, &[key(KeyCode::Esc)]);
        // Prepare is blocked on the set too.
        let acts = press(&mut app, &[ch('o')]);
        assert!(
            matches!(acts.as_slice(), [Action::Refused(l)] if l.starts_with("Prepare of TESTSET1 refused: TESTSET1 holds 1 mag(s) pending server sync")),
            "{acts:?}"
        );
        assert!(
            matches!(&app.popup, Some(Popup::Message(m)) if m[0].contains("Prepare is blocked until every mag is synced"))
        );
        press(&mut app, &[key(KeyCode::Esc)]);

        // After sync: Clean is offered, opens the popup, Esc cancels, Enter asks the runtime.
        let mut s = snapshot();
        s.sets = vec![set("TESTSET1", Some(MagState::Synced))];
        app.set_snapshot(s);
        let shown = screen(&app, 150, 42, "clean-synced");
        assert!(shown.contains("valid · 1 synced  ·  [ c Clean ]"), "{shown}");
        press(&mut app, &[ch('c')]);
        let shown = screen(&app, 150, 42, "clean-popup");
        assert!(shown.contains("All mags on TESTSET1 are on the server. Wipe master and slave?"), "{shown}");
        assert!(shown.contains("Keeps the set: magvault-backup.txt, set id, size limit, and"), "{shown}");
        assert!(press(&mut app, &[key(KeyCode::Esc)]).is_empty());
        assert!(app.popup.is_none());
        assert_eq!(app.screen, Screen::Ingest);
        let acts = press(&mut app, &[ch('c'), key(KeyCode::Enter)]);
        assert!(
            matches!(acts.as_slice(), [Action::Clean { label, password: None }] if label == "TESTSET1"),
            "{acts:?}"
        );
    }

    #[test]
    fn details_pickers_offer_profile_values_only_and_new_project() {
        let mut app = in_ingest_with_card();
        while app.pane != Pane::Details {
            press(&mut app, &[key(KeyCode::Tab)]);
        }
        press(&mut app, &[key(KeyCode::Down), key(KeyCode::Enter)]); // Format
        assert!(
            matches!(&app.popup, Some(Popup::Picker { items, .. }) if items == &vec!["XAVC S".to_string(), "ProRes RAW".to_string()])
        );
        press(&mut app, &[key(KeyCode::Down), key(KeyCode::Enter)]);
        assert_eq!(app.details.format, "ProRes RAW");
        // Shoot day typed: passed as --shoot-date.
        press(&mut app, &[key(KeyCode::Down), key(KeyCode::Down), key(KeyCode::Down), key(KeyCode::Enter)]);
        for _ in 0..10 {
            press(&mut app, &[key(KeyCode::Backspace)]);
        }
        for c in "2026-11-20".chars() {
            press(&mut app, &[ch(c)]);
        }
        press(&mut app, &[key(KeyCode::Enter)]);
        assert_eq!(app.details.shoot_date, "2026-11-20");
        // n: the temp project screen; name and frame rate required.
        press(&mut app, &[ch('n')]);
        for c in "Night".chars() {
            press(&mut app, &[ch(c)]);
        }
        assert!(press(&mut app, &[key(KeyCode::Enter)]).is_empty(), "no frame rate: not saved");
        assert!(
            matches!(&app.popup, Some(Popup::ProjectForm(f)) if f.error.as_deref().is_some_and(|e| e.contains("frame rate")))
        );
        let acts = press(&mut app, &[key(KeyCode::Down), key(KeyCode::Right), key(KeyCode::Enter)]);
        let [Action::SaveTemp { id: None, name, req, notes }] = acts.as_slice() else { panic!("{acts:?}") };
        assert_eq!((name.as_str(), req.render().as_str(), notes.as_str()), ("Night", "fps=24", ""));
        app.temp_saved(Ok(saved("Night", *req, "")), false);
        let acts = press(&mut app, &[ch('p')]);
        let [Action::Pull(a)] = acts.as_slice() else { panic!("{acts:?}") };
        assert_eq!(
            (a.base.project.as_deref(), a.base.project_id.as_deref()),
            (None, Some(TEMP_ID)),
            "every project has a UUID"
        );
        assert!(a.base.requirements.is_none());
        assert_eq!(a.base.shoot_date.as_deref(), Some("2026-11-20"));
        assert_eq!(a.base.format.as_deref(), Some("ProRes RAW"));
    }

    #[test]
    fn job_card_read_only_unless_producer() {
        let mut s = snapshot();
        let real_id = "cce28b9f-0000-4000-8000-000000000001";
        s.requirements
            .insert(real_id.into(), Requirements { fps: Some(25), res: Some(crate::cardinfo::Res::Hd), gop: None });
        s.projects.push(Known { id: TEMP_ID.into(), name: "Night".into(), kind: Kind::Temp, lock: Lock::Free });
        s.producer = Some(false);
        let mut app = App::new(s, Vec::new());
        assert!(screen(&app, 120, 36, "dashboard-jobcard").contains("[j] Job card"));
        assert_eq!(press(&mut app, &[ch('j')]).len(), 1, "j opens the Job card (and refreshes)");
        assert_eq!(app.screen, Screen::JobCard);
        let sc = screen(&app, 120, 36, "jobcard");
        for want in [
            "▶ CardTestFix",
            "Night (T)",
            "Frame rate   25 fps",
            "Resolution   HD",
            "GOP          any",
            "This key: read-only",
        ] {
            assert!(sc.contains(want), "job card misses {want:?}\n{sc}");
        }
        // A normal key: read-only; the attempt is logged (nothing is sent).
        let acts = press(&mut app, &[ch('e')]);
        assert!(matches!(&app.popup, Some(Popup::Message(m)) if m[0].starts_with("Only a producer key")));
        assert!(
            matches!(acts.as_slice(), [Action::JobCardRefused { label, why }] if label == "CardTestFix" && why.starts_with("this key is not a producer key")),
            "{acts:?}"
        );
        assert_eq!(
            crate::tui::client::jobcard_log_line(
                "CardTestFix",
                Err("this key is not a producer key; the Job card is read-only for it")
            ),
            "Job card of CardTestFix not changed: this key is not a producer key; the Job card is read-only for it"
        );
        assert_eq!(
            crate::tui::client::jobcard_log_line("Field", Ok("Field now requires 25 fps · HD")),
            "Job card of Field: Field now requires 25 fps · HD"
        );
        press(&mut app, &[key(KeyCode::Esc)]);
        // A local temp is changed in Ingest, producer or not (not a refusal: nothing logged).
        app.snap.producer = Some(true);
        assert!(press(&mut app, &[key(KeyCode::Down), ch('e')]).is_empty());
        assert!(matches!(&app.popup, Some(Popup::Message(m)) if m[0].contains("local temp project")));
        assert!(screen(&app, 120, 36, "jobcard-temp").contains("No requirements set"));
        press(&mut app, &[key(KeyCode::Esc), key(KeyCode::Up)]);
        // A producer key: frame rate 25 → 30, nothing changed is refused, Enter sends.
        press(&mut app, &[ch('e')]);
        assert!(matches!(&app.popup, Some(Popup::JobCard { .. })));
        assert!(press(&mut app, &[key(KeyCode::Enter)]).is_empty());
        assert!(matches!(&app.popup, Some(Popup::JobCard { error: Some(e), .. }) if e == "nothing changed"));
        press(&mut app, &[key(KeyCode::Right)]);
        assert!(screen(&app, 120, 36, "jobcard-form").contains("Frame rate  ◀ 30 fps ▶"));
        let acts = press(&mut app, &[key(KeyCode::Enter)]);
        assert!(
            matches!(acts.as_slice(), [Action::JobCard { project, req, .. }] if project == real_id && req.render() == "fps=30 res=HD"),
            "{acts:?}"
        );
        assert!(app.jc_sending);
        press(&mut app, &[ch('e')]);
        assert!(matches!(&app.popup, Some(Popup::Message(m)) if m[0].contains("on its way")));
        app.jobcard_done(Err("refused by serve: CardTestFix is closed".into()));
        assert!(
            !app.jc_sending && matches!(&app.popup, Some(Popup::Message(m)) if m[1].contains("CardTestFix is closed"))
        );
        // Offline: only online.
        app.popup = None;
        app.snap.server = ServerState::Offline("magvaultclient@courage".into(), "no route".into());
        press(&mut app, &[ch('e')]);
        assert!(matches!(&app.popup, Some(Popup::Message(m)) if m[0].contains("not reachable")));
        press(&mut app, &[key(KeyCode::Esc), key(KeyCode::Esc)]);
        assert_eq!(app.screen, Screen::Dashboard);
    }
}
