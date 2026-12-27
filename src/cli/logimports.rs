//! `magvault logging imports` and `logging import` (PLAN.md D31): what outside tools offer for
//! the mags' logging, and on the server a whole mag's applied, as the Logging screen's `i`.

use super::args::{confirmed, Cli};
use super::logging::{find_clip, mag, Side};
use crate::cliplog::view::{MagClips, MagRow};
use crate::cliplog::Lists;
use crate::config::Config;
use crate::error::{Error, Result};
use crate::imports::apply::Shown;
use crate::imports::{file, Import, SURE};
use crate::projects::Request;
use crate::util;

/// Every mag with an import: its name, the source, how much.
pub(super) fn all_lines(side: &Side, mags: &[MagRow]) -> Result<Vec<String>> {
    let mut out = Vec::new();
    for m in mags {
        for i in side.clips(m)?.imports {
            out.push(format!("{:<46}{:<20}{}", m.name, i.source, i.said()));
        }
    }
    if out.is_empty() {
        out.push("no import waits".into());
    }
    Ok(out)
}

/// What is offered for one mag, a line a value; what a clip has already is marked.
pub(super) fn mag_lines(open: &MagClips, lists: &Lists) -> Vec<String> {
    let mut out = Vec::new();
    for i in &open.imports {
        out.push(format!("{} · {} · created {}", i.source, i.said(), i.created));
        for o in &i.offers {
            let Some(c) = open.clips.iter().find(|c| c.id == o.clip) else { continue };
            let has = if c.saved.animals.contains(&o.animal) { "  logged" } else { "" };
            let name = lists.animal(&o.animal).unwrap_or(&o.animal);
            out.push(format!(
                "  {:03}  {:<33} {:<33} {:>5}{has}",
                c.number,
                util::cut_left(&c.rel, 33),
                name,
                file::shown(o.confidence)
            ));
        }
    }
    if out.is_empty() {
        out.push("nothing is offered for this mag".into());
    }
    out
}

/// How `logging import` was asked.
struct Asked {
    source: Option<String>,
    least: u8,
    left_out: Vec<String>,
}

/// Server `magvault logging import <mag>`: asks, then one request, all of it or none.
pub(super) fn apply(cfg: &Config, cli: &mut Cli) -> Result<()> {
    let wait = cli.wait()?;
    let least = match cli.take("--min").map(|s| file::confidence(&s)) {
        None => SURE,
        Some(Ok(Some(n))) => n,
        Some(_) => crate::bail!("--min is 0.00 to 1.00"),
    };
    let asked = Asked { source: cli.take("--source"), least, left_out: cli.take_all("--leave-out") };
    let yes = cli.yes();
    cli.reject_unknown(&["--yes", "-y"])?;
    let [_, key] = cli.positional.as_slice() else {
        crate::bail!("logging import: name one mag (see `magvault logging --help`)")
    };
    let side = Side::Server(cfg);
    let data = side.load();
    if let Some(e) = &data.error {
        crate::bail!("{e}");
    }
    let m = mag(&data.mags, key)?;
    let (r, values, clips) = request(m, &side.clips(m)?, &asked)?;
    confirmed(
        yes,
        &format!(
            "add {values_n} to {clips_n} of {}",
            m.name,
            values_n = crate::util::count(values, "value"),
            clips_n = crate::util::count(clips, "clip")
        ),
    )?;
    super::common::send_all(cfg, &[r], wait)
}

fn request(m: &MagRow, open: &MagClips, asked: &Asked) -> Result<(Request, usize, usize)> {
    let named = |i: &&Import| asked.source.as_ref().is_none_or(|s| *s == i.source);
    let found: Vec<&Import> = open.imports.iter().filter(named).collect();
    let i = match found.as_slice() {
        [one] => *one,
        [] => crate::bail!("no such import waits for {}", m.name),
        _ => crate::bail!("{} has several imports: name one with --source", m.name),
    };
    let out: Vec<&str> =
        asked.left_out.iter().map(|k| find_clip(m, &open.clips, k).map(|c| c.id.as_str())).collect::<Result<_>>()?;
    let (mut clips, mut values) = (Vec::new(), 0);
    for c in open.clips.iter().filter(|c| !out.contains(&c.id.as_str())) {
        let n = i.adds(&c.id, &c.saved.animals, asked.least).count();
        if n > 0 {
            clips.push(c.id.clone());
            values += n;
        }
    }
    if clips.is_empty() {
        return Err(Error::new(format!(
            "nothing in it is new and {} sure or more (see `magvault logging imports {}`)",
            file::shown(Some(asked.least)),
            util::esc(&m.name)
        )));
    }
    let shown = Shown { source: i.source.clone(), sha256: i.sha256.clone(), least: asked.least };
    let n = clips.len();
    Ok((Request::log_import(&m.mag.id, clips, shown)?, values, n))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cliplog::view;
    use crate::imports::fixtures::{install, offer, M};
    use crate::imports::Watch;

    #[test]
    fn an_import_is_listed_and_asked_for_without_the_clips_left_out() {
        let (s, dir) = install("cli-imports");
        let side = Side::Server(&s.cfg);
        assert_eq!(all_lines(&side, &side.load().mags).unwrap(), ["no import waits"]);
        let body = "A/C1.MP4\tanimal\tLion\t0.97\nA/C2.MP4\tanimal\tBird\t0.85\nA/C2.MP4\tanimal\tLion\t0.10\n";
        offer(&dir, "speciesnet", body);
        Watch::default().look(&s.cfg, &s.db, &s.log);
        let data = view::load(&s.cfg);
        let m = &data.mags[0];
        assert!(all_lines(&side, &data.mags).unwrap()[0].ends_with("speciesnet          3 values for 2 items"));
        let open = side.clips(m).unwrap();
        let l = mag_lines(&open, &data.lists);
        assert!(l[1].contains("001  A/C1.MP4") && l[1].contains("Lion") && l[1].ends_with(" 0.97"), "{l:?}");
        let ask = |source: Option<&str>, least, left_out: &[&str]| {
            let left_out = left_out.iter().map(|s| s.to_string()).collect();
            request(m, &open, &Asked { source: source.map(String::from), least, left_out })
        };
        let (r, values, clips) = ask(None, SURE, &[]).unwrap();
        assert_eq!((r.logging().unwrap().mag.as_str(), values, clips), (M, 2, 2));
        assert_eq!(ask(Some("speciesnet"), 0, &["1"]).map(|(_, v, c)| (v, c)).unwrap(), (2, 1));
        assert!(ask(Some("other"), SURE, &[]).unwrap_err().msg().contains("no such import"));
        assert!(ask(None, SURE, &["9"]).unwrap_err().msg().contains("no clip"));
        assert!(ask(None, 99, &[]).unwrap_err().msg().contains("0.99 sure or more"));
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
