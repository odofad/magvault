//! The per-module checks of a request's fields (after its action is known): Logging,
//! Library, Settings, Key module and Zmag manager requests.

use super::{action::RequestAction, request::Request};
use crate::error::{Error, Result};
use crate::textfile::check_card_field;

/// A Key request names a client label; `key-add` carries a public key Magvault accepts.
pub(super) fn check_keys(r: &Request) -> Result<()> {
    if !crate::gate::valid_client(&r.name) {
        crate::bail!("{:?} is not a client label", r.name);
    }
    if r.action == RequestAction::KeyAdd {
        crate::keys::parse_public(&r.public_key)?;
    }
    Ok(())
}

/// A Library request names its export; `export-create` its project and a name the bins can
/// take, `export-add` its clip.
pub(super) fn check_library(r: &Request) -> Result<()> {
    if !crate::util::uuid_ok(&r.export) {
        crate::bail!("export is not an export UUID");
    }
    match r.action {
        RequestAction::ExportCreate => {
            crate::library::check_name(&r.name).map_err(Error::new)?;
            if !crate::util::uuid_ok(&r.project) {
                crate::bail!("an export-create request names its project");
            }
        }
        RequestAction::ExportAdd if !crate::util::uuid_ok(&r.clip) => crate::bail!("clip is not a clip UUID"),
        _ => {}
    }
    Ok(())
}

/// A Settings request changes known roots, each to a one-line path.
pub(super) fn check_settings(r: &Request) -> Result<()> {
    if r.settings.is_empty() {
        crate::bail!("a settings-save request changes at least one root");
    }
    for (k, v) in &r.settings {
        if !crate::config::roots::ROOTS.contains(&k.as_str()) {
            crate::bail!("{k:?} is not a path.conf root");
        }
        check_card_field(k, v)?;
    }
    Ok(())
}

/// A Logging request names its clip (`log-clip`, with fields serve can store) or its mag.
pub(super) fn check_logging(r: &Request) -> Result<()> {
    if r.action == RequestAction::LogClip {
        if !crate::util::uuid_ok(&r.clip) {
            crate::bail!("clip is not a clip UUID");
        }
        r.log.check().map_err(Error::new)?;
    } else if !crate::util::uuid_ok(&r.mag) {
        crate::bail!("mag is not a mag UUID");
    }
    Ok(())
}

/// A Zmag manager request: `zmag-copy` names the mag and the zmag (`name`), `zmag-auto`
/// turns auto-backup `on` or `off` (`name`); `mag-evict`, `mag-unevict` and `mag-purge`
/// name the mag.
pub(super) fn check_zmag(r: &Request) -> Result<()> {
    match r.action {
        RequestAction::MagEvict | RequestAction::MagUnevict | RequestAction::MagPurge => {
            if !crate::util::uuid_ok(&r.mag) {
                crate::bail!("mag is not a mag UUID");
            }
        }
        RequestAction::ZmagForget if !crate::zmag::valid_name(&r.name) => {
            crate::bail!("{:?} is not a zmag name (zmag-NN)", r.name)
        }
        RequestAction::ZmagForget => {}
        RequestAction::DriveFailing if !crate::zmag::valid_serial(&r.name) => {
            crate::bail!("{:?} is not a drive serial", r.name)
        }
        RequestAction::DriveFailing if r.notes.len() > 300 || r.notes.contains('\n') => {
            crate::bail!("what the helper said must be one line of at most 300 bytes")
        }
        RequestAction::DriveFailing => {}
        RequestAction::ZmagCopy => {
            if !crate::util::uuid_ok(&r.mag) {
                crate::bail!("mag is not a mag UUID");
            }
            if !crate::zmag::valid_name(&r.name) {
                crate::bail!("{:?} is not a zmag name (zmag-NN)", r.name);
            }
        }
        _ if crate::zmag::Auto::parse_word(&r.name).is_none() => {
            crate::bail!("zmag-auto takes on or off, not {:?}", r.name)
        }
        _ => {}
    }
    Ok(())
}
