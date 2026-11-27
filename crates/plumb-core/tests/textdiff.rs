//! Line diff for old → new text (002 T035, research R6). Every expected diff is written by
//! hand: unified hunks with two lines of context, deletions before insertions.

use plumb_core::textdiff::{MAX_D, Op, diff, unified};

fn u(old: &str, new: &str) -> Vec<String> {
    unified(old, new)
}

#[test]
fn change_in_the_middle() {
    let old = "a\nb\nc\nd\ne\nf\ng\n";
    let new = "a\nb\nc\nD\ne\nf\ng\n";
    assert_eq!(
        u(old, new),
        ["@@ -2,5 +2,5 @@", " b", " c", "-d", "+D", " e", " f"]
    );
}

#[test]
fn insertion() {
    assert_eq!(
        u("a\nb\nc\n", "a\nb\nX\nc\n"),
        ["@@ -1,3 +1,4 @@", " a", " b", "+X", " c"]
    );
}

#[test]
fn deletion() {
    assert_eq!(
        u("a\nb\nc\nd\n", "a\nc\nd\n"),
        ["@@ -1,4 +1,3 @@", " a", "-b", " c", " d"]
    );
}

#[test]
fn empty_old_and_empty_new() {
    assert_eq!(u("", "x\ny\n"), ["@@ -0,0 +1,2 @@", "+x", "+y"]);
    // A deleted dependency: its old text, all removed.
    assert_eq!(u("x\ny\n", ""), ["@@ -1,2 +0,0 @@", "-x", "-y"]);
    assert!(u("", "").is_empty());
}

#[test]
fn identical_texts_have_no_hunks() {
    assert!(u("a\nb\n", "a\nb\n").is_empty());
    // A missing final newline is not a line difference.
    assert!(u("a\nb", "a\nb\n").is_empty());
}

fn numbered(changed: &[usize]) -> String {
    (1..=12)
        .map(|i| {
            if changed.contains(&i) {
                format!("L{i}\n")
            } else {
                format!("l{i}\n")
            }
        })
        .collect()
}

#[test]
fn two_context_lines_and_hunk_merging() {
    let old = numbered(&[]);
    // Far apart: two hunks, each with at most two lines of context.
    assert_eq!(
        u(&old, &numbered(&[1, 10])),
        [
            "@@ -1,3 +1,3 @@",
            "-l1",
            "+L1",
            " l2",
            " l3",
            "@@ -8,5 +8,5 @@",
            " l8",
            " l9",
            "-l10",
            "+L10",
            " l11",
            " l12",
        ]
    );
    // Four unchanged lines between two changes (= 2 × context): one hunk.
    assert_eq!(
        u(&old, &numbered(&[3, 8])),
        [
            "@@ -1,10 +1,10 @@",
            " l1",
            " l2",
            "-l3",
            "+L3",
            " l4",
            " l5",
            " l6",
            " l7",
            "-l8",
            "+L8",
            " l9",
            " l10",
        ]
    );
    // Five unchanged lines between them: two hunks.
    assert_eq!(
        u(&old, &numbered(&[3, 9])),
        [
            "@@ -1,5 +1,5 @@",
            " l1",
            " l2",
            "-l3",
            "+L3",
            " l4",
            " l5",
            "@@ -7,5 +7,5 @@",
            " l7",
            " l8",
            "-l9",
            "+L9",
            " l10",
            " l11",
        ]
    );
}

#[test]
fn deterministic_tie_breaking_deletions_first() {
    assert_eq!(u("x\n", "y\n"), ["@@ -1,1 +1,1 @@", "-x", "+y"]);
    assert_eq!(
        u("a\nb\n", "c\nd\n"),
        ["@@ -1,2 +1,2 @@", "-a", "-b", "+c", "+d"]
    );
    // Swapped lines: Myers keeps `b` (the first move it finds), and removes before it adds.
    assert_eq!(u("a\nb\n", "b\na\n"), ["@@ -1,2 +1,2 @@", "-a", " b", "+a"]);
    // Same input, same output.
    for _ in 0..3 {
        assert_eq!(u("a\nb\nc\n", "c\nb\na\n"), u("a\nb\nc\n", "c\nb\na\n"));
    }
}

/// The diff reproduces both texts: unchanged + removed lines are the old text, unchanged +
/// added lines the new one. Also beyond `MAX_D`, where the middle is shown removed, then added.
#[test]
fn diff_reconstructs_both_sides() {
    let big_old: String = (0..MAX_D + 100).map(|i| format!("o{i}\n")).collect();
    let big_new: String = (0..MAX_D + 100).map(|i| format!("n{i}\n")).collect();
    let cases = [
        ("a\nb\nc\n", "a\nc\nd\ne\n"),
        ("1\n2\n3\n4\n5\n", "0\n2\n3\n5\n6\n"),
        ("same\n", "same\n"),
        (big_old.as_str(), big_new.as_str()),
    ];
    for (old, new) in cases {
        let d = diff(old, new);
        let side = |skip: Op| -> String {
            d.iter()
                .filter(|l| l.op != skip)
                .map(|l| format!("{}\n", l.text))
                .collect()
        };
        assert_eq!(side(Op::Insert), old);
        assert_eq!(side(Op::Delete), new);
    }
    let d = diff(&big_old, &big_new);
    let first_insert = d.iter().position(|l| l.op == Op::Insert).unwrap();
    assert_eq!(first_insert, MAX_D + 100);
    assert!(d[..first_insert].iter().all(|l| l.op == Op::Delete));
}
