//! Mutation catalog (T033, research R13): deliberately broken variants of a generated corpus,
//! with a manifest of every injected error and its exact expected finding.
//!
//! One mutation per validation rule code, `term.duplicate` included, except:
//! - `file.encoding`: it only arises when reading files from disk (CLI tests cover it);
//! - `constraint.max`: the example schema declares no `max` constraint (hand-written fixtures
//!   cover it);
//! - `acks.*`: they concern `plumb.acks`, not corpus files (the acks-union-merge fixtures
//!   cover them).
//!
//! Every mutation edits a file no other mutation touches, and targets are chosen so no
//! finding cascades into another: procedures have no incoming references, so they host the
//! frontmatter, ID, type, field, marker and anchor mutations; the cycle and forbid mutations are
//! checked against a reachability model so they cannot combine into an unintended cycle.

use std::collections::{BTreeMap, BTreeSet};

use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;
use serde::{Deserialize, Serialize};

use crate::generate::{GenDoc, Generated, Kind, generate};

/// One expected finding (the fields `plumb validate --format json` reports).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Expected {
    pub rule: String,
    pub path: String,
    pub line: u32,
    pub value: String,
    pub suggestion: Option<String>,
}

/// A broken corpus and its manifest (sorted by path, line, rule, value).
#[derive(Clone, Debug)]
pub struct Broken {
    pub generated: Generated,
    pub manifest: Vec<Expected>,
}

/// Generate the clean corpus for `seed`/`n_files` and apply the full mutation catalog.
pub fn broken(seed: u64, n_files: usize) -> Broken {
    let generated = generate(seed, n_files);
    mutate(generated, seed)
}

struct Ctx {
    files: BTreeMap<String, Vec<String>>,
    removed: BTreeSet<String>,
    used: BTreeSet<String>,
    out: Vec<Expected>,
    rng: ChaCha8Rng,
}

impl Ctx {
    fn below(&mut self, n: usize) -> usize {
        (self.rng.next_u64() % n as u64) as usize
    }

    fn lines(&mut self, path: &str) -> &mut Vec<String> {
        self.files.get_mut(path).expect("file exists")
    }

    /// 1-based line number of the first line equal to `text` (after trimming), at or after
    /// `from` (1-based).
    fn find(&mut self, path: &str, from: usize, text: &str) -> usize {
        let lines = self.lines(path);
        from + lines[from - 1..]
            .iter()
            .position(|l| l.trim() == text)
            .unwrap_or_else(|| panic!("`{text}` not found in {path}"))
    }

    fn set(&mut self, path: &str, line: usize, text: &str) {
        self.lines(path)[line - 1] = text.to_string();
    }

    fn insert(&mut self, path: &str, line: usize, text: &str) {
        self.lines(path).insert(line - 1, text.to_string());
    }

    fn remove(&mut self, path: &str, line: usize) {
        self.lines(path).remove(line - 1);
    }

    fn expect(&mut self, rule: &str, path: &str, line: usize, value: &str, sug: Option<&str>) {
        self.out.push(Expected {
            rule: rule.to_string(),
            path: path.to_string(),
            line: line as u32,
            value: value.to_string(),
            suggestion: sug.map(str::to_string),
        });
    }

    /// Pick an unused document from `candidates` (deterministically) and mark it used.
    fn take<'a>(&mut self, candidates: &[&'a GenDoc]) -> &'a GenDoc {
        let free: Vec<&GenDoc> = candidates
            .iter()
            .copied()
            .filter(|d| !self.used.contains(&d.id))
            .collect();
        assert!(!free.is_empty(), "no unused candidate left for a mutation");
        let d = free[self.below(free.len())];
        self.used.insert(d.id.clone());
        d
    }
}

/// Dependency edges of the generated model: hard references and file → section containment.
fn model_edges(docs: &[GenDoc]) -> BTreeMap<String, BTreeSet<String>> {
    let mut edges: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for d in docs {
        for s in &d.sections {
            edges
                .entry(d.id.clone())
                .or_default()
                .insert(format!("{}#{s}", d.id));
        }
        for r in d.refs.iter().filter(|r| r.ref_type == "requires") {
            let from = match &r.source_anchor {
                Some(a) => format!("{}#{a}", d.id),
                None => d.id.clone(),
            };
            edges.entry(from).or_default().insert(r.target.clone());
        }
    }
    edges
}

fn reaches(edges: &BTreeMap<String, BTreeSet<String>>, from: &str, to_doc: &str) -> bool {
    let mut seen = BTreeSet::from([from.to_string()]);
    let mut stack = vec![from.to_string()];
    while let Some(n) = stack.pop() {
        if n == to_doc || n.starts_with(&format!("{to_doc}#")) {
            return true;
        }
        for m in edges.get(&n).into_iter().flatten() {
            if seen.insert(m.clone()) {
                stack.push(m.clone());
            }
        }
    }
    false
}

/// The 1-based line of a reference in a rendered document: frontmatter list item or marker.
fn ref_line(lines: &[String], d: &GenDoc, r: &crate::generate::GenRef) -> usize {
    match &r.source_anchor {
        None => {
            // `  <type>:` then `    - <target>` items.
            let header = lines
                .iter()
                .position(|l| l == &format!("  {}:", r.ref_type))
                .expect("refs type header");
            header
                + 1
                + lines[header + 1..]
                    .iter()
                    .position(|l| l == &format!("    - {}", r.target))
                    .expect("refs item")
                + 1
        }
        Some(anchor) => {
            let a = lines
                .iter()
                .position(|l| l == &format!("<!-- plumb:anchor {anchor} -->"))
                .unwrap_or_else(|| panic!("anchor {anchor} in {}", d.id));
            a + 1
                + lines[a + 1..]
                    .iter()
                    .position(|l| l == &format!("<!-- plumb:{} {} -->", r.ref_type, r.target))
                    .expect("marker line")
                + 1
        }
    }
}

/// Apply the catalog to a clean corpus.
pub fn mutate(generated: Generated, seed: u64) -> Broken {
    let mut ctx = Ctx {
        files: generated
            .files
            .iter()
            .map(|(p, c)| (p.clone(), c.lines().map(str::to_string).collect()))
            .collect(),
        removed: BTreeSet::new(),
        used: BTreeSet::new(),
        out: Vec::new(),
        rng: ChaCha8Rng::seed_from_u64(seed ^ 0x6d75_7461_7465),
    };
    let docs = &generated.docs;
    let by_id: BTreeMap<&str, &GenDoc> = docs.iter().map(|d| (d.id.as_str(), d)).collect();
    let of_kind = |k: Kind| -> Vec<&GenDoc> { docs.iter().filter(|d| d.kind == k).collect() };
    let mut edges = model_edges(docs);

    // --- cycle: reg R2 article A gets `requires X` where rule X has a section requiring R2#A.
    {
        let rules = of_kind(Kind::Rule);
        let x = ctx.take(&rules);
        let target = x
            .refs
            .iter()
            .find(|r| r.ref_type == "requires")
            .map(|r| r.target.clone())
            .expect("rules require a regulation article");
        let (reg_id, article) = target.split_once('#').expect("article address");
        let reg = by_id[reg_id];
        assert!(ctx.used.insert(reg.id.clone()), "regulation already used");
        // Every referrer of R2#A among X's sections joins the component.
        let mut back: Vec<&str> = x
            .refs
            .iter()
            .filter(|r| r.ref_type == "requires" && r.target == target)
            .filter_map(|r| r.source_anchor.as_deref())
            .collect();
        back.sort_unstable();
        let path = reg.path.clone();
        let anchor_line = ctx.find(&path, 1, &format!("<!-- plumb:anchor {article} -->"));
        ctx.insert(
            &path,
            anchor_line + 1,
            &format!("<!-- plumb:requires {} -->", x.id),
        );
        let example = format!(
            "{target} -> {} =contains=> {}#{} -> {target}",
            x.id, x.id, back[0]
        );
        ctx.expect("cycle", &path, anchor_line - 1, &example, None);
        edges
            .entry(target.clone())
            .or_default()
            .insert(x.id.clone());
    }

    // --- ref.deleted-target: delete a definition referenced by unused documents.
    {
        let defs = of_kind(Kind::Definition);
        let mut referrers: BTreeMap<&str, Vec<&GenDoc>> = BTreeMap::new();
        for d in docs {
            for r in &d.refs {
                if r.ref_type == "uses-term" {
                    referrers.entry(r.target.as_str()).or_default().push(d);
                }
            }
        }
        let candidates: Vec<&GenDoc> = defs
            .iter()
            .copied()
            .filter(|d| {
                referrers.get(d.id.as_str()).is_some_and(|v| {
                    (1..=3).contains(&v.len()) && v.iter().all(|x| !ctx.used.contains(&x.id))
                })
            })
            .collect();
        let def = ctx.take(&candidates);
        ctx.removed.insert(def.path.clone());
        for d in &referrers[def.id.as_str()] {
            ctx.used.insert(d.id.clone());
            for r in d.refs.iter().filter(|r| r.target == def.id) {
                let line = ref_line(&ctx.files[&d.path], d, r);
                ctx.expect("ref.deleted-target", &d.path, line, &def.id, None);
            }
        }
    }

    // --- constraint.forbid: regulation R requires procedure P, P must not reach R.
    {
        let regs = of_kind(Kind::Regulation);
        let procs = of_kind(Kind::Procedure);
        let r = ctx.take(&regs);
        let ok: Vec<&GenDoc> = procs
            .iter()
            .copied()
            .filter(|p| !reaches(&edges, &p.id, &r.id))
            .collect();
        let p = ctx.take(&ok);
        let path = r.path.clone();
        let a = ctx.find(
            &path,
            1,
            &format!("<!-- plumb:anchor {} -->", r.sections[0]),
        );
        ctx.insert(&path, a + 1, &format!("<!-- plumb:requires {} -->", p.id));
        ctx.expect("constraint.forbid", &path, a + 1, &p.id, None);
    }

    // --- ref.ambiguous-target: a new file declares the ID of a referenced rule R. Both files
    // get id.duplicate; every reference to R (any anchor) is ambiguous. Referrers must keep
    // another `requires` to a different rule, so no constraint.min follows; the old ID never
    // disappears, so nothing becomes unknown.
    {
        let rules = of_kind(Kind::Rule);
        let targets_rule = |r: &crate::generate::GenRef, rule: &GenDoc| {
            r.target.split('#').next() == Some(rule.id.as_str())
        };
        let referrers_of = |rule: &GenDoc| -> Vec<&GenDoc> {
            docs.iter()
                .filter(|d| d.refs.iter().any(|r| targets_rule(r, rule)))
                .collect()
        };
        let candidates: Vec<&GenDoc> = rules
            .iter()
            .copied()
            .filter(|rule| {
                let refs = referrers_of(rule);
                !refs.is_empty()
                    && refs.iter().all(|p| {
                        !ctx.used.contains(&p.id)
                            && p.refs
                                .iter()
                                .any(|x| x.ref_type == "requires" && !targets_rule(x, rule))
                    })
            })
            .collect();
        let rule = ctx.take(&candidates);
        let path = "rules/zz-duplicate-id.md".to_string();
        assert!(!ctx.files.contains_key(&path));
        ctx.files.insert(
            path.clone(),
            vec![
                "---".into(),
                format!("id: {}", rule.id),
                "type: rule".into(),
                "title: Duplicate".into(),
                "---".into(),
                "# Duplicate".into(),
            ],
        );
        ctx.expect("id.duplicate", &rule.path, 2, &rule.id, None);
        ctx.expect("id.duplicate", &path, 2, &rule.id, None);
        for p in referrers_of(rule) {
            ctx.used.insert(p.id.clone());
            for r in p.refs.iter().filter(|r| targets_rule(r, rule)) {
                let line = ref_line(&ctx.files[&p.path], p, r);
                ctx.expect("ref.ambiguous-target", &p.path, line, &r.target, None);
            }
        }
    }

    let procs = of_kind(Kind::Procedure);

    // --- frontmatter and field mutations on procedures (title is line 4).
    {
        let d = ctx.take(&procs);
        ctx.set(&d.path, 4, "title: a: b");
        ctx.expect("frontmatter.malformed", &d.path, 4, "title: a: b", None);
    }
    {
        let d = ctx.take(&procs);
        let t = format!("title: &t {}", d.title);
        ctx.set(&d.path, 4, &t);
        ctx.expect("frontmatter.unsupported", &d.path, 4, "anchor", None);
    }
    {
        let d = ctx.take(&procs);
        ctx.insert(&d.path, 5, "title: Again");
        ctx.expect("frontmatter.duplicate-key", &d.path, 5, "title", None);
    }
    {
        let d = ctx.take(&procs);
        ctx.remove(&d.path, 4);
        ctx.expect("field.missing", &d.path, 1, "title", None);
    }
    {
        let d = ctx.take(&procs);
        ctx.insert(&d.path, 5, "tittle: typo");
        // The document already has `title`, so suggesting it would be a duplicate key: no hint.
        ctx.expect("field.unknown", &d.path, 5, "tittle", None);
    }
    {
        let d = ctx.take(&procs);
        ctx.set(&d.path, 4, "title: [a, b]");
        ctx.expect("field.invalid", &d.path, 4, "a list", None);
    }
    // --- ID and type mutations.
    {
        let d = ctx.take(&procs);
        ctx.remove(&d.path, 2);
        ctx.expect("id.missing", &d.path, 1, "", None);
    }
    {
        let d = ctx.take(&procs);
        let bad = d.id.replacen('-', "_", 1);
        ctx.set(&d.path, 2, &format!("id: {bad}"));
        ctx.expect("id.format", &d.path, 2, &bad, Some(&d.id));
    }
    {
        let a = ctx.take(&procs);
        let b = ctx.take(&procs);
        ctx.set(&b.path, 2, &format!("id: {}", a.id));
        ctx.expect("id.duplicate", &a.path, 2, &a.id, None);
        ctx.expect("id.duplicate", &b.path, 2, &a.id, None);
    }
    {
        let d = ctx.take(&procs);
        ctx.remove(&d.path, 3);
        ctx.expect("type.missing", &d.path, 1, "", None);
    }
    {
        let d = ctx.take(&procs);
        ctx.set(&d.path, 3, "type: procedur");
        ctx.expect("type.unknown", &d.path, 3, "procedur", Some("procedure"));
    }

    // --- reference mutations (procedures keep at least one resolvable `requires`).
    {
        let with_term: Vec<&GenDoc> = docs
            .iter()
            .filter(|d| {
                d.kind != Kind::Definition && d.refs.iter().any(|r| r.ref_type == "uses-term")
            })
            .collect();
        let d = ctx.take(&with_term);
        let r = d
            .refs
            .iter()
            .find(|r| r.ref_type == "uses-term")
            .expect("uses-term");
        let line = ref_line(&ctx.files[&d.path], d, r);
        let typo = r.target.replacen("def-", "def-x", 1);
        let new = ctx.files[&d.path][line - 1].replace(&r.target, &typo);
        ctx.set(&d.path, line, &new);
        ctx.expect("ref.unknown-target", &d.path, line, &typo, Some(&r.target));
    }
    let first_requires_marker = |d: &GenDoc| {
        d.refs
            .iter()
            .find(|r| r.ref_type == "requires" && r.source_anchor.is_some())
            .cloned()
            .expect("procedures have requires markers")
    };
    {
        let d = ctx.take(&procs);
        let r = first_requires_marker(d);
        let line = ref_line(&ctx.files[&d.path], d, &r);
        let doc = r.target.split('#').next().unwrap_or_default();
        let bad = format!("{doc}#missing-anchor");
        ctx.set(&d.path, line, &format!("<!-- plumb:requires {bad} -->"));
        ctx.expect("ref.unknown-anchor", &d.path, line, &bad, None);
    }
    {
        let d = ctx.take(&procs);
        let r = first_requires_marker(d);
        let line = ref_line(&ctx.files[&d.path], d, &r);
        ctx.set(
            &d.path,
            line,
            &format!("<!-- plumb:requries {} -->", r.target),
        );
        ctx.expect(
            "ref.unknown-type",
            &d.path,
            line,
            "requries",
            Some("requires"),
        );
    }
    {
        let d = ctx.take(&procs);
        let r = first_requires_marker(d);
        let line = ref_line(&ctx.files[&d.path], d, &r);
        let bad = r.target.to_uppercase();
        ctx.set(&d.path, line, &format!("<!-- plumb:requires {bad} -->"));
        ctx.expect("ref.malformed", &d.path, line, &bad, None);
    }
    {
        let d = ctx.take(&procs);
        let a = ctx.find(
            &d.path,
            1,
            &format!("<!-- plumb:anchor {} -->", d.sections[0]),
        );
        let target = format!("{}#{}", d.id, d.sections[0]);
        ctx.insert(&d.path, a + 1, &format!("<!-- plumb:requires {target} -->"));
        ctx.expect("ref.self", &d.path, a + 1, &target, None);
    }

    // --- marker and anchor mutations.
    {
        let d = ctx.take(&procs);
        let a = ctx.find(
            &d.path,
            1,
            &format!("<!-- plumb:anchor {} -->", d.sections[0]),
        );
        ctx.insert(&d.path, a + 1, "<!-- plumb:requires -->");
        ctx.expect(
            "marker.malformed",
            &d.path,
            a + 1,
            "<!-- plumb:requires -->",
            None,
        );
    }
    {
        let d = ctx.take(&procs);
        // The intro paragraph follows `# title` and a blank line; a marker right after it is
        // an HTML block interrupting nothing: it is outside every marker block.
        let h1 = ctx.find(&d.path, 1, &format!("# {}", d.title));
        let m = "<!-- plumb:see-also def-unused -->";
        ctx.insert(&d.path, h1 + 3, m);
        ctx.expect("marker.misplaced", &d.path, h1 + 3, m, None);
    }
    {
        let d = ctx.take(&procs);
        let h1 = ctx.find(&d.path, 1, &format!("# {}", d.title));
        let m = "<!-- plumb:anchor top -->";
        ctx.insert(&d.path, h1 + 1, m);
        ctx.expect("marker.level1", &d.path, h1 + 1, m, None);
    }
    {
        let multi: Vec<&GenDoc> = procs
            .iter()
            .copied()
            .filter(|d| d.sections.len() >= 2)
            .collect();
        let d = ctx.take(&multi);
        let old = &d.sections[1];
        let bad = {
            let mut s = old.replacen('-', "_", 1);
            s.replace_range(0..1, &s[0..1].to_uppercase());
            s
        };
        let a = ctx.find(&d.path, 1, &format!("<!-- plumb:anchor {old} -->"));
        ctx.set(&d.path, a, &format!("<!-- plumb:anchor {bad} -->"));
        ctx.expect("anchor.format", &d.path, a, &bad, Some(old));
    }
    {
        let d = ctx.take(&procs);
        let a = ctx.find(
            &d.path,
            1,
            &format!("<!-- plumb:anchor {} -->", d.sections[0]),
        );
        ctx.insert(&d.path, a + 1, "<!-- plumb:anchor extra -->");
        ctx.expect("anchor.multiple", &d.path, a + 1, "extra", None);
    }
    {
        let d = ctx.take(&procs);
        // The ignored reference targets an existing definition: references under a heading
        // without an anchor are still checked, and this one must not add a finding.
        let def = docs
            .iter()
            .find(|x| x.kind == Kind::Definition && !ctx.removed.contains(&x.path))
            .expect("a definition remains")
            .id
            .clone();
        let lines = ctx.lines(&d.path);
        lines.push(String::new());
        lines.push("## Note".to_string());
        lines.push(format!("<!-- plumb:see-also {def} -->"));
        let heading = lines.len() - 1;
        ctx.expect("anchor.required", &d.path, heading, "Note", None);
    }
    {
        let multi: Vec<&GenDoc> = procs
            .iter()
            .copied()
            // At least three steps: the two duplicated anchors become ambiguous (no edges), so a
            // third step must keep the procedure's `requires` (no constraint.min cascade).
            .filter(|d| d.sections.len() >= 3)
            .collect();
        let d = ctx.take(&multi);
        let first = ctx.find(
            &d.path,
            1,
            &format!("<!-- plumb:anchor {} -->", d.sections[0]),
        );
        let second = ctx.find(
            &d.path,
            1,
            &format!("<!-- plumb:anchor {} -->", d.sections[1]),
        );
        let dup = format!("<!-- plumb:anchor {} -->", d.sections[0]);
        ctx.set(&d.path, second, &dup);
        ctx.expect("anchor.duplicate", &d.path, first, &d.sections[0], None);
        ctx.expect("anchor.duplicate", &d.path, second, &d.sections[0], None);
    }

    // --- constraint.min: a procedure whose `requires` all become `see-also`.
    {
        let d = ctx.take(&procs);
        for l in ctx.lines(&d.path).iter_mut() {
            if l.starts_with("<!-- plumb:requires ") {
                *l = l.replacen("plumb:requires", "plumb:see-also", 1);
            } else if l == "  requires:" {
                *l = "  see-also:".to_string();
            }
        }
        ctx.expect("constraint.min", &d.path, 1, "0", None);
    }

    // --- frontmatter.missing: a new file without frontmatter.
    {
        let path = "procedures/zz-notes.md".to_string();
        assert!(!ctx.files.contains_key(&path));
        ctx.files.insert(
            path.clone(),
            vec!["# Notes".into(), String::new(), "Loose notes.".into()],
        );
        ctx.expect("frontmatter.missing", &path, 1, "", None);
    }

    // --- term.duplicate (US7, FR-036): definition B also declares A's term, upper-cased with
    // doubled spaces (the same term after case-fold + whitespace collapse). One finding at the
    // first declaration in (path, line) order, value as written there; no hint. Last in the
    // catalog, so the earlier mutations' choices do not change.
    {
        let defs: Vec<&GenDoc> = of_kind(Kind::Definition)
            .into_iter()
            .filter(|d| !ctx.removed.contains(&d.path) && !d.terms.is_empty())
            .collect();
        let a = ctx.take(&defs);
        let b = ctx.take(&defs);
        let term = a.terms[0].clone();
        let variant = term.to_uppercase().replace(' ', "  ");
        let a_line = ctx.find(&a.path, 1, "defines:") + 1;
        let b_line = ctx.find(&b.path, 1, "defines:") + 2; // after B's own term
        ctx.insert(&b.path, b_line, &format!("  - {variant}"));
        if (a.path.as_str(), a_line) < (b.path.as_str(), b_line) {
            ctx.expect("term.duplicate", &a.path, a_line, &term, None);
        } else {
            ctx.expect("term.duplicate", &b.path, b_line, &variant, None);
        }
    }
    let mut generated = generated;
    generated.files = ctx
        .files
        .into_iter()
        .filter(|(p, _)| !ctx.removed.contains(p))
        .map(|(p, lines)| {
            let mut s = lines.join("\n");
            s.push('\n');
            (p, s)
        })
        .collect();
    let mut manifest = ctx.out;
    manifest.sort_by(|a, b| {
        (&a.path, a.line, &a.rule, &a.value).cmp(&(&b.path, b.line, &b.rule, &b.value))
    });
    Broken {
        generated,
        manifest,
    }
}

/// Compare a manifest with the findings of `plumb validate --format json` output, as multisets
/// (a finding reported twice, or expected twice, counts twice). Returns (missing, unexpected).
pub fn compare(manifest: &[Expected], validate_json: &str) -> (Vec<Expected>, Vec<Expected>) {
    let v: serde_json::Value = serde_json::from_str(validate_json).expect("validate JSON");
    let got: Vec<Expected> = v["result"]["findings"]
        .as_array()
        .expect("findings array")
        .iter()
        .map(|f| Expected {
            rule: f["rule"].as_str().unwrap_or_default().to_string(),
            path: f["path"].as_str().unwrap_or_default().to_string(),
            line: f["line"].as_u64().unwrap_or_default() as u32,
            value: f["value"].as_str().unwrap_or_default().to_string(),
            suggestion: f["suggestion"].as_str().map(str::to_string),
        })
        .collect();
    let count = |v: &[Expected]| {
        let mut m: BTreeMap<Expected, usize> = BTreeMap::new();
        for e in v {
            *m.entry(e.clone()).or_default() += 1;
        }
        m
    };
    let (want, have) = (count(manifest), count(&got));
    let excess = |a: &BTreeMap<Expected, usize>, b: &BTreeMap<Expected, usize>| {
        let mut out = Vec::new();
        for (e, n) in a {
            for _ in *b.get(e).unwrap_or(&0)..*n {
                out.push(e.clone());
            }
        }
        out
    };
    (excess(&want, &have), excess(&have, &want))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_is_deterministic_and_covers_codes() {
        let a = broken(1, 1000);
        let b = broken(1, 1000);
        assert_eq!(a.manifest, b.manifest);
        assert_eq!(a.generated.files, b.generated.files);
        let codes: BTreeSet<&str> = a.manifest.iter().map(|e| e.rule.as_str()).collect();
        let want = [
            "anchor.duplicate",
            "anchor.format",
            "anchor.multiple",
            "anchor.required",
            "constraint.forbid",
            "constraint.min",
            "cycle",
            "field.invalid",
            "field.missing",
            "field.unknown",
            "frontmatter.duplicate-key",
            "frontmatter.malformed",
            "frontmatter.missing",
            "frontmatter.unsupported",
            "id.duplicate",
            "id.format",
            "id.missing",
            "marker.level1",
            "marker.malformed",
            "marker.misplaced",
            "ref.ambiguous-target",
            "ref.deleted-target",
            "ref.malformed",
            "ref.self",
            "ref.unknown-anchor",
            "ref.unknown-target",
            "ref.unknown-type",
            "term.duplicate",
            "type.missing",
            "type.unknown",
        ];
        assert_eq!(codes.into_iter().collect::<Vec<_>>(), want);
    }

    #[test]
    fn compare_counts_duplicates() {
        let e = Expected {
            rule: "ref.self".into(),
            path: "a.md".into(),
            line: 3,
            value: "x".into(),
            suggestion: None,
        };
        let json = |n: usize| {
            let one = r#"{"rule":"ref.self","path":"a.md","line":3,"value":"x","suggestion":null}"#;
            format!(
                r#"{{"result":{{"findings":[{}]}}}}"#,
                vec![one; n].join(",")
            )
        };
        assert_eq!(
            compare(std::slice::from_ref(&e), &json(1)),
            (vec![], vec![])
        );
        assert_eq!(
            compare(std::slice::from_ref(&e), &json(2)),
            (vec![], vec![e.clone()])
        );
        assert_eq!(
            compare(&[e.clone(), e.clone()], &json(1)),
            (vec![e], vec![])
        );
    }

    #[test]
    fn malformed_yaml_line_is_the_bad_line() {
        // The chosen construct must be reported by saphyr on the edited line itself; this is
        // checked end to end in plumb-core's validate tests, here only that the edit lands on
        // the title line.
        let b = broken(2, 1000);
        let e = b
            .manifest
            .iter()
            .find(|e| e.rule == "frontmatter.malformed")
            .expect("malformed mutation");
        let lines: Vec<&str> = b.generated.files[&e.path].lines().collect();
        assert_eq!(lines[e.line as usize - 1], "title: a: b");
    }
}
