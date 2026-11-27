//! The exit code table shared by all commands (001 contracts/cli.md; 002 contracts/cli.md adds
//! exit code 6).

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
    /// Waiting on the user: nothing is unresolved, at least one open item is escalated (002).
    WaitingOnUser = 6,
}

impl Exit {
    pub fn code(self) -> i32 {
        self as i32
    }

    /// Position in the precedence order (lower wins): 2, 3, 5, 4, 1, 6, 0. 002 contracts/cli.md
    /// fixes 3 > 5 > 1 > 6 > 0; usage errors stop before anything runs, and "no baseline" keeps
    /// its 001 place (after input errors, before negative results).
    fn rank(self) -> u8 {
        match self {
            Exit::Usage => 0,
            Exit::Schema => 1,
            Exit::Input => 2,
            Exit::NoBaseline => 3,
            Exit::Negative => 4,
            Exit::WaitingOnUser => 5,
            Exit::Ok => 6,
        }
    }

    /// `code` when `cond` holds, else `Ok`: one candidate for [`Exit::most_severe`].
    pub fn when(cond: bool, code: Exit) -> Exit {
        if cond { code } else { Exit::Ok }
    }

    /// The code that wins when several apply.
    pub fn most_severe(codes: impl IntoIterator<Item = Exit>) -> Exit {
        codes
            .into_iter()
            .min_by_key(|c| c.rank())
            .unwrap_or(Exit::Ok)
    }
}

#[cfg(test)]
mod tests {
    use super::Exit::{self, *};

    #[test]
    fn waiting_on_the_user_is_6() {
        assert_eq!(WaitingOnUser.code(), 6);
    }

    /// 002 contracts/cli.md: 3, then 5, then 1, then 6, then 0.
    #[test]
    fn precedence() {
        let order = [Schema, Input, Negative, WaitingOnUser, Ok];
        for (i, a) in order.iter().enumerate() {
            for b in &order[i..] {
                assert_eq!(Exit::most_severe([*a, *b]), *a, "{a:?} vs {b:?}");
                assert_eq!(Exit::most_severe([*b, *a]), *a, "{b:?} vs {a:?}");
            }
        }
        assert_eq!(Exit::most_severe([WaitingOnUser, Negative, Ok]), Negative);
        assert_eq!(Exit::most_severe([Ok, WaitingOnUser]), WaitingOnUser);
        assert_eq!(Exit::most_severe([]), Ok);
        assert_eq!(Exit::most_severe([NoBaseline, Negative]), NoBaseline);
        assert_eq!(Exit::most_severe([NoBaseline, Input]), Input);
    }

    #[test]
    fn when_is_ok_unless_the_condition_holds() {
        assert_eq!(Exit::when(true, Negative), Negative);
        assert_eq!(Exit::when(false, Negative), Ok);
        assert_eq!(
            Exit::most_severe([Exit::when(false, Input), Exit::when(true, WaitingOnUser)]),
            WaitingOnUser
        );
    }
}
