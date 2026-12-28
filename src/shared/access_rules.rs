//! The people and the computers that have access to a server (PLAN.md D32, D72): the names and
//! the numbers their accounts may have, and `users.txt` in the config folder, which keeps them.
//! serve writes the file; the root helper checks every account by the same rules, and reads
//! the file when the drives are moved to another server. It holds no password and no key.
//!
//! Standard library only, no `crate::` paths: it compiles inside both binaries.

pub const FORMAT: &str = "magvault-users/1";
pub const FILE: &str = "users.txt";

/// The start of every such account's name. It keeps them clear of the server's own people.
pub const PREFIX: &str = "mg_";
/// Their numbers: above the ones Ubuntu gives to people one after the other, below systemd's.
pub const FIRST: u32 = 40_000;
pub const LAST: u32 = 40_999;
/// The longest name of an account Linux takes.
const NAME_MAX: usize = 32;
/// The longest name of a person or a computer, as people write it.
const SHOWN_MAX: usize = 64;

/// Whose account it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Person,
    /// A computer that several people use. It never has a flag.
    Shared,
}

impl Kind {
    pub fn word(self) -> &'static str {
        match self {
            Kind::Person => "person",
            Kind::Shared => "shared",
        }
    }
}

/// An account of the file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct User {
    pub account: String,
    pub number: u32,
    pub kind: Kind,
    /// May manage projects; may run the server. Neither: dumps cards and logs, as everybody.
    pub producer: bool,
    pub admin: bool,
    /// Access was taken away. The line stays, so that the name and the number are never
    /// another's.
    pub gone: bool,
    /// The day access was given, `2026-12-28`.
    pub since: String,
    /// The name people read.
    pub name: String,
}

/// An account's name for a person's or a computer's: `John Smith` is `mg_john_smith`. Empty
/// when nothing of the name can be in one.
pub fn account_for(name: &str) -> String {
    let mut s = String::new();
    for c in name.trim().chars().flat_map(char::to_lowercase) {
        match plain(c) {
            Some(c) => s.push(c),
            None if !s.ends_with('_') && !s.is_empty() => s.push('_'),
            None => {}
        }
    }
    let s: String = s.chars().take(NAME_MAX - PREFIX.len()).collect();
    let s = s.trim_matches(['_', '-']);
    if s.is_empty() {
        String::new()
    } else {
        format!("{PREFIX}{s}")
    }
}

/// A letter as it may be in an account's name; an accent is left out.
fn plain(c: char) -> Option<char> {
    Some(match c {
        'a'..='z' | '0'..='9' | '-' => c,
        'à'..='å' => 'a',
        'ç' => 'c',
        'è'..='ë' => 'e',
        'ì'..='ï' => 'i',
        'ñ' => 'n',
        'ò'..='ö' | 'ø' => 'o',
        'ù'..='ü' => 'u',
        _ => return None,
    })
}

/// One of these accounts, by its name.
pub fn valid_account(account: &str) -> bool {
    account.len() <= NAME_MAX
        && account.strip_prefix(PREFIX).is_some_and(|rest| {
            rest.starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit())
                && rest.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '-' | '_'))
        })
}

pub fn valid_number(number: u32) -> bool {
    (FIRST..=LAST).contains(&number)
}

/// A name as it may be shown and kept: one line, no separator, not too long.
pub fn valid_shown(name: &str) -> bool {
    !name.is_empty()
        && name.trim() == name
        && name.chars().count() <= SHOWN_MAX
        && !name.chars().any(|c| c.is_control() || c == '|')
}

/// The fewest letters of an administrator's password.
pub const PASSWORD_MIN: usize = 8;

/// Why this cannot be an administrator's password, if it cannot.
pub fn password_refusal(password: &str) -> Option<String> {
    if password.chars().count() < PASSWORD_MIN {
        Some(format!("a password has at least {PASSWORD_MIN} letters"))
    } else if password.len() > 200 || password.chars().any(char::is_control) {
        Some("this cannot be typed again as a password".into())
    } else {
        None
    }
}

/// How the line with a new password begins on its way to the root helper: sudo's own password
/// may stand before it, and sudo leaves that there when a rule of its lets somebody in without.
pub const NEW_PASSWORD: &str = "new:";

/// The new password in what the root helper was given: the last line, by its name and never by
/// its place alone. `None`: there is none, or something else with it.
pub fn new_password(given: &str) -> Option<&str> {
    let lines: Vec<&str> = given.strip_suffix('\n')?.split('\n').collect();
    match lines[..] {
        [last] | [_, last] => last.strip_prefix(NEW_PASSWORD),
        _ => None,
    }
}

/// The next number nobody had: after every one that is in the file or on this computer.
/// `None`: they have run out.
pub fn next_number(taken: impl Iterator<Item = u32>) -> Option<u32> {
    let next = taken.filter(|n| valid_number(*n)).max().map_or(FIRST, |n| n + 1);
    valid_number(next).then_some(next)
}

fn flags(u: &User) -> String {
    let all = [(u.producer, "producer"), (u.admin, "admin")];
    let on: Vec<&str> = all.iter().filter(|(on, _)| *on).map(|(_, w)| *w).collect();
    if on.is_empty() {
        "-".into()
    } else {
        on.join(",")
    }
}

/// `account | number | person or shared | flags or - | active or gone | since | name`.
pub fn render(users: &[User]) -> String {
    std::iter::once(format!("format: {FORMAT}\n")).chain(users.iter().map(|u| line(u) + "\n")).collect()
}

/// One account, as a line of the file has it and as a request does.
pub fn line(u: &User) -> String {
    let state = if u.gone { "gone" } else { "active" };
    let kind = u.kind.word();
    format!("{} | {} | {kind} | {} | {state} | {} | {}", u.account, u.number, flags(u), u.since, u.name)
}

/// Read the file. Whoever wrote it, nothing passes that is not an account of this kind; one
/// line that is wrong refuses the file, as root may be about to act on it.
///
/// # Errors
/// It is no such file, one of a newer Magvault, or the line that is wrong.
pub fn parse(text: &str) -> Result<Vec<User>, String> {
    let mut lines = text.lines();
    match lines.next().and_then(|l| l.strip_prefix("format:")).map(str::trim) {
        Some(FORMAT) => {}
        Some(other) if other.starts_with("magvault-users/") => return Err("it was written by a newer Magvault".into()),
        _ => return Err(format!("{FILE} is not what a Magvault server writes")),
    }
    let mut users: Vec<User> = Vec::new();
    for (n, l) in lines.enumerate().filter(|(_, l)| !l.trim().is_empty()) {
        let u = user(l).map_err(|why| format!("{FILE}, line {}: {why}", n + 2))?;
        if users.iter().any(|x| x.account == u.account || x.number == u.number) {
            return Err(format!("{FILE}, line {}: that account or number is there twice", n + 2));
        }
        users.push(u);
    }
    Ok(users)
}

/// Read a [`line`].
///
/// # Errors
/// What is wrong with it.
pub fn user(line: &str) -> Result<User, &'static str> {
    let f: Vec<&str> = line.splitn(7, " | ").collect();
    let [account, number, kind, flags, state, since, name] = f.as_slice() else { return Err("seven parts are needed") };
    let kind = match *kind {
        "person" => Kind::Person,
        "shared" => Kind::Shared,
        _ => return Err("neither a person nor a shared computer"),
    };
    let mut u = User {
        account: account.to_string(),
        number: number.parse().map_err(|_| "not a number")?,
        kind,
        producer: false,
        admin: false,
        gone: match *state {
            "active" => false,
            "gone" => true,
            _ => return Err("neither active nor gone"),
        },
        since: since.to_string(),
        name: name.to_string(),
    };
    for word in flags.split(',').filter(|w| *w != "-") {
        match word {
            "producer" => u.producer = true,
            "admin" => u.admin = true,
            _ => return Err("an unknown flag"),
        }
    }
    check(&u).map(|()| u)
}

/// May there be such an account?
///
/// # Errors
/// Why not.
pub fn check(u: &User) -> Result<(), &'static str> {
    let day = |d: &str| d.len() == 10 && d.chars().all(|c| c.is_ascii_digit() || c == '-');
    if !valid_account(&u.account) {
        Err("not the name of such an account")
    } else if !valid_number(u.number) {
        Err("not the number of such an account")
    } else if !valid_shown(&u.name) || !day(&u.since) {
        Err("not a name, or not a day")
    } else if u.kind == Kind::Shared && (u.producer || u.admin) {
        Err("a shared computer has no flag")
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn thabo() -> User {
        User {
            account: "mg_thabo_nkosi".into(),
            number: FIRST,
            kind: Kind::Person,
            producer: true,
            admin: false,
            gone: false,
            since: "2026-12-28".into(),
            name: "Thabo Nkosi".into(),
        }
    }

    #[test]
    fn a_new_password_is_known_by_its_name_and_the_openers_is_never_taken_for_it() {
        assert_eq!(new_password("new:the new one\n"), Some("the new one"));
        assert_eq!(new_password("mine\nnew:the new one\n"), Some("the new one"), "sudo left the first line");
        assert_eq!(new_password("new:mine\nnew:the new one\n"), Some("the new one"));
        for bad in ["", "\n", "mine\n", "mine\nthe new one\n", "new:cut of", "new:a\nmine\n", "a\nb\nnew:c\n"] {
            assert_eq!(new_password(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn a_persons_name_becomes_an_accounts_name_that_linux_takes() {
        for (name, account) in [
            ("John Smith", "mg_john_smith"),
            ("  Zoë  O'Brien ", "mg_zoe_o_brien"),
            ("ws-logging-2", "mg_ws-logging-2"),
            ("root", "mg_root"),
            ("名前", ""),
            ("../../etc", "mg_etc"),
        ] {
            assert_eq!(account_for(name), account, "{name}");
            assert!(account.is_empty() || valid_account(account));
        }
        let long = account_for(&"a".repeat(80));
        assert!(long.len() == NAME_MAX && valid_account(&long));
        for bad in ["thabo", "mg_", "mg_-x", "mg_A", "mg_a b", "mg_a/../b", "mg_a:b", "root"] {
            assert!(!valid_account(bad), "{bad}");
        }
    }

    #[test]
    fn a_password_has_eight_letters_and_is_one_line() {
        assert!(password_refusal("seven77").is_some() && password_refusal("eight888").is_none());
        assert!(password_refusal("two lines\nroot:x").is_some() && password_refusal(&"a".repeat(201)).is_some());
    }

    #[test]
    fn a_number_is_never_given_twice_and_never_an_ordinary_persons() {
        assert_eq!(next_number([].into_iter()), Some(FIRST));
        assert_eq!(next_number([1000, FIRST, FIRST + 4, 60_001].into_iter()), Some(FIRST + 5));
        assert_eq!(next_number([LAST].into_iter()), None);
    }

    #[test]
    fn the_file_reads_back_and_one_wrong_line_refuses_it_whole() {
        let cart = User {
            account: "mg_rafiki".into(),
            number: FIRST + 1,
            kind: Kind::Shared,
            producer: false,
            gone: true,
            name: "rafiki (field cart)".into(),
            ..thabo()
        };
        let text = render(&[thabo(), cart.clone()]);
        assert_eq!(parse(&text), Ok(vec![thabo(), cart]));
        assert!(text.contains("mg_thabo_nkosi | 40000 | person | producer | active | 2026-12-28 | Thabo Nkosi\n"));
        let good = "mg_a | 40005 | person | - | active | 2026-12-28 | A";
        for (from, to) in [
            ("mg_a", "root"),
            ("40005", "0"),
            ("40005", "1000"),
            ("40005", "40000"),
            ("| - |", "| wheel |"),
            ("person | -", "shared | admin"),
            ("active", "x"),
            ("2026-12-28", "today"),
            (" | A", " | A\u{1b}[2J"),
            (" | A", ""),
        ] {
            assert!(parse(&format!("{text}{}\n", good.replacen(from, to, 1))).is_err(), "{to}");
        }
        assert!(parse(&format!("{text}{good}\n")).is_ok());
        assert!(parse("format: magvault-users/2\n").unwrap_err().contains("newer") && parse("").is_err());
    }
}
