//! The operating manual inside the program (PLAN.md D77, issue 72): the pages of
//! `docs/sop/`, built in, so it is there without the internet and is always the one of this
//! version. The screens show it (`tui/manual.rs`), `magvault manual` prints it.

/// A page: its short name (the file's), and its text.
pub struct Page {
    pub name: &'static str,
    pub text: &'static str,
}

macro_rules! pages {
    ($($name:literal)*) => {
        &[$(Page { name: $name, text: include_str!(concat!("../docs/sop/", $name, ".md")) }),*]
    };
}

/// In the order of the contents: everybody's first, then the administrator's.
pub const PAGES: &[Page] = pages!(
    "manual" "troubleshooting" "cards" "logging" "producer" "field-shoot" "set-up-a-client"
    "server-health" "library" "zmags" "accounts" "set-up-a-server" "updating" "snapshots"
    "lost-database" "samba-exports" "read-access" "reader-keys" "event-folder" "client-gate"
);

/// A piece of a page, without its markup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Block {
    Heading(String),
    Text(String),
    /// A line of a list: its mark (`·`, `2.`), and what it says.
    Item(String, String),
    /// A row of a table, each cell with its column's name.
    Row(Vec<(String, String)>),
    Code(String),
}

/// The page of this name.
pub fn find(name: &str) -> Option<&'static Page> {
    PAGES.iter().find(|p| p.name == name)
}

impl Page {
    /// Its title, as a person reads it in a list.
    pub fn title(&self) -> String {
        let first = self.text.lines().next().unwrap_or_default();
        let title = plain(first.trim_start_matches('#').trim()).replace("SOP: ", "");
        let title = title.split(" (").next().unwrap_or(&title);
        let mut letters = title.chars();
        letters.next().map(|c| c.to_uppercase().chain(letters).collect()).unwrap_or_default()
    }

    /// What it says, without the title and the line about how far it was tried.
    pub fn blocks(&self) -> Vec<Block> {
        let mut out = Vec::new();
        let mut lines = self.text.lines().skip(1).peekable();
        while let Some(line) = lines.next() {
            let t = line.trim();
            if t.starts_with("```") {
                out.extend(lines.by_ref().take_while(|l| !l.trim().starts_with("```")).map(|l| Block::Code(l.into())));
            } else if t.starts_with('|') {
                let mut rows = vec![cells(t)];
                while let Some(l) = lines.next_if(|l| l.trim().starts_with('|')) {
                    rows.push(cells(l.trim()));
                }
                out.extend(table(&rows));
            } else if t.starts_with('#') {
                out.push(Block::Heading(plain(t.trim_start_matches('#').trim())));
            // Not the line across the page.
            } else if !(t.is_empty() || t == "---") {
                let mut all = t.to_string();
                while let Some(l) = lines.next_if(|l| goes_on(l)) {
                    all.push(' ');
                    all.push_str(l.trim());
                }
                out.extend(paragraph(&all));
            }
        }
        out
    }
}

/// A line that belongs to the paragraph or list line before it.
fn goes_on(line: &str) -> bool {
    let t = line.trim();
    !(t.is_empty() || t.starts_with(['#', '|']) || t.starts_with("```") || item(t).is_some())
}

/// The mark of a list line and the rest of it.
fn item(t: &str) -> Option<(&str, &str)> {
    let (mark, rest) = t.split_once(' ')?;
    let number = mark.strip_suffix('.').is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()));
    match mark {
        "-" | "*" => Some(("·", rest)),
        _ if number => Some((mark, rest)),
        _ => None,
    }
}

fn paragraph(t: &str) -> Option<Block> {
    match item(t) {
        Some((mark, rest)) => Some(Block::Item(mark.into(), plain(rest))),
        // For who writes the manual, not for who reads it.
        None if t.starts_with("Status:") => None,
        None => Some(Block::Text(plain(t))),
    }
}

fn cells(row: &str) -> Vec<String> {
    row.trim_matches('|').split('|').map(|c| plain(c.trim())).collect()
}

/// The rows of a table under its first two lines (the names, and the rule).
fn table(rows: &[Vec<String>]) -> Vec<Block> {
    let Some(names) = rows.first() else { return Vec::new() };
    let row = |r: &Vec<String>| Block::Row(names.iter().cloned().zip(r.iter().cloned()).collect());
    rows.iter().skip(2).map(row).collect()
}

/// Text without its markup: `**bold**`, `*slanted*`, `` `code` `` and `[words](link)` are their words.
fn plain(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some((before, link)) = rest.split_once('[') {
        let words = link.split_once("](").and_then(|(words, to)| Some((words, to.split_once(')')?.1)));
        out.push_str(before);
        rest = match words {
            Some((words, after)) => {
                out.push_str(words);
                after
            }
            None => {
                out.push('[');
                link
            }
        };
    }
    out.push_str(rest);
    // A `*` inside `code` is the code's own.
    out.split('`').enumerate().map(|(i, t)| if i % 2 == 0 { t.replace('*', "") } else { t.into() }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_page_of_the_manual_is_in_the_program() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/sop");
        let mut files: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .filter_map(|e| e.unwrap().file_name().to_str()?.strip_suffix(".md").map(str::to_string))
            .collect();
        let mut here: Vec<&str> = PAGES.iter().map(|p| p.name).collect();
        files.sort();
        here.sort_unstable();
        assert_eq!(here, files);
        for p in PAGES {
            assert!(!p.title().is_empty() && !p.title().contains("SOP") && p.blocks().len() > 4, "{}", p.name);
        }
    }

    #[test]
    fn the_manual_says_the_words_of_the_screens() {
        for p in PAGES {
            // What stands in backticks is typed, or is a file's name.
            let said: String = p.text.split('`').step_by(2).collect();
            for word in ["location", "Location", "Unassigned", "Project manager"] {
                assert!(!said.contains(word), "{}: {word}", p.name);
            }
        }
    }

    #[test]
    fn a_page_is_read_without_its_markup() {
        let p = Page {
            name: "x",
            text: "# SOP: a **test** (admin)\n\nStatus: draft.\n\nOne `mg_*` `F1`\nline, see [Cards](cards.md).\n\n## Do\n\n1. Press\n   `p`.\n- That\n\n| See | Do |\n|---|---|\n| `x [1]` | wait |\n\n```\n sudo ls\n```\n\n---\n*Version 1.*\n",
        };
        assert_eq!(p.title(), "A test");
        let cell = |a: &str, b: &str| (a.to_string(), b.to_string());
        assert_eq!(
            p.blocks(),
            [
                Block::Text("One mg_* F1 line, see Cards.".into()),
                Block::Heading("Do".into()),
                Block::Item("1.".into(), "Press p.".into()),
                Block::Item("·".into(), "That".into()),
                Block::Row(vec![cell("See", "x [1]"), cell("Do", "wait")]),
                Block::Code(" sudo ls".into()),
                Block::Text("Version 1.".into()),
            ]
        );
    }
}
