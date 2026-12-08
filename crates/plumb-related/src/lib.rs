//! 010 US3, US4: advisory semantic candidates (`plumb related`, `plumb sections`), outside the
//! deterministic core's results (research R1). Nothing here creates an edge: the agent judges
//! and links with `plumb link`.

pub mod detln;
pub mod index;
pub mod rank;
pub mod sections;
pub mod segments;
pub mod signals;

pub use rank::{RelatedAllResult, RelatedOutput, RelatedResult, Run, related, related_all};
