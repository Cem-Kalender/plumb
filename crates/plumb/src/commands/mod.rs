//! One module per subcommand; `lib.rs` only parses arguments and dispatches.

pub mod ack;
pub mod check;
pub mod edit;
pub mod escalate;
pub mod graph;
pub mod guide;
pub mod hook;
pub mod impact;
pub mod lock;
pub mod mentions;
pub mod plugin;
pub mod requirements;
pub mod stale;
pub mod status;
pub mod validate;
