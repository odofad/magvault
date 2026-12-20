//! `magvault cards`: the camera cards mounted now, and on a client each card's dump status
//! (PLAN.md "Card dump status"). `--details`: what Ingest's card pane shows (rulebook §20,
//! parity gap G2): shoot date, clips and size, frame rate, resolution and GOP, mixed
//! cameras, a missing ffprobe. Read-only.

use super::args::{scan_roots, Cli};
use crate::client::staging;
use crate::error::Result;
use crate::{camera_meta, cardinfo, config, discover, fieldset, probe, profiles, time, util};

/// `magvault cards [--details] [--scan-root <dir>]`.
pub(super) fn run(cli: &mut Cli) -> Result<()> {
    let roots = scan_roots(cli);
    let details = cli.flag(&["--details"]);
    cli.reject_unknown(&["--details"])?;
    let mut client_cfg = None;
    let cams = match config::resolve_dir(cli.config.as_deref()) {
        Ok(dir) => match config::read_mode(&dir)? {
            config::Mode::Server => profiles::load_cameras(&config::load(&dir)?.paths.cameras).profiles,
            config::Mode::Client => {
                let cc = config::load_client(&dir)?;
                let cams = profiles::load_cameras(&cc.cameras).profiles;
                client_cfg = Some(cc);
                cams
            }
        },
        Err(_) => Vec::new(),
    };
    let cards = discover::find_cards(&discover::volumes(&roots), &cams);
    if cards.is_empty() {
        println!("no camera card detected");
    }
    // Client: the dump status of each card (PLAN.md "Card dump status").
    let dump = client_cfg.as_ref().map(|cc| {
        let ledger = staging::dumps(cc);
        let sets = fieldset::sets(&fieldset::drives(&roots));
        cards
            .iter()
            .map(|c| staging::card_status(&ledger, c.fingerprint.as_deref(), c.identity.as_deref(), &cc.staging, &sets))
            .collect::<Vec<_>>()
    });
    for (i, c) in cards.iter().enumerate() {
        println!("{:>2}  {}", i + 1, c.line());
        if let Some(d) = dump.as_ref().and_then(|v| v.get(i)) {
            let colour = match d {
                staging::DumpStatus::NotDumped => "red",
                staging::DumpStatus::Safe { .. } => "green",
                _ => "yellow",
            };
            let note = match d {
                staging::DumpStatus::Matches { folder } => {
                    format!(" (mag {folder}, from another volume)")
                }
                _ => String::new(),
            };
            println!("    dump: {} [{colour}]{note}", d.text());
        }
        if details {
            let display = client_cfg.as_ref().map(|cc| cc.display).unwrap_or_default();
            for line in detail_lines(&c.volume.mount, &display) {
                println!("    {line}");
            }
        }
    }
    Ok(())
}

/// A card's summary, as Ingest's card pane shows it (the card is probed, nothing copied).
fn detail_lines(mount: &std::path::Path, display: &time::DisplayStyle) -> Vec<String> {
    let ffprobe = probe::ffprobe_available();
    let p = match probe::probe(mount, ffprobe) {
        Ok(p) => p,
        Err(e) => return vec![format!("cannot read the card: {}", util::esc(e.msg()))],
    };
    let sm = cardinfo::summarize(&p);
    let mut l = vec![
        format!("shoot date  {}", sm.shoot_range(display).unwrap_or_else(|| "unknown".into())),
        format!("clips       {}", sm.clips),
        format!("total size  {}", util::human(sm.bytes)),
        format!("frame rate  {}", sm.fps_label()),
        format!("resolution  {}", sm.res_label()),
        format!("GOP         {}", sm.gop_label()),
    ];
    let hints = camera_meta::read(&p);
    if hints.len() > 1 {
        let models: Vec<String> = hints.iter().map(|h| h.model.clone()).collect();
        l.push(format!(
            "WARNING: more than one camera on this card: {}. One mag is one camera; ingest asks first.",
            models.join(", ")
        ));
    }
    if !ffprobe {
        l.push("WARNING: ffprobe not found: frame rate, resolution, GOP and clip times are not read".into());
    }
    l
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cards_details_are_its_summary_and_a_card_that_cannot_be_read_says_so() {
        let dir = crate::testkit::scratch("cli-cards-details");
        let clips = dir.join("CARD/PRIVATE/M4ROOT/CLIP");
        std::fs::create_dir_all(&clips).unwrap();
        std::fs::write(clips.join("C0001.MP4"), vec![0u8; 1000]).unwrap();
        std::fs::write(clips.join("C0002.MP4"), vec![0u8; 500]).unwrap();
        let l = detail_lines(&dir.join("CARD"), &time::DisplayStyle::default());
        assert!(l[0].starts_with("shoot date  "), "{l:?}");
        assert_eq!(l[1..3], ["clips       2".to_string(), format!("total size  {}", util::human(1500))]);
        for (i, label) in [(3, "frame rate  "), (4, "resolution  "), (5, "GOP         ")] {
            assert!(l[i].starts_with(label), "{l:?}");
        }
        let gone = detail_lines(&dir.join("NO-CARD"), &time::DisplayStyle::default());
        assert_eq!(gone.len(), 1);
        assert!(gone[0].starts_with("cannot read the card: "), "{gone:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
