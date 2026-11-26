//! Seeded generator of policy-style fixture corpora with error manifests (dev only, R13).
//!
//! Everything is derived from the raw output of `ChaCha8Rng` seeded with a fixed `u64`
//! (`next_u64` and a modulo), never from rand's distribution algorithms, so a corpus depends
//! only on the seed, the file count and this code.

pub mod generate;

pub use generate::{GenDoc, GenRef, Generated, Kind, generate};

/// The example schema the generated corpora use (examples/schema/plumb.toml).
pub const EXAMPLE_SCHEMA: &str = include_str!("../../../examples/schema/plumb.toml");
