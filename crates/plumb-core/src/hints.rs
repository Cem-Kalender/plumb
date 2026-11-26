//! Deterministic diagnostic hints (research R14, Principle I). Hints are computed only after the
//! finding list is final and never change which findings exist or the exit code.

use std::collections::BTreeMap;

/// The closest candidate to `value` by Levenshtein distance, if any qualifies: distance ≤ 2 and
/// ≤ a third of `value`'s length (3·d ≤ len). Ties: smallest distance, then byte order.
pub fn closest<'a, I>(value: &str, candidates: I) -> Option<String>
where
    I: IntoIterator<Item = &'a str>,
{
    let len = value.chars().count();
    let mut best: Option<(usize, &str)> = None;
    for c in candidates {
        crate::work::step(1);
        if c == value {
            continue;
        }
        let d = strsim::levenshtein(value, c);
        if d <= 2 && d * 3 <= len && best.is_none_or(|b| (d, c) < b) {
            best = Some((d, c));
        }
    }
    best.map(|(_, c)| c.to_string())
}

/// The largest hint distance for a value of `len` characters: d ≤ 2 and 3·d ≤ len.
fn max_distance(len: usize) -> usize {
    (len / 3).min(2)
}

/// Candidates in a trie, for [`closest`]-equivalent lookups that do not compare the value with
/// every candidate. A query walks the trie depth first, carrying one row of the Levenshtein table
/// per node, and stops descending where every entry of the row exceeds the allowed distance. The
/// work is the number of trie nodes within that distance of a prefix of the value — independent
/// of how many other candidates exist — so resolving all hints is near linear in the corpus.
pub struct NearIndex {
    words: Vec<String>,
    /// Trie nodes: children by char, and the candidate ending here.
    nodes: Vec<(BTreeMap<char, usize>, Option<usize>)>,
}

impl NearIndex {
    pub fn new<I: IntoIterator<Item = S>, S: Into<String>>(candidates: I) -> NearIndex {
        let mut words: Vec<String> = candidates.into_iter().map(Into::into).collect();
        words.sort();
        words.dedup();
        let mut nodes: Vec<(BTreeMap<char, usize>, Option<usize>)> = vec![(BTreeMap::new(), None)];
        for (i, w) in words.iter().enumerate() {
            let mut n = 0;
            for c in w.chars() {
                n = match nodes[n].0.get(&c) {
                    Some(&next) => next,
                    None => {
                        nodes.push((BTreeMap::new(), None));
                        let next = nodes.len() - 1;
                        nodes[n].0.insert(c, next);
                        next
                    }
                };
            }
            nodes[n].1 = Some(i);
        }
        NearIndex { words, nodes }
    }

    /// The candidates that [`closest`] would accept for `value`, sorted best first (smallest
    /// distance, then byte order).
    pub fn near(&self, value: &str) -> Vec<&str> {
        let chars: Vec<char> = value.chars().collect();
        let max = max_distance(chars.len());
        if max == 0 {
            return Vec::new();
        }
        let first: Vec<usize> = (0..=chars.len()).collect();
        let mut out: Vec<(usize, &str)> = Vec::new();
        let mut stack: Vec<(usize, Vec<usize>)> = vec![(0, first)];
        while let Some((node, row)) = stack.pop() {
            crate::work::step(1);
            if let Some(w) = self.nodes[node].1
                && row[chars.len()] <= max
                && self.words[w] != value
            {
                out.push((row[chars.len()], self.words[w].as_str()));
            }
            for (&c, &child) in &self.nodes[node].0 {
                let mut next = Vec::with_capacity(row.len());
                next.push(row[0] + 1);
                for j in 1..=chars.len() {
                    let substitute = row[j - 1] + usize::from(chars[j - 1] != c);
                    next.push(substitute.min(row[j] + 1).min(next[j - 1] + 1));
                }
                if next.iter().min().is_some_and(|m| *m <= max) {
                    stack.push((child, next));
                }
            }
        }
        out.sort();
        out.into_iter().map(|(_, w)| w).collect()
    }
}

/// Lowercase ASCII letters and digits are kept; every other run of characters becomes one
/// hyphen; leading and trailing hyphens are dropped (research R6).
pub fn slugify(text: &str) -> String {
    let mut out = String::new();
    let mut pending_hyphen = false;
    for ch in text.chars() {
        let c = ch.to_ascii_lowercase();
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            if pending_hyphen && !out.is_empty() {
                out.push('-');
            }
            pending_hyphen = false;
            out.push(c);
        } else {
            pending_hyphen = true;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closest_rules() {
        let ids = ["rule-payment-terms", "rule-payment-term", "rule-base"];
        assert_eq!(
            closest("rule-paymnet-terms", ids).as_deref(),
            Some("rule-payment-terms")
        );
        // Ties at equal distance go to byte order.
        assert_eq!(closest("abcd", ["abce", "abcf"]).as_deref(), Some("abce"));
        // Distance 2 needs at least 6 characters; distance 1 at least 3.
        assert_eq!(closest("titel", ["title"]), None);
        assert_eq!(closest("tittle", ["title"]).as_deref(), Some("title"));
        assert_eq!(closest("s9", ["s1"]), None);
        assert_eq!(closest("same", ["same"]), None);
    }

    /// The index finds exactly what a scan with [`closest`] finds (best first).
    #[test]
    fn near_index_matches_closest() {
        let words = [
            "rule-payment-terms",
            "rule-payment-term",
            "rule-base",
            "rule-bas",
            "rule-bsae",
            "abce",
            "abcf",
            "s1",
            "s10",
            "title",
            "tittle",
            "x",
            "rule-r000001",
            "rule-q000001",
            "rule-r000012",
            "définition",
            "definition",
        ];
        let ix = NearIndex::new(words);
        for v in words.iter().copied().chain([
            "rule-paymnet-terms",
            "abcd",
            "titel",
            "s9",
            "rule-r000002",
            "definiton",
            "rulé-base",
            "ab",
            "",
        ]) {
            assert_eq!(
                ix.near(v).first().map(|s| s.to_string()),
                closest(v, words),
                "{v}"
            );
        }
    }

    #[test]
    fn slugify_rules() {
        assert_eq!(slugify("Bad_Anchor"), "bad-anchor");
        assert_eq!(slugify("proc_bad"), "proc-bad");
        assert_eq!(slugify("  Hello,  World!! "), "hello-world");
        assert_eq!(slugify("Ünïcode"), "n-code");
        assert_eq!(slugify("___"), "");
    }
}
