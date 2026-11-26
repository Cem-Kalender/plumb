//! Rewriting addresses in `plumb.acks` for `rename-id` (FR-005a/b), with the acknowledgements
//! reader and canonical writer of `crate::acks` (US4).
//!
//! A file that cannot be rewritten canonically without loss — malformed lines, or entries that
//! share a key but differ (`acks.conflict`) — is an error, and so is a rename that would make
//! two entries conflict: rename-id then writes nothing (all or nothing, FR-005a).

use std::collections::BTreeMap;

use crate::acks::{Ack, check_acks, read_acks, render_acks};
use crate::model::Address;

/// `text` with every `dependent` and `dependency` that `map` renames rewritten, in canonical
/// form; `Ok(None)` when no entry changes (the file is then not written).
pub fn rename_in_acks(
    text: &str,
    map: &dyn Fn(&Address) -> Option<Address>,
) -> Result<Option<String>, String> {
    let check = check_acks(text);
    if let Some(m) = check.malformed.first() {
        return Err(format!("plumb.acks line {}: {}", m.line, m.message));
    }
    if let Some(group) = check.conflicts.first() {
        return Err(format!(
            "plumb.acks lines {:?} acknowledge the same edge with different content (acks.conflict)",
            group
        ));
    }
    let (entries, _) = read_acks(text);
    let mut changed = false;
    let renamed: Vec<Ack> = entries
        .into_iter()
        .map(|(_, mut a)| {
            for x in [&mut a.dependent, &mut a.dependency] {
                if let Some(new) = map(x) {
                    *x = new;
                    changed = true;
                }
            }
            a
        })
        .collect();
    if !changed {
        return Ok(None);
    }
    let mut by_key: BTreeMap<(&Address, &Address, &str), &str> = BTreeMap::new();
    for a in &renamed {
        match by_key.insert(a.key(), &a.reason) {
            Some(other) if other != a.reason => {
                return Err(format!(
                    "the rename would leave two different acknowledgements of {} on {} (acks.conflict)",
                    a.dependent, a.dependency
                ));
            }
            _ => {}
        }
    }
    Ok(Some(render_acks(&renamed)))
}

#[cfg(test)]
mod tests {
    use super::rename_in_acks;
    use crate::model::Address;

    const FP: &str = "0123456789abcdef0123456789abcdef";

    fn line(dependent: &str, dependency: &str, reason: &str) -> String {
        format!(
            "{{\"dependent\":\"{dependent}\",\"dependency\":\"{dependency}\",\"fp\":\"{FP}\",\"reason\":\"{reason}\"}}\n"
        )
    }

    #[test]
    fn rewrites_sorts_and_refuses_what_it_cannot_keep() {
        let map = |a: &Address| (a.as_str() == "rule-b").then(|| Address::parse("rule-c").unwrap());
        let text = format!(
            "{{\"plumb_acks\":1}}\n{}{}",
            line("rule-b", "reg-x", "r"),
            line("rule-a", "reg-y", "s")
        );
        assert_eq!(
            rename_in_acks(&text, &map).unwrap().unwrap(),
            format!(
                "{{\"plumb_acks\":1}}\n{}{}",
                line("rule-a", "reg-y", "s"),
                line("rule-c", "reg-x", "r")
            )
        );
        assert_eq!(rename_in_acks(&text, &|_| None).unwrap(), None);
        assert!(rename_in_acks("{\"plumb_acks\":1}\nnot json\n", &map).is_err());
        // Renaming rule-b to rule-c would make two different entries share a key.
        let clash = format!(
            "{{\"plumb_acks\":1}}\n{}{}",
            line("rule-b", "reg-x", "r"),
            line("rule-c", "reg-x", "other")
        );
        assert!(rename_in_acks(&clash, &map).is_err());
    }
}
