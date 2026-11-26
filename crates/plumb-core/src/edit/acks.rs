//! Rewriting addresses in `plumb.acks` for `rename-id` (FR-005a/b), against the format in
//! contracts/lock-format.md. Small and isolated on purpose: US4 brings the acknowledgements
//! reader and writer, and this module is then replaced by them.
//!
//! Every write is the canonical form: the header, then one line per entry with the keys
//! `dependent`, `dependency`, `fp`, `reason` in that order, sorted by (dependent, dependency,
//! fp) — and by reason for conflicting entries, which are kept for `validate` to report —
//! exact duplicates removed.

use serde_json::Value;

/// One acknowledgement entry.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Entry {
    dependent: String,
    dependency: String,
    fp: String,
    reason: String,
}

fn parse(text: &str) -> Result<Vec<Entry>, String> {
    let mut entries = Vec::new();
    let mut header = false;
    for (i, raw) in text.lines().enumerate() {
        if raw.trim().is_empty() {
            continue;
        }
        let bad = |what: &str| format!("plumb.acks line {}: {what}", i + 1);
        let Ok(Value::Object(o)) = serde_json::from_str::<Value>(raw) else {
            return Err(bad("not a JSON object"));
        };
        if o.contains_key("plumb_acks") {
            if o.get("plumb_acks") != Some(&Value::from(1)) || o.len() != 1 {
                return Err(bad("unsupported header; expected {\"plumb_acks\":1}"));
            }
            header = true;
            continue;
        }
        let field = |k: &str| o.get(k).and_then(Value::as_str).map(str::to_string);
        match (
            field("dependent"),
            field("dependency"),
            field("fp"),
            field("reason"),
        ) {
            (Some(dependent), Some(dependency), Some(fp), Some(reason)) if o.len() == 4 => entries
                .push(Entry {
                    dependent,
                    dependency,
                    fp,
                    reason,
                }),
            _ => {
                return Err(bad(
                    "an entry needs exactly `dependent`, `dependency`, `fp`, `reason`",
                ));
            }
        }
    }
    if !header {
        return Err("plumb.acks: missing header {\"plumb_acks\":1}".to_string());
    }
    Ok(entries)
}

fn js(s: &str) -> String {
    serde_json::to_string(s).expect("strings serialize")
}

/// `text` with every `dependent` and `dependency` that `map` renames rewritten, in canonical
/// form; `Ok(None)` when no entry changes (the file is then not written). A file plumb cannot
/// read is an error: rename-id then writes nothing (all or nothing, FR-005a).
pub fn rename_in_acks(
    text: &str,
    map: &dyn Fn(&str) -> Option<String>,
) -> Result<Option<String>, String> {
    let mut entries = parse(text)?;
    let mut changed = false;
    for e in &mut entries {
        for a in [&mut e.dependent, &mut e.dependency] {
            if let Some(new) = map(a) {
                *a = new;
                changed = true;
            }
        }
    }
    if !changed {
        return Ok(None);
    }
    entries.sort();
    entries.dedup();
    let mut out = String::from("{\"plumb_acks\":1}\n");
    for e in entries {
        out.push_str(&format!(
            "{{\"dependent\":{},\"dependency\":{},\"fp\":{},\"reason\":{}}}\n",
            js(&e.dependent),
            js(&e.dependency),
            js(&e.fp),
            js(&e.reason)
        ));
    }
    Ok(Some(out))
}

#[cfg(test)]
mod tests {
    use super::rename_in_acks;

    #[test]
    fn rewrites_sorts_and_dedups() {
        let text = "{\"plumb_acks\":1}\n{\"dependent\":\"b\",\"dependency\":\"x\",\"fp\":\"1\",\"reason\":\"r\\nq\"}\n{\"dependent\":\"a\",\"dependency\":\"y\",\"fp\":\"2\",\"reason\":\"s\"}\n";
        let map = |a: &str| (a == "b").then(|| "c".to_string());
        assert_eq!(
            rename_in_acks(text, &map).unwrap().unwrap(),
            "{\"plumb_acks\":1}\n{\"dependent\":\"a\",\"dependency\":\"y\",\"fp\":\"2\",\"reason\":\"s\"}\n{\"dependent\":\"c\",\"dependency\":\"x\",\"fp\":\"1\",\"reason\":\"r\\nq\"}\n"
        );
        assert_eq!(rename_in_acks(text, &|_| None).unwrap(), None);
        assert!(rename_in_acks("{\"plumb_acks\":1}\nnot json\n", &map).is_err());
        assert!(rename_in_acks("", &map).is_err());
    }
}
