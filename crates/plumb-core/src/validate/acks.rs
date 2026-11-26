//! `plumb.acks` findings (US4, contracts/lock-format.md "Canonical form and union merges",
//! contracts/findings.md): `acks.not-canonical` once per file at the first line that differs
//! from the canonical form (suggestion `plumb ack --normalize`), `acks.conflict` once per key
//! at its first line with the other lines in `related`, `acks.malformed` per bad line.

use super::finding::{Issue, RuleCode};
use super::{Hint, Pending};
use crate::acks::{ACKS_FILE, check_acks};
use crate::model::{Location, RelPath};

pub fn check(text: Option<&str>, out: &mut Vec<Pending>) {
    let Some(text) = text else { return };
    let path = RelPath::new(ACKS_FILE).expect("a valid corpus path");
    let line_text = |n: u32| {
        text.lines()
            .nth(n.saturating_sub(1) as usize)
            .unwrap_or("")
            .to_string()
    };
    let c = check_acks(text);
    if let Some(n) = c.not_canonical {
        out.push(Pending::new(
            Issue::new(
                RuleCode::AcksNotCanonical,
                n,
                line_text(n),
                "plumb.acks is not in canonical form (header first and once, entries sorted by dependent, dependency and fp, no duplicate lines), e.g. after a union merge",
                "rewrite plumb.acks in canonical form (sorted, deduplicated, header first)",
            )
            .at(&path),
            Hint::Exact("plumb ack --normalize".into()),
        ));
    }
    for group in c.conflicts {
        let mut f = Issue::new(
            RuleCode::AcksConflict,
            group[0],
            line_text(group[0]),
            format!(
                "{} entries acknowledge the same dependent, dependency and fingerprint with different reasons; they still count as an acknowledgement",
                group.len()
            ),
            "delete all but one of these lines by hand, then run `plumb ack --normalize`",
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
                RuleCode::AcksMalformed,
                m.line,
                m.text,
                format!("malformed acknowledgement: {}; the line is ignored", m.message),
                "fix the line by hand: {\"dependent\":…,\"dependency\":…,\"fp\":<32 hex>,\"reason\":<non-empty>}",
            )
            .at(&path),
        ));
    }
}
