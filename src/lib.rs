//! Magvault: archive and retrieval for camera media mags. The `magvault` binary is a thin
//! entry point (`src/main.rs`) into [`cli::run`]; every module lives in this library so
//! integration tests in `tests/` can reach it (rulebook §2, §7).

pub mod access;
pub mod awake;
pub mod camera_meta;
pub mod cardinfo;
pub mod catalog;
pub mod catalogue;
pub mod client;
pub mod cliplog;
pub mod cmd;
pub mod config;
pub mod db;
pub mod discover;
pub mod fieldset;
#[macro_use]
pub mod error;
pub mod about;
pub mod bridge;
pub mod claims;
pub mod cli;
pub mod encoder;
pub mod event_folder;
pub mod events;
pub mod gate;
pub mod hash;
pub mod hash_consts;
pub mod health;
pub mod heartbeat;
pub mod imports;
pub mod ingest;
pub mod init;
pub mod interrupt;
pub mod join;
pub mod keys;
pub mod layout;
pub mod library;
pub mod lists;
pub mod log;
pub mod logretention;
pub mod logview;
pub mod mag;
pub mod magcard;
pub mod manual;
pub mod mhl;
pub mod out;
pub mod player;
pub mod probe;
pub mod profile_edit;
pub mod profile_update;
pub mod profiles;
pub mod projects;
pub mod published;
pub mod readers;
pub mod reconcile;
pub mod restore;
pub mod serve;
pub mod setup;
pub mod shared;
pub mod snapshots;
pub mod storage;
pub mod sys;
pub mod textfile;
pub mod time;
pub mod tui;
pub mod ui;
pub mod upgrade;
pub mod util;
pub mod window;
pub mod zmag;

#[cfg(any(test, feature = "testkit"))]
pub mod testkit;
