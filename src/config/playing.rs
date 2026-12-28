//! A client's settings for playing proxies in Logging (PLAN.md D39, D41), in its
//! `magvault.conf`: how the proxy cache fills and how big it may get, the projects that are
//! mirrored, whether a clip starts by itself, and where the player is.

use super::roots::RootCheck;

/// The keys, as Settings show them (the player's path is changed in the file only).
pub const PROXY_FETCH: &str = "proxy_fetch";
pub const PROXY_CACHE_GB: &str = "proxy_cache_gb";
pub const MIRROR_PROJECTS: &str = "mirror_projects";
pub const AUTOPLAY: &str = "logging_autoplay_seconds";
pub const PLAYING_KEYS: [&str; 4] = [PROXY_FETCH, PROXY_CACHE_GB, MIRROR_PROJECTS, AUTOPLAY];
pub(super) const PLAYER: &str = "magplay";

crate::text_enum! {
    /// `proxy_fetch:`: which proxies a client fetches.
    #[derive(Default)]
    pub enum Fetch {
        /// The selected clip's, and the next ones ahead of it.
        #[default]
        AsYouPlay = "as-you-play",
        /// All of a mag's, once it is opened.
        WholeMag = "whole-mag",
        /// Every one of the chosen projects, whether opened or not.
        Mirror = "mirror",
    }
}

impl Fetch {
    pub fn label(self) -> &'static str {
        match self {
            Fetch::AsYouPlay => "as you play",
            Fetch::WholeMag => "whole mag",
            Fetch::Mirror => "mirror",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Playing {
    pub fetch: Fetch,
    /// What the cache may hold, in GB (10^9 bytes); `None`: Magvault decides by the disk.
    pub limit_gb: Option<u64>,
    /// The projects `mirror` keeps, by name.
    pub mirror: Vec<String>,
    /// Play a clip once it has been selected this long; `None`: never by itself.
    pub autoplay: Option<u64>,
    /// The player's program.
    pub program: String,
}

impl Default for Playing {
    fn default() -> Self {
        Playing {
            fetch: Fetch::default(),
            limit_gb: None,
            mirror: Vec::new(),
            autoplay: None,
            program: crate::player::PROGRAM.into(),
        }
    }
}

impl Playing {
    /// Take a line of `magvault.conf`; an empty value is the default. False: not one of these
    /// keys.
    ///
    /// # Errors
    /// What the value must be.
    pub(super) fn set(&mut self, key: &str, value: &str) -> Result<bool, &'static str> {
        let or = Playing::default();
        let value = value.trim();
        match key {
            PROXY_FETCH if value.is_empty() => self.fetch = or.fetch,
            PROXY_FETCH => self.fetch = value.parse().map_err(|_| "must be as-you-play, whole-mag or mirror")?,
            PROXY_CACHE_GB if value.is_empty() => self.limit_gb = or.limit_gb,
            PROXY_CACHE_GB => match value.parse() {
                Ok(n @ 1..=1_000_000) => self.limit_gb = Some(n),
                _ => return Err("must be a whole number of GB, 1 or more"),
            },
            MIRROR_PROJECTS if value.chars().any(char::is_control) => return Err("must be project names, with commas"),
            MIRROR_PROJECTS => self.mirror = crate::textfile::split_list(value),
            AUTOPLAY => match value.parse::<u64>() {
                _ if value.is_empty() => self.autoplay = None,
                Ok(n @ 0..=3600) => self.autoplay = (n > 0).then_some(n),
                _ => return Err("must be a whole number of seconds (0: off)"),
            },
            PLAYER => self.program = if value.is_empty() { or.program } else { value.into() },
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// A setting's value, as the file has it.
    pub fn value(&self, key: &str) -> String {
        match key {
            PROXY_FETCH => self.fetch.to_string(),
            PROXY_CACHE_GB => self.limit_gb.map(|n| n.to_string()).unwrap_or_default(),
            MIRROR_PROJECTS => self.mirror.join(", "),
            AUTOPLAY => self.autoplay.unwrap_or_default().to_string(),
            _ => String::new(),
        }
    }
}

/// A value's check in Settings; `None` for another key.
pub fn check_playing(key: &str, value: &str) -> Option<RootCheck> {
    PLAYING_KEYS.contains(&key).then(|| match Playing::default().set(key, value) {
        Ok(_) => RootCheck::Exists,
        Err(why) => RootCheck::Error(why.into()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_setting_is_read_and_given_back_and_a_bad_one_says_what_it_must_be() {
        let mut p = Playing::default();
        for (k, v) in
            [(PROXY_FETCH, "mirror"), (PROXY_CACHE_GB, "200"), (MIRROR_PROJECTS, "Night, Day"), (AUTOPLAY, "3")]
        {
            assert_eq!(p.set(k, v), Ok(true));
            assert_eq!(p.value(k), v);
        }
        assert_eq!((p.fetch, p.limit_gb, p.autoplay), (Fetch::Mirror, Some(200), Some(3)));
        assert_eq!(p.mirror, ["Night", "Day"]);
        assert_eq!(p.set("debug", "yes"), Ok(false), "not one of these");
        p.set(PLAYER, "/opt/magplay").unwrap();
        assert_eq!(p.program, "/opt/magplay");
        for k in PLAYING_KEYS.iter().chain([&PLAYER]) {
            p.set(k, "").unwrap();
        }
        assert_eq!(p, Playing::default(), "empty is the default");
        for (k, v) in [(PROXY_FETCH, "all"), (PROXY_CACHE_GB, "0"), (PROXY_CACHE_GB, "many"), (AUTOPLAY, "soon")] {
            assert!(matches!(check_playing(k, v), Some(RootCheck::Error(e)) if e.starts_with("must be ")), "{k} {v}");
        }
        assert_eq!(check_playing(AUTOPLAY, "0"), Some(RootCheck::Exists));
        assert_eq!(check_playing("staging", "x"), None);
    }
}
