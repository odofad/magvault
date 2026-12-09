//! The terminal UIs (ratatui): the client TUI (`client`: dashboard, Ingest, Prepare and
//! Clean) and the server TUI (`server`), with the widgets they share (`widgets`, the text
//! field `input`, the Library screen `library`) and the job pane
//! through which a step they run reports to the operator (`ui`).

pub mod client;
pub mod input;
pub mod library;
pub mod server;
pub mod settings;
pub mod ui;
pub mod widgets;
