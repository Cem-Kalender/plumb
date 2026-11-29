//! 006 `plumb.notlinks` (FR-020–FR-026, contracts/files.md): not-a-link records, built on
//! [`crate::record_file`] in US3. Its problems are reported by the readers of spec FR-025 in
//! `notlinks_problems`, never as validation findings.

/// The not-a-link records file name (relative to the corpus root).
pub const NOTLINKS_FILE: &str = "plumb.notlinks";

/// contracts/files.md: the problem codes of `plumb.notlinks` (not validate rules).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ProblemCode {
    /// Lines out of order or exact duplicates.
    NotCanonical,
    /// Two lines with one key and different `reason`.
    Conflict,
    /// A line that is not a record or the header.
    Malformed,
}

impl ProblemCode {
    pub const ALL: [ProblemCode; 3] = [
        ProblemCode::NotCanonical,
        ProblemCode::Conflict,
        ProblemCode::Malformed,
    ];

    /// The code as written in output, e.g. `notlinks.conflict`.
    pub fn as_str(self) -> &'static str {
        match self {
            ProblemCode::NotCanonical => "notlinks.not-canonical",
            ProblemCode::Conflict => "notlinks.conflict",
            ProblemCode::Malformed => "notlinks.malformed",
        }
    }
}
