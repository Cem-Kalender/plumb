//! The `ref_profile` tool result (003 US3; contracts/mcp.md "Size"): like every tool result
//! (`super::tools`), but the profile is cut by its own rule, because its large list is nested:
//!
//! - Every reference type entry stays, with its `total` and `class`; its `pairs` are cut at
//!   whole pairs, with `omitted: {"pairs": n}` in that entry.
//! - Suggestions are cut first: the budget goes to pairs, taken round-robin over the reference
//!   types (the first pair of each type, then the second, …), so every type keeps its most
//!   telling pairs; what remains goes to whole suggestions, with `result.omitted.suggestions`.
//! - The JSON fits the 40,000-character cap by construction (filled against the worst-case
//!   skeleton); the text shows exactly the kept pairs and suggestions, cut again (same order)
//!   to the 9,000-character text cap, with the truncation notice counting everything left out.

use serde_json::{Map, Value, json};

use super::tools::{JSON_CAP, chars, clip, notice};
use crate::hook::CAP as TEXT_CAP;
use crate::render;

/// The guidance of the call (`super::tools::guidance`) and how to narrow it.
pub struct Guidance {
    pub kind: &'static str,
    pub message: String,
    pub command: Option<String>,
    pub narrow: &'static str,
}

/// How much of the profile is kept: per reference type the number of pairs (a prefix), and
/// the number of suggestions (a prefix).
#[derive(Clone, PartialEq, Eq)]
struct Kept {
    pairs: Vec<usize>,
    suggestions: usize,
}

fn array<'v>(v: &'v Value, k: &str) -> &'v [Value] {
    v[k].as_array().map_or(&[], Vec::as_slice)
}

/// The tool result for a `ref-profile` envelope whose `result` is a profile.
pub fn result(
    code: i32,
    envelope: Value,
    cli_text: &str,
    full_command: &str,
    g: &Guidance,
    mismatch: Option<&crate::context::VersionMismatch>,
) -> Value {
    let types: Vec<Value> = array(&envelope["result"], "ref_types").to_vec();
    let suggestions: Vec<Value> = array(&envelope["result"], "suggestions").to_vec();
    let lens: Vec<usize> = types.iter().map(|t| array(t, "pairs").len()).collect();
    let all = Kept {
        pairs: lens.clone(),
        suggestions: suggestions.len(),
    };
    let omitted_of = |k: &Kept| -> usize {
        lens.iter().zip(&k.pairs).map(|(l, k)| l - k).sum::<usize>() + suggestions.len()
            - k.suggestions
    };
    let assemble = |k: &Kept| -> Value {
        let mut sc = envelope.clone();
        let total = omitted_of(k);
        if let Some(result) = sc.get_mut("result").and_then(Value::as_object_mut) {
            if let Some(Value::Array(ts)) = result.get_mut("ref_types") {
                for ((t, kept), len) in ts.iter_mut().zip(&k.pairs).zip(&lens) {
                    if let Some(o) = t.as_object_mut() {
                        if let Some(Value::Array(p)) = o.get_mut("pairs") {
                            p.truncate(*kept);
                        }
                        if kept < len {
                            o.insert("omitted".into(), json!({"pairs": len - kept}));
                        }
                    }
                }
            }
            if let Some(Value::Array(s)) = result.get_mut("suggestions") {
                s.truncate(k.suggestions);
            }
            if k.suggestions < suggestions.len() {
                result.insert(
                    "omitted".into(),
                    json!({"suggestions": suggestions.len() - k.suggestions}),
                );
            }
        }
        let mut msg = g.message.clone();
        if total > 0 {
            msg.push_str(&format!(
                " Lists were cut ({}, see `truncation`): {} to narrow the result, or run `{full_command}` for everything.",
                render::plural(total, "more entry", "more entries"),
                g.narrow
            ));
        }
        sc["exit_code"] = json!(code);
        sc["guidance"] = json!({"kind": g.kind, "message": msg, "command": g.command});
        if total > 0 {
            sc["truncation"] =
                json!({"truncated": true, "omitted": total, "full_command": full_command});
        }
        if let Some(m) = mismatch
            && let Value::Object(rest) = sc
        {
            let mut first = Map::new();
            first.insert(
                "version_mismatch".into(),
                json!({"message": m.message, "expected": m.expected, "running": m.running}),
            );
            first.extend(rest);
            return Value::Object(first);
        }
        sc
    };
    let mut kept = all.clone();
    if chars(&assemble(&all)) > JSON_CAP {
        let none = Kept {
            pairs: vec![0; lens.len()],
            suggestions: 0,
        };
        let pair_cost = |t: usize, i: usize| {
            types[t]["pairs"][i].to_string().chars().count() + usize::from(i > 0)
        };
        let sugg_cost = |i: usize| suggestions[i].to_string().chars().count() + usize::from(i > 0);
        kept = fill(
            &lens,
            suggestions.len(),
            JSON_CAP,
            chars(&assemble(&none)),
            &pair_cost,
            &sugg_cost,
        );
    }
    let sc = assemble(&kept);
    let omitted = omitted_of(&kept);
    let mut next = format!(
        "plumb: next step ({}): {}",
        sc["guidance"]["kind"].as_str().unwrap_or_default(),
        sc["guidance"]["message"].as_str().unwrap_or_default()
    );
    if let Some(c) = sc["guidance"]["command"].as_str() {
        next.push_str(&format!(" (`{c}`)"));
    }
    let head = mismatch.map_or(0, |m| m.message.chars().count() + 1);
    let mut text = match parse_text(cli_text, &types, &suggestions) {
        Some(t) => t.render(&kept, omitted, full_command, &next, TEXT_CAP - head),
        // The text does not have the expected shape (never expected): say nothing the
        // structured content could lack.
        None => {
            let mut lines = Vec::new();
            if omitted > 0 {
                lines.push(notice(omitted, full_command));
            }
            lines.push(next.clone());
            lines.join("\n")
        }
    };
    if let Some(m) = mismatch {
        text = format!("{}\n{text}", m.message);
    }
    let serialized = sc.to_string();
    json!({
        "content": [
            {"type": "text", "text": text},
            {"type": "text", "text": serialized},
        ],
        "structuredContent": sc,
        "isError": matches!(code, 2 | 3 | 5),
    })
}

/// Keep pairs round-robin over the types (within each type's `limit`), then suggestions in
/// order, while `used` plus each entry's cost stays within `cap`; stops at the first entry
/// that does not fit, so every kept list is a prefix.
fn fill(
    limits: &[usize],
    suggestions: usize,
    cap: usize,
    mut used: usize,
    pair_cost: &dyn Fn(usize, usize) -> usize,
    sugg_cost: &dyn Fn(usize) -> usize,
) -> Kept {
    let mut k = Kept {
        pairs: vec![0; limits.len()],
        suggestions: 0,
    };
    let rounds = limits.iter().copied().max().unwrap_or(0);
    'pairs: for r in 0..rounds {
        for (t, limit) in limits.iter().enumerate() {
            if r >= *limit {
                continue;
            }
            let c = pair_cost(t, r);
            if used + c > cap {
                break 'pairs;
            }
            used += c;
            k.pairs[t] += 1;
        }
    }
    // Suggestions only once every pair is kept (pairs come first).
    if k.pairs == limits {
        for i in 0..suggestions {
            let c = sugg_cost(i);
            if used + c > cap {
                break;
            }
            used += c;
            k.suggestions += 1;
        }
    }
    k
}

/// The CLI text split along the profile (render.rs `ref_profile_lines`): per reference type its
/// header line and one block per pair (the pair line and its example lines); the suggestions
/// line and one block per suggestion (its TOML lines); everything after (summary, errors).
struct Text {
    types: Vec<(String, Vec<Vec<String>>)>,
    sugg_header: String,
    suggestions: Vec<Vec<String>>,
    tail: Vec<String>,
}

fn parse_text(cli_text: &str, types: &[Value], suggestions: &[Value]) -> Option<Text> {
    let lines: Vec<&str> = cli_text.lines().collect();
    let mut at = 0;
    let take = |at: &mut usize, n: usize| -> Option<Vec<String>> {
        let b = lines
            .get(*at..*at + n)?
            .iter()
            .map(|s| s.to_string())
            .collect();
        *at += n;
        Some(b)
    };
    let mut out_types = Vec::new();
    for t in types {
        let header = take(&mut at, 1)?.remove(0);
        let mut pairs = Vec::new();
        for p in array(t, "pairs") {
            pairs.push(take(&mut at, 1 + array(p, "examples").len())?);
        }
        out_types.push((header, pairs));
    }
    let sugg_header = take(&mut at, 1)?.remove(0);
    let mut out_sugg = Vec::new();
    for s in suggestions {
        out_sugg.push(take(&mut at, s["toml"].as_str()?.lines().count())?);
    }
    let tail = lines[at..].iter().map(|s| s.to_string()).collect();
    Some(Text {
        types: out_types,
        sugg_header,
        suggestions: out_sugg,
        tail,
    })
}

impl Text {
    fn compose(&self, k: &Kept, omitted: usize, full_command: &str, next: &str) -> Vec<String> {
        let mut out = Vec::new();
        for ((header, pairs), n) in self.types.iter().zip(&k.pairs) {
            out.push(header.clone());
            out.extend(pairs[..*n].iter().flatten().cloned());
        }
        // "Suggested constraints: none." stays; the header of cut-away suggestions does not.
        if self.suggestions.is_empty() || k.suggestions > 0 {
            out.push(self.sugg_header.clone());
        }
        out.extend(self.suggestions[..k.suggestions].iter().flatten().cloned());
        out.extend(self.tail.iter().cloned());
        if omitted > 0 {
            out.push(notice(omitted, full_command));
        }
        out.push(next.to_string());
        out
    }

    /// The text of the kept entries, cut further (same order) to `cap` characters.
    fn render(
        &self,
        k: &Kept,
        omitted: usize,
        full_command: &str,
        next: &str,
        cap: usize,
    ) -> String {
        let whole = self.compose(k, omitted, full_command, next).join("\n");
        if whole.chars().count() <= cap {
            return whole;
        }
        // Over the cap: every line clipped; the fixed lines first, then whole pair and
        // suggestion blocks while they fit.
        let size = |b: &[String]| b.iter().map(|l| clip(l).chars().count() + 1).sum::<usize>();
        let shown: usize = k.pairs.iter().sum::<usize>() + k.suggestions;
        let none = Kept {
            pairs: vec![0; k.pairs.len()],
            suggestions: 0,
        };
        let mut fixed = self.compose(&none, omitted + shown, full_command, next);
        if !self.suggestions.is_empty() && k.suggestions > 0 {
            fixed.push(self.sugg_header.clone());
        }
        let used = size(&fixed);
        let t = fill(
            &k.pairs,
            k.suggestions,
            cap,
            used,
            &|t, i| size(&self.types[t].1[i]),
            &|i| size(&self.suggestions[i]),
        );
        let dropped = shown - t.pairs.iter().sum::<usize>() - t.suggestions;
        let text = self
            .compose(&t, omitted + dropped, full_command, next)
            .iter()
            .map(|l| clip(l))
            .collect::<Vec<_>>()
            .join("\n");
        if text.chars().count() > cap {
            text.chars().take(cap).collect()
        } else {
            text
        }
    }
}
