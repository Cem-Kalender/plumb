//! Seeded generator of policy-style fixture corpora with error manifests (dev only, R13).
//!
//! Everything is derived from the raw output of `ChaCha8Rng` seeded with a fixed `u64`
//! (`next_u64` and a modulo), never from rand's distribution algorithms, so a corpus depends
//! only on the seed, the file count and this code.

pub mod generate;
pub mod mutate;
pub mod scenario;

pub use generate::{
    GenDoc, GenRef, Generated, Kind, ONBOARDING_NUMBERINGS, Onboarding, OnboardingSize, Planted,
    cycle_heavy, cycle_heavy_components, generate, mentions_schema, onboarding, onboarding_schema,
    onboarding_sized, with_mentions,
};
pub use mutate::{Broken, Expected, broken, compare};
pub use scenario::{Scenario, scenario};

/// The example schema the generated corpora use (examples/schema/plumb.toml).
pub const EXAMPLE_SCHEMA: &str = include_str!("../../../examples/schema/plumb.toml");
