//! `plumb.lock` reading (contracts/lock-format.md, data-model.md "Lock"). Writing comes in US3.
//!
//! Readers accept entries in any order and exact duplicates (e.g. after a union merge);
//! malformed lines and conflicting duplicates are input errors (exit 5).

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value};

use crate::model::{Address, RelPath};

/// A node entry: one per file and anchored section.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LockNode {
    pub path: RelPath,
    /// Fingerprint (32 lowercase hex chars).
    pub fp: String,
    /// Source hash, file nodes only (FR-024).
    pub src: Option<String>,
}

/// An edge entry: one per declared reference.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct LockEdge {
    pub from: Address,
    pub ref_type: String,
    pub to: Address,
}

/// A parsed lock.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Lock {
    pub nodes: BTreeMap<Address, LockNode>,
    pub edges: BTreeSet<LockEdge>,
}

/// A problem in the lock file, with its 1-based line.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct LockError {
    pub line: u32,
    pub message: String,
}

fn is_hash(s: &str) -> bool {
    s.len() == 32
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn keys_are(obj: &Map<String, Value>, allowed: &[&str]) -> bool {
    obj.keys().all(|k| allowed.contains(&k.as_str()))
}

fn str_field<'a>(obj: &'a Map<String, Value>, key: &str) -> Option<&'a str> {
    obj.get(key).and_then(Value::as_str)
}

/// Read `plumb.lock`. Always returns the entries that could be read plus every error.
pub fn read_lock(text: &str) -> (Lock, Vec<LockError>) {
    let mut lock = Lock::default();
    let mut errors = Vec::new();
    let mut header_seen = false;
    for (i, raw) in text.lines().enumerate() {
        let line = (i + 1) as u32;
        if raw.trim().is_empty() {
            continue;
        }
        let mut err = |message: String| errors.push(LockError { line, message });
        let obj = match serde_json::from_str::<Value>(raw) {
            Ok(Value::Object(o)) => o,
            _ => {
                err("not a JSON object".to_string());
                continue;
            }
        };
        if obj.contains_key("plumb_lock") {
            if header_seen {
                // A duplicate header (e.g. after a union merge) is tolerated if identical.
                if obj.get("plumb_lock") != Some(&Value::from(1)) || obj.len() != 1 {
                    err("conflicting header".to_string());
                }
                continue;
            }
            if obj.get("plumb_lock") != Some(&Value::from(1)) || obj.len() != 1 {
                err("unsupported lock header; expected {\"plumb_lock\":1}".to_string());
            }
            if !lock.nodes.is_empty() || !lock.edges.is_empty() {
                err("the header must be the first entry".to_string());
            }
            header_seen = true;
        } else if obj.contains_key("node") {
            let addr = str_field(&obj, "node").and_then(Address::parse);
            let path = str_field(&obj, "path").and_then(|p| RelPath::new(p).ok());
            let fp = str_field(&obj, "fp").filter(|f| is_hash(f));
            let src = obj.get("src").map(|v| v.as_str().filter(|s| is_hash(s)));
            let (Some(addr), Some(path), Some(fp)) = (addr, path, fp) else {
                err("node entry needs a valid `node` address, `path` and 32-hex `fp`".to_string());
                continue;
            };
            if !keys_are(&obj, &["node", "path", "fp", "src"]) {
                err("node entry has unknown keys".to_string());
                continue;
            }
            let src = match (addr.is_file(), src) {
                (true, Some(Some(s))) => Some(s.to_string()),
                (true, _) => {
                    err(format!("file node `{addr}` needs a 32-hex `src`"));
                    continue;
                }
                (false, None) => None,
                (false, Some(_)) => {
                    err(format!("section node `{addr}` must not have `src`"));
                    continue;
                }
            };
            let node = LockNode {
                path,
                fp: fp.to_string(),
                src,
            };
            match lock.nodes.get(&addr) {
                Some(existing) if *existing != node => {
                    err(format!("conflicting entries for node `{addr}`"));
                }
                Some(_) => {}
                None => {
                    lock.nodes.insert(addr, node);
                }
            }
        } else if obj.contains_key("edge") {
            let from = str_field(&obj, "edge").and_then(Address::parse);
            let to = str_field(&obj, "to").and_then(Address::parse);
            let ref_type = str_field(&obj, "type").filter(|t| crate::model::is_slug(t));
            match (from, ref_type, to) {
                (Some(from), Some(t), Some(to)) if keys_are(&obj, &["edge", "type", "to"]) => {
                    lock.edges.insert(LockEdge {
                        from,
                        ref_type: t.to_string(),
                        to,
                    });
                }
                _ => err("edge entry needs valid `edge`, `type` and `to`".to_string()),
            }
        } else {
            err("unknown entry kind".to_string());
        }
    }
    // An empty or whitespace-only lock is malformed, not an empty lock: accepting it would let
    // staleness checks fail open.
    if !header_seen {
        errors.push(LockError {
            line: 1,
            message: "missing header {\"plumb_lock\":1}".to_string(),
        });
    }
    errors.sort();
    (lock, errors)
}

#[cfg(test)]
mod tests {
    use super::*;

    const H: &str = "0123456789abcdef0123456789abcdef";

    #[test]
    fn reads_valid_lock_in_any_order_with_duplicates() {
        let text = format!(
            "{{\"plumb_lock\":1}}\n{{\"edge\":\"a#s\",\"type\":\"requires\",\"to\":\"b\"}}\n{{\"node\":\"b\",\"path\":\"b.md\",\"fp\":\"{H}\",\"src\":\"{H}\"}}\n{{\"node\":\"a#s\",\"path\":\"a.md\",\"fp\":\"{H}\"}}\n{{\"node\":\"b\",\"path\":\"b.md\",\"fp\":\"{H}\",\"src\":\"{H}\"}}\n"
        );
        let (lock, errors) = read_lock(&text);
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(lock.nodes.len(), 2);
        assert_eq!(
            lock.nodes[&Address::parse("b").unwrap()].src.as_deref(),
            Some(H)
        );
        assert_eq!(lock.edges.len(), 1);
    }

    #[test]
    fn reports_malformed_lines() {
        let text = format!(
            "{{\"plumb_lock\":1}}\nnot json\n{{\"node\":\"b\",\"path\":\"b.md\",\"fp\":\"xyz\",\"src\":\"{H}\"}}\n{{\"node\":\"c\",\"path\":\"c.md\",\"fp\":\"{H}\"}}\n{{\"node\":\"c#s\",\"path\":\"c.md\",\"fp\":\"{H}\",\"src\":\"{H}\"}}\n{{\"what\":1}}\n"
        );
        let (_, errors) = read_lock(&text);
        let lines: Vec<u32> = errors.iter().map(|e| e.line).collect();
        assert_eq!(lines, [2, 3, 4, 5, 6]);
    }

    #[test]
    fn conflicting_duplicates_and_missing_header() {
        let text = format!(
            "{{\"node\":\"b\",\"path\":\"b.md\",\"fp\":\"{H}\",\"src\":\"{H}\"}}\n{{\"node\":\"b\",\"path\":\"x.md\",\"fp\":\"{H}\",\"src\":\"{H}\"}}\n"
        );
        let (_, errors) = read_lock(&text);
        let msgs: Vec<&str> = errors.iter().map(|e| e.message.as_str()).collect();
        assert!(msgs.iter().any(|m| m.starts_with("missing header")));
        assert!(msgs.iter().any(|m| m.starts_with("conflicting entries")));
    }

    #[test]
    fn empty_or_blank_lock_is_missing_its_header() {
        for text in ["", "   \n\n\t\n"] {
            let (_, errors) = read_lock(text);
            assert_eq!(errors.len(), 1, "{text:?}");
            assert_eq!(errors[0].line, 1);
            assert!(errors[0].message.starts_with("missing header"), "{text:?}");
        }
    }
}
