//! `magvault bins …` on the server (PLAN.md "Export bins browser"; parity gap G9): the
//! exports found under `bins/` with their status, and one export's card, mags and folder on
//! disk. Read-only, as the browser is: exports are made and changed in the Library.

use super::args::Cli;
use crate::error::Result;
use crate::library::bins::{self, Bin};
use crate::{config, db, util};

/// Server `magvault bins [list]` / `magvault bins show <export>` / `magvault bins grant`.
pub(super) fn server_bins(cfg: &config::Config, cli: &mut Cli) -> Result<()> {
    let pos = cli.positional.clone();
    cli.reject_unknown(&[])?;
    let db = db::Db::open_readonly(&cfg.paths.db_file())?;
    let list = bins::scan(cfg, &db)?;
    let lines = match pos.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        [] | ["list"] => list_lines(&list),
        ["show", name] => show_lines(find(&list, name)?),
        ["show"] => bail!("bins show needs an export's name (from `magvault bins`)"),
        ["grant"] => crate::library::grant::grant_bins(&cfg.paths.bins)?,
        [sub, ..] if *sub == "list" || *sub == "show" => bail!("bins {sub}: too many arguments"),
        [other, ..] => bail!("unknown bins action {other:?} (list, show, grant)"),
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

/// One line per export, newest card first: name, project, card date, status, mag counts.
fn list_lines(list: &[Bin]) -> Vec<String> {
    if list.is_empty() {
        return vec!["no exports in bins/ yet (the Library makes them)".into()];
    }
    let nw = list.iter().map(|b| b.name.chars().count()).max().unwrap_or(4).max(4) + 2;
    let mut out = vec![format!("{:<nw$}{:<20}{:<12}{:<9}mags", "name", "project", "date", "status")];
    for b in list {
        let project = b.card.as_ref().map(|c| c.project_name.as_str()).unwrap_or("—");
        let (status, counts) = match b.status() {
            Some(s) if b.building => (s.as_str().to_string(), format!("{} · {}", counts(b), b.hidden())),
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

/// `2 waiting · 1 cold`, or that the card has no mags.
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
    if !c.notes.is_empty() {
        out.push(format!("notes    {}", util::esc(&c.notes)));
    }
    out.push(format!("status   {}  ({})", b.status().map(|s| s.as_str()).unwrap_or(""), counts(b)));
    if let Some(why) = b.why() {
        out.push(format!("why      {}", util::esc(&why)));
    }
    if b.to_check > 0 {
        out.push(format!("check    full check: {mags} to go", mags = crate::util::count(b.to_check, "mag")));
    }
    out.push(String::new());
    out.push(format!("mags ({}: name, status, folder)", b.mags.len()));
    for m in &b.mags {
        out.push(format!("  {}  {}  {}", m.name, m.status, util::esc(&m.folder)));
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
    use crate::projects::Request;
    use crate::testkit;

    const P: &str = "cce28b9f-0000-4000-8000-0000000000a1";
    const M: &str = "cce28b9f-0000-4000-8000-0000000000b1";
    const X: &str = "cce28b9f-0000-4000-8000-0000000000c1";

    #[test]
    fn the_exports_are_listed_and_one_is_shown_with_its_mags_and_folder() {
        let s = testkit::server("cli-bins");
        assert_eq!(
            list_lines(&bins::scan(&s.cfg, &s.db).unwrap())[0],
            "no exports in bins/ yet (the Library makes them)"
        );
        testkit::project(&s.db, P, "Bamba", crate::projects::Kind::Real, Some(25));
        testkit::mag(&s.db, M, P, &[("A/C1.MP4", b"one")]);
        for r in [Request::export_create(X, P, "Cuts").unwrap(), Request::export_add(X, M).unwrap()] {
            crate::library::apply::apply_for_test(&s.cfg, &s.db, &r, "op", "2026-11-22T14:30:00Z").unwrap();
        }
        crate::library::export::show_for_test(&s.cfg, "Cuts").unwrap();
        std::fs::create_dir_all(s.cfg.paths.bins.join("Loose")).unwrap();
        let list = bins::scan(&s.cfg, &s.db).unwrap();
        let l = list_lines(&list);
        assert_eq!(l.len(), 3, "{l:?}");
        assert!(
            l[1].starts_with("Cuts ") && l[1].contains("Bamba") && l[1].contains("2026-11-22  waiting  1 waiting"),
            "{l:?}"
        );
        assert!(l[2].starts_with("Loose ") && l[2].contains("no card") && l[2].contains("no exportcard.txt"), "{l:?}");

        let shown = show_lines(find(&list, "Cuts").unwrap()).join("\n");
        assert!(
            shown.contains(&format!("in db    {X}")) && shown.contains("mags (1: name, status, folder)"),
            "{shown}"
        );
        assert!(shown.contains("on disk\n  bins/Cuts/"), "{shown}");
        assert!(
            shown.contains(&format!("  2026_12_01_Bamba_FS5_Mag01  waiting  {}", testkit::folder(M))),
            "the mag by its name, as the screen (D1)\n{shown}"
        );
        assert!(show_lines(find(&list, "Loose").unwrap()).join("\n").contains("PROBLEM  no exportcard.txt"));
        assert!(find(&list, "Nope").is_err());
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
