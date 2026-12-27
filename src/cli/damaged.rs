//! `magvault damaged` (PLAN.md D66): the damaged mag's screen from the command line: what is
//! wrong, which copies are good, and the good files put back. Reading is anybody's here;
//! putting back is the admin's, by a request to serve.

use super::args::Cli;
use crate::config;
use crate::db::Db;
use crate::error::{Error, Result};
use crate::projects::{Request, RequestAction};
use crate::util::esc;
use crate::zmag::mend::shown::{self, Damaged, View};
use crate::zmag::mend::store::Step;

/// `magvault damaged --help`.
pub(super) const HELP: &str = "\
magvault damaged — mags with damaged files, and putting the good files back

When a file of a mag is found to be wrong or missing, Magvault compares the whole mag and
every copy at hand (the daily snapshots and the zmags docked) with the two lists made when
the card was first read: the server's record and the ASC MHL in the mag. A copy of a file is
good only when it matches both.

USAGE
  magvault damaged [list]
  magvault damaged show <mag>
  magvault damaged mend <mag> [--from <copy>]     (admin)
  magvault damaged look <mag>                     (admin)

mend puts only the damaged files back, from the nearest good copy or the one named (a
snapshot or a zmag, as show names it), and then checks the whole mag. The damaged files are
kept aside until that check has passed. When the only good copy is on a zmag that is not
docked, dock it: the files are then put back by themselves. When a file matches the card and
only the server's record is wrong, mend puts the record right, as long as a docked zmag
holds the same file. look compares everything again.
  --wait <seconds>      how long to wait for serve's answer (default 30)

EXAMPLE
  magvault damaged mend 2026_11_26_Lions_At_Home_FX6_Mag02 --from zmag-03
";

/// `magvault damaged …` on the server.
pub(super) fn server_damaged(cfg: &config::Config, cli: &mut Cli) -> Result<()> {
    let from = cli.take("--from");
    let wait = cli.wait()?;
    cli.reject_unknown(&[])?;
    let pos = cli.positional.clone();
    let words: Vec<&str> = pos.iter().map(String::as_str).collect();
    if from.is_some() && words.first() != Some(&"mend") {
        bail!("--from is for `damaged mend`");
    }
    let db = Db::open_readonly(&cfg.paths.db_file())?;
    let cams = crate::profiles::load_cameras(&cfg.paths.cameras).profiles;
    let v = shown::read(cfg, &db, &crate::mag::names::Names::load(&db, &cams)?)?;
    let find = |key: &str| -> Result<&Damaged> {
        let id = crate::catalog::find_mag(&db, &cams, key)?
            .ok_or_else(|| Error::new(format!("no mag with UUID, folder or name {key:?} in the database")))?;
        v.mags.iter().find(|m| m.id == id).ok_or_else(|| Error::new(format!("{} is not damaged", esc(key))))
    };
    let lines = match words.as_slice() {
        [] | ["list"] => list_lines(&v),
        ["show", m] => show_lines(&v, find(m)?),
        ["mend", m] => return super::common::send_all(cfg, &[mend_request(&v, find(m)?, from.as_deref())?], wait),
        ["look", m] => {
            let r = Request::on_mag(RequestAction::MagLook, &find(m)?.id)?;
            return super::common::send_all(cfg, &[r], wait);
        }
        _ => bail!("damaged: wrong arguments (see `magvault damaged --help`)"),
    };
    super::common::print_lines(lines)
}

/// The files of `m` put back from `from`, or from the best copy.
fn mend_request(v: &View, m: &Damaged, from: Option<&str>) -> Result<Request> {
    if let Some(copy) = from {
        return Request::mag_mend(&m.id, copy);
    }
    if m.damage.step == Step::Looked && m.to_mend() == 0 {
        bail!("{} {}; there is nothing to put back", m.name, m.says());
    }
    match m.best(v.drives.as_deref()) {
        Some(c) => Request::mag_mend(&m.id, &c.source),
        None if m.to_dock().is_empty() => bail!("{} {}; no good copy is known", m.name, m.says()),
        None => bail!("{} {}; no good copy is here: dock {}", m.name, m.says(), m.to_dock()),
    }
}

fn list_lines(v: &View) -> Vec<String> {
    let mut out: Vec<String> = v.drives.iter().cloned().collect();
    out.extend(v.mags.iter().map(|m| format!("{} {}", m.name, m.says())));
    if v.mags.is_empty() {
        out.push("no mag is damaged".into());
    }
    out
}

fn show_lines(v: &View, m: &Damaged) -> Vec<String> {
    let mut out: Vec<String> = v.drives.iter().map(|d| format!("{d} Mend the mag from a zmag.")).collect();
    out.push(format!("{} {}", m.name, m.says()));
    out.push(format!("folder {}", m.folder));
    if !m.damage.error.is_empty() {
        out.push(format!("the last try: {}", m.damage.error));
    }
    out.extend(m.files.iter().map(|f| format!("  {}: {}", f.name(), f.what.says())));
    if !m.copies.is_empty() && m.to_mend() > 0 && m.damage.step == Step::Looked {
        out.push("copies:".into());
        out.extend(m.copies.iter().map(|c| format!("  {:<32}{}", c.source, m.copy_says(c))));
    }
    if m.can_mend() {
        if let Some(c) = m.best(v.drives.as_deref()) {
            out.push(if m.only_records() {
                format!("`magvault damaged mend` puts the record right; {} holds the same", c.source)
            } else {
                format!("`magvault damaged mend` puts the files back from {}", c.source)
            });
        }
    } else if m.to_mend() > 0 && !m.to_dock().is_empty() {
        out.push(format!("no good copy is here: dock {}", m.to_dock()));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::zmag::mend::fixtures;
    use crate::zmag::mend::store::State;

    #[test]
    fn it_lists_what_is_damaged_and_mends_from_the_best_copy_or_the_named_one() {
        let v = View { mags: vec![fixtures::damaged()], drives: None };
        let m = &v.mags[0];
        assert_eq!(list_lines(&v), ["26 Nov 2026 · Lions At Home · FX6 · Mag 02 has 2 damaged files"]);
        assert_eq!(list_lines(&View::default()), ["no mag is damaged"]);
        let text = show_lines(&v, m).join("\n");
        for want in
            ["A001C004_261126XY.MXF: does not match the card", "auto-1225", "puts the files back from auto-1225"]
        {
            assert!(text.contains(want), "misses {want:?}\n{text}");
        }
        let from = |r: Request| r.zmag().unwrap().zmag.clone();
        assert_eq!(from(mend_request(&v, m, None).unwrap()), "auto-1225");
        assert_eq!(from(mend_request(&v, m, Some("zmag-03")).unwrap()), "zmag-03");
        let mut none = m.clone();
        none.copies.retain(|c| c.state != State::Good);
        assert!(mend_request(&v, &none, None).unwrap_err().msg().ends_with("dock zmag-07"));
        assert!(show_lines(&v, &none).join("\n").contains("no good copy is here: dock zmag-07"));
    }
}
