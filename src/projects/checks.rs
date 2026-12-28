//! The per-module checks of a request's fields (after its action is known): Logging,
//! Library, Settings, Access and Zmag manager requests.

use super::{action::RequestAction, request::Request};
use crate::error::{Error, Result};
use crate::shared::access_rules::valid_account;
use crate::textfile::check_card_field;

/// A Key request names a key's label; one that adds a key carries a public key Magvault accepts.
pub(super) fn check_keys(r: &Request) -> Result<()> {
    let b = r.keys()?;
    match r.action {
        RequestAction::AccessKeep if b.user.is_none() => crate::bail!("{} names nobody", r.action),
        RequestAction::AccessKeep => return Ok(()),
        RequestAction::AccessEnd | RequestAction::ComputerAdd if !valid_account(&b.account) => {
            crate::bail!("{:?} is not an account of somebody with access", b.account)
        }
        RequestAction::AccessEnd => return Ok(()),
        _ => {}
    }
    if !crate::gate::valid_client(&b.label) {
        crate::bail!("{:?} is not a client label", b.label);
    }
    if r.action.keys().contains(&super::action::Slot::PublicKey) {
        crate::keys::parse_public(&b.public_key)?;
    }
    Ok(())
}

/// A Library request names its export; `export-create` its project and a name the bins can
/// take, `export-add` its mags. `mag-move`, `mag-copy` and `mag-remove` name their mag and the
/// projects it leaves and joins.
pub(super) fn check_library(r: &Request) -> Result<()> {
    let b = r.library()?;
    let id = |v: &str, what: &str| {
        if crate::util::uuid_ok(v) {
            Ok(())
        } else {
            Err(Error::new(format!("{what} is not a {what} UUID")))
        }
    };
    match r.action {
        RequestAction::MagMove | RequestAction::MagCopy | RequestAction::MagRemove => {
            b.mags().try_for_each(|m| id(m, "mag"))?;
            if r.action != RequestAction::MagCopy {
                id(&b.project, "project")?;
            }
            if r.action != RequestAction::MagRemove && !crate::util::uuid_ok(&b.target) {
                crate::bail!("target is not a project UUID");
            }
            return Ok(());
        }
        _ => {}
    }
    if r.action != RequestAction::ExportAdd {
        one_mag(r, &b.also)?;
    }
    if !crate::util::uuid_ok(&b.export) {
        crate::bail!("export is not an export UUID");
    }
    match r.action {
        RequestAction::ExportCreate => {
            crate::library::check_name(&b.name).map_err(Error::new)?;
            if !crate::util::uuid_ok(&b.project) {
                crate::bail!("an export-create request names its project");
            }
        }
        RequestAction::ExportAdd => b.mags().try_for_each(|m| id(m, "mag"))?,
        _ => {}
    }
    Ok(())
}

/// A Settings request changes known roots, each to a one-line path.
/// A Profile editor request: a profile id (it is the file name, so never a path), only the
/// type's own fields, a copy only of a new profile (PLAN.md D51).
pub(super) fn check_profile(r: &Request) -> Result<()> {
    let b = r.profile()?;
    for id in std::iter::once(&b.id).chain((!b.from.is_empty()).then_some(&b.from)) {
        if !crate::profiles::valid_id(id) {
            crate::bail!("{id:?} is not a profile id");
        }
    }
    if !b.from.is_empty() && !b.new {
        crate::bail!("only a new profile is copied from another");
    }
    let keys = b.kind.keys();
    for (k, v) in &b.values {
        if !keys.contains(&k.as_str()) {
            crate::bail!("{k:?} is not a field of {} profiles", b.kind);
        }
        check_card_field(k, v)?;
    }
    if r.action == RequestAction::ProfileSave && b.values.is_empty() {
        crate::bail!("a profile-save request carries the profile's fields");
    }
    Ok(())
}

pub(super) fn check_settings(r: &Request) -> Result<()> {
    let b = r.settings()?;
    if b.roots.is_empty() {
        crate::bail!("a settings-save request changes at least one root");
    }
    for (k, v) in &b.roots {
        if !crate::config::roots::ROOTS.contains(&k.as_str()) {
            crate::bail!("{k:?} is not a path.conf root");
        }
        check_card_field(k, v)?;
    }
    Ok(())
}

/// A Logging request names its clips and the fields that change (`log-items`), its clip or
/// mag and a text (`note-add`), or its mag. The values' form is checked as they are read;
/// serve checks them against the lists.
pub(super) fn check_logging(r: &Request) -> Result<()> {
    let b = r.logging()?;
    if let Some(i) = b.items.iter().find(|i| !crate::util::uuid_ok(i)) {
        crate::bail!("item {i:?} is not a clip's id");
    }
    let on_mag = || match crate::util::uuid_ok(&b.mag) {
        true => Ok(()),
        false => Err(Error::new("mag is not a mag UUID".into())),
    };
    match r.action {
        RequestAction::LogItems if b.items.is_empty() => crate::bail!("log-items needs at least one item"),
        RequestAction::LogItems if b.values.is_empty() => crate::bail!("log-items needs at least one field"),
        RequestAction::LogItems => {}
        RequestAction::LogImport => {
            on_mag()?;
            if b.items.is_empty() || b.import.is_none() {
                crate::bail!("log-import needs an import and at least one item");
            }
        }
        RequestAction::ProxyFault => {
            if b.items.len() != 1 || b.text.is_empty() {
                crate::bail!("proxy-fault needs one item and a text");
            }
            crate::cliplog::check_text("text", &b.text).map_err(Error::new)?;
        }
        RequestAction::NoteAdd => {
            if b.text.is_empty() {
                crate::bail!("a note needs a text");
            }
            crate::cliplog::check_text("note", &b.text).map_err(Error::new)?;
            match b.items.as_slice() {
                [] => on_mag()?,
                [_] if b.mag.is_empty() => {}
                _ => crate::bail!("a note is on one clip or on one mag"),
            }
        }
        RequestAction::LogMag if !b.operator.is_empty() && !crate::util::uuid_ok(&b.operator) => {
            crate::bail!("operator is not a person's id")
        }
        _ => on_mag()?,
    }
    if r.action == RequestAction::LogMag {
        on_mag()?;
    }
    Ok(())
}

/// An action about one mag only is refused with more, never applied to the first alone.
fn one_mag(r: &Request, also: &[String]) -> Result<()> {
    if !also.is_empty() {
        crate::bail!("{} takes one mag, not {}", r.action, also.len() + 1);
    }
    Ok(())
}

/// A Zmag manager request: `zmag-copy` names the mag (or several) and the zmag, `zmag-check` the
/// zmag and maybe mags, `zmag-check-stop` and `zmag-forget` the zmag,
/// `drive-failing` the serial and what the helper said; `mag-evict`, `mag-unevict` and
/// `mag-purge` name the mag, `mag-pull` too, by folder or id; `pull-cancel` the pull.
pub(super) fn check_zmag(r: &Request) -> Result<()> {
    let b = r.zmag()?;
    let mag_ok = || if crate::util::uuid_ok(&b.mag) { Ok(()) } else { Err(Error::new("mag is not a mag UUID".into())) };
    let zmag_ok = || {
        if crate::zmag::valid_name(&b.zmag) {
            Ok(())
        } else {
            Err(Error::new(format!("{:?} is not a zmag name (zmag-NN)", b.zmag)))
        }
    };
    if !matches!(r.action, RequestAction::ZmagCopy | RequestAction::ZmagCheck) {
        one_mag(r, &b.also)?;
    }
    match r.action {
        RequestAction::MagEvict | RequestAction::MagUnevict | RequestAction::MagPurge | RequestAction::MagLook => {
            mag_ok()
        }
        RequestAction::MagMend if b.zmag.is_empty() || b.zmag.contains('/') => {
            crate::bail!("name is not a zmag or a snapshot")
        }
        RequestAction::MagMend => mag_ok(),
        // A program names a mag as the catalogue does, by its folder, or by its id.
        RequestAction::MagPull if b.mag.is_empty() => crate::bail!("the request has no mag: line"),
        RequestAction::MagPull if b.mag.contains('/') => {
            crate::bail!("mag is not a mag's folder name")
        }
        RequestAction::MagPull if b.reason.len() > crate::zmag::asks::REASON_MAX => {
            crate::bail!("the reason is longer than {} bytes", crate::zmag::asks::REASON_MAX)
        }
        RequestAction::PullCancel if !crate::util::uuid_ok(&b.pull) => crate::bail!("pull is not a pull's id"),
        RequestAction::ZmagForget | RequestAction::ZmagCheckStop => zmag_ok(),
        // Without a mag: every copy on the zmag.
        RequestAction::ZmagCheck if b.mag.is_empty() => zmag_ok(),
        RequestAction::ZmagCheck => mag_ok().and_then(|()| zmag_ok()),
        RequestAction::DriveFailing if !crate::zmag::valid_serial(&b.serial) => {
            crate::bail!("{:?} is not a drive serial", b.serial)
        }
        // §14 allowed: a check that the helper's text is one line, not a decision by its words.
        RequestAction::DriveFailing if b.said.len() > 300 || b.said.contains('\n') => {
            crate::bail!("what the helper said must be one line of at most 300 bytes")
        }
        RequestAction::ZmagCopy => mag_ok().and_then(|()| zmag_ok()),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile_edit::ProfileKind;

    #[test]
    fn a_profile_request_names_a_profile_id_and_only_its_types_fields() {
        let save = |id: &str, new: bool, from: &str, values: &[(&str, &str)]| {
            let mut r = Request::profile_delete(ProfileKind::Encoder, id).unwrap();
            r.action = RequestAction::ProfileSave;
            if let super::super::Body::Profiles(b) = &mut r.body {
                b.new = new;
                b.from = from.into();
                b.values = values.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
            }
            check_profile(&r).map_err(|e| e.into_msg())
        };
        assert!(save("review-540", true, "default-320p", &[("height", "540")]).is_ok());
        assert!(save("../x", false, "", &[("height", "540")]).unwrap_err().contains("is not a profile id"));
        assert!(save("a", true, "../b", &[("height", "540")]).unwrap_err().contains("is not a profile id"));
        assert!(save("a", false, "b", &[("height", "540")]).unwrap_err().contains("only a new profile is copied"));
        assert!(save("a", false, "", &[("gamma", "x")])
            .unwrap_err()
            .contains("\"gamma\" is not a field of encoder profiles"));
        assert!(save("a", false, "", &[]).unwrap_err().contains("carries the profile's fields"));
        assert!(check_profile(&Request::profile_delete(ProfileKind::Camera, "sony-fx6").unwrap()).is_ok());
    }
}
