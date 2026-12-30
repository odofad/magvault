//! An older server's datasets do not take the lists (ACLs) that letting people in needs:
//! `acltype` is off there. The update switches it on for the datasets of the folders that need
//! it, and for no other; a pool itself and a zmag stay as they are.

use super::readers::archives_folder;
use super::snapshot_rules::{pool_of, valid_dataset};
use super::zmag::capture;
use super::zmag_rules::{STEP, TYPE_PROP, TYPE_VALUE};
use super::{mounts, run};
use std::path::Path;

const ACLTYPE: &str = "acltype";
/// What zfs calls it, by version.
const ON: [&str; 2] = ["posix", "posixacl"];

/// Whether these folders take a list, as far as zfs says.
#[derive(Default)]
pub(super) struct Lists {
    /// The datasets that are still to be changed.
    pub off: Vec<String>,
    /// The folders that are on no such dataset: they can be tried out as they are.
    pub ready: Vec<String>,
}

/// # Errors
/// The first folder on a dataset that is not to be changed, and why.
pub(super) fn of(folders: &[String]) -> Result<Lists, String> {
    let mut all = Lists::default();
    for folder in folders {
        let (_, path) = archives_folder(folder);
        let ds = source(&mounts(), &path).filter(|ds| property(ds, "type") == "filesystem");
        let Some(ds) = ds.filter(|ds| !ON.contains(&property(ds, ACLTYPE).as_str())) else {
            all.ready.push(folder.clone());
            continue;
        };
        let kind = property(pool_of(&ds), TYPE_PROP);
        if let Some(why) = refusal(&ds, &kind, &property(&ds, "xattr")) {
            return Err(format!(
                "{folder} cannot keep a list of who may read it, which letting people in needs: {why}"
            ));
        }
        if !all.off.contains(&ds) {
            all.off.push(ds);
        }
    }
    Ok(all)
}

pub(super) fn switch_on(datasets: &[String]) {
    for ds in datasets {
        run("zfs", &["set", &format!("{ACLTYPE}=posixacl"), ds]);
        println!("{STEP}{ds} takes lists of who may read (acltype=posixacl)");
    }
}

/// What `path` is on: the mount nearest above it, the last one where several are.
fn source(mounts: &[(String, String)], path: &Path) -> Option<String> {
    let above = mounts.iter().filter(|(_, at)| path.starts_with(at));
    above.max_by_key(|(_, at)| at.len()).map(|(source, _)| source.clone())
}

/// Empty when zfs does not know the dataset.
fn property(ds: &str, name: &str) -> String {
    capture("zfs", &["get", "-H", "-o", "value", name, ds]).1.trim().to_string()
}

/// Why this dataset is not changed; `kind` is its pool's (`TYPE_PROP`).
fn refusal(ds: &str, kind: &str, xattr: &str) -> Option<String> {
    if !valid_dataset(ds) {
        return Some(format!("it is on the pool {ds} itself, which Magvault does not change (acltype is off)"));
    }
    if kind == TYPE_VALUE {
        return Some(format!("{ds} is on a zmag, which Magvault does not change (acltype is off)"));
    }
    (xattr == "off").then(|| format!("{ds} keeps no extended attributes (xattr=off)"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_nearest_dataset_is_changed_and_no_pool_or_zmag() {
        let of = |s: &str, at: &str| (s.to_string(), at.to_string());
        let all = [of("/dev/sda2", "/"), of("tank", "/data"), of("tank/mags", "/data/mags"), of("tank/m", "/data/m")];
        assert_eq!(source(&all, Path::new("/data/mags/.incoming")).as_deref(), Some("tank/mags"));
        assert_eq!(source(&all, Path::new("/data/proxies")).as_deref(), Some("tank"));
        assert_eq!(source(&all, Path::new("/home/x")).as_deref(), Some("/dev/sda2"));
        assert_eq!(refusal("tank/mags", "-", "on"), None);
        for (ds, kind, xattr, want) in [
            ("tank", "-", "sa", "the pool tank itself"),
            ("zmag-01/mags", TYPE_VALUE, "sa", "on a zmag"),
            ("tank/mags", "-", "off", "xattr=off"),
        ] {
            assert!(refusal(ds, kind, xattr).unwrap_or_default().contains(want), "{want}");
        }
    }
}
