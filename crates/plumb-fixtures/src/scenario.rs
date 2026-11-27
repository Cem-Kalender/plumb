//! The benchmark scenario of 002 (T095–T097; SC-016, research R13): the generated corpus with
//! its `plumb.lock` and `plumb.snapshot` committed, one regulation section edited (the one with
//! the most hard dependents in the regulation file whose sections have the most, as in 001's
//! T088), and one direct dependent of the edit acknowledged so that its own dependents are
//! reported as passed-on pairs. Text only, so the core benchmarks build a `Corpus` from it and
//! the CLI/MCP benchmark writes it to disk.

use std::collections::BTreeMap;

use plumb_core::Corpus;
use plumb_core::lockfile::read_lock;
use plumb_core::model::{Address, RelPath};
use plumb_core::schema::parse_schema;

use crate::generate::generate;

/// The scenario's files and the edited file.
#[derive(Clone, Debug)]
pub struct Scenario {
    /// Corpus-relative path → content, with the edit applied.
    pub files: BTreeMap<String, String>,
    pub schema: String,
    /// The committed lock and snapshot (of the unedited corpus).
    pub lock: String,
    pub snapshot: String,
    /// `plumb.acks`: one acknowledgement of a direct dependent of the edit.
    pub acks: String,
    /// The edited file, corpus-relative.
    pub edited: String,
}

impl Scenario {
    /// The in-memory corpus with lock, snapshot and acknowledgements committed.
    pub fn corpus(&self) -> Corpus {
        let mut c = Corpus::new(parse_schema(&self.schema).expect("example schema"));
        for (p, t) in &self.files {
            c.insert_file(RelPath::new(p).expect("generated path"), t);
        }
        c.lock = Some(read_lock(&self.lock).0);
        c.lock_text = Some(self.lock.clone());
        c.snapshot = Some(self.snapshot.clone());
        c.set_acks(&self.acks);
        c
    }

    /// Every file of the corpus root as written to disk: the knowledge files, `plumb.toml`,
    /// `plumb.lock`, `plumb.snapshot` and `plumb.acks`.
    pub fn disk_files(&self) -> BTreeMap<String, String> {
        let mut all = self.files.clone();
        all.insert("plumb.toml".into(), self.schema.clone());
        all.insert("plumb.lock".into(), self.lock.clone());
        all.insert("plumb.snapshot".into(), self.snapshot.clone());
        all.insert("plumb.acks".into(), self.acks.clone());
        all
    }
}

/// The scenario on the generated corpus of `seed` with `n_files` files.
pub fn scenario(seed: u64, n_files: usize) -> Scenario {
    let g = generate(seed, n_files);
    let schema = parse_schema(&g.schema).expect("example schema");
    let mut base = Corpus::new(schema);
    for (p, t) in &g.files {
        base.insert_file(RelPath::new(p).expect("generated path"), t);
    }
    let parsed = base.parse();
    let dependents = |id, anchor| {
        parsed
            .graph
            .propagation_dependents(&Address::section(id, anchor))
            .len()
    };
    let file = parsed
        .documents
        .iter()
        .filter(|d| {
            d.id.as_ref()
                .is_some_and(|i| i.as_str().starts_with("reg-"))
        })
        .max_by_key(|d| {
            let id = d.id.as_ref().expect("filtered");
            let n: usize = d.sections.iter().map(|s| dependents(id, &s.anchor)).sum();
            (n, std::cmp::Reverse(d.path.clone()))
        })
        .expect("a regulation");
    let id = file.id.as_ref().expect("filtered");
    let section = file
        .sections
        .iter()
        .max_by_key(|s| dependents(id, &s.anchor))
        .expect("a section");
    let path = file.path.to_string();
    let at = section.range.end;
    let mut files = g.files.clone();
    let text = &g.files[&path];
    files.insert(
        path.clone(),
        format!(
            "{}\nEdited for the benchmark.\n\n{}",
            &text[..at],
            &text[at..]
        ),
    );
    let mut s = Scenario {
        files,
        schema: g.schema.clone(),
        lock: g.lock.clone(),
        snapshot: g.snapshot.clone(),
        acks: "{\"plumb_acks\":1}\n".into(),
        edited: path,
    };
    // Acknowledge the first direct pair whose dependent has hard dependents of its own: they
    // become passed-on pairs.
    let c = s.corpus();
    let after = c.parse();
    let entry = plumb_core::stale::stale(&c)
        .result
        .entries
        .into_iter()
        .find(|e| {
            e.passed_on.is_none() && !after.graph.propagation_dependents(&e.dependent).is_empty()
        })
        .expect("a direct pair whose dependent has dependents");
    s.acks.push_str(&format!(
        "{{\"dependent\":\"{}\",\"dependency\":\"{}\",\"fp\":\"{}\",\"reason\":\"Unaffected by the benchmark edit.\"}}\n",
        entry.dependent.as_str(),
        entry.dependency.as_str(),
        entry.current_fp
    ));
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The scenario has what the benchmarks measure: an acknowledged pair, passed-on pairs,
    /// unresolved pairs with old texts from the snapshot, and no input errors.
    #[test]
    fn scenario_has_passed_on_pairs_and_texts() {
        let s = scenario(1, 200);
        let c = s.corpus();
        assert!(c.input_errors.is_empty(), "{:?}", c.input_errors);
        let entries = plumb_core::stale::stale(&c).result.entries;
        assert!(entries.iter().any(|e| e.passed_on.is_some()));
        assert!(entries.iter().any(|e| {
            e.passed_on.is_none()
                && matches!(e.change.old, plumb_core::output::OldText::Text { .. })
        }));
    }
}
