//! `magvault logging proxies` on a client (PLAN.md D41): the mags whose proxies are in the
//! client's cache, and all of one mag's proxies fetched before a trip.

use super::logging::mag;
use crate::client::logging;
use crate::client::proxies::{Cache, Fetcher, Step, Want};
use crate::config::ClientConfig;
use crate::error::{Error, Result};
use crate::util::{esc, human};
use std::process::ExitCode;

/// How proxies are fetched, how full the cache is, and its mags, the one that goes first first.
pub(super) fn lines(cc: &ClientConfig) -> Result<Vec<String>> {
    let cache = Cache::of(cc);
    let held = cache.held()?;
    let bytes = held.iter().map(|h| h.bytes).sum();
    let mut out = vec![
        format!("fetch    {}", cc.playing.fetch.label()),
        format!("cache    {}", esc(&cache.root().display().to_string())),
        format!("holds    {} of {} GB", human(bytes), cc.playing.limit_gb),
    ];
    let mags = logging::load(cc).mags;
    for h in held {
        let name = mags.iter().find(|m| m.mag.folder == h.folder).map_or(&h.folder, |m| &m.name);
        out.push(format!("{:>10}  {}", human(h.bytes), esc(name)));
    }
    Ok(out)
}

/// Fetch every proxy of a mag. Exit 1 when some did not come.
pub(super) fn fetch(cc: &ClientConfig, key: &str) -> Result<ExitCode> {
    let mut fetcher = Fetcher::new(cc).ok_or_else(|| Error::new("no server configured".to_string()))?;
    if logging::none_yet(cc) {
        logging::fetch(cc, &super::outbox::server(cc)?)?;
    }
    let data = logging::load(cc);
    if let Some(e) = &data.error {
        bail!("{e}");
    }
    let m = mag(&data.mags, key)?;
    let open = logging::load_clips(cc, &m.mag)?;
    let all: Vec<String> = open.clips.iter().filter_map(|c| open.proxies.get(&c.id).cloned()).collect();
    fetcher.catalogue(logging::mirrored(cc)?);
    // Whoever logs a mag, its proxies stay: the TUI may be playing them.
    let logged = data.mags.iter().filter(|m| m.claim.is_some()).map(|m| m.mag.folder.clone()).collect();
    fetcher.want_all(Want { mag: all.clone(), logging: logged });
    let (cache, mut lacking) = (Cache::of(cc), 0);
    while all.iter().filter(|r| !cache.has(r)).count() > lacking {
        crate::interrupt::check()?;
        match fetcher.step()? {
            Step::Went(room) if room.full => {
                bail!("the proxy cache is full, and every mag in it has to stay (see `magvault settings`)")
            }
            Step::Missing { rel, why } => {
                lacking += 1;
                println!("not fetched: {}: {}", esc(&rel), esc(&why));
            }
            Step::Idle => break,
            _ => {}
        }
    }
    let here = all.iter().filter(|r| cache.has(r)).count();
    println!("{here} of {} clips of {} have their proxy here", open.clips.len(), esc(&m.name));
    Ok(if lacking > 0 { ExitCode::from(1) } else { ExitCode::SUCCESS })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_cache_says_how_it_fills() {
        let cc = ClientConfig::for_tests(&crate::testkit::scratch("cli-logproxies"));
        let said = lines(&cc).unwrap();
        assert_eq!((said.len(), said[0].as_str()), (3, "fetch    as you play"));
        assert!(said[2].ends_with(" of 50 GB"), "{}", said[2]);
        assert!(fetch(&cc, "x").unwrap_err().msg().contains("no server"));
        let _ = std::fs::remove_dir_all(&cc.dir);
    }
}
