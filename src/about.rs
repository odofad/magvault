//! The About page (PLAN.md "About"): Magvault's rhino, the version and the commit it is
//! built from, copyright and licence, where to find more, and the third-party software with
//! its licences. `magvault about` prints all of it; the TUI's About (F1, then `a`) shows the
//! same with the crates counted by licence.

/// The logo: a rhino, plain ASCII so it shows in any terminal (the owner's pick, 18
/// December 2026).
pub const RHINO: [&str; 6] = [
    r"      /|   ,^.",
    r"     / |_.'   `-._______________",
    r"    <     o                     `-.",
    r"     `-._   ._____________.--.     \~",
    r"         | |               |  |  | |",
    r"         |_|               |__|  |_|",
];

/// Under the rhino.
pub const NAME: &str = "   M A G V A U L T";

/// The crates Magvault is built from (`share/third-party.txt`, written by
/// `tests/third-party.sh` from Cargo.lock).
const THIRD_PARTY: &str = include_str!("../share/third-party.txt");

/// Software Magvault runs but does not contain, with its licence.
const TOOLS: [(&str, &str); 8] = [
    ("rsync and rrsync", "GPL-3.0"),
    ("FFmpeg and ffprobe", "GPL-2.0+ (Ubuntu)"),
    ("OpenZFS (zpool, zfs)", "CDDL-1.0"),
    ("OpenSSH (ssh, ssh-keygen)", "BSD"),
    ("smartmontools (smartctl)", "GPL-2.0"),
    ("util-linux (lsblk, findmnt)", "GPL-2.0"),
    ("sudo", "ISC"),
    ("git (at build time only)", "GPL-2.0"),
];

/// `0.1.0 (4a9d61a)`: the version and the commit it is built from.
pub fn version() -> String {
    format!("{} ({})", env!("CARGO_PKG_VERSION"), env!("MAGVAULT_COMMIT"))
}

/// One crate of the third-party list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Crate {
    pub name: String,
    pub version: String,
    pub licence: String,
}

/// The crates in `share/third-party.txt`.
pub fn crates() -> Vec<Crate> {
    THIRD_PARTY
        .lines()
        .filter(|l| !l.starts_with('#') && !l.starts_with("format:") && !l.trim().is_empty())
        .filter_map(|l| {
            let mut w = l.splitn(3, ' ');
            Some(Crate { name: w.next()?.into(), version: w.next()?.into(), licence: w.next()?.into() })
        })
        .collect()
}

/// The top of the page: the rhino, the name, and who, what and which licence.
fn head() -> Vec<String> {
    let mut l: Vec<String> = RHINO.iter().map(|s| (*s).to_string()).collect();
    l.push(String::new());
    l.push(format!("{NAME}      archive system for camera media mags"));
    l.push(format!(
        "Version    {}, built from commit {} of {}",
        env!("CARGO_PKG_VERSION"),
        env!("MAGVAULT_COMMIT"),
        env!("MAGVAULT_COMMIT_DATE")
    ));
    l.push("Copyright  © 2026 Painted Dog TV (Pty) Ltd.".into());
    l.push("Licence    Apache License 2.0 (the LICENSE file); the source: https://github.com/odofad/magvault".into());
    let (build, sources) = crate::lists::species::credits();
    l.push(format!("Animals    the Painted Dog species list, build {build}, made from:"));
    l.extend(sources.iter().map(|s| format!("           {s}")));
    l.push("Family     MagPlay (player), Vitalstatistix (machine health), MagStudio (rules, backups)".into());
    l
}

/// The tools Magvault runs, and SQLite, which it links; `per_line` tools to a line.
fn tools(per_line: usize) -> Vec<String> {
    let mut l = vec!["SQLite (public domain) is linked from the system. Runs, not included:".into()];
    l.extend(TOOLS.chunks(per_line).map(|row| {
        let cells: Vec<String> = row.iter().map(|(t, lic)| format!("{t:<29}{lic:<18}")).collect();
        format!("  {}", cells.join("")).trim_end().to_string()
    }));
    l
}

/// `magvault about`: everything, every crate on its own line.
pub fn full() -> Vec<String> {
    let crates = crates();
    let mut l = head();
    l.push(String::new());
    l.push(format!("Built from {} Rust crates, each under its own licence:", crates.len()));
    let w = crates.iter().map(|c| c.name.len() + c.version.len() + 1).max().unwrap_or(0) + 2;
    l.extend(crates.iter().map(|c| format!("  {:<w$}{}", format!("{} {}", c.name, c.version), c.licence)));
    l.push(String::new());
    l.push("The words of a join code: the English list of BIP 39, by its authors (MIT)".into());
    l.push(String::new());
    l.extend(tools(1));
    l
}

/// The TUI's About: as [`full`], with the crates counted by licence.
pub fn short() -> Vec<String> {
    let crates = crates();
    let mut counts: Vec<(String, usize)> = Vec::new();
    for c in &crates {
        let lic = same_licence(&c.licence);
        match counts.iter_mut().find(|(l, _)| *l == lic) {
            Some((_, n)) => *n += 1,
            None => counts.push((lic, 1)),
        }
    }
    counts.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let mut l = head();
    l.push(String::new());
    l.push(format!("Built from {} Rust crates (every one by name: magvault about):", crates.len()));
    l.extend(counts.iter().take(2).map(|(lic, n)| format!("  {n:>3}  {lic}")));
    let rest: usize = counts.iter().skip(2).map(|(_, n)| n).sum();
    if rest > 0 {
        l.push(format!("  {rest:>3}  under other open licences"));
    }
    l.push(String::new());
    l.extend(tools(2));
    l
}

/// A licence expression with its choices in one order, so `MIT/Apache-2.0` and
/// `Apache-2.0 OR MIT` count as one licence.
fn same_licence(expr: &str) -> String {
    let mut choices: Vec<&str> = expr.split(" OR ").flat_map(|c| c.split('/')).map(str::trim).collect();
    choices.sort_unstable();
    choices.dedup();
    choices.join(" OR ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_licence_counts_once_however_its_choices_are_written() {
        assert_eq!(same_licence("MIT/Apache-2.0"), "Apache-2.0 OR MIT");
        assert_eq!(same_licence("MIT OR Apache-2.0"), same_licence("Apache-2.0 OR MIT"));
        assert_eq!(same_licence("Unlicense OR MIT"), "MIT OR Unlicense");
        assert_eq!(same_licence("MIT"), "MIT");
    }

    #[test]
    fn the_page_names_the_build_the_licence_and_every_crate() {
        assert!(version().starts_with(env!("CARGO_PKG_VERSION")) && version().ends_with(')'));
        let crates = crates();
        assert!(crates.iter().any(|c| c.name == "ratatui"), "the one direct dependency is listed");
        assert!(crates.iter().all(|c| !c.licence.is_empty() && !c.version.is_empty()));
        let full = full().join("\n");
        for want in [
            "M A G V A U L T",
            "Apache License 2.0",
            "Painted Dog TV",
            "SpeciesNet 4.0, © Google LLC",
            "Mammal Diversity Database",
            "built from commit",
            "ratatui ",
        ] {
            assert!(full.contains(want), "{want}\n{full}");
        }
        assert!(full.lines().filter(|l| l.starts_with("  ") && l.contains(" MIT")).count() > 10);
        let short = short();
        let counted: usize = short
            .iter()
            .skip_while(|l| !l.contains("Rust crates"))
            .skip(1)
            .take_while(|l| !l.is_empty())
            .flat_map(|l| l.split_whitespace().filter_map(|w| w.parse::<usize>().ok()).collect::<Vec<_>>())
            .sum();
        assert_eq!(counted, crates.len(), "the short page counts every crate once");
        assert!(short.len() <= 26, "the short page fits a 120x36 screen: {}", short.len());
        let widest = short.iter().map(String::as_str).chain(full.lines()).map(|l| l.chars().count()).max();
        assert!(widest <= Some(96), "every line fits the 96-wide popup: {widest:?}");
    }
}
