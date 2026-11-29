//! Rewriting addresses in `plumb.acks` for `rename-id` (FR-005a/b; 002: `origin` too), with
//! the acknowledgements reader and canonical writer of `crate::acks` (US4).
//!
//! A file that cannot be rewritten canonically without loss — malformed lines, or entries that
//! share a key but differ (`acks.conflict`) — is an error, and so is a rename that would make
//! two entries conflict: rename-id then writes nothing (all or nothing, FR-005a).

use std::collections::BTreeMap;

use crate::acks::{Ack, AckKey, check_acks, read_acks, render_acks};
use crate::model::Address;

/// `text` with every `dependent` and `dependency` that `map` renames rewritten, in canonical
/// form; `Ok(None)` when no entry changes (the file is then not written).
pub fn rename_in_acks(
    text: &str,
    map: &dyn Fn(&Address) -> Option<Address>,
) -> Result<Option<String>, String> {
    rename_in_acks_refreshing(text, map, &|_, _| None)
}

/// [`rename_in_acks`], also replacing a recorded fingerprint: `refresh(address, fp)` (the
/// address before the rename) gives the fingerprint that replaces `fp` (006 US6: an entry rename
/// changes the fingerprints of the entry and its containers, `edit/rename.rs`).
pub fn rename_in_acks_refreshing(
    text: &str,
    map: &dyn Fn(&Address) -> Option<Address>,
    refresh: &dyn Fn(&Address, &str) -> Option<String>,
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
            if let Some(fp) = refresh(&a.dependency, &a.fp) {
                a.fp = fp;
                changed = true;
            }
            if let (Some(o), Some(ofp)) = (&a.origin, &a.origin_fp)
                && let Some(fp) = refresh(o, ofp)
            {
                a.origin_fp = Some(fp);
                changed = true;
            }
            for x in [&mut a.dependent, &mut a.dependency]
                .into_iter()
                .chain(a.origin.as_mut())
            {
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
    let mut by_key: BTreeMap<AckKey<'_>, (&str, Option<&str>)> = BTreeMap::new();
    for a in &renamed {
        let content = (a.reason.as_str(), a.caveat.as_deref());
        match by_key.insert(a.key(), content) {
            Some(other) if other != content => {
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

    /// 002: a version 2 entry keeps its keys, and its `origin` is renamed too.
    #[test]
    fn renames_origin_and_keeps_v2_keys() {
        let map = |a: &Address| (a.as_str() == "rule-b").then(|| Address::parse("rule-c").unwrap());
        let z = "11111111111111111111111111111111";
        let text = format!(
            "{{\"plumb_acks\":2}}\n{{\"dependent\":\"proc-a\",\"dependency\":\"rule-x\",\"fp\":\"{FP}\",\"origin\":\"rule-b\",\"origin_fp\":\"{z}\",\"reason\":\"r\",\"caveat\":\"c\"}}\n"
        );
        assert_eq!(
            rename_in_acks(&text, &map).unwrap().unwrap(),
            format!(
                "{{\"plumb_acks\":2}}\n{{\"dependent\":\"proc-a\",\"dependency\":\"rule-x\",\"fp\":\"{FP}\",\"origin\":\"rule-c\",\"origin_fp\":\"{z}\",\"reason\":\"r\",\"caveat\":\"c\"}}\n"
            )
        );
    }
}
