//! `magvault bins …` on the server (PLAN.md "Export bins browser"; parity gap G9): the
//! exports found under `bins/` with their status, and one export's card, clips and folder on
//! disk. Read-only, as the browser is: exports are made and changed in the Library.

use super::args::Cli;
use crate::error::Result;
use crate::library::bins::{self, Bin};
use crate::{config, db, util};

/// Server `magvault bins [list]` / `magvault bins show <export>`.
pub(super) fn server_bins(cfg: &config::Config, cli: &mut Cli) -> Result<()> {
    let pos = cli.positional.clone();
    cli.reject_unknown(&[])?;
    let db = db::Db::open_readonly(&cfg.paths.db_file())?;
    let list = bins::scan(cfg, &db)?;
    let lines = match pos.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        [] | ["list"] => list_lines(&list),
        ["show", name] => show_lines(find(&list, name)?),
        ["show"] => bail!("bins show needs an export's name (from `magvault bins`)"),
        [sub, ..] if *sub == "list" || *sub == "show" => bail!("bins {sub}: too many arguments"),
        [other, ..] => bail!("unknown bins action {other:?} (list, show)"),
    };
    // Names under bins can come from people (Samba users may drop files there, D38).
    for l in lines {
        println!("{}", util::esc(&l));
    }
    Ok(())
}

/// The export named `name` (its folder under `bins/`).
fn find<'a>(list: &'a [Bin], name: &str) -> Result<&'a Bin> {
    list.iter().find(|b| b.name == name).ok_or_else(|| {
        crate::error::Error::new(format!("no export {:?} in bins/ (see `magvault bins`)", util::esc(name)))
    })
}

/// One line per export, newest card first: name, project, card date, status, clip counts.
fn list_lines(list: &[Bin]) -> Vec<String> {
    if list.is_empty() {
        return vec!["no exports in bins/ yet (the Library makes them)".into()];
    }
    let nw = list.iter().map(|b| b.name.chars().count()).max().unwrap_or(4).clamp(4, 40) + 2;
    let mut out = vec![format!("{:<nw$}{:<20}{:<12}{:<9}clips", "name", "project", "date", "status")];
    for b in list {
        let project = b.card.as_ref().map(|c| c.project_name.as_str()).unwrap_or("—");
        let (status, counts) = match b.status() {
            Some(s) => (s.as_str().to_string(), counts(b)),
            None => ("no card".into(), b.problem.clone().unwrap_or_default()),
        };
        out.push(format!(
            "{:<nw$}{:<20}{:<12}{status:<9}{counts}",
            util::esc(&b.name),
            util::esc(&util::cut(project, 19)),
            b.date()
        ));
    }
    out
}

/// `2 warm · 1 cold`, or that the card has no clips.
fn counts(b: &Bin) -> String {
    let c: Vec<String> = b.counts().iter().filter(|(_, n)| *n > 0).map(|(s, n)| format!("{n} {s}")).collect();
    if c.is_empty() {
        "none yet".into()
    } else {
        c.join(" · ")
    }
}

/// The browser's Export card and On disk panes as text.
fn show_lines(b: &Bin) -> Vec<String> {
    let mut out = vec![format!("export   {}", util::esc(&b.name)), format!("folder   {}", b.dir.display())];
    out.push(format!("in db    {}", b.export_id.as_deref().unwrap_or("not in the database")));
    let Some(c) = &b.card else {
        out.push(format!("PROBLEM  {}", util::esc(b.problem.as_deref().unwrap_or("no export card"))));
        return out;
    };
    out.push(format!("project  {} ({})", util::esc(&c.project_name), c.project_uuid));
    out.push(format!("created  {} by {}", c.created, util::esc(&c.created_by)));
    out.push(format!("updated  {}", c.updated));
    out.push(format!("started  {}", if c.started.is_empty() { "not started" } else { &c.started }));
    if !c.notes.is_empty() {
        out.push(format!("notes    {}", util::esc(&c.notes)));
    }
    out.push(format!("status   {}  ({})", b.status().map(|s| s.as_str()).unwrap_or(""), counts(b)));
    out.push(String::new());
    out.push("clips (mag, file, in, out, status)".into());
    let dot = |s: &str| if s.is_empty() { "·".to_string() } else { s.to_string() };
    for k in &b.clips {
        out.push(format!(
            "  {}  {}  {}  {}  {}",
            k.mag_name,
            util::esc(&k.original_filename),
            dot(&k.in_point),
            dot(&k.out_point),
            k.status
        ));
    }
    out.push(String::new());
    out.push("on disk".into());
    for l in bins::on_disk(b) {
        let note = if l.note.is_empty() { String::new() } else { format!("  ({})", l.note) };
        out.push(format!("  {}{}{note}", "  ".repeat(l.depth), util::esc(&l.name)));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::projects::{Request, RequestAction};
    use crate::testkit;

    const P: &str = "cce28b9f-0000-4000-8000-0000000000a1";
    const M: &str = "cce28b9f-0000-4000-8000-0000000000b1";
    const X: &str = "cce28b9f-0000-4000-8000-0000000000c1";

    #[test]
    fn the_exports_are_listed_and_one_is_shown_with_its_clips_and_folder() {
        let s = testkit::server("cli-bins");
        assert_eq!(
            list_lines(&bins::scan(&s.cfg, &s.db).unwrap())[0],
            "no exports in bins/ yet (the Library makes them)"
        );
        testkit::project(&s.db, P, "Bamba", crate::projects::Kind::Real, Some(25));
        testkit::mag(&s.db, M, P, &[("A/C1.MP4", b"one")]);
        for action in [RequestAction::ExportCreate, RequestAction::ExportAdd] {
            let mut r = Request::new(action).unwrap();
            (r.library_mut().export, r.library_mut().name, r.library_mut().project, r.library_mut().clip) =
                (X.into(), "Cuts".into(), P.into(), testkit::clip_id(M, 0));
            crate::library::apply::apply_for_test(&s.cfg, &s.db, &r, "op", "2026-11-22T14:30:00Z").unwrap();
        }
        std::fs::create_dir_all(s.cfg.paths.bins.join("Loose")).unwrap();
        let list = bins::scan(&s.cfg, &s.db).unwrap();
        let l = list_lines(&list);
        assert_eq!(l.len(), 3, "{l:?}");
        assert!(
            l[1].starts_with("Cuts ") && l[1].contains("Bamba") && l[1].contains("2026-11-22  warm     1 warm"),
            "{l:?}"
        );
        assert!(l[2].starts_with("Loose ") && l[2].contains("no card") && l[2].contains("no exportcard.txt"), "{l:?}");

        let shown = show_lines(find(&list, "Cuts").unwrap()).join("\n");
        assert!(shown.contains(&format!("in db    {X}")) && shown.contains("started  not started"), "{shown}");
        assert!(shown.contains("  C1.MP4  ·  ·  warm") && shown.contains("on disk\n  bins/Cuts/"), "{shown}");
        assert!(
            shown.contains("  2026_12_01_Bamba_FS5_Mag01  C1.MP4"),
            "the mag by its name, as the screen (D1)\n{shown}"
        );
        assert!(show_lines(find(&list, "Loose").unwrap()).join("\n").contains("PROBLEM  no exportcard.txt"));
        assert!(find(&list, "Nope").is_err());
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
