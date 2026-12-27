//! The Key module's form for a reader key (PLAN.md D36): a program on another machine, what
//! it may read, and its speed limit. `m` makes a new one, `e` changes the selected one. With
//! a public key pasted it is added (`reader-key-add`); without one a pair is made, and the
//! private key goes the way of a client's (`super::Hand`).

use super::{KeyAct, KeyScreen, TEXT_MAX};
use crate::keys::reader::{Part, Reads};
use crate::keys::{self, Key};
use crate::projects::Request;
use crate::tui::input::{cycle_in, text_box, Focus, TextInput};
use crate::tui::widgets::{cut, dim, key_words, sel};
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::text::Line;

/// The form's parts, top to bottom.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Row {
    Label,
    Folders,
    Pulls,
    Limit,
    PublicKey,
}

/// What the form is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum For {
    New,
    /// The key with this label is there: only what it may read changes.
    Change,
}

impl For {
    fn rows(self) -> &'static [Row] {
        match self {
            For::New => &[Row::Label, Row::Folders, Row::Pulls, Row::Limit, Row::PublicKey],
            For::Change => &[Row::Folders, Row::Pulls, Row::Limit],
        }
    }
}

#[derive(Debug)]
pub struct Program {
    pub what: For,
    pub label: TextInput,
    pub chosen: Vec<Part>,
    /// The folder the cursor is on.
    pub at: usize,
    /// May it ask for cold mags?
    pub pulls: bool,
    pub kbps: TextInput,
    pub key: TextInput,
    pub row: Row,
}

/// What a key on the form leads to.
pub enum Next {
    Stay,
    Close,
    /// Something is wrong with what was typed.
    Say(String),
    /// Send this; the text says what.
    Send(Request, String),
    Act(KeyAct),
}

impl Program {
    pub fn blank() -> Program {
        Program {
            what: For::New,
            label: TextInput::new("", 32),
            chosen: vec![Part::Catalogue],
            at: 0,
            pulls: false,
            kbps: TextInput::new("", 9),
            key: TextInput::new("", TEXT_MAX),
            row: Row::Label,
        }
    }

    /// For the key `k`; `None` when it is a client's.
    pub fn change(k: &Key) -> Option<Program> {
        let reads = k.reads.clone()?;
        let (label, kbps) = (TextInput::new(&k.label, 32), TextInput::new(&reads.limit(), 9));
        let (chosen, pulls) = (reads.parts, reads.pulls);
        Some(Program { what: For::Change, label, chosen, pulls, kbps, row: Row::Folders, ..Program::blank() })
    }

    pub fn key(&mut self, k: KeyEvent, list: &[Key]) -> Next {
        match k.code {
            KeyCode::Esc => return Next::Close,
            KeyCode::Tab => self.row = cycle_in(self.what.rows(), self.row, 1),
            KeyCode::BackTab => self.row = cycle_in(self.what.rows(), self.row, -1),
            KeyCode::Enter => return self.done(list).unwrap_or_else(|e| Next::Say(e.into_msg())),
            _ => match self.row {
                Row::Folders => self.folder_key(k.code),
                Row::Pulls => match k.code {
                    KeyCode::Char(' ') => self.pulls = !self.pulls,
                    KeyCode::Up => self.row = Row::Folders,
                    _ => {}
                },
                Row::Label => {
                    self.label.key(&k);
                }
                Row::Limit => {
                    self.kbps.key(&k);
                }
                Row::PublicKey => {
                    self.key.key(&k);
                }
            },
        }
        Next::Stay
    }

    fn folder_key(&mut self, code: KeyCode) {
        match code {
            KeyCode::Up => self.at = self.at.saturating_sub(1),
            // The list goes on to the right to ask for cold mags, below the folders.
            KeyCode::Down if self.at + 1 == Part::ALL.len() => self.row = Row::Pulls,
            KeyCode::Down => self.at = (self.at + 1).min(Part::ALL.len() - 1),
            KeyCode::Char(' ') => {
                let part = Part::ALL[self.at];
                if self.chosen.contains(&part) {
                    self.chosen.retain(|p| *p != part);
                } else {
                    self.chosen.push(part);
                }
            }
            _ => {}
        }
    }

    /// Enter: checked as serve checks it, then sent (or a pair is made first).
    fn done(&self, list: &[Key]) -> crate::error::Result<Next> {
        let (label, public) = (self.label.text().trim(), self.key.text().trim());
        if self.what == For::New {
            keys::check_new_label(list, label)?;
        }
        let words: Vec<&str> = self.chosen.iter().map(|p| p.as_str()).collect();
        let reads = Reads { pulls: self.pulls, ..Reads::parse(&words.join(","), self.kbps.text())? };
        if self.what == For::Change {
            let said = format!("{label} may read {reads}: sent to serve");
            return Ok(Next::Send(Request::reader_key_set(label, reads)?, said));
        }
        if public.is_empty() {
            return Ok(Next::Act(KeyAct::Generate(label.into(), Some(reads))));
        }
        let (_, blob) = keys::parse_public(public)?;
        let said = format!("adding {label} ({}): sent to serve", keys::fingerprint(&blob));
        Ok(Next::Send(Request::reader_key_add(label, public, reads)?, said))
    }

    pub fn title(&self) -> &'static str {
        match self.what {
            For::New => "2 New reader key",
            For::Change => "2 Reader key",
        }
    }

    pub fn lines(&self, w: usize) -> Vec<Line<'static>> {
        let focus = |r: Row| if self.row == r { Focus::On } else { Focus::Off };
        let shown = |t: &TextInput, r: Row| {
            let room = w.saturating_sub(6);
            if self.row == r {
                t.with_cursor(room)
            } else {
                cut(t.text(), room)
            }
        };
        let mut l = Vec::new();
        if self.what == For::New {
            l.push(Line::raw(" label (the program's name)"));
            l.extend(text_box(&shown(&self.label, Row::Label), "cuda-speciesnet", w, focus(Row::Label)));
        } else {
            l.push(Line::raw(format!(" label (program)  {}", self.label.text())));
        }
        l.push(Line::raw(" it may read (and nothing else)"));
        for (i, part) in Part::ALL.iter().enumerate() {
            let on = if self.chosen.contains(part) { "[x]" } else { "[ ]" };
            let cursor = sel(self.row == Row::Folders && i == self.at);
            l.push(Line::raw(cut(&format!(" {cursor}{on} {:<17}{}", part.as_str(), part.about()), w)));
        }
        let on = if self.pulls { "[x]" } else { "[ ]" };
        let cursor = sel(self.row == Row::Pulls);
        l.push(Line::raw(cut(&format!(" {cursor}{on} may ask for cold mags"), w)));
        l.push(Line::raw(" at most, KiB per second"));
        l.extend(text_box(&shown(&self.kbps, Row::Limit), "no limit", w, focus(Row::Limit)));
        if self.what == For::New {
            l.push(Line::raw(" its public key"));
            let hint = "empty: a key pair is made here";
            l.extend(text_box(&shown(&self.key, Row::PublicKey), hint, w, focus(Row::PublicKey)));
        }
        l.push(key_words("  Enter  Done    Esc  Cancel"));
        l
    }
}

/// The selected reader key's own lines: what it may read, and what can be done with it.
pub fn selected(reads: &Reads, w: usize) -> Vec<Line<'static>> {
    let mut l = vec![Line::raw(" It may read")];
    for p in &reads.parts {
        l.push(Line::raw(cut(&format!("   {:<17}{}", p.as_str(), p.about()), w)));
    }
    if reads.parts.is_empty() {
        l.push(Line::raw("   nothing"));
    }
    let limit = reads.kbps.map_or_else(|| "no speed limit".to_string(), |n| format!("at most {n} KiB/s"));
    l.push(Line::raw(format!("   {limit}, one copy at a time")));
    if reads.pulls {
        l.push(Line::raw(cut(" It may ask for cold mags", w)));
    }
    l.push(Line::raw(""));
    let how = format!(" rsync {}@<server>:<folder>/…", keys::reader::READER_USER);
    l.push(Line::styled(cut(&how, w), dim()));
    l
}

impl KeyScreen {
    /// The selected key's file.
    pub fn file_of(k: &Key) -> &'static str {
        if k.reads.is_some() {
            keys::reader::FILE
        } else {
            keys::FILE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::fixtures::screen_on;
    use super::super::perform;
    use super::*;
    use crate::projects::RequestAction;
    use crate::tui::server::tests::{ch, key, press, screen};
    use crate::tui::server::{Action, App};

    fn typed(a: &mut App, text: &str) {
        press(a, &text.chars().map(ch).collect::<Vec<_>>());
    }

    fn sent(acts: &[Action]) -> &Request {
        match acts {
            [Action::Submit(r)] => &r[0],
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_program_gets_a_key_for_the_folders_ticked_and_they_can_be_changed() {
        let (s, mut a) = screen_on("tui-keys-program");
        press(&mut a, &[ch('n'), ch('m')]);
        typed(&mut a, "cuda");
        press(&mut a, &[key(KeyCode::Tab), key(KeyCode::Down), key(KeyCode::Down), ch(' ')]);
        press(&mut a, &[key(KeyCode::Tab), ch(' '), key(KeyCode::Tab)]);
        typed(&mut a, "5000");
        for size in [(120, 36), (150, 42)] {
            let t = screen(&a, size.0, size.1);
            for want in [
                "cuda",
                "[x] catalogue ",
                "[ ] catalogue-people",
                "[x] mags",
                "5000▏",
                "[x] may ask for cold mags",
                "names of people too",
            ] {
                assert!(t.contains(want), "{size:?} {want}\n{t}");
            }
            assert!(t.contains("empty: a key pair is made here") && t.contains("Enter Done"), "{size:?}\n{t}");
        }
        press(&mut a, &[key(KeyCode::Tab)]);
        typed(&mut a, keys::fixtures::ED_B);
        let acts = press(&mut a, &[key(KeyCode::Enter)]);
        let r = sent(&acts);
        let b = r.keys().unwrap();
        let reads = b.reads.clone().unwrap();
        assert_eq!((r.action, b.label.as_str()), (RequestAction::ReaderKeyAdd, "cuda"));
        assert_eq!(reads.to_string(), "catalogue, mags, at most 5000 KiB/s, may ask for cold mags");
        // serve adds it; the list shows it below the clients' keys.
        keys::reader::add(&s.cfg.dir, "cuda", &b.public_key, &reads).unwrap();
        perform(&s.cfg, &mut a, KeyAct::Load);
        // Whether this machine has the account is not the test's to say.
        let none = crate::readers::Access { keys: crate::readers::KeysState::NoAccount, ..Default::default() };
        a.clientkeys.problem = crate::readers::keys_problem(&none);
        press(&mut a, &[key(KeyCode::Down)]);
        for size in [(120, 36), (150, 42)] {
            let t = screen(&a, size.0, size.1);
            for want in [
                "programs on other machines",
                "▶ cuda",
                "catalogue, mags ≤5000 KiB/s · may ask",
                "It may ask for cold mags",
                "at most 5000 KiB/s, one copy at a time",
                "label (program)  cuda",
                "rsync magvaultreader@<server>:<folder>/…",
                "e change what it may read   x revoke (asks)   n new key",
                "reader keys cannot log in",
                "e  Change what it may read",
                "1 key in client-keys.txt, 1 in reader-keys.txt",
            ] {
                assert!(t.contains(want), "{size:?} {want}\n{t}");
            }
        }
        press(&mut a, &[ch('e'), key(KeyCode::F(1))]);
        assert!(screen(&a, 120, 36).contains("Help · Key module"));
        let down = vec![key(KeyCode::Down); Part::ALL.len()];
        press(&mut a, &[vec![key(KeyCode::Esc)], down].concat());
        assert!(screen(&a, 120, 36).contains("▶ [x] may ask for cold mags"), "{}", screen(&a, 120, 36));
        assert!(screen(&a, 120, 36).contains("↑↓ move   Space tick"));
        press(&mut a, &vec![key(KeyCode::Up); Part::ALL.len()]);
        press(&mut a, &[ch(' ')]);
        assert!(screen(&a, 120, 36).contains("[ ] catalogue "));
        let acts = press(&mut a, &[key(KeyCode::Enter)]);
        let r = sent(&acts);
        assert_eq!(r.action, RequestAction::ReaderKeySet);
        assert_eq!(
            r.keys().unwrap().reads.as_ref().unwrap().to_string(),
            "mags, at most 5000 KiB/s, may ask for cold mags"
        );
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn a_pair_is_made_when_no_key_is_pasted_and_a_clients_key_has_no_folders() {
        let (s, mut a) = screen_on("tui-keys-program-pair");
        assert!(press(&mut a, &[ch('e')]).is_empty(), "the selected key is a client's");
        press(&mut a, &[ch('m')]);
        press(&mut a, &[key(KeyCode::Enter)]);
        assert!(screen(&a, 120, 36).contains("a label is lower-case letters"));
        typed(&mut a, "cuda");
        press(&mut a, &[key(KeyCode::Tab), ch(' '), key(KeyCode::Enter)]);
        assert!(screen(&a, 120, 36).contains("at least one folder"));
        let acts = press(&mut a, &[ch(' '), key(KeyCode::Enter)]);
        let [Action::Keys(act)] = acts.as_slice() else { panic!("{acts:?}") };
        let reqs = perform(&s.cfg, &mut a, act.clone()).unwrap();
        assert_eq!(reqs[0].action, RequestAction::ReaderKeyAdd);
        assert_eq!(a.clientkeys.hand.as_ref().unwrap().label, "cuda");
        for size in [(120, 36), (150, 42)] {
            let t = screen(&a, size.0, size.1);
            assert!(t.contains("label (program)  cuda") && t.contains("Hand it to the program's machine"), "{t}");
        }
        press(&mut a, &[ch('w')]);
        assert!(screen(&a, 120, 36).contains("/cuda.key▏"));
        press(&mut a, &[key(KeyCode::Esc)]);
        let acts = press(&mut a, &[key(KeyCode::Esc)]);
        assert_eq!(sent(&acts).action, RequestAction::KeyRevoke, "not written out: nobody holds it");
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
