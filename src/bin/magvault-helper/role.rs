//! Which side this computer is: `/etc/magvault/role` says `server` or `client`, and the helper
//! refuses the other side's verbs (PLAN.md D52). The packages install the file. Without one
//! (a computer set up by hand before the packages) every verb is allowed, as before.

use super::setup_rules::ROLE_FILE as ROLE;
use super::{die, only_roots};

/// The side a verb belongs to: field drives are the client's, everything else the server's.
fn side(verb: &str) -> &'static str {
    if verb.starts_with("usb-") {
        "client"
    } else {
        "server"
    }
}

/// Why `verb` may not run on a computer whose role file reads `role`.
fn refusal(verb: &str, role: &str) -> Option<String> {
    match (role.trim(), side(verb)) {
        (r, s) if r == s => None,
        ("server" | "client", s) => Some(format!("{verb} is for a Magvault {s}; this computer is a {}", role.trim())),
        _ => Some(format!("{ROLE} says neither server nor client")),
    }
}

/// Stop here when `verb` belongs to the other side, or when the role file cannot be trusted.
pub fn check(verb: &str) {
    let role = match std::fs::read_to_string(ROLE) {
        Ok(role) => role,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return,
        Err(e) => die(&format!("cannot read {ROLE}: {e}")),
    };
    if !only_roots(ROLE) {
        die(&format!("{ROLE} must be a file that only root can write"));
    }
    if let Some(why) = refusal(verb, &role) {
        die(&why);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_side_runs_its_own_verbs_and_a_strange_role_runs_none() {
        assert_eq!(refusal("zmag-create", "server\n"), None);
        assert_eq!(refusal("usb-format", "client"), None);
        let other = "zmag-create is for a Magvault server; this computer is a client";
        assert_eq!(refusal("zmag-create", "client\n").as_deref(), Some(other));
        for verb in ["readers-add", "snapshots-clear", "zmag-import"] {
            assert!(refusal(verb, "client").is_some(), "{verb}");
        }
        for verb in ["usb-format", "usb-clean", "usb-open"] {
            assert!(refusal(verb, "server").is_some(), "{verb}");
        }
        assert!(refusal("usb-format", "").is_some());
        assert!(refusal("zmag-create", "both").is_some());
    }
}
