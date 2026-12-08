//! 010 research R6, R7 (spec FR-032): the exact inverted index and BM25 over segment words.
//!
//! - **Boilerplate**: a segment whose (non-empty) word sequence equals that of a segment of
//!   another document; its words count nowhere (not in document frequencies, not in a query,
//!   never matched).
//! - **Stop word**: a word whose document frequency (the segments containing it, boilerplate
//!   left out) exceeds half the segments; not indexed.
//! - **Score**: the query is the set of distinct non-stop words of the subject range; a
//!   candidate's score is BM25 (k1 = 1.2, b = 0.75, IDF `ln(1 + (N − df + 0.5)/(df + 0.5))`,
//!   N the number of segments, `dl` a segment's word count, `avgdl` the mean over all segments)
//!   summed over the shared words in sorted word order; fewer than two distinct shared words, or
//!   no shared **distinctive** word, is no lexical evidence. Logarithms are [`crate::detln::ln`].
//! - **Distinctive word** (owner 2026-12-08, research R7): document frequency df with
//!   df² ≤ N. One word joins df(df − 1)/2 pairs of segments; for a distinctive word that is
//!   under N/2, so the candidates such words make grow linearly with the corpus. A shared word
//!   that is not distinctive still adds its BM25 term to a candidate that has a distinctive one.

use std::collections::{BTreeMap, BTreeSet};

use rayon::prelude::*;

use crate::detln::ln;
use crate::segments::Segment;

const K1: f64 = 1.2;
const B: f64 = 0.75;

/// The inverted index of one call.
#[derive(Debug)]
pub struct Index {
    /// Number of segments (N).
    pub n: usize,
    /// Indexed word → its id (sorted words, so ids follow word order).
    pub ids: BTreeMap<String, u32>,
    /// Word id → the word.
    pub words: Vec<String>,
    /// Word id → (segment, term frequency), segments ascending.
    pub postings: Vec<Vec<(u32, u32)>>,
    /// Word id → IDF.
    pub idf: Vec<f64>,
    /// Word id → distinctive (df² ≤ N).
    pub distinctive: Vec<bool>,
    /// Segment → the BM25 length factor `k1 · (1 − b + b · dl / avgdl)`.
    pub norm: Vec<f64>,
    /// Segment → boilerplate.
    pub boilerplate: Vec<bool>,
    /// Segment → its distinct indexed word ids, ascending (empty for boilerplate).
    pub seg_words: Vec<Vec<u32>>,
    /// Words that are stop words (document frequency over half the segments), sorted.
    pub stop_words: BTreeSet<String>,
}

impl Index {
    pub fn build(segs: &[Segment]) -> Index {
        let n = segs.len();
        // Boilerplate: the same non-empty word sequence in two documents.
        let mut seq_docs: BTreeMap<&[String], BTreeSet<usize>> = BTreeMap::new();
        for s in segs.iter().filter(|s| !s.words.is_empty()) {
            seq_docs.entry(&s.words).or_default().insert(s.doc);
        }
        let boilerplate: Vec<bool> = segs
            .iter()
            .map(|s| !s.words.is_empty() && seq_docs[s.words.as_slice()].len() > 1)
            .collect();
        // Term frequencies per segment (sorted by word; computed in parallel, each segment on
        // its own) and document frequencies (integer counts: any summation order is exact).
        let tfs: Vec<Vec<(&str, u32)>> = segs
            .par_iter()
            .zip(boilerplate.par_iter())
            .map(|(s, bp)| {
                if *bp {
                    return Vec::new();
                }
                let mut w: Vec<&str> = s.words.iter().map(String::as_str).collect();
                w.sort_unstable();
                let mut tf: Vec<(&str, u32)> = Vec::new();
                for x in w {
                    match tf.last_mut() {
                        Some((y, c)) if *y == x => *c += 1,
                        _ => tf.push((x, 1)),
                    }
                }
                tf
            })
            .collect();
        let mut all: Vec<&str> = tfs.iter().flatten().map(|(w, _)| *w).collect();
        all.par_sort_unstable();
        // Document frequencies: the runs of the sorted words (one entry per segment).
        let mut df: Vec<(&str, u32)> = Vec::new();
        for w in all {
            match df.last_mut() {
                Some((y, c)) if *y == w => *c += 1,
                _ => df.push((w, 1)),
            }
        }
        let stop = |d: u32| 2 * d as usize > n;
        let stop_words: BTreeSet<String> = df
            .iter()
            .filter(|(_, d)| stop(*d))
            .map(|(w, _)| (*w).to_string())
            .collect();
        // Word ids in word order; `id_of[i]` is the id of `df[i]` (none for a stop word).
        let mut words = Vec::new();
        let mut idf = Vec::new();
        let mut distinctive = Vec::new();
        let mut id_of: Vec<Option<u32>> = Vec::with_capacity(df.len());
        for (w, d) in &df {
            if stop(*d) {
                id_of.push(None);
                continue;
            }
            id_of.push(Some(words.len() as u32));
            words.push((*w).to_string());
            distinctive.push(u64::from(*d) * u64::from(*d) <= n as u64);
            let d = f64::from(*d);
            idf.push(ln(1.0 + (n as f64 - d + 0.5) / (d + 0.5)));
        }
        let ids: BTreeMap<String, u32> = words
            .iter()
            .enumerate()
            .map(|(i, w)| (w.clone(), i as u32))
            .collect();
        // Each segment's (id, tf), ascending (its words are sorted), in parallel.
        let seg_tf: Vec<Vec<(u32, u32)>> = tfs
            .par_iter()
            .map(|tf| {
                tf.iter()
                    .filter_map(|(w, f)| {
                        let i = df.binary_search_by(|(x, _)| x.cmp(w)).ok()?;
                        id_of[i].map(|id| (id, *f))
                    })
                    .collect()
            })
            .collect();
        let mut postings: Vec<Vec<(u32, u32)>> = vec![Vec::new(); words.len()];
        let mut seg_words = Vec::with_capacity(n);
        for (si, tf) in seg_tf.into_iter().enumerate() {
            let mut own = Vec::with_capacity(tf.len());
            for (id, f) in tf {
                postings[id as usize].push((si as u32, f));
                own.push(id);
            }
            seg_words.push(own);
        }
        // Lengths summed in segment order (integers, exact).
        let total: usize = segs.iter().map(|s| s.words.len()).sum();
        let avgdl = if n == 0 { 1.0 } else { total as f64 / n as f64 };
        let norm = segs
            .iter()
            .map(|s| {
                let ratio = if avgdl > 0.0 {
                    s.words.len() as f64 / avgdl
                } else {
                    0.0
                };
                K1 * (1.0 - B + B * ratio)
            })
            .collect();
        Index {
            n,
            ids,
            words,
            postings,
            idf,
            distinctive,
            norm,
            boilerplate,
            seg_words,
            stop_words,
        }
    }

    /// The query of the subject segments `subject`: their distinct indexed word ids, ascending
    /// (boilerplate segments contribute nothing).
    pub fn query(&self, subject: impl IntoIterator<Item = usize>) -> Vec<u32> {
        let mut q: BTreeSet<u32> = BTreeSet::new();
        for si in subject {
            q.extend(self.seg_words[si].iter().copied());
        }
        q.into_iter().collect()
    }

    /// One word's BM25 contribution to a segment with term frequency `tf`.
    pub fn contribution(&self, word: u32, seg: u32, tf: u32) -> f64 {
        let tf = f64::from(tf);
        self.idf[word as usize] * tf * (K1 + 1.0) / (tf + self.norm[seg as usize])
    }
}

/// Lexical evidence of the candidates of one query: per segment, its score (summed over the
/// shared words in word order) and the shared words with their contributions; only segments
/// sharing at least two distinct words, one of them distinctive, for which `keep` holds.
pub fn lexical(
    index: &Index,
    query: &[u32],
    keep: impl Fn(u32) -> bool,
) -> BTreeMap<u32, (f64, Vec<(u32, f64)>)> {
    let mut acc: BTreeMap<u32, (f64, Vec<(u32, f64)>)> = BTreeMap::new();
    for &w in query {
        for &(seg, tf) in &index.postings[w as usize] {
            if !keep(seg) {
                continue;
            }
            let c = index.contribution(w, seg, tf);
            let e = acc.entry(seg).or_insert((0.0, Vec::new()));
            e.0 += c;
            e.1.push((w, c));
        }
    }
    acc.retain(|_, (_, shared)| {
        shared.len() >= 2 && shared.iter().any(|(w, _)| index.distinctive[*w as usize])
    });
    acc
}

/// The reasons of a lexical entry: the shared words by contribution (descending, then word),
/// at most 5.
pub fn reasons(index: &Index, shared: &[(u32, f64)]) -> Vec<String> {
    let mut v: Vec<&(u32, f64)> = shared.iter().collect();
    v.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    v.into_iter()
        .take(5)
        .map(|(w, _)| index.words[*w as usize].clone())
        .collect()
}
