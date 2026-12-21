//! Mag folder names: `<YYYYMMDD>_<Location>_<Camera>_<Kind>_<uuid>` (PLAN.md D37, D40), the
//! shoot day, where and with what it was shot, what the card holds and a fresh mag UUID;
//! `<YYYYMMDD>_<uuid>` for mags made before Phase 7. Readers take the date from the front
//! and the UUID from the end (`shared::rules::mag_folder`).

use super::*;

/// A new mag's folder name with its location, camera and kind (D37, D40), and its UUID.
///
/// # Errors
/// A location or camera that cannot be in a folder name, or no UUID.
pub fn new_named_folder(shoot_date: &str, location: &str, camera: &str, kind: MagKind) -> Result<(String, String)> {
    let mag_uuid = util::uuid_v4()?;
    let name = format!("{}_{location}_{camera}_{}_{mag_uuid}", shoot_date.replace('-', ""), kind.as_str());
    if !is_mag_folder(&name) {
        let (l, c) = (crate::shared::rules::FOLDER_LOCATION_MAX, crate::shared::rules::FOLDER_CAMERA_MAX);
        crate::bail!(
            "{location:?} and {camera:?} cannot name a mag folder: each is letters, digits and -, the location at most {l} characters, the camera at most {c}"
        );
    }
    Ok((name, mag_uuid))
}

/// A mag folder name in the form before Phase 7 (`<YYYYMMDD>_<uuid>`), and its UUID.
pub fn new_folder_name(shoot_date: &str) -> Result<(String, String)> {
    let mag_uuid = util::uuid_v4()?;
    Ok((format!("{}_{}", shoot_date.replace('-', ""), mag_uuid), mag_uuid))
}

/// A mag folder name, in either form (`shared::rules::mag_folder`, PLAN.md D37).
pub fn is_mag_folder(name: &str) -> bool {
    crate::shared::rules::is_mag_folder(name)
}

/// What a card holds (PLAN.md D40), the last word of its folder name before the UUID.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MagKind {
    Video,
    Photo,
    Mixed,
}

impl MagKind {
    /// Its word in the folder name (`shared::rules::MAG_KINDS`).
    pub fn as_str(self) -> &'static str {
        let [video, photo, mixed] = crate::shared::rules::MAG_KINDS;
        match self {
            MagKind::Video => video,
            MagKind::Photo => photo,
            MagKind::Mixed => mixed,
        }
    }

    /// From the card's files (paths under the card): clips by extension, photos as stills in
    /// `DCIM`; `None` when it holds neither.
    pub fn of<'a>(rels: impl IntoIterator<Item = &'a str>) -> Option<MagKind> {
        let (mut video, mut photo) = (false, false);
        for rel in rels {
            video |= crate::probe::is_video_path(rel);
            photo |= crate::probe::is_photo_path(rel);
        }
        match (video, photo) {
            (true, true) => Some(MagKind::Mixed),
            (true, false) => Some(MagKind::Video),
            (false, true) => Some(MagKind::Photo),
            (false, false) => None,
        }
    }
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

    #[test]
    fn a_new_folder_carries_the_day_the_location_the_camera_the_kind_and_a_fresh_uuid() {
        let (folder, uuid) = new_named_folder("2025-05-20", "Maasai-Mara", "FX6", MagKind::Video).unwrap();
        assert_eq!(folder, format!("20250520_Maasai-Mara_FX6_video_{uuid}"));
        assert_eq!(crate::shared::rules::mag_folder_uuid(&folder), Some(uuid.as_str()));
        let e = new_named_folder("2025-05-20", "Maasai Mara", "FX6", MagKind::Video).unwrap_err().into_msg();
        assert!(e.contains("letters, digits and -"), "{e}");
        assert!(new_named_folder("2025-05-20", "Mara", "ABCDEFGHIJKLM", MagKind::Photo).is_err(), "a camera of 13");
    }

    #[test]
    fn a_cards_kind_is_its_clips_and_its_photos_in_dcim() {
        let video = ["PRIVATE/M4ROOT/CLIP/C0001.MP4", "PRIVATE/M4ROOT/THMBNL/C0001T01.JPG", "XDROOT/Thmbnl/A_T01.JPG"];
        assert_eq!(MagKind::of(video), Some(MagKind::Video), "a video camera's thumbnails are not photos");
        let photo = ["DCIM/100MSDCF/DSC00001.ARW", "DCIM/100MSDCF/DSC00001.JPG", "DCIM/._DSC00002.JPG"];
        assert_eq!(MagKind::of(photo), Some(MagKind::Photo));
        let mixed = ["dcim/101CANON/IMG_0001.CR3", "PRIVATE/M4ROOT/CLIP/C0002.MP4"];
        assert_eq!(MagKind::of(mixed), Some(MagKind::Mixed), "DCIM in any letter case");
        assert_eq!(MagKind::of(["DCIM/100GOPRO/GX010001.MP4"]), Some(MagKind::Video), "video in DCIM is video");
        assert_eq!(MagKind::of(["LICENSE/a.xml", "._C0001.MP4"]), None, "neither");
        assert_eq!([MagKind::Video, MagKind::Photo, MagKind::Mixed].map(MagKind::as_str), ["video", "photo", "mixed"]);
    }
}
