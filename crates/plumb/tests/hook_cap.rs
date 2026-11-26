//! The hook adapters' 9,000-character cap (review round 1, F1): a property-style test of
//! `plumb::hook::cap` over many input shapes.

const CAP: usize = plumb::hook::CAP;

/// The notice at the end of a truncated text, parsed: (omitted, full-list command).
fn notice(text: &str) -> Option<(usize, String)> {
    let last = text.lines().last()?;
    let rest = last.strip_prefix("plumb: list truncated, ")?;
    let (n, rest) = rest
        .split_once(" more entries omitted. Full list: ")
        .or_else(|| rest.split_once(" more entry omitted. Full list: "))?;
    Some((n.parse().ok()?, rest.to_string()))
}

/// Property-style: for many shapes of input (few or many entries, tiny or huge lines, huge head
/// lines), the capped text never exceeds the cap; when nothing is omitted there is no notice and
/// everything is present; otherwise the notice counts exactly the entries not shown.
#[test]
fn cap_never_exceeds_the_limit() {
    let mut x: u64 = 0x2545_f491_4f6c_dd1d;
    let mut next = |m: u64| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x % m
    };
    for case in 0..400 {
        let heads = next(4) as usize;
        let head: Vec<String> = (0..heads)
            .map(|i| "h".repeat([10, 300, 20_000][(next(3)) as usize]) + &i.to_string())
            .collect();
        let blocks = 1 + next(3) as usize;
        let mut groups = Vec::new();
        let mut total = 0;
        for b in 0..blocks {
            let n = [0, 1, 5, 80, 2_000][next(5) as usize];
            total += n;
            let len = [1, 40, 120, 12_000][next(4) as usize];
            let entries: Vec<String> = (0..n)
                .map(|i| format!("e{b}-{i}-{}", "x".repeat(len)))
                .collect();
            groups.push(plumb::hook::Block {
                head: (next(2) == 0)
                    .then(|| format!("block {b}:{}", "y".repeat([5, 15_000][next(2) as usize]))),
                entries,
                command: format!("cmd{b}"),
            });
        }
        let (text, omitted) = plumb::hook::cap(&head, &groups);
        assert!(
            text.chars().count() <= CAP,
            "case {case}: {}",
            text.chars().count()
        );
        let shown = text.lines().filter(|l| l.starts_with('e')).count();
        match notice(&text) {
            None => {
                assert_eq!(omitted, 0, "case {case}");
                assert_eq!(shown, total, "case {case}");
            }
            Some((n, _)) => {
                assert_eq!(n, omitted, "case {case}");
                assert_eq!(n, total - shown, "case {case}");
            }
        }
    }
}
