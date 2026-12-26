//! The import file (PLAN.md D31, `magvault-import/1`): read strictly. Anything that breaks
//! the syntax refuses the whole file. What a line names is looked up by [`super::check`].

use crate::textfile::versioned;

pub const FORMAT: &str = "magvault-import/1";
/// The largest file, the longest line, and the most values for one item.
pub const FILE_MAX: u64 = 1 << 20;
const LINE_MAX: usize = 1024;
const VALUES_MAX: usize = 20;
/// The one field an import offers (D39).
const ANIMAL: &str = "animal";
const EXT: &str = ".txt";
/// Between the source and the mag folder in a file's name.
const JOIN: &str = "--";

/// How sure the tool is, in hundredths; `None`: it does not say.
pub type Confidence = Option<u8>;

/// One line: an item of the mag and an animal seen in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub path: String,
    /// As written: an id or a name.
    pub animal: String,
    pub confidence: Confidence,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportFile {
    pub source: String,
    /// The mag's folder.
    pub mag: String,
    pub created: String,
    pub lines: Vec<Line>,
}

/// The name of `source`'s file for the mag `folder`.
pub fn name_of(source: &str, folder: &str) -> String {
    format!("{source}{JOIN}{folder}{EXT}")
}

/// A name for the tool that made a file: 1 to 32 of `a-z`, `0-9` and `-`.
pub fn is_source(s: &str) -> bool {
    (1..=32).contains(&s.len())
        && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && !s.contains(JOIN)
}

/// `0.00` to `1.00`, or `-`.
pub fn confidence(s: &str) -> Result<Confidence, String> {
    let bad = || format!("the confidence {s:?} is not 0.00 to 1.00, or -");
    match s.as_bytes() {
        b"-" => Ok(None),
        b"1.00" => Ok(Some(100)),
        [b'0', b'.', a, b] if a.is_ascii_digit() && b.is_ascii_digit() => Ok(Some((a - b'0') * 10 + (b - b'0'))),
        _ => Err(bad()),
    }
}

/// A confidence as people read it.
pub fn shown(c: Confidence) -> String {
    c.map_or_else(|| "-".to_string(), |n| format!("{}.{:02}", n / 100, n % 100))
}

/// Read the file called `name`.
///
/// # Errors
/// The first thing that is wrong with it.
pub fn parse(name: &str, text: &str) -> Result<ImportFile, String> {
    if !text.starts_with("format:") {
        return Err(format!("it does not start with format: {FORMAT}"));
    }
    let mut lines = versioned(text, FORMAT)?.lines().enumerate().map(|(i, l)| (i + 2, l));
    let mut head = |key: &str| -> Result<String, String> {
        let (_, line) = lines.next().ok_or_else(|| format!("there is no {key}: line"))?;
        let value = line.strip_prefix(key).and_then(|r| r.strip_prefix(": "));
        value.map(str::to_string).ok_or_else(|| format!("{line:?} is not the {key}: line"))
    };
    let (source, mag, created) = (head("source")?, head("mag")?, head("created")?);
    if !is_source(&source) {
        return Err(format!("the source {source:?} is not 1 to 32 of a-z, 0-9 and -"));
    }
    if name != name_of(&source, &mag) {
        return Err("its name does not say the source and the mag it holds".into());
    }
    if crate::time::parse_iso(&created).is_none() {
        return Err(format!("created: {created:?} is not a UTC time"));
    }
    let mut out = ImportFile { source, mag, created, lines: Vec::new() };
    let mut of_item: std::collections::BTreeMap<String, usize> = Default::default();
    for (n, line) in lines {
        let l = item(line).map_err(|e| format!("line {n}: {e}"))?;
        let count = of_item.entry(l.path.clone()).or_default();
        *count += 1;
        if *count > VALUES_MAX {
            return Err(format!("line {n}: more than {VALUES_MAX} values for one item"));
        }
        out.lines.push(l);
    }
    if out.lines.is_empty() {
        return Err("it offers nothing".into());
    }
    Ok(out)
}

fn item(line: &str) -> Result<Line, String> {
    if line.len() > LINE_MAX {
        return Err(format!("longer than {LINE_MAX} bytes"));
    }
    let f: Vec<&str> = line.split('\t').collect();
    let [path, field, value, sure] = f.as_slice() else {
        return Err("it needs 4 columns with a tab between them".into());
    };
    if f.iter().any(|c| c.is_empty() || c.chars().any(char::is_control)) {
        return Err("an empty column, or a control character".into());
    }
    if *field != ANIMAL {
        return Err(format!("{field:?} is not a field an import may offer ({ANIMAL})"));
    }
    Ok(Line { path: path.to_string(), animal: value.to_string(), confidence: confidence(sure)? })
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEAD: &str =
        "format: magvault-import/1\nsource: speciesnet\nmag: 20261201_a\ncreated: 2026-12-26T10:00:00Z\n";

    fn read(body: &str) -> Result<ImportFile, String> {
        parse("speciesnet--20261201_a.txt", &format!("{HEAD}{body}"))
    }

    #[test]
    fn a_file_is_read_and_anything_wrong_refuses_all_of_it() {
        let good = "A/C1.MP4\tanimal\tLion\t0.97\nA/C1.MP4\tanimal\tBird\t-\n";
        let f = read(good).unwrap();
        assert_eq!((f.source.as_str(), f.mag.as_str(), f.lines.len()), ("speciesnet", "20261201_a", 2));
        assert_eq!((f.lines[0].confidence, f.lines[1].confidence), (Some(97), None));
        for (bad, why) in [
            ("", "offers nothing"),
            ("A/C1.MP4\tanimal\tLion\n", "line 5: it needs 4 columns"),
            ("A/C1.MP4\ttag\tLion\t0.97\n", "not a field"),
            ("A/C1.MP4\tanimal\tLion\t97\n", "the confidence \"97\""),
            ("A/C1.MP4\tanimal\tLion\t1.01\n", "the confidence"),
            ("A/C1.MP4\tanimal\t\t0.97\n", "an empty column"),
            ("A/C1.MP4\tanimal\tLi\u{7}on\t0.97\n", "control character"),
            (&format!("{}\tanimal\tLion\t0.97\n", "x".repeat(1100)), "longer than"),
            (&"A/C1.MP4\tanimal\tLion\t0.97\n".repeat(21), "line 25: more than 20"),
        ] {
            let e = read(bad);
            assert!(e.as_ref().unwrap_err().contains(why), "{why}: {e:?}");
        }
        assert!(parse("other--20261201_a.txt", &format!("{HEAD}{good}")).unwrap_err().contains("its name"));
        let swapped = "format: magvault-import/1\nmag: 20261201_a\nsource: speciesnet\n";
        assert!(parse("speciesnet--20261201_a.txt", swapped).unwrap_err().contains("not the source: line"));
        assert!(parse("x", "format: magvault-import/2\n").is_err());
        assert!(parse("x", "source: speciesnet\n").unwrap_err().contains("does not start with format:"));
    }

    #[test]
    fn a_source_is_a_short_plain_name() {
        assert!(is_source("speciesnet") && is_source("speciesnet-4"));
        for bad in ["", "Species", "a b", "a--b", "../x", &"x".repeat(33)] {
            assert!(!is_source(bad), "{bad}");
        }
        assert_eq!([shown(Some(100)), shown(Some(7)), shown(None)], ["1.00", "0.07", "-"]);
    }
}
