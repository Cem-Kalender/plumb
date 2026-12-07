//! 008 FR-014 (contracts/cli.md "Findings"): with `[mentions] unresolved_paths = "finding"`,
//! every unresolved path is the finding `path.unresolved` and every ambiguous path (a self tie,
//! FR-004) `path.ambiguous`: errors at the occurrence, value the path as written. The same scan
//! as `plumb mentions`; `plumb.notlinks` is never read.

use super::finding::{Issue, RuleCode};
use super::{Hint, Pending};

pub fn check(strict: &crate::mentions::StrictFindings, out: &mut Vec<Pending>) {
    for u in &strict.unresolved_paths {
        let f = Issue::new(
            RuleCode::PathUnresolved,
            u.line,
            u.text.as_str(),
            format!("`{}` names no file of the corpus", u.text),
            "correct the path, or create the file",
        )
        .at(&u.path);
        // The hint of `plumb mentions` (the closest corpus path), computed already.
        out.push(Pending::new(
            f,
            u.hint.clone().map_or(Hint::None, Hint::Exact),
        ));
    }
    for a in &strict.ambiguous_paths {
        let others: Vec<&str> = a
            .candidates
            .iter()
            .filter(|c| c.link_command.is_some())
            .map(|c| c.path.as_str())
            .collect();
        let f = Issue::new(
            RuleCode::PathAmbiguous,
            a.line,
            a.text.as_str(),
            format!(
                "`{}` names this file first and {} further out: {}",
                a.text,
                if others.len() == 1 {
                    "another file"
                } else {
                    "other files"
                },
                others.join(", ")
            ),
            "write the path from the corpus root with `/` or relative to this file with `./`, or name the meant document with a mention marker in the same block",
        )
        .at(&a.path);
        out.push(Pending::plain(f));
    }
}
