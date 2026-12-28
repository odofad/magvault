//! The root helper's verb for a program's right to ask for cold mags (PLAN.md D36,
//! docs/app-access.md §10b):
//!
//!   readers-pulls <account> yes|no <event folder>
//!       `yes` gives an account with read access its own folder in the inbox,
//!       `inbox/<account>/` (the account writes, serve's group takes things out), and one for
//!       the answers, `answers/<account>/` (serve writes, the account's group reads). The
//!       first is the right: serve asks who owns it. `no` removes both.
//!
//! Only root can do it: `inbox/` is closed to every account but serve's, and only root gives
//! a folder to another account. The two folders are found through open handles, as in
//! `readers.rs`, and a folder that is a client key's is left alone.

use super::reader_access::{names, open_below, valid_account, READERS_GROUP, READER_USER, ROLES};
use super::readers::{ask, caller, caller_group, is_member, own_folder, uid_of};
use super::{die, sys};
use std::fs::File;
use std::io::{Error, ErrorKind, Result};
use std::os::unix::fs::{MetadataExt, PermissionsExt};

const INBOX: &str = "inbox";
const ANSWERS: &str = "answers";
/// A program's folder in the inbox: serve's group takes the requests out.
const ASKS_MODE: u32 = 0o2770;

/// Who owns one of the two folders, and its mode (`layout::CLIENT_FOLDER_MODE`,
/// `CLIENT_ANSWERS_MODE`).
#[derive(Clone, Copy)]
struct Own {
    uid: u32,
    gid: u32,
    mode: u32,
}

fn taken(what: &str) -> Error {
    Error::other(format!(
        "{what} there is somebody else's, a client key's perhaps; this program needs an account of another name"
    ))
}

/// May the folder `account` in `parent` become `own`? One that is not there, or its own
/// already, or one this helper made and did not finish.
fn free(parent: &File, account: &str, own: Own) -> Result<()> {
    let Some(f) = open_below(parent, account)? else { return Ok(()) };
    let m = f.metadata()?;
    let half_made = m.uid() == 0 && names(&f)?.is_empty();
    if m.is_dir() && (half_made || (m.uid(), m.gid()) == (own.uid, own.gid)) {
        return Ok(());
    }
    Err(taken(&format!("the folder {account}")))
}

fn make(parent: &File, account: &str, own: Own) -> Result<()> {
    match std::fs::create_dir(sys::path_of(parent).join(account)) {
        Err(e) if e.kind() != ErrorKind::AlreadyExists => return Err(e),
        _ => {}
    }
    let f = open_below(parent, account)?.ok_or_else(|| taken("what is"))?;
    std::os::unix::fs::fchown(&f, Some(own.uid), Some(own.gid))?;
    f.set_permissions(std::fs::Permissions::from_mode(own.mode))
}

fn below(event_folder: &File, name: &str) -> Result<File> {
    open_below(event_folder, name)?
        .ok_or_else(|| Error::other(format!("no folder {name}/; start `magvault serve` once")))
}

/// Both folders, the inbox last: it is the right itself.
fn give(event_folder: &File, account: &str, (uid, gid): (u32, u32), (serve, group): (u32, u32)) -> Result<()> {
    let (inbox, answers) = (below(event_folder, INBOX)?, below(event_folder, ANSWERS)?);
    let asks = Own { uid, gid: group, mode: ASKS_MODE };
    let told = Own { uid: serve, gid, mode: 0o2750 };
    free(&inbox, account, asks)?;
    free(&answers, account, told)?;
    make(&answers, account, told)?;
    make(&inbox, account, asks)
}

/// Remove both; `false` when the account has none. serve's own folder in the inbox is a
/// client key's.
pub(super) fn take(event_folder: &File, account: &str, serve: u32) -> Result<bool> {
    let inbox = below(event_folder, INBOX)?;
    let theirs = match open_below(&inbox, account)? {
        Some(f) => f.metadata()?.uid() != serve,
        None => false,
    };
    if !theirs {
        return Ok(false);
    }
    // The right goes first. Neither call follows a link, in the folder or below it.
    std::fs::remove_dir_all(sys::path_of(&inbox).join(account))?;
    let answers = below(event_folder, ANSWERS)?;
    if open_below(&answers, account)?.is_some() {
        std::fs::remove_dir_all(sys::path_of(&answers).join(account))?;
    }
    Ok(true)
}

/// `readers-setup`: a program owns its folder in the inbox, so it can close it to serve; its
/// group and mode are set again. A folder that is not the account's it is named after is
/// left alone.
pub(super) fn mend(event_folder: &File, serve: u32, group: u32) -> Result<()> {
    let Some(inbox) = open_below(event_folder, INBOX)? else { return Ok(()) };
    for name in names(&inbox)? {
        let Some(f) = open_below(&inbox, &name)? else { continue };
        let m = f.metadata()?;
        if m.is_dir() && m.uid() != serve && valid_account(&name) && uid_of(&name) == Some(m.uid()) {
            std::os::unix::fs::fchown(&f, None, Some(group))?;
            f.set_permissions(std::fs::Permissions::from_mode(ASKS_MODE))?;
        }
    }
    Ok(())
}

/// `readers-pulls`.
pub(super) fn pulls(args: &[String]) {
    let [account, what, event_folder] = args else { die("usage: readers-pulls <account> yes|no <event folder>") };
    if !valid_account(account) || ROLES.contains(&account.as_str()) {
        die(&format!("{account:?} is not a program's account name"));
    }
    if account == READER_USER {
        die("a reader key has a right of its own; it is given on the Access screen");
    }
    let (dir, shown) = own_folder(event_folder);
    let shown = shown.display();
    match what.as_str() {
        "yes" => {
            if !is_member(account, READERS_GROUP) {
                die(&format!("{account} has no read access; give it that first"));
            }
            let gid = ask("id", &["-g", account]).and_then(|g| g.parse().ok());
            let (Some(uid), Some(gid)) = (uid_of(account), gid) else {
                die(&format!("cannot read the ids of {account}"))
            };
            if let Err(e) = give(&dir, account, (uid, gid), (caller(), caller_group())) {
                die(&format!("{account} was not given the right: {e}"));
            }
            println!(
                "{account} may ask for cold mags: its requests go into {shown}/{INBOX}/{account}/, \
                 the answers come in {shown}/{ANSWERS}/{account}/"
            );
        }
        "no" => match take(&dir, account, caller()) {
            Ok(true) => println!("{account} may not ask for cold mags any more; what it asked for already stays asked"),
            Ok(false) => println!("{account} could not ask for cold mags; nothing was changed"),
            Err(e) => die(&format!("the right was not taken from {account}: {e}")),
        },
        _ => die("say yes or no"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_gets_both_folders_and_a_client_keys_are_left_alone() {
        let top = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(format!("target/tmp/pull-rights-{}", std::process::id()));
        for d in ["inbox/dit-a", "answers/dit-a"] {
            std::fs::create_dir_all(top.join(d)).unwrap();
        }
        let m = std::fs::metadata(&top).unwrap();
        let (me, group) = (m.uid(), m.gid());
        let dir = File::open(&top).unwrap();
        // The folder is serve's: another account does not get it, and it is not removed.
        std::fs::write(top.join("inbox/dit-a/x.req"), "x").unwrap();
        assert!(give(&dir, "dit-a", (4242, 4242), (me, group)).unwrap_err().to_string().contains("client key"));
        assert!(!take(&dir, "dit-a", me).unwrap() && top.join("inbox/dit-a/x.req").exists());
        assert!(!take(&dir, "speciesnet", me).unwrap(), "it has none");
        // The program's account, here the one the test runs as; serve another.
        give(&dir, "speciesnet", (me, group), (me, group)).unwrap();
        give(&dir, "speciesnet", (me, group), (me, group)).unwrap();
        let mode = |d: &str| std::fs::metadata(top.join(d)).unwrap().mode() & 0o7777;
        assert_eq!((mode("inbox/speciesnet"), mode("answers/speciesnet")), (0o2770, 0o2750));
        std::fs::create_dir_all(top.join("inbox/speciesnet/deep/er")).unwrap();
        std::os::unix::fs::symlink(top.join("inbox/dit-a"), top.join("inbox/speciesnet/link")).unwrap();
        assert!(take(&dir, "speciesnet", me + 1).unwrap());
        assert!(!top.join("inbox/speciesnet").exists() && !top.join("answers/speciesnet").exists());
        assert!(top.join("inbox/dit-a/x.req").exists(), "a link in it is not followed");
        let _ = std::fs::remove_dir_all(&top);
    }
}
