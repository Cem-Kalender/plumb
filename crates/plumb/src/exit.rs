//! The exit code table shared by all commands (contracts/cli.md).

/// Stable exit codes. Any other code (e.g. 101 on panic) is a bug.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Exit {
    /// Success; nothing to report.
    Ok = 0,
    /// Negative result (findings, unresolved dependents, check mismatch, refused operation).
    Negative = 1,
    /// Usage error (unknown flag, missing argument).
    Usage = 2,
    /// Schema error (`plumb.toml` missing, unparsable or inconsistent).
    Schema = 3,
    /// No baseline lock.
    NoBaseline = 4,
    /// Input error; result incomplete.
    Input = 5,
}

impl Exit {
    pub fn code(self) -> i32 {
        self as i32
    }
}
