//! Mags and their clips in the database. [`store`] owns the `mags` and `clips` tables;
//! the catalog (magcards, reconcile), ingest, serve, the encoder, the Project manager and
//! the TUI read and write them through it.

pub mod store;
