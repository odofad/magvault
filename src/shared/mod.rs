//! Code compiled into more than one binary (see each module).

pub mod access_rules;
pub mod acl;
pub mod in_the_way;
pub mod open_reading;
pub mod reader_access;
pub mod rules;
pub mod server_record;
pub mod setup_rules;
pub mod snapshot_rules;
pub mod zmag_rules;

// `snapshot_rules` names its times by it, here and in the helper.
use crate::time;
