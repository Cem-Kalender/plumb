//! 008 US1 (spec FR-001–FR-004, FR-006; contracts/syntax.md "US1: path readings";
//! data-model.md "US1: path ranking"): what a path written in a code span or a link or image
//! destination names.
//!
//! One rule, stated on the path's own syntax: a path has **readings**, one per base it can be
//! read against, ranked nearest first (a leading `/`: the corpus root only; a first segment `.`
//! or `..`: the file's directory only; otherwise the file's directory, every declared path root
//! containing the file longest first, then the corpus root). The **candidates** are the files
//! with a usable ID that the readings name, in rank order. [`decide`] picks the outcome: a
//! candidate selected by an occurrence marker, else the nearest candidate, except the **self
//! tie** (the nearest is the mentioning file and a farther reading names another candidate),
//! which is an ambiguous path.
//!
//! Percent-escapes are decoded per segment before the classification (FR-001). The occurrence
//! marker test needs the graph and lives in `mentions.rs`; everything here is pure.
//!
//! US2 (missing files) builds on [`readings`]: a path without a candidate is an unresolved path
//! when no reading names a corpus file (with or without an ID) and every reading lies in the
//! corpus domain (`mentions.rs`, `MentionIndex::is_unresolved`); otherwise it is silent.

use std::borrow::Cow;
use std::collections::BTreeMap;

/// One base applied to the decoded, normalized path (data-model.md `Reading`): `None` when the
/// reading leaves the corpus root.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reading {
    pub path: Option<String>,
}

/// 006 contracts/syntax.md, checked on the text as written: a candidate path is `["/"] segment
/// *("/" segment)`, each segment one or more characters other than `/`, `\`, whitespace, `*`,
/// `?`, `[`, `]`, `:` and `#`, the last one containing a `.` and not being `.` or `..`.
pub fn valid_path(c: &str) -> bool {
    let body = c.strip_prefix('/').unwrap_or(c);
    !body.is_empty()
        && body.split('/').all(|s| {
            !s.is_empty()
                && !s.chars().any(|ch| {
                    ch.is_whitespace() || matches!(ch, '\\' | '*' | '?' | '[' | ']' | ':' | '#')
                })
        })
        && last_segment(body).contains('.')
        && !matches!(last_segment(body), "." | "..")
}

/// The last `/`-separated segment of `p`.
fn last_segment(p: &str) -> &str {
    p.rsplit('/').next().unwrap_or(p)
}

fn hex(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// FR-001 decoding of one segment: `%` plus two hex digits becomes that byte, any other `%`
/// stays. `None` when the result is not UTF-8 or contains `/` (the occurrence names nothing).
pub fn decode_segment(s: &str) -> Option<Cow<'_, str>> {
    if !s.contains('%') {
        return Some(Cow::Borrowed(s));
    }
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && i + 2 < b.len()
            && let (Some(h), Some(l)) = (hex(b[i + 1]), hex(b[i + 2]))
        {
            out.push(h * 16 + l);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    let s = String::from_utf8(out).ok()?;
    (!s.contains('/')).then_some(Cow::Owned(s))
}

/// The decoded file name of a written path (its last segment decoded), for the inbound
/// prefilter: a path can name a file only when this equals the file's name.
pub fn file_name(c: &str) -> Option<Cow<'_, str>> {
    decode_segment(last_segment(c))
}

/// 008 FR-012: the path as written with each segment decoded (the leading `/` kept), the value
/// an unresolved path's hint is computed for; `None` when a segment decodes badly.
pub fn decoded(c: &str) -> Option<String> {
    let segs: Vec<Cow<'_, str>> = c.split('/').map(decode_segment).collect::<Option<_>>()?;
    Some(segs.join("/"))
}

/// Lexical `.`/`..` normalization of path segments; `None` when they leave the root.
fn normalize_segments<'s>(parts: impl Iterator<Item = &'s str>) -> Option<String> {
    let mut out: Vec<&str> = Vec::new();
    for p in parts {
        match p {
            "" | "." => {}
            ".." => {
                out.pop()?;
            }
            p => out.push(p),
        }
    }
    Some(out.join("/"))
}

/// FR-001 (contracts/syntax.md "US1: path readings"): the readings of the path `c` written in
/// the file at corpus path `from`, nearest rank first; `None` when `c` is no path (006's
/// grammar) or names nothing (a segment decoding badly, a decoded last segment `.` or `..`).
/// `roots` are the declared path roots sorted by descending length, so the containing ones come
/// nearest first. Equal readings are one, at the nearer rank.
pub fn readings(roots: &[String], from: &str, c: &str) -> Option<Vec<Reading>> {
    if !valid_path(c) {
        return None;
    }
    let (absolute, body) = match c.strip_prefix('/') {
        Some(rest) => (true, rest),
        None => (false, c),
    };
    let segs: Vec<Cow<'_, str>> = body.split('/').map(decode_segment).collect::<Option<_>>()?;
    if matches!(segs.last().map(|s| s.as_ref()), Some("." | "..")) {
        return None;
    }
    let dir = from.rsplit_once('/').map_or("", |(d, _)| d);
    let mut bases: Vec<&str> = Vec::new();
    if absolute {
        bases.push("");
    } else if matches!(segs[0].as_ref(), "." | "..") {
        bases.push(dir);
    } else {
        bases.push(dir);
        bases.extend(
            roots
                .iter()
                .filter(|r| {
                    dir.starts_with(r.as_str())
                        && (dir.len() == r.len() || dir.as_bytes()[r.len()] == b'/')
                })
                .map(String::as_str),
        );
        bases.push("");
    }
    let mut out: Vec<Reading> = Vec::with_capacity(bases.len());
    for base in bases {
        crate::work::step(1);
        let path = normalize_segments(base.split('/').chain(segs.iter().map(|s| s.as_ref())));
        // A path an earlier (nearer) reading already has is that reading (a few readings).
        if path.is_some() && out.iter().any(|r| r.path == path) {
            continue;
        }
        out.push(Reading { path });
    }
    Some(out)
}

/// FR-002: the candidates the readings name in `index` (corpus path → item, the files with a
/// usable, unambiguous ID), byte-exact, in rank order, each once.
pub fn candidates<T: Copy>(index: &BTreeMap<&str, T>, readings: &[Reading]) -> Vec<T> {
    readings
        .iter()
        .filter_map(|r| {
            crate::work::lookup(index.len());
            index.get(r.path.as_deref()?).copied()
        })
        .collect()
}

/// data-model.md `PathOutcome`: what an occurrence is, given its candidates in rank order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PathOutcome {
    /// A mention of the candidate at this index.
    Mention(usize),
    /// The mentioning file wins (the only candidate, or selected by a marker): not reported.
    SelfMention,
    /// FR-004's self tie: listed as an ambiguous path with every candidate.
    Ambiguous,
    /// No reading names a candidate.
    NoCandidate,
}

/// FR-003, FR-004: the outcome for candidates `cands` (rank order) in the mentioning file
/// `own`, where `selected` is the index of the one candidate the occurrence markers select
/// (`None` when they select none or several).
pub fn decide<T: PartialEq>(cands: &[T], own: &T, selected: Option<usize>) -> PathOutcome {
    let Some(first) = cands.first() else {
        return PathOutcome::NoCandidate;
    };
    if let Some(i) = selected {
        return if cands[i] == *own {
            PathOutcome::SelfMention
        } else {
            PathOutcome::Mention(i)
        };
    }
    if first != own {
        PathOutcome::Mention(0)
    } else if cands.len() > 1 {
        PathOutcome::Ambiguous
    } else {
        PathOutcome::SelfMention
    }
}

/// The nearest-ranked candidate of `c` written in the file at `from` (no marker, no self tie):
/// [`readings`] then [`candidates`]. `roots` must be sorted by descending length.
pub fn resolve_path<T: Copy>(
    index: &BTreeMap<&str, T>,
    roots: &[String],
    from: &str,
    c: &str,
) -> Option<T> {
    let r = readings(roots, from, c)?;
    candidates(index, &r).first().copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths(roots: &[&str], from: &str, c: &str) -> Option<Vec<Option<String>>> {
        let roots: Vec<String> = roots.iter().map(|r| r.to_string()).collect();
        readings(&roots, from, c).map(|v| v.into_iter().map(|r| r.path).collect())
    }

    fn some(v: &[&str]) -> Option<Vec<Option<String>>> {
        Some(v.iter().map(|p| Some(p.to_string())).collect())
    }

    /// contracts/syntax.md "US1: path readings": the bases per form, nearest first, equal
    /// readings once, a reading leaving the corpus root kept as `None` at its rank.
    #[test]
    fn readings_per_form() {
        let roots = ["services/billing", "services"];
        let f = "services/billing/docs/guide/invoicing.md";
        assert_eq!(
            paths(&roots, f, "docs/x.md"),
            some(&[
                "services/billing/docs/guide/docs/x.md",
                "services/billing/docs/x.md",
                "services/docs/x.md",
                "docs/x.md"
            ])
        );
        assert_eq!(paths(&roots, f, "/docs/x.md"), some(&["docs/x.md"]));
        assert_eq!(
            paths(&roots, f, "../x.md"),
            some(&["services/billing/docs/x.md"])
        );
        assert_eq!(
            paths(&roots, f, "%2E/x.md"),
            some(&["services/billing/docs/guide/x.md"])
        );
        // A root equal to the file's directory is the directory's reading.
        assert_eq!(
            paths(&roots, "services/billing/CLAUDE.md", "CLAUDE.md"),
            some(&[
                "services/billing/CLAUDE.md",
                "services/CLAUDE.md",
                "CLAUDE.md"
            ])
        );
        // Leaving the root: `None` at that rank.
        assert_eq!(
            paths(&roots, "services/a.md", "../../x.md"),
            Some(vec![None])
        );
        assert_eq!(paths(&roots, f, "docs/x.md:1"), None);
        assert_eq!(paths(&roots, f, "a%2Fb.md"), None);
    }

    #[test]
    fn decide_rules() {
        use PathOutcome::*;
        assert_eq!(decide::<u8>(&[], &0, None), NoCandidate);
        assert_eq!(decide(&[1, 0], &0, None), Mention(0));
        assert_eq!(decide(&[0, 1], &0, None), Ambiguous);
        assert_eq!(decide(&[0], &0, None), SelfMention);
        assert_eq!(decide(&[0, 1], &0, Some(1)), Mention(1));
        assert_eq!(decide(&[0, 1], &0, Some(0)), SelfMention);
        assert_eq!(decide(&[1, 2], &0, Some(1)), Mention(1));
    }
}
