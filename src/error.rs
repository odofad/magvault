//! **Compiled into the root helper too** (`src/bin/magvault-helper/main.rs`, `#[path]`): a
//! change here changes the binary that runs as root.
//!
//! Single error type for the whole program: a message for the operator and a kind that
//! callers can match on (rulebook §4: never match an error by its wording).
//!
//! The message is what the operator reads and what the logs record; it is part of the
//! observable contract. The kind is for code: a caller that must react to one failure
//! (the committer is down, the caller is not the admin, …) checks [`Error::kind`].
//! Errors made with [`Error::new`], `bail!` or `.ctx()` are [`ErrorKind::Other`] until
//! their call site is given a kind.

use std::fmt;

/// What went wrong, for callers that react to a specific failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorKind {
    /// Not classified yet: the default for every existing call site.
    Other,
    /// A named thing (project, mag, job, profile, file) does not exist.
    NotFound,
    /// Refused by a rule (serve, the gate, a lock, a requirement).
    Refused,
    /// An Encoder action from an account that is not the admin.
    NotAdmin,
    /// The gate answers but `magvault serve` (the committer) is not running.
    CommitterDown,
    /// A file does not match its manifest or hash, or the database file is damaged.
    Integrity,
    /// The database stayed busy past its timeout.
    Busy,
    /// A required external tool (rsync, ffprobe, ffmpeg, sudo, …) is missing.
    ToolMissing,
    /// An external tool ran and failed or timed out.
    ToolFailed,
    /// A file system or other I/O error.
    Io,
    /// Text that could not be parsed (a card, a request, a config file).
    Parse,
    /// A required value was not given (a new temp project's frame rate).
    Missing,
    /// The server is there and does not take this computer's key.
    NoAccess,
    /// The server is not set up: no database (`magvault init` makes it). Its own exit
    /// status, so systemd does not restart serve again and again.
    NotSetUp,
}

impl ErrorKind {
    /// Not the sender's fault: a disk, a tool, the database (serve answers `failed`, not
    /// `refused`, and logs an ERROR; audit 2026-12-19, C8). Every other kind is a rule the
    /// request broke, or not classified yet.
    pub fn is_failure(self) -> bool {
        match self {
            ErrorKind::Io | ErrorKind::ToolMissing | ErrorKind::ToolFailed | ErrorKind::Integrity | ErrorKind::Busy => {
                true
            }
            ErrorKind::Other
            | ErrorKind::NotFound
            | ErrorKind::Refused
            | ErrorKind::NotAdmin
            | ErrorKind::CommitterDown
            | ErrorKind::Parse
            | ErrorKind::Missing
            | ErrorKind::NoAccess
            | ErrorKind::NotSetUp => false,
        }
    }
}

/// An error: what the operator reads, and its kind.
#[derive(Debug)]
pub struct Error {
    kind: ErrorKind,
    msg: String,
}

impl Error {
    /// An error of kind [`ErrorKind::Other`].
    pub fn new(msg: String) -> Error {
        Error { kind: ErrorKind::Other, msg }
    }

    /// An error of the given kind.
    pub fn with(kind: ErrorKind, msg: impl Into<String>) -> Error {
        Error { kind, msg: msg.into() }
    }

    pub fn kind(&self) -> ErrorKind {
        self.kind
    }

    /// The operator-facing message.
    pub fn msg(&self) -> &str {
        &self.msg
    }

    pub fn into_msg(self) -> String {
        self.msg
    }
}

pub type Result<T> = std::result::Result<T, Error>;

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.msg)
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::with(ErrorKind::Io, e.to_string())
    }
}

impl From<std::num::ParseIntError> for Error {
    fn from(e: std::num::ParseIntError) -> Self {
        Error::with(ErrorKind::Parse, e.to_string())
    }
}

/// Return early with a formatted error (kind [`ErrorKind::Other`]).
#[macro_export]
macro_rules! bail {
    ($($arg:tt)*) => { return Err($crate::error::Error::new(format!($($arg)*))) };
}

/// Attach context to io/other errors.
pub trait Context<T> {
    /// # Errors
    /// The original error, its message prefixed with `what`. Its kind stays: a disk error
    /// is [`ErrorKind::Io`] with or without the words.
    fn ctx<S: Into<String>>(self, what: S) -> Result<T>;
}

impl<T, E: Into<Error>> Context<T> for std::result::Result<T, E> {
    fn ctx<S: Into<String>>(self, what: S) -> Result<T> {
        self.map_err(|e| {
            let e: Error = e.into();
            Error::with(e.kind, format!("{}: {}", what.into(), e.msg))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn context_keeps_what_kind_of_error_it_was() {
        let disk: std::io::Result<()> = Err(std::io::Error::from_raw_os_error(5));
        let e = disk.ctx("cannot read A/C1.MP4").unwrap_err();
        assert_eq!(e.kind(), ErrorKind::Io);
        assert!(e.msg().starts_with("cannot read A/C1.MP4: "), "{}", e.msg());
        let ours: Result<()> = Err(Error::with(ErrorKind::Refused, "no"));
        assert_eq!(ours.ctx("asked").unwrap_err().kind(), ErrorKind::Refused);
        assert_eq!("x".parse::<u8>().ctx("a number").unwrap_err().kind(), ErrorKind::Parse);
    }

    #[test]
    fn a_failure_is_a_kind_that_is_not_the_senders_fault() {
        use ErrorKind::*;
        let failures: Vec<ErrorKind> = [
            Other,
            NotFound,
            Refused,
            NotAdmin,
            CommitterDown,
            Integrity,
            Busy,
            ToolMissing,
            ToolFailed,
            Io,
            Parse,
            Missing,
        ]
        .into_iter()
        .filter(|k| k.is_failure())
        .collect();
        assert_eq!(failures, [Integrity, Busy, ToolMissing, ToolFailed, Io]);
    }

    #[test]
    fn message_is_kept_and_kind_defaults_to_other() {
        let e = Error::new("no project \"X\"".to_string());
        assert_eq!((e.kind(), e.msg()), (ErrorKind::Other, "no project \"X\""));
        assert_eq!(e.to_string(), "no project \"X\"");
    }

    #[test]
    fn io_errors_are_kind_io_and_ctx_keeps_the_wording() {
        let io: Result<()> = Err(std::io::Error::new(std::io::ErrorKind::NotFound, "gone").into());
        assert_eq!(io.as_ref().map_err(Error::kind).unwrap_err(), ErrorKind::Io);
        let c: Result<()> = Err::<(), _>(Error::new("gone".into())).ctx("cannot read card");
        assert_eq!(c.unwrap_err().msg(), "cannot read card: gone");
    }
}
