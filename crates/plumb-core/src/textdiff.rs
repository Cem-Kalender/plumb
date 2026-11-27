//! Line diff for rendering old → new text (002 research R6, FR-016).
//!
//! Rendering only: the diff never affects a result, a status or an exit code (Principle I).
//! The algorithm is Myers' O((N+M)·D) greedy diff over lines, after stripping the common prefix
//! and suffix. Ties are broken deterministically, and within every run of changed lines all
//! removed lines come before all added lines. When the edit distance of the middle part exceeds
//! [`MAX_D`] (pathologically different texts), the middle part is shown as removed, then added,
//! which is still a correct (if not minimal) diff and keeps memory bounded.
//!
//! Lines are `\n`-separated; a final line without `\n` is a line too, and an empty text has no
//! lines.

/// Lines of context around every change.
pub const CONTEXT: usize = 2;

/// Largest edit distance computed exactly (memory is O(D²)).
pub const MAX_D: usize = 500;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Equal,
    Delete,
    Insert,
}

/// One line of a diff: unchanged, removed (from the old text) or added (from the new text).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DiffLine<'a> {
    pub op: Op,
    pub text: &'a str,
}

/// A hunk: a run of changes with up to [`CONTEXT`] unchanged lines around them. Starts are
/// 1-based line numbers; for an empty side the start is the line before (0 at the top), as in
/// unified diffs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hunk<'a> {
    pub old_start: usize,
    pub old_len: usize,
    pub new_start: usize,
    pub new_len: usize,
    pub lines: Vec<DiffLine<'a>>,
}

/// The lines of `text`: split at `\n`, without a trailing empty piece.
pub fn lines(text: &str) -> Vec<&str> {
    let mut v: Vec<&str> = text.split('\n').collect();
    if v.last() == Some(&"") {
        v.pop();
    }
    v
}

/// The full line diff of `old` and `new` (every line, unchanged ones included).
pub fn diff<'a>(old: &'a str, new: &'a str) -> Vec<DiffLine<'a>> {
    let (a, b) = (lines(old), lines(new));
    let prefix = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let suffix = a[prefix..]
        .iter()
        .rev()
        .zip(b[prefix..].iter().rev())
        .take_while(|(x, y)| x == y)
        .count();
    let (am, bm) = (&a[prefix..a.len() - suffix], &b[prefix..b.len() - suffix]);
    let middle = myers(am, bm).unwrap_or_else(|| {
        let mut ops = vec![Op::Delete; am.len()];
        ops.extend(std::iter::repeat_n(Op::Insert, bm.len()));
        ops
    });
    let mut out = Vec::with_capacity(a.len() + b.len());
    out.extend(a[..prefix].iter().map(|t| DiffLine {
        op: Op::Equal,
        text: t,
    }));
    let (mut i, mut j) = (0, 0);
    for op in deletions_first(middle) {
        let text = match op {
            Op::Equal => {
                i += 1;
                j += 1;
                am[i - 1]
            }
            Op::Delete => {
                i += 1;
                am[i - 1]
            }
            Op::Insert => {
                j += 1;
                bm[j - 1]
            }
        };
        out.push(DiffLine { op, text });
    }
    out.extend(a[a.len() - suffix..].iter().map(|t| DiffLine {
        op: Op::Equal,
        text: t,
    }));
    out
}

/// Within every maximal run of non-equal operations, all deletions first, then all insertions.
fn deletions_first(ops: Vec<Op>) -> Vec<Op> {
    let mut out = Vec::with_capacity(ops.len());
    let (mut del, mut ins) = (0, 0);
    let flush = |out: &mut Vec<Op>, del: &mut usize, ins: &mut usize| {
        out.extend(std::iter::repeat_n(Op::Delete, *del));
        out.extend(std::iter::repeat_n(Op::Insert, *ins));
        (*del, *ins) = (0, 0);
    };
    for op in ops {
        match op {
            Op::Delete => del += 1,
            Op::Insert => ins += 1,
            Op::Equal => {
                flush(&mut out, &mut del, &mut ins);
                out.push(Op::Equal);
            }
        }
    }
    flush(&mut out, &mut del, &mut ins);
    out
}

/// Myers' greedy forward algorithm with a trace for backtracking. `None` when the edit
/// distance exceeds [`MAX_D`].
fn myers(a: &[&str], b: &[&str]) -> Option<Vec<Op>> {
    let (n, m) = (a.len() as isize, b.len() as isize);
    let limit = (a.len() + b.len()).min(MAX_D) as isize;
    let off = limit + 1;
    let at = |k: isize| (k + off) as usize;
    let mut v = vec![0isize; (2 * limit + 3) as usize];
    let mut trace: Vec<Vec<isize>> = Vec::new();
    for d in 0..=limit {
        trace.push(v.clone());
        let mut k = -d;
        while k <= d {
            let down = k == -d || (k != d && v[at(k - 1)] < v[at(k + 1)]);
            let mut x = if down { v[at(k + 1)] } else { v[at(k - 1)] + 1 };
            let mut y = x - k;
            while x < n && y < m && a[x as usize] == b[y as usize] {
                x += 1;
                y += 1;
            }
            v[at(k)] = x;
            if x >= n && y >= m {
                return Some(backtrack(&trace, n, m, at));
            }
            k += 2;
        }
    }
    None
}

fn backtrack(trace: &[Vec<isize>], n: isize, m: isize, at: impl Fn(isize) -> usize) -> Vec<Op> {
    let (mut x, mut y) = (n, m);
    let mut ops = Vec::new();
    for (d, v) in trace.iter().enumerate().rev() {
        let d = d as isize;
        let k = x - y;
        if d == 0 {
            break;
        }
        let down = k == -d || (k != d && v[at(k - 1)] < v[at(k + 1)]);
        let prev_k = if down { k + 1 } else { k - 1 };
        let prev_x = v[at(prev_k)];
        let prev_y = prev_x - prev_k;
        while x > prev_x && y > prev_y {
            ops.push(Op::Equal);
            x -= 1;
            y -= 1;
        }
        if down {
            ops.push(Op::Insert);
            y -= 1;
        } else {
            ops.push(Op::Delete);
            x -= 1;
        }
    }
    while x > 0 && y > 0 {
        ops.push(Op::Equal);
        x -= 1;
        y -= 1;
    }
    ops.reverse();
    ops
}

/// The hunks of the diff of `old` and `new` with `context` unchanged lines around each change;
/// hunks whose context would touch or overlap are merged. Empty when the texts are equal.
pub fn hunks<'a>(old: &'a str, new: &'a str, context: usize) -> Vec<Hunk<'a>> {
    let all = diff(old, new);
    let changes: Vec<usize> = (0..all.len()).filter(|&i| all[i].op != Op::Equal).collect();
    let mut spans: Vec<(usize, usize)> = Vec::new();
    for &c in &changes {
        let (s, e) = (c.saturating_sub(context), (c + context + 1).min(all.len()));
        match spans.last_mut() {
            Some(last) if s <= last.1 => last.1 = e,
            _ => spans.push((s, e)),
        }
    }
    // Line numbers before each position of `all`.
    let (mut old_no, mut new_no) = (Vec::with_capacity(all.len()), Vec::with_capacity(all.len()));
    let (mut i, mut j) = (0, 0);
    for l in &all {
        old_no.push(i);
        new_no.push(j);
        match l.op {
            Op::Equal => {
                i += 1;
                j += 1;
            }
            Op::Delete => i += 1,
            Op::Insert => j += 1,
        }
    }
    spans
        .into_iter()
        .map(|(s, e)| {
            let lines = all[s..e].to_vec();
            let old_len = lines.iter().filter(|l| l.op != Op::Insert).count();
            let new_len = lines.iter().filter(|l| l.op != Op::Delete).count();
            let start = |before: usize, len: usize| if len == 0 { before } else { before + 1 };
            Hunk {
                old_start: start(old_no[s], old_len),
                old_len,
                new_start: start(new_no[s], new_len),
                new_len,
                lines,
            }
        })
        .collect()
}

/// The diff as unified-diff lines without file headers: `@@ -a,b +c,d @@`, then ` ` (unchanged),
/// `-` (removed) or `+` (added) and the line. Lines are returned unescaped.
pub fn unified(old: &str, new: &str) -> Vec<String> {
    let mut out = Vec::new();
    for h in hunks(old, new, CONTEXT) {
        out.push(format!(
            "@@ -{},{} +{},{} @@",
            h.old_start, h.old_len, h.new_start, h.new_len
        ));
        for l in h.lines {
            let p = match l.op {
                Op::Equal => ' ',
                Op::Delete => '-',
                Op::Insert => '+',
            };
            out.push(format!("{p}{}", l.text));
        }
    }
    out
}
