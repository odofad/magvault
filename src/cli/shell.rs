//! Magvault as a login shell (PLAN.md D72): the accounts of people and shared computers have
//! no other. sshd starts a key's forced command as `<shell> -c "<command>"`; that one command,
//! as `magvault authorized-keys` wrote it, is taken, and nothing else ever runs. Started at
//! the server's own keyboard there is no argument, and Magvault opens as always.

use crate::error::{Error, ErrorKind, Result};
use std::path::Path;

/// The arguments to go on with: these, or those of the command that sshd gave the shell.
///
/// # Errors
/// The command is not Magvault's own gate.
pub(super) fn arguments(args: Vec<String>) -> Result<Vec<String>> {
    let [dash_c, line] = args.as_slice() else { return Ok(args) };
    if dash_c != "-c" {
        return Ok(args);
    }
    let exe = std::env::current_exe().map_err(|e| Error::new(format!("cannot find the magvault binary: {e}")))?;
    gate_line(line, &exe).ok_or_else(|| Error::with(ErrorKind::Refused, "this account opens Magvault only"))
}

/// `<exe> --config <dir> gate …`, or the door's `<exe> gate --join <folder>`, taken apart at its spaces: a key line holds no quotes
/// (`keys::in_command`), and no shell reads it.
fn gate_line(line: &str, exe: &Path) -> Option<Vec<String>> {
    let words: Vec<&str> = line.split(' ').collect();
    let ([program, "--config", _, "gate", ..] | [program, "gate", "--join", _]) = words.as_slice() else { return None };
    (Path::new(program) == exe).then(|| words[1..].iter().map(ToString::to_string).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_gate_of_this_very_program_runs_from_a_shells_command() {
        let exe = Path::new("/usr/bin/magvault");
        let line = "/usr/bin/magvault --config /srv/c gate --spool /s --results /r --client ws-one";
        let args = gate_line(line, exe).unwrap();
        assert_eq!(args[..3], ["--config", "/srv/c", "gate"]);
        assert!(gate_line("/usr/bin/magvault gate --join /srv/e", exe).is_some());
        for other in [
            "",
            "/usr/bin/magvault gate --join /srv/e x",
            "sh",
            "/usr/bin/magvault",
            "/usr/bin/magvault ui",
            "/usr/bin/magvault --config /srv/c ui",
            "/tmp/magvault --config /srv/c gate --spool /s",
            "sh -c id; /usr/bin/magvault --config /srv/c gate",
        ] {
            assert!(gate_line(other, exe).is_none(), "{other}");
        }
        let said = arguments(vec!["-c".into(), "id".into()]).unwrap_err();
        assert_eq!(said.kind(), ErrorKind::Refused);
        let typed = vec!["logs".to_string(), "-f".into()];
        assert_eq!(arguments(typed.clone()).unwrap(), typed);
    }
}
