//! Magvault: archive and retrieval for camera media mags. The `magvault` binary is a thin
//! entry point (`src/main.rs`) into [`cli::main`]; every module lives in this library so
//! integration tests in `tests/` can reach it (rulebook §2, §7).

pub mod camera_meta;
pub mod cardinfo;
pub mod catalog;
pub mod client;
pub mod client_ingest;
pub mod cmd;
pub mod config;
pub mod db;
pub mod discover;
pub mod fieldset;
#[macro_use]
pub mod error;
pub mod cli;
pub mod encoder;
pub mod gate;
pub mod hash;
pub mod hash_consts;
pub mod help;
pub mod ingest;
pub mod init;
pub mod interrupt;
pub mod log;
pub mod mag;
pub mod magcard;
pub mod mhl;
pub mod out;
pub mod probe;
pub mod profiles;
pub mod projects;
pub mod pullback;
pub mod reconcile;
pub mod serve;
pub mod shared;
pub mod staging;
pub mod sync;
pub mod sys;
pub mod temps;
pub mod textfile;
pub mod time;
pub mod tui;
pub mod usb;
pub mod util;
