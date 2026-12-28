//! The few words Magvault has with sway, which draws the window: over its own socket
//! (`sway-ipc(7)`: a head with the length and the kind, then text), answers in JSON.

use super::fit::{self, Fit};
use super::Kind;
use crate::error::{Context, Error, Result};
use crate::player::json::Json;
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::time::{Duration, Instant};

pub const PLAYER: &str = "[app_id=\"^magplay$\"]";
pub const TERMINAL: &str = "[app_id=\"^magvault$\"]";
/// The player over the whole window. The mark says that it is, to [`SMALL`].
const LARGE: &str = "focus, fullscreen enable, mark --add large";
/// The player in its place again; refused when it is not large.
pub const SMALL: &str = "[con_mark=\"^large$\"] fullscreen disable, unmark large";
/// The workspace of a player that is behind the terminal.
const BEHIND: &str = "video";

/// The player large; refused when there is none.
pub fn large() -> String {
    format!("{PLAYER} {LARGE}")
}

/// The same, only for a player that is behind the terminal.
pub fn large_from_behind() -> String {
    format!("[app_id=\"^magplay$\" workspace=\"^{BEHIND}$\"] {LARGE}")
}

const MAGIC: &[u8; 6] = b"i3-ipc";
const RUN: u32 = 0;
const SUBSCRIBE: u32 = 2;
const OUTPUTS: u32 = 3;
/// No answer is longer.
const LONGEST: u32 = 4 * 1024 * 1024;
/// A desktop gives a new window its size within this, and lets it be this long.
const SETTLES: Duration = Duration::from_secs(4);
const RESTS: Duration = Duration::from_millis(400);
/// What the layout opens with on a desktop (`window.sway`): the desktop still has to answer.
const OPENS: (u32, u32) = (5120, 2880);
/// The terminal's workspace, sway's first.
const FRONT: &str = "1";

/// What puts the player in its place. The last rule given wins: it may have been behind before.
fn moves(fit: &Fit) -> Vec<String> {
    match fit.player {
        Some(width) => {
            vec![format!("move to workspace {FRONT}"), "move right".into(), format!("resize set width {width} px")]
        }
        None => vec![format!("move to workspace {BEHIND}")],
    }
}

/// Where the player goes when it opens.
pub fn place(fit: &Fit) -> String {
    // A rule for each: a comma would end the first when sway is asked while it runs.
    moves(fit).iter().map(|m| format!("for_window {PLAYER} {m}")).collect::<Vec<_>>().join("; ")
}

/// The screen or window sway draws on: its size as things are drawn on it, in its own pixels,
/// and the scale between the two.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Drawn {
    size: (u32, u32),
    pixels: (u32, u32),
    scale: f64,
}

impl Drawn {
    /// Its size, had it the scale `first`: from the pixels, which another scale leaves alone.
    fn at(&self, first: f64) -> (u32, u32) {
        let of = |n: u32| (f64::from(n) / first).round() as u32;
        (of(self.pixels.0), of(self.pixels.1))
    }
}

/// From sway's answer; `None` when it is gone.
fn drawn(outputs: &Json) -> Option<Drawn> {
    let on = |o: &&Json| o.get("active") == Some(&Json::Bool(true));
    let output = outputs.list().iter().find(on)?;
    let of = |what: &str| {
        let n = |k: &str| output.get(what)?.get(k)?.number().filter(|n| *n >= 1.0).map(|n| n as u32);
        Some((n("width")?, n("height")?))
    };
    let size = of("rect")?;
    let (w, h) = of("current_mode").unwrap_or(size);
    // A screen that stands upright says its pixels lying down.
    let pixels = if (w > h) == (size.0 > size.1) { (w, h) } else { (h, w) };
    let scale = output.get("scale").and_then(Json::number).filter(|n| *n > 0.0).unwrap_or(1.0);
    Some(Drawn { size, pixels, scale })
}

/// `width` pixels, counted as things are drawn at `scale`.
fn narrowed(width: u32, scale: f64) -> u32 {
    if scale == 1.0 {
        return width;
    }
    ((f64::from(width) / scale) as u32).saturating_sub(1)
}

/// Why sway did not do it; `None` when all of it was done.
fn refused(answer: &Json) -> Option<String> {
    let no = |a: &&Json| a.get("success") != Some(&Json::Bool(true));
    let first = answer.list().iter().find(no)?;
    Some(first.get("error").and_then(Json::text).unwrap_or("it did not say why").to_string())
}

pub struct Sway(UnixStream);

impl Sway {
    /// # Errors
    /// This is not the inside of the window.
    pub fn connect() -> Result<Sway> {
        let at = std::env::var_os("SWAYSOCK").ok_or_else(|| Error::new("this is not Magvault's window".into()))?;
        UnixStream::connect(at).map(Sway).ctx("the window does not answer")
    }

    fn send(&mut self, kind: u32, text: &str) -> std::io::Result<()> {
        let mut m = MAGIC.to_vec();
        m.extend((text.len() as u32).to_ne_bytes());
        m.extend(kind.to_ne_bytes());
        m.extend(text.as_bytes());
        self.0.write_all(&m)
    }

    fn hear(&mut self) -> Result<Json> {
        let mut head = [0; 14];
        self.0.read_exact(&mut head).ctx("the window is gone")?;
        let long = u32::from_ne_bytes([head[6], head[7], head[8], head[9]]);
        if !head.starts_with(MAGIC) || long > LONGEST {
            bail!("the window answers something strange");
        }
        let mut body = vec![0; long as usize];
        self.0.read_exact(&mut body).ctx("the window is gone")?;
        Json::parse(&String::from_utf8_lossy(&body))
            .ok_or_else(|| Error::new("the window answers something strange".into()))
    }

    fn ask(&mut self, kind: u32, text: &str) -> Result<Json> {
        self.send(kind, text).ctx("the window is gone")?;
        self.hear()
    }

    /// # Errors
    /// sway refuses, or has gone.
    pub fn run(&mut self, command: &str) -> Result<()> {
        match refused(&self.ask(RUN, command)?) {
            None => Ok(()),
            Some(why) => Err(Error::new(format!("the window did not do it: {why}"))),
        }
    }

    fn drawn(&mut self) -> Result<Option<Drawn>> {
        self.ask(OUTPUTS, "").map(|o| drawn(&o))
    }

    fn size(&mut self) -> Result<Option<(u32, u32)>> {
        self.drawn().map(|d| d.map(|d| d.size))
    }

    /// The window's size once the desktop has given it one that stays.
    ///
    /// # Errors
    /// sway has gone, or draws on nothing.
    pub fn settled(&mut self) -> Result<(u32, u32)> {
        let begun = Instant::now();
        let (mut last, mut since) = (self.size()?, begun);
        while begun.elapsed() < SETTLES && (last.is_none_or(|s| s == OPENS) || since.elapsed() < RESTS) {
            std::thread::sleep(Duration::from_millis(50));
            let now = self.size()?;
            if now != last {
                (last, since) = (now, Instant::now());
            }
        }
        last.ok_or_else(|| Error::new("there is no screen to draw the window on".into()))
    }

    /// Keep everything fitting when the window changes, and end it all when it is closed. On a
    /// computer with nothing behind Magvault there is no window to close: no screen there
    /// means a monitor that is off, or that another login is on it, and a copy goes on.
    pub fn until_closed(&mut self, fit: &Fit, kind: Option<Kind>) {
        // Gone is what it waits for.
        let _ = self.watch(fit, kind);
    }

    fn watch(&mut self, fit: &Fit, kind: Option<Kind>) -> Result<()> {
        self.ask(SUBSCRIBE, "[\"output\",\"window\"]")?;
        let mut other = Sway::connect()?;
        let mut now = *fit;
        let mut first = None;
        loop {
            match other.drawn()? {
                None if kind == Some(Kind::Alone) => {}
                None => return other.run("exit"),
                Some(d) => {
                    let first = *first.get_or_insert(d.scale);
                    now = other.refit(fit, now, d, first)?;
                }
            }
            self.hear()?;
        }
    }

    /// Make the text and the player fit what is `drawn` on now. `begun` is what the terminal
    /// was started with, at the scale `first`; the answer is what fits now.
    fn refit(&mut self, begun: &Fit, was: Fit, d: Drawn, first: f64) -> Result<Fit> {
        let next = fit::of(d.at(first));
        let scale = fit::scale(begun, &next);
        if next.font != was.font {
            self.run(&format!("output * scale {:.4}", first * scale))?;
        }
        // Drawn at the scale sway made of it, which is not quite the one asked for: never so
        // wide that the terminal misses a column. A new scale is heard, and comes here again.
        let drawn = self.drawn()?.map_or(d.scale, |d| d.scale) / first;
        let there = Fit { player: next.player.map(|w| narrowed(w, drawn)), ..next };
        if next.player.is_some() != was.player.is_some() {
            // Refused when it is not large.
            let _ = self.run(SMALL);
            self.run(&place(&there))?;
            for m in moves(&there) {
                // There may be no player.
                let _ = self.run(&format!("{PLAYER} {m}"));
            }
            self.run(&format!("{TERMINAL} focus"))?;
        } else if let Some(width) = there.player {
            // There may be no player, or it is large.
            let _ = self.run(&format!("{PLAYER} resize set width {width} px"));
        }
        Ok(next)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_size_is_that_of_the_screen_in_use_and_none_when_the_window_is_gone() {
        let of = |t: &str| drawn(&Json::parse(t).unwrap()).map(|d| d.size);
        let on = r#"{"active":true,"rect":{"x":0,"y":0,"width":1920,"height":1080}}"#;
        let off = r#"{"active":false,"rect":{"x":0,"y":0,"width":0,"height":0}}"#;
        assert_eq!(of(&format!("[{off},{on}]")), Some((1920, 1080)));
        assert_eq!(of(&format!("[{off}]")), None);
        assert_eq!(of("[]"), None);
    }

    #[test]
    fn a_scaled_window_has_the_size_it_had() {
        let of = |rect: &str| {
            let mode = r#""current_mode":{"width":1920,"height":1080}"#;
            let t = format!(r#"[{{"active":true,"scale":1.5,"rect":{{{rect}}},{mode}}}]"#);
            drawn(&Json::parse(&t).unwrap()).unwrap()
        };
        let lying = of(r#""width":1280,"height":720"#);
        assert_eq!((lying.at(1.0), lying.at(1.5)), ((1920, 1080), (1280, 720)));
        assert_eq!(of(r#""width":720,"height":1280"#).at(1.0), (1080, 1920));
        // 150 columns of 16 pixels stay beside a player of 1440 on a screen of 3840.
        let scale = 191.0 / 120.0;
        assert_eq!(narrowed(1440, 1.0), 1440);
        assert!((f64::from(2412 - narrowed(1440, scale)) * scale) as u32 >= 2400);
    }

    #[test]
    fn a_refusal_says_why_and_a_yes_to_all_is_none() {
        let of = |t: &str| refused(&Json::parse(t).unwrap());
        assert_eq!(of(r#"[{"success":true},{"success":true}]"#), None);
        assert_eq!(
            of(r#"[{"success":true},{"success":false,"error":"No matching node."}]"#).unwrap(),
            "No matching node."
        );
    }

    #[test]
    fn the_player_is_beside_the_terminal_or_behind_it() {
        assert!(place(&Fit { font: 17, player: Some(720) }).ends_with("resize set width 720 px"));
        assert!(place(&Fit { font: 17, player: None }).ends_with("move to workspace video"));
    }

    #[test]
    fn it_speaks_and_hears_over_a_socket() {
        let (here, mut there) = UnixStream::pair().unwrap();
        let t = std::thread::spawn(move || {
            let mut m = [0; 14 + 4];
            there.read_exact(&mut m).unwrap();
            let answer = br#"[{"success":true}]"#;
            there.write_all(b"i3-ipc").unwrap();
            there.write_all(&(answer.len() as u32).to_ne_bytes()).unwrap();
            there.write_all(&0u32.to_ne_bytes()).unwrap();
            there.write_all(answer).unwrap();
            m
        });
        let mut s = Sway(here);
        s.run("exit").unwrap();
        assert!(t.join().unwrap().ends_with(b"exit"));
        assert!(s.run("exit").is_err(), "it is gone");
    }
}
