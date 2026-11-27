//! `plumb.escalations` findings (002 contracts/files.md "`plumb.escalations`"), exactly like
//! `plumb.acks`: `escalations.not-canonical` once per file at the first line that differs from
//! the canonical form (suggestion `plumb escalate --normalize`), `escalations.conflict` once per
//! key at its first line with the other lines in `related`, `escalations.malformed` per bad line.

use super::finding::{Issue, RuleCode};
use super::{Hint, Pending};
use crate::escalations::{ESCALATIONS_FILE, check_escalations};
use crate::model::{Location, RelPath};

pub fn check(text: Option<&str>, out: &mut Vec<Pending>) {
    let Some(text) = text else { return };
    let path = RelPath::new(ESCALATIONS_FILE).expect("a valid corpus path");
    let line_text = |n: u32| {
        text.lines()
            .nth(n.saturating_sub(1) as usize)
            .unwrap_or("")
            .to_string()
    };
    let c = check_escalations(text);
    if let Some(n) = c.not_canonical {
        out.push(Pending::new(
            Issue::new(
                RuleCode::EscalationsNotCanonical,
                n,
                line_text(n),
                "plumb.escalations is not in canonical form (header first and once, pair entries sorted by dependent, dependency, fp, origin and origin_fp, then finding entries sorted by path, rule and value, no duplicate lines), e.g. after a union merge",
                "rewrite plumb.escalations in canonical form (sorted, deduplicated, header first)",
            )
            .at(&path),
            Hint::Exact("plumb escalate --normalize".into()),
        ));
    }
    for group in c.conflicts {
        let mut f = Issue::new(
            RuleCode::EscalationsConflict,
            group[0],
            line_text(group[0]),
            format!(
                "{} entries escalate the same item with different questions",
                group.len()
            ),
            "delete all but one of these lines by hand, then run `plumb escalate --normalize`",
        )
        .at(&path);
        f.related = group[1..]
            .iter()
            .map(|&line| Location {
                path: path.clone(),
                line,
            })
            .collect();
        out.push(Pending::plain(f));
    }
    for m in c.malformed {
        out.push(Pending::plain(
            Issue::new(
                RuleCode::EscalationsMalformed,
                m.line,
                m.text,
                format!("malformed escalation: {}; the line is ignored", m.message),
                "fix the line by hand: a pair entry {\"dependent\":…,\"dependency\":…,\"fp\":<32 hex>,\"origin\"?:…,\"origin_fp\"?:<32 hex>,\"question\":<non-empty>} or a finding entry {\"finding\":{\"path\":…,\"rule\":…,\"value\":…},\"question\":<non-empty>}",
            )
            .at(&path),
        ));
    }
}
