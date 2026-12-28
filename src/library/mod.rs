//! The Library module's server side (PLAN.md "Library module", "Export bins",
//! "exportcard.txt", D35): exports of whole mags, their cards in the bins folder, and the
//! cold-pull requests an export makes for the Zmag manager. The server TUI's Library screen
//! and `magvault exports` send the changes as requests; serve applies them ([`apply`]). A
//! client only looks, at its copy of the catalogue ([`source`]); the gate refuses its export
//! requests ([`gate`]).
//!
//! An export is a folder `bins/<name>/` holding `exportcard.txt` (the record, [`card`]) and
//! a copy of each of its mags; the database indexes it ([`store`]). serve's worker copies
//! the mags in ([`export`]), and notices what people deleted or changed there ([`watch`]).

pub mod apply;
pub mod bins;
pub mod card;
pub mod export;
pub mod gate;
pub mod grant;
pub mod rows;
pub mod search;
pub mod sort;
pub mod source;
pub mod store;
pub mod watch;

/// An export as the Library screens show it: its header, its mags with their copy state and
/// its cold pulls.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExportView {
    pub id: String,
    pub name: String,
    pub project_id: String,
    pub mags: Vec<store::ExportMag>,
    pub pulls: Vec<store::ColdPull>,
}

/// An export as the Library's name prompt knows it: a name typed again reopens it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExportName {
    pub id: String,
    pub name: String,
    /// Empty when its project was removed.
    pub project_id: String,
    /// Its folder was deleted from the bins (D38); exporting under its name brings it back.
    /// Known on the server only.
    pub removed: bool,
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

/// A name the bins can take, made from `text` (a project's or a mag's name): every other
/// character becomes `-`, no leading `.`, at most [`NAME_MAX`] characters. The name prompt
/// offers it; the admin may change it.
pub fn suggest_name(text: &str) -> String {
    let s: String = text
        .trim()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') { c } else { '-' })
        .collect();
    s.trim_start_matches('.').chars().take(NAME_MAX).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_suggested_name_is_one_the_bins_can_take() {
        assert_eq!(suggest_name("Lions At Home"), "Lions-At-Home");
        assert_eq!(suggest_name("2026_11_27_Bamba_A7III_Mag13"), "2026_11_27_Bamba_A7III_Mag13");
        assert_eq!(suggest_name(" .Ågo/2 "), "-go-2");
        assert_eq!(suggest_name(&"x".repeat(80)).len(), NAME_MAX);
        for t in ["Lions At Home", " .Ågo/2 ", "Ngorongoro Crater (2025)"] {
            assert_eq!(check_name(&suggest_name(t)), Ok(()), "{t}");
        }
    }

    #[test]
    fn an_export_name_is_a_safe_folder_name() {
        assert_eq!(check_name("Bamba-Cutaways_v2.1"), Ok(()));
        for bad in ["", ".hidden", "a/b", "a b", "..", "é", &"x".repeat(NAME_MAX + 1)] {
            assert!(check_name(bad).is_err(), "{bad:?}");
        }
    }
}
