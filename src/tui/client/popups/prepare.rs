//! Prepare a field backup set in two steps: pick and confirm the master (its size is the
//! set size), then a slave of the same size or larger. Each step asks for your password
//! before it writes; Esc is logged at both steps.

use super::*;
use crate::fieldset;
use crate::fieldset::Disk;
use crate::tui::nav;
use crate::tui::widgets::{bold, dim, key_words, needs_look};

impl App {
    pub(super) fn prepare_key(&mut self, mut p: PrepareState, k: KeyEvent) -> Option<Action> {
        let rows = prepare_rows(&self.snap, &p.step);
        match k.code {
            KeyCode::Esc => return self.prepare_cancelled(p),
            c if nav::moves(c) && !p.confirm => {
                p.sel = nav::step(c, p.sel, rows.len());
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
            KeyCode::Enter => return self.prepare_pick(p, &rows),
            _ => self.popup = Some(Popup::Prepare(p)),
        }
        None
    }

    /// Esc: logged at both steps; at a confirmation it goes back to the picker.
    fn prepare_cancelled(&mut self, mut p: PrepareState) -> Option<Action> {
        // Logged at both steps (hardware test 2026-12-02: Esc on the slave
        // confirmation, after the master was written, left no log line).
        let what = match (&p.step, p.confirm) {
            (PrepStep::Master, true) => "prepare first drive cancelled at the confirmation; nothing written".to_string(),
            (PrepStep::Master, false) => "prepare cancelled; nothing written".to_string(),
            (PrepStep::Slave { label, .. }, true) => format!(
                "prepare second drive of {label} cancelled at the confirmation; first drive already prepared, second drive not written"
            ),
            (PrepStep::Slave { label, .. }, false) => format!(
                "second drive step cancelled; the first drive of {label} already prepared, set not usable until a second drive is prepared"
            ),
        };
        self.log(what.clone());
        if p.confirm {
            p.confirm = false;
            self.popup = Some(Popup::Prepare(p));
        }
        Some(Action::PrepareCancelled(what))
    }

    /// Enter: pick the drive (unless it is refused), confirm it, then your password.
    fn prepare_pick(&mut self, p: PrepareState, rows: &[usize]) -> Option<Action> {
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
        // Confirmed: your password next (in the TUI), then the step runs.
        let op = match &p.step {
            PrepStep::Master => SudoOp::PrepareMaster { disk, label: p.label.clone() },
            PrepStep::Slave { label, .. } => SudoOp::PrepareSlave { disk, label: label.clone() },
        };
        self.sudo_step(op)
    }

    pub(in crate::tui::client) fn open_prepare(&mut self) -> Option<Action> {
        // On a set row: a set waiting for its slave continues at step 2; a set with pending
        // mags or a complete set is not prepared again.
        if self.pane == Pane::Targets {
            if let Some(TargetRow::Set(i)) = self.targets().get(self.target_sel).cloned() {
                let s = self.snap.sets[i].clone();
                if let Err(e) = fieldset::prepare_allowed_set(&s) {
                    let line = crate::fieldset::usb::refusal(&format!("Prepare of {}", s.label), e.msg());
                    self.popup = Some(Popup::Message(vec![e.into_msg()]));
                    return Some(Action::Refused(line));
                }
                match (&s.master, &s.slave) {
                    (Some(m), None) => {
                        self.popup = Some(Popup::Prepare(PrepareState {
                            step: PrepStep::Slave {
                                label: s.label.clone(),
                                set_size: s.set_size,
                                master_mount: m.clone(),
                            },
                            sel: 0,
                            label: s.label.clone(),
                            confirm: false,
                            note: None,
                        }));
                    }
                    _ => {
                        self.popup = Some(Popup::Message(vec![format!(
                            "{} is already a set. Prepare is only for a new set (Clean empties a synced set).",
                            s.label
                        )]))
                    }
                }
                return None;
            }
        }
        let mut st =
            PrepareState { step: PrepStep::Master, sel: 0, label: "FIELD-A".into(), confirm: false, note: None };
        // Preselect the drive under the cursor in Targets.
        if let Some(TargetRow::Drive(i)) = self.targets().get(self.target_sel).cloned() {
            let rows = prepare_rows(&self.snap, &st.step);
            if let Some(pos) = rows.iter().position(|r| *r == i) {
                st.sel = pos;
            }
        }
        self.popup = Some(Popup::Prepare(st));
        self.update_prepare_note();
        None
    }

    /// Drives offered in the Prepare popup (indices into `snap.drives`).
    pub fn prepare_rows(&self) -> Vec<usize> {
        match &self.popup {
            Some(Popup::Prepare(p)) => prepare_rows(&self.snap, &p.step),
            _ => Vec::new(),
        }
    }

    pub(in crate::tui::client) fn update_prepare_note(&mut self) {
        let rows = self.prepare_rows();
        let snap = self.snap.clone();
        let Some(Popup::Prepare(p)) = &mut self.popup else { return };
        p.note = rows.get(p.sel).and_then(|&i| match &snap.drives[i] {
            DriveRow::Folder(_) => Some("a folder, not a drive: Prepare needs a real USB disk".into()),
            DriveRow::Disk(c) => match (&c.disk, &p.step) {
                (Err(why), _) => Some(why.clone()),
                (Ok(_), PrepStep::Master) => None,
                (Ok(d), PrepStep::Slave { set_size, .. }) => match fieldset::slave_plan(*set_size, d.size) {
                    Err(e) => Some(format!("Refused: {}", e.msg())),
                    Ok((_, 0)) => None,
                    Ok(_) => Some(format!(
                        "Will use {} of it, as much as the first drive has. Rest unused.",
                        human(*set_size)
                    )),
                },
            },
        });
    }

    /// After a successful master prepare the popup moves on to the slave step.
    pub fn master_prepared(&mut self, label: &str) {
        let set = self.snap.sets.iter().find(|s| s.label == label && s.slave.is_none()).cloned();
        match set.and_then(|s| s.master.clone().map(|m| (s, m))) {
            Some((s, m)) => {
                self.popup = Some(Popup::Prepare(PrepareState {
                    step: PrepStep::Slave { label: s.label.clone(), set_size: s.set_size, master_mount: m },
                    sel: 0,
                    label: s.label.clone(),
                    confirm: false,
                    note: None,
                }));
                self.update_prepare_note();
            }
            None => {
                self.popup = Some(Popup::Message(vec![format!(
                    "First drive of {label} prepared; mount it to add the second drive."
                )]))
            }
        }
    }
}

pub(super) fn panel(app: &App, ps: &PrepareState) -> Panel {
    let tech = app.show_tech;
    let rows = app.prepare_rows();
    let (title, intro) = match &ps.step {
        PrepStep::Master => (
            "Prepare USB drive · step 1 of 2 · first drive".to_string(),
            "Mount the smaller drive first and prepare it as the first drive.".to_string(),
        ),
        PrepStep::Slave { label, set_size, .. } => (
            format!("Prepare USB drive · step 2 of 2 · second drive of {label}"),
            format!("The second drive must be as big as the first one ({}) or bigger.", human(*set_size)),
        ),
    };
    let mut l =
        vec![Line::raw(""), Line::styled(format!("  {intro}"), bold()), Line::raw(""), Line::raw("  Connected drives")];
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
        l.push(if n.starts_with("Will use") { Line::raw(format!("  {n}")) } else { needs_look(format!("  {n}")) });
    }
    l.extend(step_lines(app, ps, disk));
    l.push(Line::raw("  Nothing is written until your password is accepted."));
    if !tech {
        l.push(key_words("  d shows device names"));
    }
    l.push(Line::raw(""));
    l.push(key_words("  Esc  Cancel · nothing is written until the password is accepted"));
    (title, l, 96)
}

/// What the chosen drive will become (once picked) or how to pick it.
fn step_lines(app: &App, ps: &PrepareState, disk: Option<&Disk>) -> Vec<Line<'static>> {
    let tech = app.show_tech;
    let mut l = Vec::new();
    match (&ps.step, disk, ps.confirm) {
        (PrepStep::Master, Some(d), true) => {
            l.push(Line::raw(format!("  First drive   {}", disk_name(d, tech))));
            l.push(Line::raw(format!("  Set size {}   label {}  (e edit)", human(d.size / 4096 * 4096), ps.label)));
            l.push(needs_look(format!("  ALL DATA ON THIS DRIVE ({}) WILL BE DESTROYED.", disk_name(d, tech))));
            l.push(key_words("  Enter  Confirm size then your password;"));
            l.push(Line::raw("  then: format ext4, write magvault-backup.txt (first drive)."));
        }
        (PrepStep::Slave { .. }, Some(d), true) => {
            l.push(Line::raw(format!("  Second drive    {}", disk_name(d, tech))));
            l.push(needs_look(format!("  ALL DATA ON THIS DRIVE ({}) WILL BE DESTROYED.", disk_name(d, tech))));
            l.push(key_words("  Enter  Confirm then your password;"));
            l.push(Line::raw("  then: limit to the set size, write magvault-backup.txt (second drive)."));
        }
        (PrepStep::Master, _, _) => {
            l.push(Line::raw("  Enter  pick as the first drive"));
            l.push(Line::raw("  Pick the first drive. Its size becomes the size of the set."));
        }
        (PrepStep::Slave { .. }, _, _) => {
            l.push(Line::raw("  Enter  pick as the second drive · a smaller drive is refused"))
        }
    }
    l
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::fieldset::SetStatus;

    use crate::tui::client::tests::*;

    use std::path::PathBuf;

    #[test]
    fn prepare_popup_opens_and_esc_returns_to_ingest() {
        let mut app = in_ingest_with_card();
        to_targets_row(&mut app, 2); // first not-valid drive (NEW_64)
        press(&mut app, &[ch('o')]);
        let s = screen(&app, 150, 42, "prepare-master");
        for want in [
            "Prepare USB drive · step 1 of 2 · first drive",
            "Mount the smaller drive first and prepare it as the first drive.",
            "ST500LM021 · 64.0 GB · NEW_64",
            "ST500LM021 · 128.0 GB · NEW_128",
            "this drive already holds ZFS data",
            "Esc Cancel   nothing is written until the password is accepted",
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
        // Confirm → your password, in the TUI; Esc cancels (reported), Enter runs.
        assert!(press(&mut app, &[key(KeyCode::Enter), key(KeyCode::Enter)]).is_empty());
        assert!(matches!(&app.popup, Some(Popup::Password { .. })));
        for c in "s3cret".chars() {
            press(&mut app, &[ch(c)]);
        }
        let s = screen(&app, 150, 42, "sudo-prompt");
        assert!(s.contains("Prepare the first drive of FIELD-A needs your password."), "{s}");
        assert!(s.contains("Password  ••••••"), "{s}");
        assert!(!s.contains("s3cret"), "the password is never shown");
        let acts = press(&mut app, &[key(KeyCode::Esc)]);
        assert!(
            matches!(acts.as_slice(), [Action::SudoCancelled(w)] if w == "Prepare the first drive of FIELD-A"),
            "{acts:?}"
        );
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
        assert!(s.contains("already holds ZFS data. Magvault will not erase it."), "{s}");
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
        m.status = SetStatus::Incomplete("second drive not mounted".into());
        s.sets = vec![m];
        app.set_snapshot(s);
        app.master_prepared("FIELD-A");
        let shown = screen(&app, 150, 42, "prepare-slave");
        assert!(shown.contains("step 2 of 2 · second drive of FIELD-A"), "{shown}");
        assert_eq!(
            app.prepare_rows(),
            vec![1, 2, 3],
            "the first drive (/dev/sdb) is not offered as its own second drive"
        );
        assert!(shown.contains("▶ ST500LM021 · 128.0 GB · NEW_128"), "{shown}");
        // Rows: NEW_128, NEW_32, ZFS disk. The larger one: "Will use …".
        let p = |app: &App| match &app.popup {
            Some(Popup::Prepare(p)) => p.note.clone().unwrap_or_default(),
            _ => String::new(),
        };
        assert_eq!(p(&app), "Will use 64.0 GB of it, as much as the first drive has. Rest unused.");
        // Esc on the slave confirmation (the master is already written): back to the list, and
        // logged.
        let acts = press(&mut app, &[key(KeyCode::Enter), key(KeyCode::Esc)]);
        assert!(
            matches!(acts.as_slice(), [Action::PrepareCancelled(w)] if w == "prepare second drive of FIELD-A cancelled at the confirmation; first drive already prepared, second drive not written"),
            "{acts:?}"
        );
        assert!(matches!(&app.popup, Some(Popup::Prepare(p)) if !p.confirm));
        assert!(app.log.iter().any(|l| l.contains("second drive not written")));
        press(&mut app, &[key(KeyCode::Down)]);
        assert!(
            p(&app).starts_with("Refused: the second drive (32.0 GB) is smaller than the first drive (64.0 GB)"),
            "{}",
            p(&app)
        );
        assert!(
            press(&mut app, &[key(KeyCode::Enter), key(KeyCode::Enter)]).is_empty(),
            "a smaller second drive is refused"
        );
        press(&mut app, &[key(KeyCode::Up)]);
        let acts = press(&mut app, &[key(KeyCode::Enter), key(KeyCode::Enter)]);
        assert!(
            matches!(acts.as_slice(), [Action::PrepareSlave { disk, label, password: None }] if disk.path == "/dev/sdc" && label == "FIELD-A"),
            "{acts:?}"
        );
    }
}
