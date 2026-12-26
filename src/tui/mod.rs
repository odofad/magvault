//! The terminal UIs (ratatui): the client TUI (`client`: dashboard, Ingest, Prepare and
//! Clean) and the server TUI (`server`), with the widgets they share (`widgets`, the text
//! field `input`, the Library screen `library`, the Logging screen
//! `logging`, the keys that move in a list `nav`) and the job pane
//! through which a step they run reports to the operator (`ui`).

pub mod client;
pub mod forms;
pub mod input;
pub mod library;
pub mod logging;
pub mod nav;
pub mod server;
pub mod settings;
#[cfg(test)]
pub mod testing;
pub mod ui;
pub mod widgets;
