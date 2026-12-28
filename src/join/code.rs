//! The code that lets a computer in once (PLAN.md D72; the design, §3): three
//! words and four digits, `KUDU RIVER 4821 MOPANE`, read aloud or sent by phone. Bound to the
//! server's own SSH key, it is made into the key that opens the door and a secret that only
//! the two sides know. Whoever stands in for the server has another SSH key and so gets
//! neither. The code itself is never written, sent or logged.

use super::scrypt::{hmac, scrypt, Cost};
use crate::error::{Context, Error, Result};
use crate::keys::handover::{public_of, PrivateKey};
use crate::keys::{b64_encode, parse_public};
use std::io::Read;

/// BIP 39's English words (MIT): 2048 of them, no two alike in their first four letters.
const WORDS: &str = include_str!("../../share/join-words.txt");
/// The digits' count of possibilities.
const NUMBERS: u32 = 10_000;

/// Not printed by `{:?}`.
#[derive(Clone, PartialEq, Eq)]
pub struct Code {
    words: [u16; 3],
    number: u16,
}

impl std::fmt::Debug for Code {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Code(***)")
    }
}

fn word(i: u16) -> &'static str {
    WORDS.lines().nth(i as usize).unwrap_or_default()
}

/// A word by its whole or by its first four letters, as they tell every word apart.
fn number_of(typed: &str) -> Option<u16> {
    let long_enough = typed.len() >= 4;
    let i = WORDS.lines().position(|w| w == typed || (long_enough && w.starts_with(typed)))?;
    u16::try_from(i).ok()
}

impl Code {
    /// A new one, from the system's randomness.
    ///
    /// # Errors
    /// There is none.
    pub fn new() -> Result<Code> {
        let mut b = [0u8; 10];
        std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut b)).ctx("cannot read /dev/urandom")?;
        let word = |i: usize| u16::from_le_bytes([b[i], b[i + 1]]) % 2048;
        // Of four thousand million numbers: the last ones' little advantage is nothing.
        let number = u32::from_le_bytes([b[6], b[7], b[8], b[9]]) % NUMBERS;
        Ok(Code { words: [word(0), word(2), word(4)], number: number as u16 })
    }

    /// As it is shown: `KUDU RIVER 4821 MOPANE`.
    pub fn shown(&self) -> String {
        self.plain().to_uppercase()
    }

    fn plain(&self) -> String {
        let [a, b, c] = self.words.map(word);
        format!("{a} {b} {:04} {c}", self.number)
    }

    /// As somebody typed it: large or small letters, any spaces or dashes, the number at any
    /// place, and a word's first four letters for the word.
    ///
    /// # Errors
    /// Which part is not one of a code.
    pub fn parse(typed: &str) -> Result<Code> {
        let typed = typed.to_lowercase();
        let parts: Vec<&str> = typed.split(|c: char| !c.is_ascii_alphanumeric()).filter(|p| !p.is_empty()).collect();
        let (numbers, words): (Vec<&str>, Vec<&str>) =
            parts.into_iter().partition(|p| p.chars().all(|c| c.is_ascii_digit()));
        let ([number], [a, b, c]) = (numbers.as_slice(), words.as_slice()) else {
            crate::bail!("a code is three words and a number of four digits");
        };
        let known = |w: &str| number_of(w).ok_or_else(|| Error::new(format!("{w:?} is not a word of a code")));
        let words = [known(a)?, known(b)?, known(c)?];
        let number = Some(number).filter(|n| n.len() == 4).and_then(|n| n.parse().ok());
        Ok(Code { words, number: number.ok_or_else(|| Error::new("the number has four digits".into()))? })
    }

    /// The two keys that this code makes with the server whose own public key is `server`.
    ///
    /// # Errors
    /// ssh-keygen does not work.
    pub fn keys(&self, server: &str, cost: Cost) -> Result<Keys> {
        let mut out = [0u8; 64];
        scrypt(self.plain().as_bytes(), &bound("magvault-join/1 key", &[&host(server)?]), cost, &mut out);
        let (seed, secret) = out.split_at(32);
        let door = private_key(seed);
        let mut k = [0; 32];
        k.copy_from_slice(secret);
        Ok(Keys { public: public_of(&door)?, door, secret: Known(k) })
    }
}

/// What a code is made into.
#[derive(Debug)]
pub struct Keys {
    /// Opens the door, once.
    pub door: PrivateKey,
    /// Its public half, `ssh-ed25519 <base64>`.
    pub public: String,
    pub secret: Known,
}

/// A secret that both sides know and that never leaves either. Not printed by `{:?}`.
#[derive(Clone)]
pub struct Known([u8; 32]);

impl std::fmt::Debug for Known {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Known(***)")
    }
}

impl Drop for Known {
    fn drop(&mut self) {
        self.0.fill(0);
        std::hint::black_box(&self.0);
    }
}

impl Known {
    pub fn hex(&self) -> String {
        crate::hash::hex(&self.0)
    }

    pub fn of_hex(text: &str) -> Option<Known> {
        let mut k = [0; 32];
        if text.len() != 64 || !text.is_ascii() {
            return None;
        }
        for (i, b) in k.iter_mut().enumerate() {
            *b = u8::from_str_radix(&text[2 * i..2 * i + 2], 16).ok()?;
        }
        Some(Known(k))
    }

    /// The server's proof that it knows the code: over its own key and the new computer's.
    ///
    /// # Errors
    /// One of the two is not a public key.
    pub fn proof(&self, server: &str, client: &str) -> Result<String> {
        let over = bound("magvault-join/1 server", &[&host(server)?, &host(client)?]);
        Ok(crate::hash::hex(&hmac(&self.0, &[&over])))
    }

    /// The three words that both screens show: other keys give other words, and making them
    /// is as slow as trying a code.
    ///
    /// # Errors
    /// One of the two is not a public key.
    pub fn words(&self, server: &str, client: &str, cost: Cost) -> Result<String> {
        let mut out = [0u8; 6];
        scrypt(&self.0, &bound("magvault-join/1 words", &[&host(server)?, &host(client)?]), cost, &mut out);
        let word = |i: usize| word(u16::from_le_bytes([out[i], out[i + 1]]) % 2048);
        Ok(format!("{} · {} · {}", word(0), word(2), word(4)))
    }
}

/// A public key without its comment, whatever way it was written.
fn host(public: &str) -> Result<String> {
    parse_public(public).map(|(kind, blob)| format!("{kind} {blob}"))
}

/// What a sum is for and what it is over, each with its length, so that no two sums that are
/// different ever go over the same bytes.
fn bound(what: &str, over: &[&str]) -> Vec<u8> {
    let part = |p: &str| [&(p.len() as u32).to_be_bytes()[..], p.as_bytes()].concat();
    std::iter::once(what).chain(over.iter().copied()).flat_map(part).collect()
}

/// An ed25519 key of this seed, as OpenSSH reads it (PKCS 8, RFC 8410).
fn private_key(seed: &[u8]) -> PrivateKey {
    const HEAD: [u8; 16] = [0x30, 0x2e, 2, 1, 0, 0x30, 5, 6, 3, 0x2b, 0x65, 0x70, 4, 0x22, 4, 0x20];
    let body = b64_encode(&[&HEAD, seed].concat());
    PrivateKey::of(format!("-----BEGIN PRIVATE KEY-----\n{body}\n-----END PRIVATE KEY-----\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys::fixtures::{ED_A, ED_B};

    /// Quick: the slow sum itself is held to its RFC beside it.
    const QUICK: Cost = Cost { n: 16, r: 1, p: 1 };

    #[test]
    fn a_code_is_read_as_people_type_it() {
        let c = Code::parse("abandon river 0482 zoo").unwrap();
        assert_eq!(c.shown(), "ABANDON RIVER 0482 ZOO");
        for typed in
            ["ABANDON RIVER 0482 ZOO", " aban-rive-0482-zoo ", "abandon river zoo 0482", "aband  RIVE, 0482 zoo"]
        {
            assert_eq!(Code::parse(typed).unwrap(), c, "{typed}");
        }
        for bad in
            ["", "abandon river zoo", "abandon river 482 zoo", "abandon river 0482", "aba river 0482 zoo", "x y 1234 z"]
        {
            assert!(Code::parse(bad).is_err(), "{bad}");
        }
        assert_ne!(Code::parse("river abandon 0482 zoo").unwrap(), c, "in their order");
        let new = Code::new().unwrap();
        assert_eq!(Code::parse(&new.shown()).unwrap(), new);
        assert_ne!(Code::new().unwrap(), new);
        assert!(!format!("{new:?}").to_uppercase().contains(new.shown().split(' ').next().unwrap()));
    }

    #[test]
    fn no_two_words_begin_with_the_same_four_letters() {
        let short: std::collections::BTreeSet<&str> = WORDS.lines().map(|w| &w[..w.len().min(4)]).collect();
        assert_eq!((WORDS.lines().count(), short.len()), (2048, 2048));
    }

    #[test]
    fn both_sides_get_the_same_keys_and_words_and_another_server_gets_others() {
        let code = Code::parse("abandon river 0482 zoo").unwrap();
        let (a, b) = (code.keys(ED_A, QUICK).unwrap(), code.keys(ED_A, QUICK).unwrap());
        assert_eq!(a.public, b.public);
        assert!(parse_public(&a.public).unwrap().0 == "ssh-ed25519");
        let words = |k: &Keys, s: &str, c: &str| k.secret.words(s, c, QUICK).unwrap();
        assert_eq!(words(&a, ED_A, ED_B), words(&b, ED_A, ED_B));
        assert_eq!(a.secret.proof(ED_A, ED_B).unwrap(), b.secret.proof(ED_A, ED_B).unwrap());
        // The same code at a server that only says it is that one, or with one letter changed.
        for other in [code.keys(ED_B, QUICK), Code::parse("abandon river 0483 zoo").unwrap().keys(ED_A, QUICK)] {
            let other = other.unwrap();
            assert_ne!(other.public, a.public);
            assert_ne!(words(&other, ED_A, ED_B), words(&a, ED_A, ED_B));
        }
        assert_ne!(a.secret.proof(ED_A, ED_A).unwrap(), a.secret.proof(ED_A, ED_B).unwrap());
        assert_ne!(words(&a, ED_A, ED_A), words(&a, ED_A, ED_B));
        let again = Known::of_hex(&a.secret.hex()).unwrap();
        assert_eq!(again.proof(ED_A, ED_B).unwrap(), a.secret.proof(ED_A, ED_B).unwrap());
        assert!(Known::of_hex("00").is_none() && Known::of_hex(&"é".repeat(32)).is_none());
        assert_eq!(format!("{:?}", a.secret), "Known(***)");
    }
}
