//! The Library module's server side (PLAN.md "Library module", "Export bins",
//! "exportcard.txt"): exports, their cards in the bins folder, and the cold-pull requests an
//! export makes for the Zmag manager. The server TUI's Library screen sends the changes as
//! requests; serve applies them ([`apply`]). A client's Library reads and asks through the
//! gate ([`gate`]).
//!
//! An export is a folder `bins/<name>/` holding `exportcard.txt` (the record, [`card`]); the
//! database indexes it ([`store`]). This pass writes the card and the cold-pull requests;
//! copying the media into the folder comes later.

pub mod apply;
pub mod bins;
pub mod card;
pub mod gate;
pub mod source;
pub mod store;

/// An export as the Library screens show it: its header, its clips and its cold pulls.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExportView {
    pub id: String,
    pub name: String,
    pub project_id: String,
    /// When `e` started it (the card's `started`); empty before.
    pub started: String,
    pub clips: Vec<store::ExportClip>,
    pub pulls: Vec<store::ColdPull>,
}

/// An export as the Library's name prompt knows it: a name typed again reopens it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExportName {
    pub id: String,
    pub name: String,
    /// Empty when its project was removed.
    pub project_id: String,
}

/// The longest export name, in characters.
pub const NAME_MAX: usize = 64;

/// An export's name as given: it is the folder's name in the bins, so letters, digits, `-`,
/// `_` and `.` only, not starting with `.`.
pub fn check_name(name: &str) -> Result<(), String> {
    if name.is_empty() {
        return Err("an export needs a name".into());
    }
    if name.chars().count() > NAME_MAX {
        return Err(format!("an export name is at most {NAME_MAX} characters"));
    }
    if name.starts_with('.') {
        return Err("an export name cannot start with '.'".into());
    }
    if let Some(c) = name.chars().find(|c| !(c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))) {
        return Err(format!("{c:?} cannot be in an export name (letters, digits, - _ . only)"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_export_name_is_a_safe_folder_name() {
        assert_eq!(check_name("Bamba-Cutaways_v2.1"), Ok(()));
        for bad in ["", ".hidden", "a/b", "a b", "..", "é", &"x".repeat(NAME_MAX + 1)] {
            assert!(check_name(bad).is_err(), "{bad:?}");
        }
    }
}
