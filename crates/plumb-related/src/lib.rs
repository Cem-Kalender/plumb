//! 010 US3, US4: advisory semantic candidates (`plumb related`, `plumb sections`), outside the
//! deterministic core's results (research R1). Nothing here creates an edge: the agent judges
//! and links with `plumb link`.

pub mod detln;
pub mod index;
pub mod rank;
pub mod sections;
pub mod segments;
pub mod signals;

// The skeleton (010 T001) declares the dependencies US3 and US4 build on.
use plumb_core as _;
use rayon as _;
use serde as _;
