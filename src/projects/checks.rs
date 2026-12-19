//! The per-module checks of a request's fields (after its action is known): Logging,
//! Library, Settings, Key module and Zmag manager requests.

use super::{action::RequestAction, request::Request};
use crate::error::{Error, Result};
use crate::textfile::check_card_field;

/// A Key request names a client label; `key-add` carries a public key Magvault accepts.
pub(super) fn check_keys(r: &Request) -> Result<()> {
    let b = r.keys()?;
    if !crate::gate::valid_client(&b.label) {
        crate::bail!("{:?} is not a client label", b.label);
    }
    if r.action == RequestAction::KeyAdd {
        crate::keys::parse_public(&b.public_key)?;
    }
    Ok(())
}

/// A Library request names its export; `export-create` its project and a name the bins can
/// take, `export-add` its clip.
pub(super) fn check_library(r: &Request) -> Result<()> {
    let b = r.library()?;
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
        RequestAction::ExportAdd if !crate::util::uuid_ok(&b.clip) => crate::bail!("clip is not a clip UUID"),
        _ => {}
    }
    Ok(())
}

/// A Settings request changes known roots, each to a one-line path.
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

/// A Logging request names its clip (`log-clip`, with fields serve can store) or its mag.
pub(super) fn check_logging(r: &Request) -> Result<()> {
    let b = r.logging()?;
    if r.action == RequestAction::LogClip {
        if !crate::util::uuid_ok(&b.clip) {
            crate::bail!("clip is not a clip UUID");
        }
        b.log.check().map_err(Error::new)?;
    } else if !crate::util::uuid_ok(&b.mag) {
        crate::bail!("mag is not a mag UUID");
    }
    Ok(())
}

/// A Zmag manager request: `zmag-copy` names the mag and the zmag, `zmag-forget` the zmag,
/// `drive-failing` the serial and what the helper said; `mag-evict`, `mag-unevict` and
/// `mag-purge` name the mag. (`zmag-auto`'s on or off is checked as it is read.)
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
    match r.action {
        RequestAction::MagEvict | RequestAction::MagUnevict | RequestAction::MagPurge => mag_ok(),
        RequestAction::ZmagForget => zmag_ok(),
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
