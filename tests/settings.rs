//! Settings through serve's spool (PLAN.md "Settings module"): the admin's `settings-save`
//! rewrites `path.conf` roots, creates what is missing and is logged; a root with an error
//! changes nothing.

#![allow(clippy::unwrap_used)]

mod common;
use common::*;
use magvault::projects::RequestAction as A;

#[test]
fn the_admin_saves_new_roots_and_serve_logs_it() {
    let s = server("settings-save");
    let new_bins = s.root.join("exports").display().to_string();
    let o = apply(&s, &request(A::SettingsSave, |r| r.settings_mut().roots = vec![("bins".into(), new_bins.clone())]));
    assert!(o.ok(), "{o:?}");
    assert!(
        o.message.starts_with("path.conf saved (bins: ") && o.message.ends_with("restart serve to use the new roots")
    );
    assert!(s.root.join("exports").is_dir());
    assert_eq!(magvault::config::load(&s.cfg.dir).unwrap().paths.bins, s.root.join("exports"));
    let lines = log_lines(&s, "INFO", "settings");
    assert!(lines.len() == 1 && lines[0].contains("settings-save by "), "{lines:?}");

    let before = std::fs::read_to_string(s.cfg.dir.join("path.conf")).unwrap();
    std::fs::write(s.root.join("afile"), b"x").unwrap();
    let bad = s.root.join("afile").display().to_string();
    let o = apply(&s, &request(A::SettingsSave, |r| r.settings_mut().roots = vec![("logs".into(), bad)]));
    assert!(!o.ok() && o.message.contains("logs: not a folder; nothing was saved"), "{o:?}");
    assert_eq!(std::fs::read_to_string(s.cfg.dir.join("path.conf")).unwrap(), before);
    assert_eq!(log_lines(&s, "WARN", "settings").len(), 1);
}
