//! Mag folder names: `<YYYYMMDD>_<uuid>`, the shoot day and a fresh mag UUID.

use super::*;

pub fn new_folder_name(shoot_date: &str) -> Result<(String, String)> {
    let mag_uuid = util::uuid_v4()?;
    Ok((format!("{}_{}", shoot_date.replace('-', ""), mag_uuid), mag_uuid))
}

/// Mag folder name: `YYYYMMDD_<full lowercase uuid>`.
pub fn is_mag_folder(name: &str) -> bool {
    crate::shared::rules::is_mag_folder(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_mag_folder_is_the_compact_shoot_day_and_a_fresh_uuid() {
        let (folder, uuid) = new_folder_name("2026-12-01").unwrap();
        assert_eq!(folder, format!("20261201_{uuid}"));
        assert!(is_mag_folder(&folder));
        assert_ne!(new_folder_name("2026-12-01").unwrap().1, uuid, "a new UUID each time");
        assert!(!is_mag_folder("20261201_not-a-uuid"));
        assert!(!is_mag_folder(&uuid));
    }
}
