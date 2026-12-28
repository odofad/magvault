//! Where and by whom a card was shot, and the mag's folder name (PLAN.md D37, D39, D40),
//! chosen before the operator confirms: the folder name cannot change afterwards.
//!
//! The location is picked from the locations list, or on a client made with the mag
//! (`--new-place`); `--yes` without `--location` refuses. The camera operator is picked from the people list, or left empty (owner,
//! 21 December 2026): an unknown person goes into Notes. The camera is the profile's
//! `short_name:` (`Mixed` for a card of several cameras); the kind is the card's content.

use super::*;
use crate::cliplog::Kind;
use crate::lists::places::{typed, Typed};
use crate::lists::{Location, Person};

/// The lists the pickers offer, as this machine has them.
#[derive(Debug, Clone, Default)]
pub struct PickLists {
    pub locations: Vec<Location>,
    pub people: Vec<Person>,
    /// Why a list may be short here (a client: when it last synced, or that it never did);
    /// said with a refusal. Empty on the server.
    pub why_short: String,
    /// On a client: when the older of the lists was fetched.
    pub synced: Option<i64>,
}

impl PickLists {
    /// The server's own lists.
    ///
    /// # Errors
    /// A list cannot be read.
    pub fn server(cfg: &Config) -> Result<PickLists> {
        Ok(PickLists {
            locations: crate::lists::locations(cfg)?,
            people: crate::lists::people(cfg)?,
            why_short: String::new(),
            synced: None,
        })
    }
}

/// What the card itself says: its kind (D40); a card with neither clips nor photos is
/// `video` (owner, 21 December 2026). The rest is chosen in [`choose_facts`].
pub fn card_facts(probe: &Probe) -> crate::mag::store::MagFacts {
    let kind = MagKind::of(probe.files.iter().map(|f| f.rel.as_str())).unwrap_or(MagKind::Video);
    crate::mag::store::MagFacts { kind: kind.as_str().into(), ..Default::default() }
}

/// Pick the location and the operator, then name the mag (`d.folder`, `d.mag_uuid`).
///
/// # Errors
/// No location given under `--yes`, a name not on a list, no name a camera can carry, or
/// the operator cancelled a question.
pub fn choose_facts(a: &Args, lists: &PickLists, d: &mut Details, ui: &dyn Ui) -> Result<()> {
    d.facts.location = choose_location(a, lists, ui)?;
    d.facts.camera_operator = choose_operator(a, &lists.people, operator_word(&d.facts.kind), ui)?;
    let camera = camera_word(d)?;
    let kind = match d.facts.kind.as_str() {
        "photo" => MagKind::Photo,
        "mixed" => MagKind::Mixed,
        _ => MagKind::Video,
    };
    let (folder, uuid) = new_named_folder(&d.shoot_date, &d.facts.location, &camera, kind)?;
    (d.folder, d.mag_uuid) = (folder, uuid);
    Ok(())
}

fn choose_location(a: &Args, lists: &PickLists, ui: &dyn Ui) -> Result<String> {
    let in_use: Vec<&str> = lists.locations.iter().filter(|l| l.in_use()).map(|l| l.name.as_str()).collect();
    let short = if lists.why_short.is_empty() { String::new() } else { format!(" ({})", lists.why_short) };
    match &a.location {
        Some(l) if in_use.contains(&l.as_str()) => Ok(l.clone()),
        Some(l) if a.new_place => match typed(&lists.locations, l).map_err(Error::new)? {
            Typed::Known(name) | Typed::New { name, .. } => Ok(name),
        },
        Some(l) => {
            let near = match typed(&lists.locations, l) {
                Ok(Typed::New { near, .. }) if !near.is_empty() => format!("; near it: {}", near.join(", ")),
                _ => String::new(),
            };
            crate::bail!("location {l:?} is not on the locations list{short}{near}; see `magvault locations`")
        }
        None if in_use.is_empty() => {
            crate::bail!("no locations on the list{short}: a producer or the admin adds them on the server")
        }
        None if a.yes => crate::bail!("--yes needs --location <name> (see `magvault locations`)"),
        None => match ui.choose("Location (where the card was mainly shot)", &in_use)? {
            Some(i) => Ok(in_use[i].to_string()),
            None => crate::bail!("cancelled: no location; nothing was written"),
        },
    }
}

/// The operator's id, or empty: not on the list (said in Notes for a logger to set).
fn choose_operator(a: &Args, people: &[Person], who: &str, ui: &dyn Ui) -> Result<String> {
    match &a.operator {
        Some(o) => match crate::lists::find_person(people, o) {
            Some(p) => Ok(p.id.clone()),
            None => crate::bail!("camera operator {o:?} is not on the people list; see `magvault people`"),
        },
        None if a.yes || people.is_empty() => Ok(String::new()),
        None => {
            let mut names: Vec<&str> = people.iter().map(|p| p.name.as_str()).collect();
            names.push(NOT_ON_LIST);
            match ui.choose(who, &names)? {
                Some(i) if i < people.len() => Ok(people[i].id.clone()),
                Some(_) => Ok(String::new()),
                None => crate::bail!("cancelled: no camera operator chosen; nothing was written"),
            }
        }
    }
}

/// What the person who shot a mag of this kind is called; a card of clips and photos has a
/// camera operator.
pub fn operator_word(kind: &str) -> &'static str {
    let of = if kind == MagKind::Photo.as_str() { Kind::Photo } else { Kind::Video };
    of.operator_word()
}

/// The last choice of the operator picker: nobody on the list (D39).
pub const NOT_ON_LIST: &str = "not on the list (say who in Notes)";

/// The camera in the folder name: the profile's `short_name:`, or `Mixed` for a card of
/// several cameras (D37).
fn camera_word(d: &Details) -> Result<String> {
    if !d.mixed.is_empty() {
        return Ok(crate::mag::names::MIXED.to_string());
    }
    if !crate::profiles::valid_short_name(&d.cam.short_name) {
        crate::bail!(
            "camera profile {} has no short_name: a mag folder name needs one (at most {}; Profiles)",
            d.cam.id,
            crate::shared::rules::FOLDER_CAMERA_MAX
        );
    }
    Ok(d.cam.short_name.clone())
}

/// The summary's lines for the facts and the folder name.
pub fn fact_lines(d: &Details, people: &[Person], dest: &str) -> Vec<String> {
    let operator = match people.iter().find(|p| p.id == d.facts.camera_operator) {
        Some(p) => p.name.clone(),
        None => "not set (say who in Notes; a logger sets it)".into(),
    };
    let who = operator_word(&d.facts.kind).rsplit(' ').next().unwrap_or_default().to_lowercase();
    vec![
        format!("location    {}", d.facts.location),
        format!("{who:<11} {operator}"),
        format!("kind        {}", d.facts.kind),
        format!("folder      {dest}{}/  (fixed for good)", d.folder),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lists::State;

    struct Picks(Vec<Option<usize>>, std::sync::Mutex<Vec<String>>);

    impl Ui for Picks {
        fn say(&self, _: &str) {}
        fn progress_every(&self) -> Option<Duration> {
            None
        }
        fn progress(&self, _: &str, _: u64, _: u64) {}
        fn progress_end(&self, _: &str, _: u64, _: u64) {}
        fn pass_through(&self, _: &[u8]) -> bool {
            false
        }
        fn confirm(&self, _: &str) -> Result<bool> {
            Ok(true)
        }
        fn choose(&self, q: &str, options: &[&str]) -> Result<Option<usize>> {
            let mut asked = self.1.lock().unwrap();
            asked.push(format!("{q}: {}", options.join(", ")));
            Ok(self.0[asked.len() - 1])
        }
    }

    fn lists() -> PickLists {
        let loc = |name: &str, state| Location { name: name.into(), state, added_at: "t".into(), added_by: "w".into() };
        let person = |id: &str, name: &str| Person {
            id: id.into(),
            name: name.into(),
            added_at: "t".into(),
            added_by: "w".into(),
        };
        PickLists {
            locations: vec![loc("Arusha", State::Retired), loc("Maasai-Mara", State::InUse)],
            people: vec![person("cce28b9f-0000-4000-8000-0000000000b1", "Anna Kirui")],
            why_short: String::new(),
            synced: None,
        }
    }

    fn details() -> Details {
        let s = crate::testkit::server("facts");
        let d = super::super::tests::details(&s);
        let _ = std::fs::remove_dir_all(&s.root);
        d
    }

    #[test]
    fn under_yes_the_location_is_given_and_on_the_list_and_the_folder_says_it_all() {
        let mut d = details();
        let none = Picks(Vec::new(), Default::default());
        let a = |l: Option<&str>| Args { yes: true, location: l.map(str::to_string), ..Default::default() };
        let e = choose_facts(&a(None), &lists(), &mut d, &none).unwrap_err().into_msg();
        assert_eq!(e, "--yes needs --location <name> (see `magvault locations`)");
        let e = choose_facts(&a(Some("Arusha")), &lists(), &mut d, &none).unwrap_err().into_msg();
        assert!(e.starts_with("location \"Arusha\" is not on the locations list"), "retired: {e}");
        let e = choose_facts(&a(Some("Masai-Mara")), &lists(), &mut d, &none).unwrap_err().into_msg();
        assert!(e.contains("not on the locations list; near it: Maasai-Mara;"), "{e}");
        let new = |l: &str| Args { new_place: true, ..a(Some(l)) };
        choose_facts(&new("Tsavo East"), &lists(), &mut d, &none).unwrap();
        assert!(d.folder.starts_with("20261201_Tsavo-East_FS5_"), "{}", d.folder);
        assert!(choose_facts(&new("Arusha"), &lists(), &mut d, &none).is_err(), "retired");
        choose_facts(&a(Some("Maasai-Mara")), &lists(), &mut d, &none).unwrap();
        assert_eq!(d.folder, format!("20261201_Maasai-Mara_FS5_video_{}", d.mag_uuid));
        assert!(d.facts.camera_operator.is_empty(), "optional under --yes");
        let lines = fact_lines(&d, &lists().people, "/srv/mags/");
        assert_eq!(lines[1], "operator    not set (say who in Notes; a logger sets it)");
        assert_eq!(lines[3], format!("folder      /srv/mags/{}/  (fixed for good)", d.folder));
    }

    #[test]
    fn without_yes_the_operator_picks_from_the_lists() {
        let mut d = details();
        let ui = Picks(vec![Some(0), Some(0)], Default::default());
        choose_facts(&Args::default(), &lists(), &mut d, &ui).unwrap();
        assert_eq!(d.facts.location, "Maasai-Mara");
        assert_eq!(d.facts.camera_operator, "cce28b9f-0000-4000-8000-0000000000b1");
        let asked = ui.1.lock().unwrap().clone();
        assert_eq!(
            asked,
            [
                "Location (where the card was mainly shot): Maasai-Mara",
                &format!("Camera operator: Anna Kirui, {NOT_ON_LIST}")
            ]
        );
        let nobody = Picks(vec![Some(0), Some(1)], Default::default());
        choose_facts(&Args::default(), &lists(), &mut d, &nobody).unwrap();
        assert!(d.facts.camera_operator.is_empty(), "not on the list");
        let named = Args {
            operator: Some("anna kirui".into()),
            location: Some("Maasai-Mara".into()),
            yes: true,
            ..Default::default()
        };
        choose_facts(&named, &lists(), &mut d, &nobody).unwrap();
        assert_eq!(d.facts.camera_operator, "cce28b9f-0000-4000-8000-0000000000b1", "by name in any case");
    }

    #[test]
    fn a_short_list_says_why_and_a_camera_needs_a_short_name() {
        let mut d = details();
        let none = Picks(Vec::new(), Default::default());
        let empty = PickLists { why_short: "never synced".into(), ..Default::default() };
        let e = choose_facts(&Args::default(), &empty, &mut d, &none).unwrap_err().into_msg();
        assert_eq!(e, "no locations on the list (never synced): a producer or the admin adds them on the server");
        d.cam.short_name = "sony-pxw-fs5-long".into();
        let a = Args { yes: true, location: Some("Maasai-Mara".into()), ..Default::default() };
        assert!(choose_facts(&a, &lists(), &mut d, &none).unwrap_err().msg().contains("has no short_name"));
        d.mixed = vec!["FS5".into(), "FX6".into()];
        choose_facts(&a, &lists(), &mut d, &none).unwrap();
        assert!(d.folder.contains("_Maasai-Mara_Mixed_video_"), "{}", d.folder);
    }
}
