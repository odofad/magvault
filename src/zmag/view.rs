//! What the Zmag manager and `magvault zmags` show, read from the pools (`zfs`, no root) and
//! the database (read-only), kept out of the TUI so the command line does not depend on it
//!: the online mags and their copies, a tab per zmag (local pools and remote
//! stations), the copies running and queued, the open cold-pull requests.

use crate::config::Config;
use crate::db::Db;
use crate::error::Result;
use crate::library::store::OpenPull;
use crate::mag::store::{MagSize, MagStatus};
use crate::zmag::store::{self, CopyJob, CopyJobStatus, Placement, PlacementStatus};
use crate::zmag::zfs::Pool;
use crate::zmag::Role;

/// Where a zmag is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Place {
    /// Imported on this server (`mounted`: its file system is mounted).
    Local { mounted: bool },
    /// Known from the database only: a remote station's, a local one not plugged in, or
    /// one forgotten.
    Away { station: store::Station },
}

/// One zmag tab.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tab {
    pub id: String,
    pub role: Option<Role>,
    pub place: Place,
    /// `ONLINE`, `DEGRADED`, … (empty when it is not here).
    pub health: String,
    pub size: u64,
    pub alloc: u64,
    pub last_seen: String,
}

impl Tab {
    /// Copies and pool actions need it here and mounted.
    pub fn usable(&self) -> bool {
        self.place == Place::Local { mounted: true }
    }

    pub fn remote(&self) -> bool {
        matches!(&self.place, Place::Away { station: store::Station::Remote(_) })
    }

    /// The admin said it is gone for good: its copies do not count.
    pub fn forgotten(&self) -> bool {
        matches!(&self.place, Place::Away { station: store::Station::Forgotten })
    }

    /// Known here but not plugged in (and not forgotten): it can be forgotten.
    pub fn unplugged(&self) -> bool {
        matches!(&self.place, Place::Away { station: store::Station::Local })
    }

    /// `01` of `zmag-01` (the copies column heads).
    pub fn short(&self) -> &str {
        self.id.strip_prefix("zmag-").unwrap_or(&self.id)
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ZData {
    /// Online mags, newest first.
    pub mags: Vec<MagSize>,
    /// Every mag (a zmag also holds mags that are cold on the server now).
    pub all_mags: Vec<MagSize>,
    /// Cold mags whose folder is still on the server ("warm & cold": the recycle bin), newest first.
    pub bin: Vec<MagSize>,
    /// Cleared mags whose files wait for the root helper to delete them (their folder names).
    pub waiting: Vec<String>,
    /// The server's mags folder (where the helper deletes what waits).
    pub mags_root: String,
    /// Each mag's display name by folder (PLAN.md D1, D2: in its first project).
    pub names: std::collections::BTreeMap<String, String>,
    /// Projects with online mags: (id, name), by name.
    pub projects: Vec<(String, String)>,
    pub tabs: Vec<Tab>,
    /// How many more drives of each zmag plugged in here may fail.
    pub may_fail: std::collections::BTreeMap<String, usize>,
    pub placements: Vec<Placement>,
    /// Copies queued or running, then the last few finished.
    pub jobs: Vec<CopyJob>,
    pub pulls: Vec<OpenPull>,
    /// The server's own pool, whose drives are kept well as a zmag's are.
    pub server: Option<Tab>,
    /// Pools on the system that are not zmags (never touched).
    pub others: Vec<String>,
    /// Serials of drives SMART called failing (the helper refused them).
    pub failing: std::collections::BTreeSet<String>,
    /// Why the pools or the database could not be read.
    pub error: Option<String>,
}

impl ZData {
    /// The pools whose drives are looked after: the server's own, then the zmags.
    pub fn pools(&self) -> Vec<Tab> {
        self.server.iter().chain(&self.tabs).cloned().collect()
    }

    /// The cleared mags waiting to be deleted with their size (as stored at ingest; 0 when
    /// the database no longer knows the folder): their files are still on the server.
    /// A mag's display name by its folder (PLAN.md D1); the folder when it has none.
    pub fn name<'a>(&'a self, folder: &'a str) -> &'a str {
        self.names.get(folder).map_or(folder, String::as_str)
    }

    pub fn waiting_sizes(&self) -> Vec<(&str, u64)> {
        let size = |f: &str| self.all_mags.iter().find(|m| m.folder == f).map_or(0, |m| m.size);
        self.waiting.iter().map(|f| (f.as_str(), size(f))).collect()
    }

    /// Zmags holding a complete copy of `mag`.
    pub fn copies(&self, mag: &str) -> Vec<&str> {
        self.placements
            .iter()
            .filter(|p| p.mag_id == mag && p.status == PlacementStatus::Complete)
            .map(|p| p.zmag_id.as_str())
            .collect()
    }

    /// `two drives may fail`, for a zmag plugged in here.
    pub fn safety(&self, zmag: &str) -> Option<String> {
        Some(match self.may_fail.get(zmag)? {
            0 => "no other drive may fail".into(),
            1 => "one drive may fail".into(),
            n => format!("{} drives may fail", crate::setup::plan::number(*n)),
        })
    }

    /// How many copies on `zmag` wait for the check the admin asked for.
    pub fn checks_of(&self, zmag: &str) -> usize {
        self.placements.iter().filter(|p| p.zmag_id == zmag && p.check_asked).count()
    }

    /// Why `zmag` cannot be ejected now: a copy or a pull uses it. A check does not hold it:
    /// it is stopped first.
    pub fn in_use(&self, zmag: &str) -> Option<String> {
        let job = self.jobs.iter().any(|j| j.zmag_id == zmag && j.status == store::CopyJobStatus::Running);
        let pull = |p: &crate::library::store::OpenPull| {
            p.zmag_id == zmag && p.status == crate::library::store::PullStatus::Pulling
        };
        (job || self.pulls.iter().any(pull))
            .then(|| format!("{zmag} is in use by a copy or pull; eject it when that ends"))
    }

    /// What the contents pane says of a mag that is not online: `warm & cold` (evicted, still
    /// on the server), `cold`, `pulling`; empty when it is online.
    pub fn state_word(&self, mag: &str) -> &'static str {
        match self.all_mags.iter().find(|m| m.id == mag).map(|m| m.status) {
            Some(MagStatus::Cold) if self.bin.iter().any(|b| b.id == mag) => "warm & cold",
            Some(MagStatus::Cold) => "cold",
            Some(MagStatus::Pulling) => "pulling",
            _ => "",
        }
    }

    pub fn placement(&self, mag: &str, zmag: &str) -> Option<&Placement> {
        self.placements.iter().find(|p| p.mag_id == mag && p.zmag_id == zmag)
    }

    /// The mags on a zmag (complete, copying or failed) in display-name order, with their
    /// size.
    pub fn contents(&self, zmag: &str) -> Vec<(&Placement, String, u64)> {
        let mut v: Vec<(&Placement, String, u64)> = self
            .placements
            .iter()
            .filter(|p| p.zmag_id == zmag)
            .map(|p| {
                let m = self.all_mags.iter().find(|m| m.id == p.mag_id);
                (p, m.map(|m| m.folder.clone()).unwrap_or_else(|| p.mag_id.clone()), m.map_or(0, |m| m.size))
            })
            .collect();
        v.sort_by_cached_key(|(_, folder, _)| self.names.get(folder).cloned().unwrap_or_else(|| folder.clone()));
        v
    }
}

/// A zmag mounted here, for one project (PLAN.md D6: the Project manager's `z`).
#[derive(Debug, Clone, PartialEq)]
pub struct OnZmag {
    pub zmag: String,
    pub free: u64,
    /// The project's mags with a complete copy there.
    pub here: usize,
    /// The project's mags on the server's disk with no copy there yet (id, size): the ones
    /// to send.
    pub missing: Vec<(String, u64)>,
    /// The project's mags with no copy there that are not on the server's disk: skipped.
    pub cold: usize,
}

impl OnZmag {
    /// What the missing mags take.
    pub fn needs(&self) -> u64 {
        self.missing.iter().map(|m| m.1).sum()
    }

    /// The whole set fits in the free space (checked before anything is queued).
    pub fn fits(&self) -> bool {
        self.needs() <= self.free
    }
}

/// Each zmag mounted here, for a project's `mags` (ids). A copy queued or running there
/// counts as neither here nor missing: it is on its way.
pub fn on_zmags(z: &ZData, mags: &[String]) -> Vec<OnZmag> {
    let open = |m: &str, t: &str| {
        z.jobs.iter().any(|j| {
            j.mag_id == m && j.zmag_id == t && matches!(j.status, CopyJobStatus::Queued | CopyJobStatus::Running)
        })
    };
    z.tabs
        .iter()
        .filter(|t| t.usable())
        .map(|t| {
            let mut row = OnZmag {
                zmag: t.id.clone(),
                free: t.size.saturating_sub(t.alloc),
                here: 0,
                missing: Vec::new(),
                cold: 0,
            };
            for m in mags {
                let placed = z.placement(m, &t.id).map(|p| p.status);
                if placed == Some(PlacementStatus::Complete) {
                    row.here += 1;
                } else if placed == Some(PlacementStatus::Copying) || open(m, &t.id) {
                    continue;
                } else {
                    match z.all_mags.iter().find(|x| &x.id == m) {
                        Some(x) if x.status == MagStatus::Online => row.missing.push((m.clone(), x.size)),
                        _ => row.cold += 1,
                    }
                }
            }
            row
        })
        .collect()
}

/// Read everything the main view shows.
pub fn load(cfg: &Config) -> ZData {
    let mut d = ZData::default();
    let pools = match crate::zmag::zfs::pools() {
        Ok(p) => {
            d.server = crate::storage::own_pool(cfg, &p).map(|p| here(&p, None));
            d.others = p.others.into_iter().map(|p| p.name).collect();
            let asked = |p: &Pool| Some((p.name.clone(), crate::zmag::zfs::status(&p.name).ok()?.may_fail()?));
            d.may_fail = p.zmags.iter().filter_map(asked).collect();
            p.zmags
        }
        Err(e) => {
            d.error = Some(format!("pools not read: {} (zfsutils-linux)", e.msg()));
            Vec::new()
        }
    };
    if let Err(e) = from_db(cfg, &mut d, &pools) {
        d.error = Some(format!("not read: {}", e.msg()));
    }
    d
}

fn from_db(cfg: &Config, d: &mut ZData, pools: &[Pool]) -> Result<()> {
    let db = Db::open_readonly(&cfg.paths.db_file())?;
    let all = crate::mag::store::sizes(&db)?;
    d.mags = all.iter().filter(|m| m.status == MagStatus::Online).cloned().collect();
    d.mags_root = cfg.paths.mags.to_string_lossy().into_owned();
    d.failing = crate::zmag::store::failing(&db)?;
    d.waiting = waiting(&cfg.paths.mags)?;
    d.bin = Vec::new();
    for m in all.iter().filter(|m| m.status == MagStatus::Cold) {
        if crate::mag::on_server(&cfg.paths.mags, &m.folder)? {
            d.bin.push(m.clone());
        }
    }
    let cams = crate::profiles::load_cameras(&cfg.paths.cameras).profiles;
    let named = crate::mag::names::Names::load(&db, &cams)?;
    d.names = all.iter().map(|m| (m.folder.clone(), named.or_folder(&m.id, &m.folder, None).to_string())).collect();
    // By display name, as the Library and `magvault mags` list them: day, project, camera, number.
    let by_name = |m: &crate::mag::store::MagSize| d.names.get(&m.folder).cloned().unwrap_or_default();
    d.mags.sort_by_cached_key(by_name);
    d.bin.sort_by_cached_key(by_name);
    d.all_mags = all;
    let names: std::collections::BTreeMap<String, String> =
        crate::projects::store::list(&db)?.into_iter().map(|p| (p.id, p.name)).collect();
    let mut projects: Vec<(String, String)> = d
        .mags
        .iter()
        .map(|m| (m.project_id.clone(), names.get(&m.project_id).cloned().unwrap_or_else(|| m.project_id.clone())))
        .collect();
    projects.sort_by(|a, b| a.1.cmp(&b.1));
    projects.dedup();
    d.projects = projects;
    d.placements = store::placements(&db)?;
    d.jobs = store::jobs(&db, 5)?;
    d.pulls = crate::library::store::open_pulls(&db)?;
    d.tabs = tabs(pools, &store::zmags(&db)?);
    Ok(())
}

/// The cleared mags waiting in the mags folder (`.clearing-<folder>`), by folder.
///
/// # Errors
/// The mags folder cannot be listed: never "nothing waiting", which would hide the step
/// that deletes them.
pub fn waiting(mags: &std::path::Path) -> Result<Vec<String>> {
    let d = std::fs::read_dir(mags)
        .map_err(|e| crate::error::Error::new(format!("cannot list the mags folder {}: {e}", mags.display())))?;
    let mut v: Vec<String> = d
        .flatten()
        .filter_map(|e| {
            let n = e.file_name().to_string_lossy().into_owned();
            n.strip_prefix(crate::shared::zmag_rules::CLEARING)
                .filter(|f| crate::shared::zmag_rules::valid_mag_folder(f))
                .map(str::to_string)
        })
        .collect();
    v.sort();
    Ok(v)
}

/// A tab per local zmag pool, then per zmag the database knows that is not here (a remote
/// station's, or a local one not plugged in), by name.
pub fn tabs(pools: &[Pool], known: &[store::Zmag]) -> Vec<Tab> {
    let mut t: Vec<Tab> =
        pools.iter().map(|p| here(p, known.iter().find(|z| z.id == p.name).map(|z| z.role))).collect();
    for z in known.iter().filter(|z| !pools.iter().any(|p| p.name == z.id)) {
        t.push(Tab {
            id: z.id.clone(),
            role: Some(z.role),
            place: Place::Away { station: z.station.clone() },
            health: String::new(),
            size: z.capacity.unwrap_or(0).max(0) as u64,
            alloc: 0,
            last_seen: z.last_seen_at.clone(),
        });
    }
    // The forgotten ones last: a screen opens on the first.
    let gone = |t: &Tab| t.place == Place::Away { station: store::Station::Forgotten };
    t.sort_by(|a, b| (gone(a), &a.id).cmp(&(gone(b), &b.id)));
    t
}

/// The tab of a pool that is open here; `role`: as the database has it.
fn here(p: &Pool, role: Option<Role>) -> Tab {
    Tab {
        id: p.name.clone(),
        role: p.role.or(role),
        place: Place::Local { mounted: p.mountpoint.is_some() },
        health: p.health.clone(),
        size: p.size,
        alloc: p.alloc,
        last_seen: String::new(),
    }
}

/// The role a new zmag is proposed: every mag needs a primary and a backup, so the one there
/// is none of, else the one with less room left.
pub fn missing_role(tabs: &[Tab]) -> Role {
    let room = |role: Role| {
        let of = tabs.iter().filter(|t| t.role == Some(role) && !t.forgotten());
        of.map(|t| t.size.saturating_sub(t.alloc)).fold(None, |sum: Option<u64>, free| Some(sum.unwrap_or(0) + free))
    };
    // `None`, there is none, is less than any room.
    if room(Role::Backup) < room(Role::Primary) {
        Role::Backup
    } else {
        Role::Primary
    }
}

/// The largest zmag of the other role, when a new one of `role` with this much room is
/// smaller: it cannot hold a copy of everything on that one.
pub fn larger_partner(tabs: &[Tab], role: Role, room: u64) -> Option<&Tab> {
    let partners = tabs.iter().filter(|t| t.role == Some(role.other()) && !t.forgotten());
    partners.max_by_key(|t| t.size).filter(|t| t.size > room)
}

/// Zmags and mags for the tests of a project sent to a zmag (here and in the Project manager).
#[cfg(test)]
pub(crate) mod fixture {
    use super::*;

    /// A local zmag tab; `place` says whether it is mounted.
    pub fn tab(id: &str, size: u64, alloc: u64, place: Place) -> Tab {
        Tab {
            id: id.into(),
            role: Some(Role::Primary),
            place,
            health: "ONLINE".into(),
            size,
            alloc,
            last_seen: String::new(),
        }
    }

    fn mag(id: &str, status: MagStatus, size: u64) -> MagSize {
        MagSize { id: id.into(), folder: format!("20261201_{id}"), project_id: "p".into(), status, size }
    }

    /// A project's mags m1–m4 (m3 cold; m1 on zmag-02, m4 queued there) and three zmags:
    /// zmag-01 nearly full, zmag-02 roomy, zmag-03 not mounted.
    pub fn project_zmags() -> ZData {
        let placed = |m: &str, z: &str, status| Placement {
            mag_id: m.into(),
            zmag_id: z.into(),
            status,
            copy_number: None,
            copied_at: String::new(),
            verified_at: String::new(),
            check_asked: false,
            error: String::new(),
        };
        ZData {
            tabs: vec![
                tab("zmag-01", 1000, 900, Place::Local { mounted: true }),
                tab("zmag-02", 5000, 1000, Place::Local { mounted: true }),
                tab("zmag-03", 9000, 0, Place::Local { mounted: false }),
            ],
            all_mags: vec![
                mag("m1", MagStatus::Online, 300),
                mag("m2", MagStatus::Online, 200),
                mag("m3", MagStatus::Cold, 400),
                mag("m4", MagStatus::Online, 100),
            ],
            placements: vec![placed("m1", "zmag-02", PlacementStatus::Complete)],
            jobs: vec![CopyJob {
                id: "j1".into(),
                mag_id: "m4".into(),
                folder: "20261201_m4".into(),
                zmag_id: "zmag-02".into(),
                status: CopyJobStatus::Queued,
                bytes_total: 100,
                bytes_done: 0,
                requested_by: "magvault".into(),
                created_at: String::new(),
                error: String::new(),
            }],
            ..Default::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_zmag_is_proposed_the_role_that_is_missing_or_short_of_room() {
        let zmag =
            |role, size| Tab { role: Some(role), ..fixture::tab("zmag-01", size, 0, Place::Local { mounted: true }) };
        let (p, b) = (Role::Primary, Role::Backup);
        assert_eq!(missing_role(&[]), p);
        assert_eq!(missing_role(&[zmag(p, 9)]), b);
        assert_eq!(missing_role(&[zmag(b, 0)]), p);
        assert_eq!(missing_role(&[zmag(p, 9), zmag(b, 5)]), b);
        assert_eq!(missing_role(&[zmag(p, 5), zmag(b, 5)]), p);
        let gone = Tab { place: Place::Away { station: store::Station::Forgotten }, ..zmag(p, 9) };
        assert_eq!(missing_role(&[gone, zmag(b, 5)]), p);
    }

    #[test]
    fn a_new_zmag_that_cannot_hold_all_of_its_partner_is_known_before_it_is_made() {
        let zmag =
            |id, role, size| Tab { role: Some(role), ..fixture::tab(id, size, 0, Place::Local { mounted: true }) };
        let there = [zmag("zmag-01", Role::Primary, 12), zmag("zmag-02", Role::Primary, 9)];
        let larger = |role, room| larger_partner(&there, role, room).map(|t| t.id.as_str());
        assert_eq!(larger(Role::Backup, 8), Some("zmag-01"));
        assert_eq!(larger(Role::Backup, 12), None);
        assert_eq!(larger(Role::Primary, 1), None, "there is no backup yet");
        let gone = Tab { place: Place::Away { station: store::Station::Forgotten }, ..there[0].clone() };
        assert_eq!(larger_partner(&[gone], Role::Backup, 1), None);
    }

    #[test]
    fn the_forgotten_zmags_come_last() {
        let s = crate::testkit::server("zmag-tabs");
        for id in ["zmag-01", "zmag-02", "zmag-03"] {
            store::seen(&s.db, id, Role::Primary, id, 100, "t0").unwrap();
        }
        store::forget(&s.db, "zmag-01").unwrap();
        let ids: Vec<String> = tabs(&[], &store::zmags(&s.db).unwrap()).into_iter().map(|t| t.id).collect();
        assert_eq!(ids, ["zmag-02", "zmag-03", "zmag-01"]);
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn a_mags_folder_that_cannot_be_listed_is_an_error_not_nothing_waiting() {
        let d = crate::testkit::scratch("zmag-waiting");
        let f = "20261201_3687d233-62b8-49d2-8180-e01d11ba6647";
        std::fs::create_dir(d.join(format!("{}{f}", crate::shared::zmag_rules::CLEARING))).unwrap();
        assert_eq!(waiting(&d).unwrap(), [f]);
        let e = waiting(&d.join("missing")).unwrap_err().into_msg();
        assert!(e.starts_with("cannot list the mags folder "), "{e}");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn local_pools_and_zmags_only_known_to_the_database_each_get_a_tab() {
        let pool = |n: &str, mounted: bool| Pool {
            name: n.into(),
            guid: "g".into(),
            size: 10,
            alloc: 4,
            health: "ONLINE".into(),
            role: Some(Role::Primary),
            mountpoint: mounted.then(|| format!("/mnt/zmags/{n}").into()),
        };
        let known = |id: &str, station: &str| store::Zmag {
            id: id.into(),
            role: Role::Backup,
            pool_guid: "g".into(),
            station: store::Station::parse(station),
            capacity: Some(20),
            created_at: "t".into(),
            last_seen_at: "t9".into(),
        };
        let t = tabs(
            &[pool("zmag-02", true), pool("zmag-01", false)],
            &[known("zmag-02", "local"), known("zmag-03", "station-2"), known("zmag-04", "local")],
        );
        let ids: Vec<&str> = t.iter().map(|x| x.id.as_str()).collect();
        assert_eq!(ids, ["zmag-01", "zmag-02", "zmag-03", "zmag-04"]);
        assert!(t[1].usable() && !t[0].usable(), "zmag-01 is imported but not mounted");
        assert!(t[2].remote() && !t[3].remote(), "zmag-04 is local but not plugged in");
        assert_eq!((t[2].role, t[2].size, t[2].short()), (Some(Role::Backup), 20, "03"));
    }

    #[test]
    fn each_mounted_zmag_counts_the_projects_mags_there_missing_and_cold() {
        let ids: Vec<String> = ["m1", "m2", "m3", "m4"].map(String::from).to_vec();
        let r = on_zmags(&fixture::project_zmags(), &ids);
        assert_eq!(r.iter().map(|r| r.zmag.as_str()).collect::<Vec<_>>(), ["zmag-01", "zmag-02"], "mounted only");
        assert_eq!((r[0].free, r[0].here, r[0].needs(), r[0].cold, r[0].fits()), (100, 0, 600, 1, false));
        assert_eq!((r[1].free, r[1].here, r[1].cold, r[1].fits()), (4000, 1, 1, true));
        assert_eq!(r[1].missing, [("m2".to_string(), 200)], "m4's copy is on its way");
    }
}
