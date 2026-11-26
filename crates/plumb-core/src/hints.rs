//! Deterministic diagnostic hints (research R14, Principle I). Hints are computed only after the
//! finding list is final and never change which findings exist or the exit code.

/// The closest candidate to `value` by Levenshtein distance, if any qualifies: distance ≤ 2 and
/// ≤ a third of `value`'s length (3·d ≤ len). Ties: smallest distance, then byte order.
pub fn closest<'a, I>(value: &str, candidates: I) -> Option<String>
where
    I: IntoIterator<Item = &'a str>,
{
    let len = value.chars().count();
    let mut best: Option<(usize, &str)> = None;
    for c in candidates {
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

    #[test]
    fn slugify_rules() {
        assert_eq!(slugify("Bad_Anchor"), "bad-anchor");
        assert_eq!(slugify("proc_bad"), "proc-bad");
        assert_eq!(slugify("  Hello,  World!! "), "hello-world");
        assert_eq!(slugify("Ünïcode"), "n-code");
        assert_eq!(slugify("___"), "");
    }
}
