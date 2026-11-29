//! 006 research R10: a generic JSON-lines record file (header line, one record per line), the
//! shape of `plumb.acks`: reading with malformed lines reported, the canonical form (header
//! first and once, records sorted, exact duplicates removed), and the check against it
//! (not canonical, conflicts, malformed). `plumb.notlinks` is built on it; `plumb.acks` and
//! `plumb.escalations` keep their own code (not migrated in 006).

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value};

pub use crate::acks::Malformed;

/// One kind of record file.
pub trait Record: Clone + Ord {
    /// The key whose records conflict when their content differs.
    type Key<'a>: Ord
    where
        Self: 'a;
    /// The header object's only key (`plumb_notlinks`); the header is `{"<key>":1}`.
    const HEADER_KEY: &'static str;
    /// The record's key.
    fn key(&self) -> Self::Key<'_>;
    /// The record's canonical line: keys in the fixed order, no insignificant whitespace.
    fn line(&self) -> String;
    /// A record from a JSON object that is not the header, or why it is not one.
    fn parse(obj: &Map<String, Value>) -> Result<Self, String>;
}

/// The header line of `R`'s file.
pub fn header<R: Record>() -> String {
    format!("{{\"{}\":1}}", R::HEADER_KEY)
}

enum Line<R> {
    Header,
    Entry(R),
}

fn parse_line<R: Record>(raw: &str) -> Result<Line<R>, String> {
    let obj: Map<String, Value> = match serde_json::from_str(raw) {
        Ok(Value::Object(o)) => o,
        _ => return Err("not a JSON object".into()),
    };
    if let Some(v) = obj.get(R::HEADER_KEY) {
        return if v.as_u64() == Some(1) && obj.len() == 1 {
            Ok(Line::Header)
        } else {
            Err(format!("unsupported header; expected {}", header::<R>()))
        };
    }
    R::parse(&obj).map(Line::Entry)
}

/// Read a record file: the valid records with their 1-based lines (in file order), and the
/// malformed lines (in line order). Blank lines and header lines are skipped.
pub fn read<R: Record>(text: &str) -> (Vec<(u32, R)>, Vec<Malformed>) {
    let mut records = Vec::new();
    let mut malformed = Vec::new();
    for (i, raw) in text.lines().enumerate() {
        let line = (i + 1) as u32;
        if raw.trim().is_empty() {
            continue;
        }
        match parse_line::<R>(raw) {
            Ok(Line::Entry(r)) => records.push((line, r)),
            Ok(Line::Header) => {}
            Err(message) => malformed.push(Malformed {
                line,
                text: raw.to_string(),
                message,
            }),
        }
    }
    (records, malformed)
}

/// The canonical text of `records`: header, records sorted, exact duplicates removed. Records
/// that conflict (same key, different content) are all kept, so callers that write must
/// refuse conflicts first.
pub fn render<'a, R: Record + 'a>(records: impl IntoIterator<Item = &'a R>) -> String {
    let mut v: Vec<&R> = records.into_iter().collect();
    v.sort();
    v.dedup();
    let mut out = header::<R>();
    out.push('\n');
    for r in v {
        out.push_str(&r.line());
        out.push('\n');
    }
    out
}

/// What keeps a record file from its canonical form.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Check {
    /// The first valid line that differs from the canonical form (unsorted, duplicated, header
    /// missing, misplaced or repeated).
    pub not_canonical: Option<u32>,
    /// Groups of lines (at least two) whose records share a key but differ.
    pub conflicts: Vec<Vec<u32>>,
    pub malformed: Vec<Malformed>,
}

/// Check `text` against the canonical form. Malformed lines are reported on their own and left
/// out of the comparison.
pub fn check<R: Record>(text: &str) -> Check {
    let (records, malformed) = read::<R>(text);
    let malformed_lines: BTreeSet<u32> = malformed.iter().map(|m| m.line).collect();
    let actual: Vec<(u32, &str)> = text
        .lines()
        .enumerate()
        .map(|(i, l)| ((i + 1) as u32, l))
        .filter(|(n, l)| !l.trim().is_empty() && !malformed_lines.contains(n))
        .collect();
    let mut sorted: Vec<&R> = records.iter().map(|(_, r)| r).collect();
    sorted.sort();
    sorted.dedup();
    let mut canonical = vec![header::<R>()];
    canonical.extend(sorted.iter().map(|r| r.line()));
    let not_canonical = actual
        .iter()
        .zip(canonical.iter().map(Some).chain(std::iter::repeat(None)))
        .find(|((_, a), c)| Some(&a.to_string()) != *c)
        .map(|((n, _), _)| *n)
        .or_else(|| {
            (actual.len() < canonical.len()).then(|| actual.last().map_or(1, |(n, _)| n + 1))
        });
    let mut by_key: BTreeMap<R::Key<'_>, Vec<(u32, &R)>> = BTreeMap::new();
    for (line, r) in &records {
        by_key.entry(r.key()).or_default().push((*line, r));
    }
    let conflicts = by_key
        .into_values()
        .filter(|group| group.iter().any(|(_, r)| *r != group[0].1))
        .map(|group| group.into_iter().map(|(l, _)| l).collect())
        .collect();
    Check {
        not_canonical,
        conflicts,
        malformed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A record of two key fields and a note.
    #[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
    struct Rec {
        a: String,
        b: String,
        note: String,
    }

    impl Record for Rec {
        type Key<'a> = (&'a str, &'a str);
        const HEADER_KEY: &'static str = "plumb_test";
        fn key(&self) -> (&str, &str) {
            (&self.a, &self.b)
        }
        fn line(&self) -> String {
            serde_json::json!({"a": self.a, "b": self.b, "note": self.note}).to_string()
        }
        fn parse(obj: &Map<String, Value>) -> Result<Rec, String> {
            if obj.len() != 3 {
                return Err("a record has the keys a, b, note".into());
            }
            let f = |k: &str| {
                obj.get(k)
                    .and_then(Value::as_str)
                    .map(str::to_string)
                    .ok_or(format!("`{k}` must be a string"))
            };
            let note = f("note")?;
            if note.trim().is_empty() {
                return Err("`note` must be non-empty text".into());
            }
            Ok(Rec {
                a: f("a")?,
                b: f("b")?,
                note,
            })
        }
    }

    const H: &str = "{\"plumb_test\":1}";

    fn line(a: &str, b: &str, note: &str) -> String {
        format!("{{\"a\":\"{a}\",\"b\":\"{b}\",\"note\":\"{note}\"}}")
    }

    fn file(lines: &[&str]) -> String {
        lines.iter().map(|l| format!("{l}\n")).collect()
    }

    #[test]
    fn canonical_file_has_no_problems() {
        let text = file(&[
            H,
            &line("x", "1", "n"),
            &line("x", "2", "n"),
            &line("y", "1", "m"),
        ]);
        assert_eq!(check::<Rec>(&text), Check::default());
        let (records, malformed) = read::<Rec>(&text);
        assert!(malformed.is_empty());
        assert_eq!(
            records.iter().map(|(l, _)| *l).collect::<Vec<_>>(),
            [2, 3, 4]
        );
        let rs: Vec<Rec> = records.into_iter().map(|(_, r)| r).collect();
        assert_eq!(render(&rs), text);
    }

    #[test]
    fn unsorted_lines_are_not_canonical_at_the_first_difference() {
        let text = file(&[
            H,
            &line("x", "1", "n"),
            &line("y", "1", "m"),
            &line("x", "2", "n"),
        ]);
        let c = check::<Rec>(&text);
        assert_eq!(c.not_canonical, Some(3));
        assert!(c.conflicts.is_empty() && c.malformed.is_empty());
    }

    #[test]
    fn exact_duplicates_are_not_canonical_and_render_once() {
        let l = line("x", "1", "n");
        let text = file(&[H, &l, &l]);
        assert_eq!(check::<Rec>(&text).not_canonical, Some(3));
        let rs: Vec<Rec> = read::<Rec>(&text).0.into_iter().map(|(_, r)| r).collect();
        assert_eq!(render(&rs), file(&[H, &l]));
    }

    #[test]
    fn missing_misplaced_or_repeated_header() {
        let l = line("x", "1", "n");
        assert_eq!(check::<Rec>(&file(&[&l])).not_canonical, Some(1));
        assert_eq!(check::<Rec>(&file(&[&l, H])).not_canonical, Some(1));
        assert_eq!(check::<Rec>(&file(&[H, &l, H])).not_canonical, Some(3));
        // An empty file lacks its header.
        assert_eq!(check::<Rec>("").not_canonical, Some(1));
        // Blank lines are ignored.
        assert_eq!(check::<Rec>(&file(&[H, "", &l])).not_canonical, None);
    }

    #[test]
    fn same_key_different_content_conflicts() {
        let text = file(&[
            H,
            &line("x", "1", "first"),
            &line("x", "1", "second"),
            &line("y", "1", "m"),
        ]);
        let c = check::<Rec>(&text);
        assert_eq!(c.conflicts, [vec![2, 3]]);
        assert_eq!(c.not_canonical, None);
        // Both records are read; rendering keeps both (callers refuse conflicts first).
        let rs: Vec<Rec> = read::<Rec>(&text).0.into_iter().map(|(_, r)| r).collect();
        assert_eq!(rs.len(), 3);
        assert_eq!(render(&rs), text);
    }

    #[test]
    fn malformed_lines_are_reported_and_left_out() {
        let l = line("x", "1", "n");
        let text = file(&[
            H,
            "not json",
            &l,
            "{\"a\":\"x\",\"b\":\"2\"}",
            "{\"a\":\"x\",\"b\":\"3\",\"note\":\" \"}",
            "{\"plumb_test\":2}",
            "[1]",
        ]);
        let c = check::<Rec>(&text);
        let lines: Vec<u32> = c.malformed.iter().map(|m| m.line).collect();
        assert_eq!(lines, [2, 4, 5, 6, 7]);
        assert_eq!(c.malformed[0].message, "not a JSON object");
        assert_eq!(c.malformed[2].message, "`note` must be non-empty text");
        assert_eq!(
            c.malformed[3].message,
            "unsupported header; expected {\"plumb_test\":1}"
        );
        assert_eq!(c.malformed[0].text, "not json");
        // The valid lines alone are canonical.
        assert_eq!(c.not_canonical, None);
        assert_eq!(read::<Rec>(&text).0.len(), 1);
    }
}
