//! Encoder profiles of an older server, once proxies became H.264 only (PLAN.md D82). A
//! profile that made proxies of another format goes on as a file for people, under its own
//! name. Run by the update of an older server, and by serve when it starts, as a new package
//! alone runs no update; the second time there is nothing left to do.

use crate::config::Config;
use crate::error::{Error, Result};
use crate::layout::SHARED_FILE;
use crate::profile_edit::{self as pe, Draft, Entry, ProfileKind};
use crate::profiles::{self, FOR_PEOPLE, PROXY_LOCK};
use crate::textfile::{atomic_write_mode, set_keys};

/// The HQ profile that shipped until now, H.265, and the one that takes its place.
const OLD_HQ: &str = "hevc-hq";
const HQ: &str = "default-hq";
/// `OLD_HQ` as each build shipped it (SHA-256): one of these is nobody's own work.
const OLD_HQ_SHIPPED: [&str; 3] = [
    "6d76318c359c0a992e34f91e3485c9b86359ebbfc55f39c849bd6f7c3414d54b",
    "8c5e02e546f068c94ffba2c0a70df0e9e9c7af55765a4c7b618376630eb5073d",
    "68dc44b3b6162655138b87a4c201960fefe18734f557180444f4d0b6b498e557",
];
const BY: &str = "the update";

/// Put right every profile that breaks the lock of proxies; a line each, logged too. One
/// that could not be changed is said, and still refused by whoever reads it.
pub fn proxies_are_h264(cfg: &Config) -> Vec<String> {
    let log = crate::log::Log::new(&cfg.paths.logs);
    let mut said = Vec::new();
    let broken = pe::list(ProfileKind::Encoder, &cfg.paths.encoders);
    for e in broken.iter().filter(|e| e.problem.as_deref() == Some(PROXY_LOCK)) {
        match put_right(cfg, e) {
            Ok(lines) => {
                lines.iter().for_each(|l| log.info("profiles", l));
                said.extend(lines);
            }
            Err(why) => {
                let line = format!("{}: could not be made a file for people: {}", e.id, why.msg());
                log.warn("profiles", &line);
                said.push(line);
            }
        }
    }
    said
}

/// The profile that stands in for `id`, which the update removed: a job may still name it.
pub fn successor(id: &str) -> Option<&'static str> {
    (id == OLD_HQ).then_some(HQ)
}

fn put_right(cfg: &Config, e: &Entry) -> Result<Vec<String>> {
    let mut d = Draft::open(ProfileKind::Encoder, &e.path)?;
    if e.id == OLD_HQ && OLD_HQ_SHIPPED.contains(&crate::hash::sha256_hex(d.original.as_bytes()).as_str()) {
        let new = ship_hq(cfg)?;
        std::fs::remove_file(&e.path)?;
        return Ok(vec![format!("{OLD_HQ}: gone, as {new}")]);
    }
    let why = match d.value("codec") {
        "libx264" | "h264_vaapi" => "it is not MP4 with AAC sound",
        _ => "it is not H.264, 8-bit",
    };
    if let Some(shipped) = library_profile(cfg, &e.id) {
        // Every mag's proxies need this one: it is made whole, and what was here gets a name.
        let own = free_id(cfg, &e.id)?;
        let mut copy = Draft::create(ProfileKind::Encoder, &cfg.paths.encoders, &own, Some(&d))?;
        copy.set("type", FOR_PEOPLE).map_err(Error::new)?;
        pe::save(cfg, &copy, BY)?;
        let named = [("name".to_string(), e.id.clone()), ("id".to_string(), e.id.clone())];
        atomic_write_mode(&e.path, set_keys(shipped, &named).as_bytes(), SHARED_FILE)?;
        return Ok(vec![
            format!("{own}: now a file for people ({why}); it was {}", e.id),
            format!("{}: makes the proxies again as Magvault ships it", e.id),
        ]);
    }
    d.set("type", FOR_PEOPLE).map_err(Error::new)?;
    pe::save(cfg, &d, BY)?;
    let mut said = vec![format!("{}: now a file for people ({why})", e.id)];
    if e.id == OLD_HQ {
        said.push(ship_hq(cfg)?);
    }
    Ok(said)
}

/// The new HQ profile, unless there is one of that name.
fn ship_hq(cfg: &Config) -> Result<String> {
    let path = cfg.paths.encoders.join(format!("{HQ}.enc"));
    if !path.exists() {
        atomic_write_mode(&path, shipped(HQ)?.as_bytes(), SHARED_FILE)?;
    }
    Ok(format!("{HQ} makes the HQ proxies now, in H.264"))
}

fn shipped(id: &str) -> Result<&'static str> {
    crate::init::starter_encoder(&format!("{id}.enc")).ok_or_else(|| Error::new(format!("no {id} in this build")))
}

/// The shipped profile that stands in for `id`, when the 320p proxies are made with `id`.
fn library_profile(cfg: &Config, id: &str) -> Option<&'static str> {
    const CPU: &str = "default-320p";
    const GPU: &str = "default-320p-gpu";
    let s = &cfg.settings;
    let of = |set: &Option<String>, default: &'static str| {
        (id == default || set.as_deref() == Some(id)).then(|| shipped(default).ok()).flatten()
    };
    of(&s.default_profile_320p, CPU).or_else(|| of(&s.default_profile_320p_gpu, GPU))
}

/// `<id>-own`, or the first with a number that is free.
fn free_id(cfg: &Config, id: &str) -> Result<String> {
    let free = |t: &String| profiles::valid_id(t) && !cfg.paths.encoders.join(format!("{t}.enc")).exists();
    let own = format!("{id}-own");
    let numbered = (2..100).map(|n| format!("{own}{n}"));
    std::iter::once(own.clone())
        .chain(numbered)
        .find(free)
        .ok_or_else(|| Error::new(format!("no free name for the old {id}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit;

    /// H.265 as `hevc-hq` was, under another name, with a comment of its maker.
    fn hevc(id: &str, kind: &str) -> String {
        format!(
            "format: magvault-encoder/1\n# ours\nname: {id}\nid: {id}\ntype: {kind}\ncodec: libx265\nheight: source\n\
             rate_control: bitrate\nbitrate: 40M\naudio_codec: aac\ncontainer: mp4\n"
        )
    }

    #[test]
    fn a_shipped_h265_hq_gives_way_to_the_h264_one() {
        let s = testkit::server("prof-lock-shipped");
        let dir = &s.cfg.paths.encoders;
        // The first one that shipped, as an installed server has it.
        let old = "name: hevc-hq\nid: hevc-hq\ntype: hq\ncodec: libx265\nheight: source\nrate_control: bitrate\n\
                   bitrate: 40M\npreset: medium\naudio_codec: aac\naudio_bitrate: 192k\ncontainer: mp4\n\n\
                   **Rules enforced at encode time (not editable)**\n";
        std::fs::write(dir.join("hevc-hq.enc"), old).unwrap();
        std::fs::remove_file(dir.join("default-hq.enc")).unwrap();
        let said = proxies_are_h264(&s.cfg);
        assert_eq!(said, ["hevc-hq: gone, as default-hq makes the HQ proxies now, in H.264"]);
        assert!(!dir.join("hevc-hq.enc").exists());
        assert_eq!(std::fs::read_to_string(dir.join("default-hq.enc")).unwrap(), shipped(HQ).unwrap());
        assert!(proxies_are_h264(&s.cfg).is_empty(), "nothing the second time");
    }

    #[test]
    fn a_profile_somebody_made_stays_as_a_file_for_people() {
        let s = testkit::server("prof-lock-own");
        let dir = &s.cfg.paths.encoders;
        let put = |id: &str, kind: &str| std::fs::write(dir.join(format!("{id}.enc")), hevc(id, kind)).unwrap();
        put("client-review", "hq");
        put("hevc-hq", "hq");
        put("master", "custom");
        let mov = shipped(HQ).unwrap().replace("default-hq", "quick").replace("container: mp4", "container: mov");
        std::fs::write(dir.join("quick.enc"), mov).unwrap();
        let said = proxies_are_h264(&s.cfg);
        assert_eq!(
            said,
            [
                "client-review: now a file for people (it is not H.264, 8-bit)",
                "hevc-hq: now a file for people (it is not H.264, 8-bit)",
                "default-hq makes the HQ proxies now, in H.264",
                "quick: now a file for people (it is not MP4 with AAC sound)",
            ]
        );
        let now = std::fs::read_to_string(dir.join("client-review.enc")).unwrap();
        assert_eq!(now, hevc("client-review", "custom"), "only its type changed");
        assert_eq!(std::fs::read_to_string(dir.join("master.enc")).unwrap(), hevc("master", "custom"), "untouched");
        let all = profiles::load_encoders(dir);
        assert!(all.invalid.is_empty(), "{:?}", all.invalid);
        assert!(testkit::log_text(&s.cfg.paths.logs).contains("client-review: now a file for people"));
        assert!(proxies_are_h264(&s.cfg).is_empty());
    }

    #[test]
    fn the_library_keeps_a_profile_that_makes_its_proxies() {
        let mut s = testkit::server("prof-lock-library");
        s.cfg.settings.default_profile_320p_gpu = Some("our-card".into());
        let dir = s.cfg.paths.encoders.clone();
        let own = hevc("default-320p", "320p");
        std::fs::write(dir.join("default-320p.enc"), &own).unwrap();
        std::fs::write(dir.join("default-320p-own.enc"), hevc("default-320p-own", "custom")).unwrap();
        let card = hevc("our-card", "320p").replace("libx265", "hevc_vaapi");
        std::fs::write(dir.join("our-card.enc"), card).unwrap();
        let said = proxies_are_h264(&s.cfg);
        assert_eq!(said.len(), 4, "{said:?}");
        assert_eq!(said[0], "default-320p-own2: now a file for people (it is not H.264, 8-bit); it was default-320p");
        assert_eq!(said[3], "our-card: makes the proxies again as Magvault ships it");
        assert_eq!(std::fs::read_to_string(dir.join("default-320p.enc")).unwrap(), shipped("default-320p").unwrap());
        let kept = std::fs::read_to_string(dir.join("default-320p-own2.enc")).unwrap();
        assert!(kept.contains("# ours\n") && kept.contains("codec: libx265\n"), "{kept}");
        let all = profiles::load_encoders(&dir).profiles;
        let ours = all.iter().find(|p| p.id == "our-card").unwrap();
        assert!(ours.library() && ours.codec == "h264_vaapi");
        assert!(proxies_are_h264(&s.cfg).is_empty());
    }
}
