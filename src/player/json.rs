//! The little JSON the player's protocol needs: one value a line, read into [`Json`], and
//! text written as a JSON string. Magvault's own files and wires hold no JSON.

use std::str::Chars;

/// Deeper than any line of `magplay/1`; a line nested deeper is refused, not followed.
const DEEPEST: usize = 16;

#[derive(Debug, Clone, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Number(f64),
    Text(String),
    List(Vec<Json>),
    Object(Vec<(String, Json)>),
}

impl Json {
    /// The value `text` holds; `None` when it is not JSON.
    pub fn parse(text: &str) -> Option<Json> {
        let mut r = Reader { rest: text.chars() };
        let v = r.value(0)?;
        r.space();
        r.rest.as_str().is_empty().then_some(v)
    }

    /// An object's field, when this is an object that has it.
    pub fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Object(fields) => fields.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    pub fn text(&self) -> Option<&str> {
        match self {
            Json::Text(s) => Some(s),
            _ => None,
        }
    }

    pub fn number(&self) -> Option<f64> {
        match self {
            Json::Number(n) => Some(*n),
            _ => None,
        }
    }

    pub fn list(&self) -> &[Json] {
        match self {
            Json::List(v) => v,
            _ => &[],
        }
    }
}

/// `s` as a JSON string, with its quotes.
pub fn quoted(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if c.is_control() => {
                c.encode_utf16(&mut [0; 2]).iter().for_each(|u| out.push_str(&format!("\\u{u:04x}")))
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

struct Reader<'a> {
    rest: Chars<'a>,
}

impl Reader<'_> {
    fn peek(&self) -> Option<char> {
        self.rest.clone().next()
    }

    fn space(&mut self) {
        while matches!(self.peek(), Some(' ' | '\t' | '\n' | '\r')) {
            self.rest.next();
        }
    }

    /// Take `c`, when it is next.
    fn take(&mut self, c: char) -> bool {
        let here = self.peek() == Some(c);
        if here {
            self.rest.next();
        }
        here
    }

    fn word(&mut self, word: &str, v: Json) -> Option<Json> {
        self.rest = self.rest.as_str().strip_prefix(word)?.chars();
        Some(v)
    }

    fn value(&mut self, depth: usize) -> Option<Json> {
        if depth > DEEPEST {
            return None;
        }
        self.space();
        match self.peek()? {
            'n' => self.word("null", Json::Null),
            't' => self.word("true", Json::Bool(true)),
            'f' => self.word("false", Json::Bool(false)),
            '"' => self.string().map(Json::Text),
            '[' => self.items(']', |r| r.value(depth + 1)).map(Json::List),
            '{' => self
                .items('}', |r| {
                    r.space();
                    let key = r.string()?;
                    r.space();
                    r.take(':').then_some(())?;
                    Some((key, r.value(depth + 1)?))
                })
                .map(Json::Object),
            _ => self.number(),
        }
    }

    /// What is between the bracket that is next and `end`, with commas between.
    fn items<T>(&mut self, end: char, mut one: impl FnMut(&mut Self) -> Option<T>) -> Option<Vec<T>> {
        self.rest.next();
        let mut out = Vec::new();
        self.space();
        if self.take(end) {
            return Some(out);
        }
        loop {
            out.push(one(self)?);
            self.space();
            if self.take(end) {
                return Some(out);
            }
            self.take(',').then_some(())?;
        }
    }

    fn number(&mut self) -> Option<Json> {
        let text = self.rest.as_str();
        let end = text.find(|c: char| !matches!(c, '0'..='9' | '-' | '+' | '.' | 'e' | 'E')).unwrap_or(text.len());
        let n: f64 = text[..end].parse().ok()?;
        self.rest = text[end..].chars();
        Some(Json::Number(n))
    }

    fn string(&mut self) -> Option<String> {
        self.take('"').then_some(())?;
        let mut out = String::new();
        loop {
            match self.rest.next()? {
                '"' => return Some(out),
                '\\' => out.push(self.escaped()?),
                c => out.push(c),
            }
        }
    }

    fn escaped(&mut self) -> Option<char> {
        Some(match self.rest.next()? {
            'n' => '\n',
            't' => '\t',
            'r' => '\r',
            'b' => '\u{8}',
            'f' => '\u{c}',
            'u' => {
                let first = self.unit()?;
                // Half of a pair: the other half follows.
                let pair = if (0xd800..0xdc00).contains(&first) {
                    (self.take('\\') && self.take('u')).then_some(())?;
                    vec![first, self.unit()?]
                } else {
                    vec![first]
                };
                char::decode_utf16(pair).next()?.ok()?
            }
            c @ ('"' | '\\' | '/') => c,
            _ => return None,
        })
    }

    fn unit(&mut self) -> Option<u16> {
        let hex = self.rest.as_str().get(..4)?;
        let n = u16::from_str_radix(hex, 16).ok()?;
        self.rest = self.rest.as_str()[4..].chars();
        Some(n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_of_the_protocol_is_read() {
        let j = Json::parse(
            r#" {"event": "opened", "fps":"25/1","n":-1.5e1,"audio":[{"channel":0},{}],"tc":null,"ok":true, "l":[]} "#,
        )
        .unwrap();
        assert_eq!(j.get("event").and_then(Json::text), Some("opened"));
        assert_eq!(j.get("n").and_then(Json::number), Some(-15.0));
        assert_eq!(j.get("audio").unwrap().list().len(), 2);
        assert_eq!((j.get("tc"), j.get("ok")), (Some(&Json::Null), Some(&Json::Bool(true))));
        assert!(j.get("l").unwrap().list().is_empty() && j.get("none").is_none());
    }

    #[test]
    fn any_text_comes_back_as_it_was() {
        for s in ["", "A001 \"x\"\\y/é😀", "tab\tline\nnull\0 \u{9f}"] {
            assert_eq!(Json::parse(&quoted(s)), Some(Json::Text(s.into())), "{s:?}");
        }
        assert_eq!(Json::parse(r#""\ud83d\ude00\/""#), Some(Json::Text("😀/".into())));
    }

    #[test]
    fn what_is_not_json_is_refused() {
        let deep = "[".repeat(100_000);
        let bad =
            ["", "{", "[1,]", "{\"a\" 1}", "nul", "\"open", "1 2", "\"\\x\"", "\"\\ud83d\"", "\"\\u00", "-", &deep];
        for s in bad {
            assert_eq!(Json::parse(s), None, "{}", &s[..s.len().min(20)]);
        }
    }
}
