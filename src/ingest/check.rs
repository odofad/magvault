//! The check stage, before anything is copied: the tools, the source (a card, not a
//! Magvault folder or root), the probe, the details the operator confirms (camera, format,
//! gamma, gamut, shoot day), mixed cameras, the project's requirements, the summary, and
//! the free space.

use super::picture::{Known, Settled};
use super::*;

pub fn require_tool(name: &str, args: &[&str], why: &str) -> Result<()> {
    match Cmd::new(name).args(args).timeout(cmd::QUICK).output() {
        Ok(o) if o.status.success() => Ok(()),
        _ => Err(Error::new(format!("`{name}` not found or not working: {why}"))),
    }
}

/// Canonical source directory. Refuses sources that overlap a Magvault root and folders
/// that already are Magvault mags (they hold `magcard.txt` / `ascmhl/`).
pub fn check_source(source: &Path, roots: &[&Path]) -> Result<PathBuf> {
    let src = std::fs::canonicalize(source).ctx(format!("source {}", esc(&source.display().to_string())))?;
    if !src.is_dir() {
        crate::bail!("source {} is not a directory", esc(&src.display().to_string()));
    }
    for root in roots {
        if let Ok(r) = std::fs::canonicalize(root) {
            if src.starts_with(&r) || r.starts_with(&src) {
                crate::bail!(
                    "source {} overlaps the Magvault root {}; ingest from a card or a separate folder",
                    esc(&src.display().to_string()),
                    r.display()
                );
            }
        }
    }
    if src.join(magcard::FILE_NAME).exists() || src.join(mhl::DIR).is_dir() {
        crate::bail!(
            "source {} already contains {} or {}/ — it looks like a Magvault mag folder, not a card. \
             Mags on a field backup set go to the server by themselves.",
            esc(&src.display().to_string()),
            magcard::FILE_NAME,
            mhl::DIR
        );
    }
    if src.join(crate::fieldset::FILE).exists() {
        crate::bail!("source {} is a Magvault field backup drive, not a card", esc(&src.display().to_string()));
    }
    Ok(src)
}

pub fn load_cameras_logged(dir: &Path, log: &Log, ui: &dyn Ui) -> Vec<CameraProfile> {
    let cams = profiles::load_cameras(dir);
    for (p, e) in &cams.invalid {
        ui.say(&format!("warning: camera profile {} ignored: {e}", p.display()));
        log.warn("ingest", &format!("camera profile {} ignored: {e}", p.display()));
    }
    cams.profiles
}

pub fn probe_source(src: &Path, ui: &dyn Ui) -> Result<Probe> {
    ui.say(&format!("probing {} …", esc(&src.display().to_string())));
    let probe = probe::probe(src, true)?;
    for missing in probe::missing_tools(Some(&probe)) {
        ui.say(&format!("WARNING: {missing}"));
    }
    if probe.files.is_empty() {
        crate::bail!("nothing to ingest: {} contains no files", esc(&src.display().to_string()));
    }
    for c in &probe.clips {
        if let Some(e) = &c.info.probe_error {
            ui.say(&format!("warning: ffprobe could not read {}: {}", esc(&probe.files[c.file].rel), esc(e)));
        }
    }
    Ok(probe)
}

/// The value given, or else the one found; only from the camera's own list.
fn pick(
    cam: &CameraProfile,
    what: &str,
    given: &Option<String>,
    list: &[String],
    found: Settled,
) -> Result<(String, Known)> {
    let (v, known) = match given {
        Some(v) => (v.clone(), Known::Given),
        None => (found.value, found.known),
    };
    if !list.contains(&v) {
        crate::bail!("{what} {v:?} is not offered by camera profile {} (choose one of: {})", cam.id, list.join(", "));
    }
    Ok((v, known))
}

/// The format, the gamma and the gamut. They are facts of video: a photo mag has none (D40).
fn picture_details(a: &Args, probe: &Probe, cam: &CameraProfile, kind: &str) -> Result<[(String, Known); 3]> {
    let given = [("format", &a.format), ("gamma", &a.gamma), ("gamut", &a.gamut)];
    if kind == MagKind::Photo.as_str() {
        if let Some((what, _)) = given.iter().find(|(_, v)| v.as_ref().is_some_and(|v| !v.is_empty())) {
            crate::bail!("this card holds photos only: photos have no {what}");
        }
        return Ok([(); 3].map(|()| (String::new(), Known::Card)));
    }
    let says = super::picture::read(probe);
    Ok([
        pick(cam, "format", &a.format, &cam.file_formats, says.format(cam))?,
        pick(cam, "gamma", &a.gamma, &cam.gamma, says.gamma(cam))?,
        pick(cam, "gamut", &a.gamut, &cam.gamut, says.gamut(cam))?,
    ])
}

/// Camera, format, gamma, gamut, shoot day and notes: from flags, else guessed; values
/// only from the camera profile (PLAN.md "Camera profiles").
pub fn choose_details(a: &Args, probe: &Probe, cams: &[CameraProfile], src: &Path) -> Result<Details> {
    let card_hints = crate::camera_meta::read(probe);
    let mixed: Vec<String> =
        if card_hints.len() > 1 { card_hints.iter().map(|h| h.model.clone()).collect() } else { Vec::new() };
    let hints = match &a.model {
        Some(m) => {
            vec![crate::camera_meta::Hint { model: crate::camera_meta::normalise(m), source: "given by the operator" }]
        }
        None => card_hints,
    };
    let model_hint = crate::camera_meta::describe(&hints).map(|h| h.replace('|', "/"));
    if let Some(h) = &model_hint {
        check_card_field("model hint", h)?;
    }
    let cam = choose_camera(a, probe, cams, &hints)?.clone();
    let facts = super::facts::card_facts(probe);
    let [(file_format, k_format), (gamma, k_gamma), (gamut, k_gamut)] = picture_details(a, probe, &cam, &facts.kind)?;
    let (shoot_date, shoot_src) = match &a.shoot_date {
        Some(d) => {
            if time::parse_date(d).is_none() {
                crate::bail!("--shoot-date {d:?} must be a real date in the form YYYY-MM-DD");
            }
            (d.clone(), "given")
        }
        None => probe::guess_shoot_day(probe)
            .ok_or_else(|| Error::new("cannot guess the shoot day; pass --shoot-date YYYY-MM-DD".into()))?,
    };
    let notes = a.notes.clone().unwrap_or_default();
    check_card_field("--notes", &notes)?;
    let source_label = src.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    check_card_field("source folder name", &source_label)?;
    Ok(Details {
        cam,
        file_format,
        gamma,
        gamut,
        known: [k_format, k_gamma, k_gamut],
        shoot_date,
        shoot_src,
        notes,
        source_label,
        model_hint,
        mixed,
        facts,
        folder: String::new(),
        mag_uuid: String::new(),
    })
}

/// One mag is one camera (PLAN.md "Mag rules"). A card whose live media names more than
/// one camera is never ingested silently: the operator is warned and asked; `--yes`
/// refuses unless `--mixed-ok` is given.
/// A card with neither clips nor photos (licence files, a card the camera only formatted): its files are kept
/// as a mag only after a deliberate yes, or with `--allow-empty`; `--yes` alone refuses
/// (owner, 21 December 2026). Before anything is copied.
///
/// # Errors
/// Refused, or the operator said no.
pub fn confirm_clips(a: &Args, probe: &Probe, ui: &dyn Ui) -> Result<()> {
    if !probe.clips.is_empty() {
        return Ok(());
    }
    let msg = "no clips and no photos on this card: only its files would be kept (no 320p proxies, nothing to log)";
    if a.allow_empty {
        ui.say(&format!("WARNING: {msg} (accepted with --allow-empty)"));
        return Ok(());
    }
    if a.yes {
        crate::bail!("{msg}. Nothing copied. Pass --allow-empty to ingest its files anyway.");
    }
    ui.say(&format!("WARNING: {msg}."));
    if !ui.confirm("Ingest its files as a mag anyway?")? {
        crate::bail!("cancelled (no clips); nothing was written");
    }
    Ok(())
}

pub fn confirm_mixed(a: &Args, d: &Details, ui: &dyn Ui) -> Result<()> {
    if d.mixed.is_empty() {
        return Ok(());
    }
    let msg = format!(
        "this card holds clips from more than one camera ({}); one mag is one camera, and the whole card would become one mag labelled {}",
        d.mixed.join(", "),
        d.cam.name
    );
    if a.mixed_ok {
        ui.say(&format!("WARNING: {msg} (accepted with --mixed-ok)"));
        return Ok(());
    }
    if a.yes {
        crate::bail!(
            "{msg}. Nothing copied. Split the card by camera, or pass --mixed-ok to ingest it as one mag anyway."
        );
    }
    ui.say(&format!("WARNING: {msg}."));
    if !ui.confirm("Ingest the whole card as one mag anyway?")? {
        crate::bail!("cancelled (mixed cameras); nothing was written");
    }
    Ok(())
}

/// The project's requirements and how the card compares (PLAN.md "Project requirements
/// warning"). Not a hard stop.
pub fn check_requirements(req: &Requirements, probe: &Probe) -> (Summary, Check) {
    let s = cardinfo::summarize(probe);
    let c = req.check(&s);
    (s, c)
}

/// The summary's line for a card with neither clips nor photos: its files are kept, nothing more.
pub const NO_CLIPS: &str =
    "WARNING     no clips and no photos on this card: only its files are kept (no 320p proxies, nothing to log)";

/// Summary lines for the confirmation: the card's frame rate / resolution / GOP and, when
/// the project has requirements, the result.
pub fn requirement_lines(req: &Requirements, s: &Summary, c: &Check) -> Vec<String> {
    if s.only_photos() {
        return vec![format!("card        {}", s.media())];
    }
    let mut v = vec![format!("card        {} · {} · {}", s.fps_label(), s.res_label(), s.gop_label())];
    if s.clips == 0 {
        v.push(NO_CLIPS.to_string());
    }
    if !req.is_empty() {
        v.push(format!("requires    {}", req.display()));
        // "Meets" only for what was checked: nothing is checked on a card with no clips.
        let required = [req.fps.is_some(), req.res.is_some(), req.gop.is_some()].into_iter().filter(|r| *r).count();
        if s.clips == 0 {
            v.push("            not checked: no clips on this card".to_string());
            return v;
        }
        if c.ok() {
            if c.unchecked.is_empty() {
                v.push("            card meets the project requirements".to_string());
            } else if c.unchecked.len() < required {
                v.push("            card meets the requirements that could be checked".to_string());
            }
        } else {
            v.push(format!(
                "WARNING     {} ({}). Not a hard stop; logged to the project.",
                cardinfo::WARNING,
                c.line()
            ));
        }
        if !c.unchecked.is_empty() {
            v.push(format!("            not checked: {}", c.unchecked.join(", ")));
        }
    }
    v
}

/// The confirmation summary (stderr). `extra` lines go after the project line.
pub fn print_summary(
    src: &Path,
    probe: &Probe,
    a: &Args,
    d: &Details,
    project: &ProjectChoice,
    extra: &[String],
    ui: &dyn Ui,
) {
    let media = probe.files.iter().filter(|f| f.role == Role::Media).count();
    let sidecars = probe.files.iter().filter(|f| f.role == Role::Sidecar).count();
    ui.say("");
    ui.say(&format!("  source      {}", esc(&src.display().to_string())));
    ui.say(&format!(
        "  files       {} ({}, {}, {} other) · {}",
        probe.files.len(),
        cardinfo::summarize(probe).media(),
        util::count(sidecars, "sidecar"),
        probe.files.len() - media - sidecars,
        human(probe.total_bytes)
    ));
    let guessed = |given: bool| if given { "" } else { "  (guessed)" };
    ui.say(&format!("  camera      {} [{}]{}", d.cam.name, d.cam.id, guessed(a.camera.is_some())));
    if let Some(h) = &d.model_hint {
        ui.say(&format!("  model hint  {h}  — confirm, or pass --model <name>"));
    }
    let picture = [("format", &d.file_format), ("gamma", &d.gamma), ("gamut", &d.gamut)];
    for ((what, v), known) in picture.iter().zip(d.known).filter(|((_, v), _)| !v.is_empty()) {
        ui.say(&format!("  {what:<10}  {v}{}", known.note()));
    }
    ui.say(&format!(
        "  shoot day   {}{}",
        d.shoot_date,
        if d.shoot_src == "given" { String::new() } else { format!("  (guessed: {})", d.shoot_src) }
    ));
    ui.say(&format!("  project     {}", project.summary_line()));
    if !d.notes.is_empty() {
        ui.say(&format!("  notes       {}", d.notes));
    }
    for l in extra {
        ui.say(&format!("  {l}"));
    }
    ui.say("");
}

/// Free space on the filesystem of `dir`: `bytes` plus 1 % plus `extra`.
pub fn check_space(dir: &Path, bytes: u64, extra: u64) -> Result<()> {
    let need = bytes + bytes / 100 + extra;
    let avail = util::free_bytes(dir)?;
    if avail < need {
        crate::bail!(
            "not enough space in {}: need {} (card {} + margin), {} free",
            dir.display(),
            human(need),
            human(bytes),
            human(avail)
        );
    }
    Ok(())
}

fn choose_camera<'a>(
    a: &Args,
    probe: &Probe,
    cams: &'a [CameraProfile],
    hints: &[crate::camera_meta::Hint],
) -> Result<&'a CameraProfile> {
    let available = || cams.iter().map(|c| c.id.as_str()).collect::<Vec<_>>().join(", ");
    if cams.is_empty() {
        crate::bail!("no valid camera profiles; ingest can only offer values from existing profiles (missing profile? admin only)");
    }
    match &a.camera {
        Some(id) => cams
            .iter()
            .find(|c| &c.id == id)
            .ok_or_else(|| Error::new(format!("camera profile {id:?} not found (available: {})", available()))),
        None => crate::discover::guess_camera(probe, cams, hints).map_err(|why| {
            Error::new(format!("camera missing: {why}; pass --camera <profile id> (available: {})", available()))
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{card, details, existing, fps, REAL};
    use super::*;
    use crate::testkit;
    use crate::ui::tests::Recorder;

    #[test]
    fn a_card_is_accepted_and_magvault_folders_or_roots_are_refused_as_sources() {
        let dir = testkit::scratch("ingest-source");
        let card = card(&dir);
        let mags = dir.join("mags");
        std::fs::create_dir_all(mags.join("inside")).unwrap();
        assert_eq!(check_source(&card, &[&mags]).unwrap(), std::fs::canonicalize(&card).unwrap());
        assert!(check_source(&dir.join("missing"), &[]).is_err());
        assert!(check_source(&card.join("PRIVATE/XDROOT/Clip/Clip0001.MXF"), &[]).is_err(), "a file");
        assert!(check_source(&mags.join("inside"), &[&mags]).is_err(), "inside a Magvault root");
        assert!(check_source(&dir, &[&mags]).is_err(), "a Magvault root inside the source");
        for marker in [magcard::FILE_NAME, crate::fieldset::FILE] {
            let d = dir.join(format!("with-{marker}"));
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(d.join(marker), "x").unwrap();
            assert!(check_source(&d, &[]).is_err(), "{marker}: a mag or a field backup drive, not a card");
        }
        let d = dir.join("with-mhl");
        std::fs::create_dir_all(d.join(mhl::DIR)).unwrap();
        assert!(check_source(&d, &[]).is_err(), "an ascmhl/ folder: a mag");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn details_default_to_the_camera_profile_and_only_take_values_it_offers() {
        let s = testkit::server("ingest-details");
        let card = card(&s.root);
        let probe = probe::probe(&card, false).unwrap();
        let cams = profiles::load_cameras(&s.cfg.paths.cameras).profiles;
        let base =
            Args { camera: Some("sony-pxw-fs5".into()), shoot_date: Some("2026-12-01".into()), ..Default::default() };
        let d = choose_details(&base, &probe, &cams, &card).unwrap();
        assert_eq!(
            (d.cam.id.as_str(), d.file_format.as_str(), d.gamma.as_str(), d.gamut.as_str()),
            ("sony-pxw-fs5", "XAVC HD", "Rec.709", "Rec.709"),
            "the profile's defaults"
        );
        assert_eq!((d.shoot_date.as_str(), d.shoot_src, d.source_label.as_str()), ("2026-12-01", "given", "CARD"));
        let given = Args { gamma: Some("S-Log2".into()), model: Some("PXW-FS5".into()), ..base.clone() };
        let d = choose_details(&given, &probe, &cams, &card).unwrap();
        assert_eq!(d.gamma, "S-Log2");
        assert!(d.model_hint.is_some(), "--model becomes the model hint");
        for bad in [
            Args { format: Some("ProRes".into()), ..base.clone() },
            Args { gamma: Some("S-Log3".into()), ..base.clone() },
            Args { gamut: Some("S-Gamut3".into()), ..base.clone() },
            Args { shoot_date: Some("2026-02-30".into()), ..base.clone() },
            Args { notes: Some("a | b".into()), ..base.clone() },
            Args { camera: Some("no-such-camera".into()), ..base.clone() },
        ] {
            assert!(choose_details(&bad, &probe, &cams, &card).is_err(), "{bad:?}");
        }
        assert!(choose_details(&base, &probe, &[], &card).is_err(), "no camera profiles at all");
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn a_card_with_no_clips_is_asked_about_and_refused_with_yes_alone() {
        let dir = testkit::scratch("ingest-no-clips");
        let card = dir.join("CARD/PMBP");
        std::fs::create_dir_all(&card).unwrap();
        std::fs::write(card.join("LICENSE.TXT"), b"licence").unwrap();
        let empty = probe::probe(&dir.join("CARD"), false).unwrap();
        assert!(empty.clips.is_empty());
        let yes = Args { yes: true, ..Default::default() };
        let e = confirm_clips(&yes, &empty, &Recorder::default()).unwrap_err().into_msg();
        assert!(
            e.starts_with("no clips and no photos on this card")
                && e.ends_with("Pass --allow-empty to ingest its files anyway.")
        );
        assert!(confirm_clips(&Args { allow_empty: true, ..yes.clone() }, &empty, &Recorder::default()).is_ok());
        for (answer, ok) in [(true, true), (false, false)] {
            let ui = Recorder { answer: Some(answer), ..Default::default() };
            assert_eq!(confirm_clips(&Args::default(), &empty, &ui).is_ok(), ok, "answered {answer}");
            assert_eq!(ui.questions.lock().unwrap()[0], "Ingest its files as a mag anyway?");
        }
        let with_clips = probe::probe(&super::super::tests::card(&dir), false).unwrap();
        assert!(confirm_clips(&yes, &with_clips, &Recorder::default()).is_ok(), "a card with clips: nothing asked");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_card_of_several_cameras_needs_mixed_ok_when_nobody_is_asked() {
        let s = testkit::server("ingest-mixed");
        let mut d = details(&s);
        let yes = Args { yes: true, ..Default::default() };
        assert!(confirm_mixed(&yes, &d, &Recorder::default()).is_ok(), "one camera");
        d.mixed = vec!["PXW-FS5".into(), "ILME-FX6".into()];
        assert!(confirm_mixed(&yes, &d, &Recorder::default()).is_err(), "--yes alone refuses");
        assert!(confirm_mixed(&Args { mixed_ok: true, ..yes }, &d, &Recorder::default()).is_ok());
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn the_summary_and_the_mixed_card_question_reach_the_operator_through_the_ui() {
        let s = testkit::server("ingest-summary-ui");
        let mut d = details(&s);
        let src = card(&s.root);
        let probe = probe::probe(&src, false).unwrap();
        let ui = Recorder::default();
        d.known[1] = Known::Guess;
        print_summary(&src, &probe, &Args::default(), &d, &existing(REAL, Kind::Real), &["route  x".into()], &ui);
        let lines = ui.lines.lock().unwrap().clone();
        assert_eq!((lines.first().map(String::as_str), lines.last().map(String::as_str)), (Some(""), Some("")));
        assert!(lines.contains(&format!("  source      {}", src.display())), "{lines:#?}");
        assert!(lines.iter().any(|l| l.starts_with("  files       3 (2 clips, 1 sidecar, 0 other) · ")), "{lines:#?}");
        assert!(lines.contains(&"  gamma       S-Log2  (guessed)".to_string()), "{lines:#?}");
        assert!(lines.contains(&"  notes       B cam".to_string()), "{lines:#?}");
        assert!(lines.contains(&"  route  x".to_string()), "{lines:#?}");
        assert!(ui.questions.lock().unwrap().is_empty(), "the summary asks nothing");

        d.mixed = vec!["PXW-FS5".into(), "ILME-FX6".into()];
        for (answer, ok) in [(true, true), (false, false)] {
            let ui = Recorder { answer: Some(answer), ..Default::default() };
            assert_eq!(confirm_mixed(&Args::default(), &d, &ui).is_ok(), ok, "answered {answer}");
            assert_eq!(*ui.questions.lock().unwrap(), ["Ingest the whole card as one mag anyway?"]);
            let warned = ui.lines.lock().unwrap();
            assert!(
                warned.len() == 1 && warned[0].starts_with("WARNING: this card holds clips from more than one camera")
            );
        }
        let ui = Recorder::default();
        confirm_mixed(&Args { mixed_ok: true, ..Default::default() }, &d, &ui).unwrap();
        assert!(ui.lines.lock().unwrap()[0].ends_with("(accepted with --mixed-ok)"), "warned, not asked");
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn requirement_lines_add_the_result_only_when_the_project_has_requirements() {
        let dir = testkit::scratch("ingest-req-lines");
        let probe = probe::probe(&card(&dir), false).unwrap();
        let none = Requirements::default();
        let (summary, check) = check_requirements(&none, &probe);
        assert!(check.ok());
        assert_eq!(requirement_lines(&none, &summary, &check).len(), 1, "the card line only");
        let missing = Check { mismatches: vec!["frame rate".into()], unchecked: vec!["GOP".into()] };
        let lines = requirement_lines(&fps(25), &summary, &missing);
        assert_eq!(lines.len(), 4, "card, requires, the warning, what was not checked: {lines:?}");
        assert!(lines[2].starts_with("WARNING"));
        // Nothing checked is never "meets".
        let unknown = Check { mismatches: vec![], unchecked: vec!["frame rate (not reported)".into()] };
        let lines = requirement_lines(&fps(25), &summary, &unknown);
        assert!(!lines.iter().any(|l| l.contains("meets")), "{lines:?}");
        // A card with no clips says so, and nothing is checked.
        let empty = crate::cardinfo::Summary { clips: 0, ..summary.clone() };
        let lines = requirement_lines(&fps(25), &empty, &unknown);
        assert_eq!(lines[1], NO_CLIPS);
        assert_eq!(lines.last().unwrap(), "            not checked: no clips on this card");
        assert!(!lines.iter().any(|l| l.contains("meets")), "{lines:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn ingest_refuses_a_copy_that_would_not_fit() {
        let dir = testkit::scratch("ingest-space");
        assert!(check_space(&dir, 0, 0).is_ok());
        assert!(check_space(&dir, u64::MAX / 200, 0).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_required_tool_must_run_and_succeed() {
        assert!(require_tool("true", &[], "test").is_ok());
        for missing in ["false", "magvault-no-such-tool"] {
            let e = require_tool(missing, &["--version"], "rsync is required").unwrap_err();
            assert_eq!(e.msg(), format!("`{missing}` not found or not working: rsync is required"));
        }
    }
}
