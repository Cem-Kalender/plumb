//! One module per subcommand; `lib.rs` only parses arguments and dispatches.

pub mod ack;
pub mod edit;
pub mod escalate;
pub mod graph;
pub mod guide;
pub mod hook;
pub mod impact;
pub mod lock;
pub mod requirements;
pub mod stale;
pub mod validate;
