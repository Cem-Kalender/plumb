//! `plumb rename-id <old> <new>` (FR-005a, FR-005b): one plan that rewrites the declaration,
//! every reference (frontmatter `refs` and markers, of every document), every mention marker
//! (003 FR-038: inline and marker-block forms), the acknowledgements,
//! the escalations (002 FR-055) and the lock — or nothing.
//!
//! Accepted forms (also the ones validation suggests):
//! - an ID to an ID (`id.format` hints): the `id` line is rewritten; the new ID must be valid
//!   for the document's type and not exist;
//! - a section address to one in the same file (`anchor.format` hints): the anchor marker is
//!   rewritten; the new anchor must be valid and not exist in the file;
//! - an address that no longer exists but is in the lock, to one that exists (a section moved
//!   or an ID changed by hand; `ref.deleted-target` hints): only references, acknowledgements
//!   and the lock are rewritten. A section that still exists is never moved to another file.
//!
//! The lock keeps each fingerprint under the new address (a moved section's node takes the path
//! of its new file). A rewritten file's `src` is updated to its new content only if it matched
//! the lock before (the file was untouched), so a rename alone touches nothing (FR-024).

use std::collections::BTreeMap;

use super::{
    Edit, EditPlan, LineEdits, Refusal, line_starts, line_text, refs_lists, replace_id_value,
    replace_marker_arg, set_line, unknown_address, write_refs_list,
};
use crate::lockfile::{Lock, LockEdge, render_lock};
use crate::model::{Address, DocId};
use crate::parse::{Origin, RawScalar};
use crate::validate::fields::id_problem;
use crate::validate::finding::RuleCode;
use crate::{Corpus, InputError, InputErrorKind};

const FIX_FORMS: &str = "rename an ID to an ID, or a section address to a section address";

pub fn rename_id(corpus: &Corpus, old: &str, new: &str) -> Edit {
    if let Some(e) = Edit::input_errors(corpus) {
        return e;
    }
    let schema = &corpus.schema;
    let parsed = corpus.parse();
    let (g, docs) = (&parsed.graph, &parsed.documents);
    let malformed = |v: &str, why: String| {
        Edit::refused(Refusal::arg(RuleCode::RefMalformed, v, why, FIX_FORMS))
    };
    let Some(old_a) = Address::parse(old) else {
        return malformed(old, format!("`{old}` is not an address `<id>[#<anchor>]`"));
    };
    let Some(new_a) = Address::parse(new) else {
        return malformed(new, format!("`{new}` is not an address `<id>[#<anchor>]`"));
    };
    if old_a.is_file() != new_a.is_file() || old_a.is_entry() != new_a.is_entry() {
        let kinds = if old_a.is_entry() || new_a.is_entry() {
            "ID, section or entry"
        } else {
            "ID or section"
        };
        return malformed(
            new,
            format!("`{old}` and `{new}` are not the same kind of address ({kinds})"),
        );
    }
    if old_a == new_a {
        return Edit::planned(EditPlan::default());
    }
    let decl = |id: &str| {
        docs.iter()
            .find(|d| d.id.as_ref().map(DocId::as_str) == Some(id))
    };
    for a in [&old_a, &new_a] {
        if g.is_ambiguous(a) {
            return Edit::refused(Refusal::arg(
                RuleCode::RefAmbiguousTarget,
                a.as_str(),
                format!("`{a}` is declared more than once, so it cannot be renamed"),
                "make it unique first (see `plumb validate`)",
            ));
        }
    }
    let in_lock = |a: &Address| {
        corpus
            .lock
            .as_ref()
            .is_some_and(|l| l.nodes.contains_key(a))
    };
    let moved = g.node(&old_a).is_none();
    if moved {
        // The old address is gone: only a rename after a hand edit, to an existing address.
        if !in_lock(&old_a) {
            return Edit::refused(unknown_address(&parsed, schema, &old_a, old));
        }
        if let Some(r) = named_by_sections(schema, &old_a, old) {
            return Edit::refused(r);
        }
        if let Some(r) = named_by_binds(schema, &old_a, old) {
            return Edit::refused(r);
        }
        if g.node(&new_a).is_none() {
            let mut r = unknown_address(&parsed, schema, &new_a, new);
            r.message = format!(
                "`{old}` no longer exists and {}; rename-id only rewrites references to an existing address",
                r.message
            );
            return Edit::refused(r);
        }
    } else if old_a.is_file() {
        if let Some(d) = docs
            .iter()
            .find(|d| d.raw_id == RawScalar::Scalar(new.to_string()))
        {
            return Edit::refused(Refusal::at(
                RuleCode::IdDuplicate,
                &d.path,
                d.id_line,
                new,
                format!(
                    "the ID `{new}` already exists in `{}`; nothing was changed",
                    d.path
                ),
                "choose another ID",
            ));
        }
        let d = decl(old_a.doc_id()).expect("a file node has a document");
        // 006 US6: a register named by ID in plumb.toml would lose its entries (and their
        // references) with the new ID; rename-id never edits plumb.toml.
        if let Some(n) = schema
            .numberings
            .values()
            .find(|n| n.entries && n.registers.contains(old_a.doc_id()))
        {
            return Edit::refused(Refusal::arg(
                RuleCode::NumberingUnknownRegister,
                old,
                format!(
                    "`{old}` is a register of [numberings.{}] with entries, named by its ID in plumb.toml; with a new ID its entries would be gone; nothing was changed",
                    n.name
                ),
                "change the ID in the document and in `registers` of plumb.toml by hand, then run plumb rename-id <old> <new> to rewrite the references",
            ));
        }
        if let Some(r) = named_by_sections(schema, &old_a, old) {
            return Edit::refused(r);
        }
        if let Some(r) = named_by_binds(schema, &old_a, old) {
            return Edit::refused(r);
        }
        if let Some(dt) = d.doc_type.as_deref().and_then(|t| schema.doc_types.get(t))
            && let Some(problem) = id_problem(new, dt, schema)
        {
            return Edit::refused(Refusal::arg(
                RuleCode::IdFormat,
                new,
                problem,
                "use an ID in the schema's format for the document's type",
            ));
        }
    } else if let Some(key) = new_a.entry_key() {
        // 006 US6 (FR-054): an entry is renamed in its own register, by rewriting the key in its
        // definition; the new key must be one the entry's numbering defines.
        let d = decl(old_a.doc_id()).expect("an entry node has a document");
        if new_a.doc_id() != old_a.doc_id() {
            let mut r = unknown_address(&parsed, schema, &new_a, new);
            r.message = format!(
                "{}; rename-id does not move an entry: move the row or item `{old}` into `{}` by hand first",
                r.message,
                new_a.doc_id()
            );
            return Edit::refused(r);
        }
        if let Some(e) = d.entries.iter().find(|e| e.key == key) {
            return Edit::refused(Refusal::at(
                RuleCode::NumberingDuplicate,
                &d.path,
                e.line,
                key,
                format!("`{new}` already exists; nothing was changed"),
                "choose another key",
            ));
        }
        if let Some(c) = crate::numbering::containing_address(schema, d, key) {
            return Edit::refused(Refusal::arg(
                RuleCode::NumberingDuplicate,
                key,
                format!("`{key}` is already defined in `{c}`; nothing was changed"),
                "choose another key",
            ));
        }
        let e = d
            .entry(old_a.entry_key().expect("entry"))
            .expect("an entry node has an entry");
        let fits = crate::numbering::compile(schema)
            .into_iter()
            .find(|n| n.numbering.name == e.numbering)
            .is_some_and(|n| n.matcher.match_at(key, 0) == Some(key.len()));
        if !fits {
            return Edit::refused(Refusal::arg(
                RuleCode::RefMalformed,
                key,
                format!(
                    "`{key}` is not a key of the numbering `{}`, so it cannot define the entry",
                    e.numbering
                ),
                "choose a key that matches the numbering's pattern in plumb.toml",
            ));
        }
    } else {
        let anchor = new_a.anchor().expect("section");
        if new_a.doc_id() != old_a.doc_id() {
            if let Some(d) = decl(new_a.doc_id())
                && let Some(s) = d.sections.iter().find(|s| s.anchor.as_str() == anchor)
            {
                return Edit::refused(Refusal::at(
                    RuleCode::AnchorDuplicate,
                    &d.path,
                    s.anchor_line,
                    anchor,
                    format!("`{new}` already exists; nothing was changed"),
                    "choose another address",
                ));
            }
            let mut r = unknown_address(&parsed, schema, &new_a, new);
            r.message = format!(
                "{}; rename-id does not move section text: move the section `{old}` into `{}` by hand first",
                r.message,
                new_a.doc_id()
            );
            return Edit::refused(r);
        }
        if anchor.len() > schema.anchor.max_len {
            return Edit::refused(Refusal::arg(
                RuleCode::AnchorFormat,
                anchor,
                format!(
                    "anchor `{anchor}` is longer than {} characters",
                    schema.anchor.max_len
                ),
                "choose a shorter anchor",
            ));
        }
        let d = decl(old_a.doc_id()).expect("a section node has a document");
        if let Some(s) = d.sections.iter().find(|s| s.anchor.as_str() == anchor) {
            return Edit::refused(Refusal::at(
                RuleCode::AnchorDuplicate,
                &d.path,
                s.anchor_line,
                anchor,
                format!("`{new}` already exists; nothing was changed"),
                "choose another anchor",
            ));
        }
        if let Some(r) = named_by_sections(schema, &old_a, old) {
            return Edit::refused(r);
        }
        if let Some(r) = named_by_binds(schema, &old_a, old) {
            return Edit::refused(r);
        }
    }

    let map_addr = |a: &Address| -> Option<Address> {
        if old_a.is_file() {
            (a.doc_id() == old_a.doc_id()).then(|| match (a.anchor(), a.entry_key()) {
                (Some(x), _) => Address::parse(&format!("{new}#{x}")).expect("valid"),
                // 006 US6: an entry of the renamed document keeps its key.
                (None, Some(k)) => Address::parse(&format!("{new}@{k}")).expect("valid"),
                (None, None) => new_a.clone(),
            })
        } else {
            (*a == old_a).then(|| new_a.clone())
        }
    };
    let map_str = |s: &str| {
        Address::parse(s)
            .and_then(|a| map_addr(&a))
            .map(|a| a.to_string())
    };

    let mut files = Vec::new();
    for d in docs {
        let text = &corpus.files()[&d.path];
        let starts = line_starts(text);
        let mut le = LineEdits::default();
        let declares_old = d.id.as_ref().map(DocId::as_str) == Some(old_a.doc_id());
        // Per line: source start → (source end, replacement), applied right to left.
        let mut marker_lines: BTreeMap<u32, BTreeMap<usize, (usize, String)>> = BTreeMap::new();
        if !moved && declares_old {
            match old_a.anchor() {
                None if old_a.is_entry() => {
                    // 006 US6: the key in the definition (row or item), byte-exact.
                    let e = d
                        .entry(old_a.entry_key().expect("entry"))
                        .expect("the old entry exists");
                    marker_lines.entry(e.line).or_default().insert(
                        e.at,
                        (
                            e.at + e.key.len(),
                            new_a.entry_key().expect("entry").to_string(),
                        ),
                    );
                }
                None => {
                    let l = line_text(text, &starts, d.id_line);
                    let Some(new_line) = replace_id_value(&l, old, new) else {
                        return Edit::refused(cannot_rewrite(
                            RuleCode::IdFormat,
                            &d.path,
                            d.id_line,
                            old,
                        ));
                    };
                    set_line(&mut le, text, &starts, d.id_line, &new_line);
                }
                Some(a) => {
                    let s = d
                        .sections
                        .iter()
                        .find(|s| s.anchor.as_str() == a)
                        .expect("the old section exists");
                    let l = line_text(text, &starts, s.anchor_line);
                    let b = new_a.anchor().expect("section");
                    let Some(new_line) = replace_marker_arg(&l, a, b) else {
                        return Edit::refused(cannot_rewrite(
                            RuleCode::MarkerMalformed,
                            &d.path,
                            s.anchor_line,
                            a,
                        ));
                    };
                    set_line(&mut le, text, &starts, s.anchor_line, &new_line);
                }
            }
        }
        for (t, items) in refs_lists(d) {
            if items.iter().any(|i| map_str(i).is_some()) {
                let renamed = items
                    .iter()
                    .map(|i| map_str(i).unwrap_or_else(|| i.clone()))
                    .collect();
                if let Err(r) = write_refs_list(d, text, &t, renamed, &mut le) {
                    return Edit::refused(*r);
                }
            }
        }
        // Reference markers and (003 FR-038, research R14) mention markers, inline and in
        // marker blocks, rewritten per line: several comments may share a line (006 US6: inline
        // reference markers in an entry's row, next to inline mention markers).
        let markers = d
            .references()
            .filter(|r| r.origin == Origin::Marker)
            .map(|r| (&r.target, r.loc.line))
            .chain(
                d.unsourced_refs
                    .iter()
                    .filter(|r| r.origin == Origin::Marker)
                    .map(|r| (&r.target, r.loc.line)),
            );
        for (target, line) in markers {
            if let Some(n) = map_str(target) {
                let (start, _) = super::lines_range(&starts, line, line);
                let l = line_text(text, &starts, line);
                let found = comments(&l)
                    .into_iter()
                    .filter(|r| {
                        super::marker_arg_span(&l[r.clone()])
                            .is_some_and(|(a, b)| l[r.start + a..r.start + b] == **target)
                    })
                    .collect::<Vec<_>>();
                if found.is_empty() {
                    return Edit::refused(cannot_rewrite(
                        RuleCode::MarkerMalformed,
                        &d.path,
                        line,
                        target,
                    ));
                }
                for r in found {
                    let comment = &l[r.clone()];
                    let new_comment =
                        replace_marker_arg(comment, target, &n).expect("argument found");
                    marker_lines
                        .entry(line)
                        .or_default()
                        .insert(start + r.start, (start + r.end, new_comment));
                }
            }
        }
        let mentions = d
            .text_blocks
            .iter()
            .flat_map(|b| b.inline_markers.iter())
            .chain(d.mention_markers.iter());
        for m in mentions {
            let Some(n) = map_str(&m.target) else {
                continue;
            };
            let comment = &text[m.range.clone()];
            let Some(new_comment) = replace_marker_arg(comment, &m.target, &n) else {
                return Edit::refused(cannot_rewrite(
                    RuleCode::MarkerMalformed,
                    &d.path,
                    m.line,
                    &m.target,
                ));
            };
            marker_lines
                .entry(m.line)
                .or_default()
                .insert(m.range.start, (m.range.end, new_comment));
        }
        for (line, markers) in marker_lines {
            let (start, _) = super::lines_range(&starts, line, line);
            let mut l = line_text(text, &starts, line);
            for (s0, (e0, new_comment)) in markers.into_iter().rev() {
                l.replace_range(s0 - start..e0 - start, &new_comment);
            }
            set_line(&mut le, text, &starts, line, &l);
        }
        if let Some(fe) = le.into_file_edit(&d.path, text) {
            files.push(fe);
        }
    }
    // 012 FR-042: a rename that would rewrite a generated file is refused, listing every such
    // file; the generator's source is changed and the file regenerated first.
    files.sort_by(|a, b| a.path.cmp(&b.path));
    if let Some(r) = super::generated_refusal(
        corpus,
        &files,
        "change the source the file is generated from and regenerate it first, then rename",
        true,
    ) {
        return Edit::refused(r);
    }

    // 006 US6: renaming an entry rewrites its key, which is content of the entry, its sections
    // and its file. Each of those nodes that matched the lock before keeps matching it: the lock
    // and snapshot take its fingerprint after the rename, so a rename alone touches nothing.
    let refreshed: BTreeMap<Address, (String, String)> = if old_a.is_entry() && !moved {
        let after = EditPlan {
            files: files.clone(),
            ..EditPlan::default()
        }
        .apply(corpus);
        let after_parsed = after.parse();
        let now = crate::stale::current_fingerprints(&parsed);
        let then = crate::stale::current_fingerprints(&after_parsed);
        let d = decl(old_a.doc_id()).expect("an entry node has a document");
        std::iter::once(old_a.clone())
            .chain(d.containers(&old_a))
            .filter_map(|a| {
                let before = now.get(&a)?;
                let after = then.get(&map_addr(&a).unwrap_or_else(|| a.clone()))?;
                Some((a, (before.to_string(), after.to_string())))
            })
            .collect()
    } else {
        BTreeMap::new()
    };
    let refresh = |a: &Address, fp: &mut String| {
        if let Some((before, after)) = refreshed.get(a)
            && fp == before
        {
            *fp = after.clone();
        }
    };

    let lock = corpus.lock.as_ref().and_then(|l| {
        let new_path = decl(new_a.doc_id()).map(|d| d.path.clone());
        let mut out = Lock::default();
        let mut mapped = BTreeMap::new();
        for (a, n) in &l.nodes {
            match map_addr(a) {
                None => {
                    let mut n = n.clone();
                    refresh(a, &mut n.fp);
                    out.nodes.insert(a.clone(), n);
                }
                Some(b) => {
                    let mut n = n.clone();
                    refresh(a, &mut n.fp);
                    if moved && let Some(p) = &new_path {
                        n.path = p.clone();
                    }
                    mapped.insert(b, n);
                }
            }
        }
        out.nodes.extend(mapped); // a renamed entry replaces one already at the new address
        out.edges = l
            .edges
            .iter()
            .map(|e| LockEdge {
                from: map_addr(&e.from).unwrap_or_else(|| e.from.clone()),
                ref_type: e.ref_type.clone(),
                to: map_addr(&e.to).unwrap_or_else(|| e.to.clone()),
            })
            .collect();
        for fe in &files {
            // The lock's `src` leaves plumb's managed block out (006 FR-002): hash alike.
            let (before, after) = (
                crate::parse::file_src(&fe.before),
                crate::parse::file_src(&fe.after()),
            );
            for (a, n) in out.nodes.iter_mut() {
                if a.is_file() && n.path == fe.path && n.src.as_deref() == Some(before.as_str()) {
                    n.src = Some(after.clone());
                }
            }
        }
        (out != *l).then(|| render_lock(&out))
    });

    // 006 US6: acknowledgements and escalations recorded at a refreshed fingerprint keep
    // applying (an entry rename touches nothing).
    let refresh_fp = |a: &Address, fp: &str| {
        refreshed
            .get(a)
            .filter(|(before, _)| before == fp)
            .map(|(_, after)| after.clone())
    };
    let acks = match corpus
        .acks
        .as_deref()
        .map(|t| super::acks::rename_in_acks_refreshing(t, &map_addr, &refresh_fp))
    {
        None => None,
        Some(Ok(text)) => text,
        Some(Err(message)) => {
            return Edit {
                complete: false,
                errors: vec![InputError {
                    path: crate::ACKS_FILE.to_string(),
                    kind: InputErrorKind::Unreadable,
                    line: None,
                    message: format!("{message}; rename-id changed nothing"),
                }],
                ..Edit::default()
            };
        }
    };

    // 002 FR-055: escalations like acknowledgements; a finding path follows a file that moved
    // with its ID (the moved form, where the lock's path of the old ID differs from the new
    // declaration's path).
    let moved_path = (moved && old_a.is_file())
        .then(|| {
            let from = corpus.lock.as_ref()?.nodes.get(&old_a)?.path.clone();
            let to = decl(new_a.doc_id())?.path.clone();
            (from != to).then_some((from, to))
        })
        .flatten();
    let escalations = match corpus.escalations.as_deref().map(|t| {
        super::escalate::rename_in_escalations_refreshing(
            t,
            &map_addr,
            moved_path.as_ref().map(|(a, b)| (a, b)),
            &refresh_fp,
        )
    }) {
        None => None,
        Some(Ok(text)) => text,
        Some(Err(message)) => {
            return Edit {
                complete: false,
                errors: vec![InputError {
                    path: crate::ESCALATIONS_FILE.to_string(),
                    kind: InputErrorKind::Unreadable,
                    line: None,
                    message: format!("{message}; rename-id changed nothing"),
                }],
                ..Edit::default()
            };
        }
    };

    files.sort_by(|a, b| a.path.cmp(&b.path));
    let mut plan = EditPlan {
        files,
        lock,
        acks,
        escalations,
        snapshot: None,
        notlinks: None,
    };
    plan.snapshot = corpus
        .snapshot
        .as_deref()
        .and_then(|t| rename_snapshot(corpus, &plan, t, &map_addr, &refreshed));
    // 006 FR-025 (c): records are rewritten in the same step; malformed lines are kept byte for
    // byte and listed, never a reason to refuse.
    let (notlinks, notlinks_problems) = corpus
        .notlinks
        .as_deref()
        .map(|t| crate::notlinks::rename(t, &map_addr))
        .unwrap_or_default();
    plan.notlinks = notlinks;
    let mut edit = Edit::planned(plan);
    edit.notlinks_problems = notlinks_problems;
    // A file that cannot be read is not rewritten: listed, and the result is incomplete.
    if corpus.notlinks_unreadable.is_some() {
        edit.notlinks_problems = crate::notlinks::corpus_problems(corpus);
        edit.complete = false;
    }
    edit
}

/// `plumb.snapshot` re-keyed for the rename (FR-055). An entry whose fingerprint still equals
/// its node's fingerprint after the rename takes the node's text after the rename (it differs
/// only in rewritten plumb markers and IDs, which the fingerprint ignores), so the snapshot
/// stays exactly what `plumb lock` would write and `lock --check` keeps passing; every other
/// entry keeps its text. `None` when nothing changes or the snapshot is malformed (left as is).
/// Costs one parse of the corpus after the rename.
fn rename_snapshot(
    corpus: &Corpus,
    plan: &EditPlan,
    text: &str,
    map: &dyn Fn(&Address) -> Option<Address>,
    refreshed: &BTreeMap<Address, (String, String)>,
) -> Option<String> {
    let mut snapshot = crate::snapshot::rename_in_snapshot(text, map)?;
    // 006 US6: the fingerprints an entry rename refreshes in the lock (keyed by old address).
    for (a, (before, after)) in refreshed {
        let key = map(a).unwrap_or_else(|| a.clone());
        if let Some(e) = snapshot.entries.get_mut(&key)
            && e.fp == *before
        {
            e.fp = after.clone();
        }
    }
    let after = plan.apply(corpus);
    let parsed = after.parse();
    let fps = crate::stale::current_fingerprints(&parsed);
    for (a, e) in snapshot.entries.iter_mut() {
        if fps.get(a).copied() == Some(e.fp.as_str())
            && let Some(t) = crate::snapshot::node_text(&after, &parsed, a)
        {
            e.text = t;
        }
    }
    let rendered = crate::snapshot::render(&snapshot);
    (rendered != text).then_some(rendered)
}

/// The byte ranges of the `<!-- … -->` comments of `line`, in order.
fn comments(line: &str) -> Vec<std::ops::Range<usize>> {
    let mut out = Vec::new();
    let mut pos = 0;
    while let Some(i) = line[pos..].find("<!--") {
        let open = pos + i;
        let Some(j) = line[open + 4..].find("-->") else {
            break;
        };
        let close = open + 4 + j + 3;
        out.push(open..close);
        pos = close;
    }
    out
}

/// rename-id found `value` at `path:line` but cannot rewrite that line in place (e.g. an `id`
/// written as a block scalar): refuse, so no reference or declaration is left unrenamed.
fn cannot_rewrite(rule: RuleCode, path: &crate::model::RelPath, line: u32, value: &str) -> Refusal {
    Refusal::at(
        rule,
        path,
        line,
        value,
        format!(
            "rename-id cannot rewrite `{value}` on this line in place (it is not written as a plain or quoted value on one line); nothing was changed"
        ),
        "write the value on one line (e.g. `id: <id>`), then run rename-id again",
    )
}

/// 007 (spec Edge Cases, contracts/cli.md "rename-id"): rename-id never edits plumb.toml, so an
/// ID that is the document part of a `sections` address, or a section address that `sections`
/// names, would leave the numbering's definition section pointing nowhere (its register's keys
/// would be defined everywhere again, or nowhere). The refusal for the first such numbering
/// (name order), as 006's guard for `registers` with entries.
fn named_by_sections(
    schema: &crate::schema::Schema,
    old_a: &Address,
    old: &str,
) -> Option<Refusal> {
    let n = schema.numberings.values().find(|n| {
        n.sections.iter().any(|a| {
            if old_a.is_file() {
                a.doc_id() == old_a.doc_id()
            } else {
                a == old_a
            }
        })
    })?;
    let (what, part) = if old_a.is_file() {
        ("its ID is the document of a section address", "ID")
    } else {
        ("it is a section address", "anchor")
    };
    Some(Refusal::arg(
        RuleCode::NumberingUnknownSection,
        old,
        format!(
            "`{old}` is named in `sections` of [numberings.{}] in plumb.toml ({what}); with a new {part} that address would name no section; nothing was changed",
            n.name
        ),
        &format!(
            "change the {part} in the document and in `sections` of plumb.toml by hand, then run plumb rename-id <old> <new> to rewrite the references"
        ),
    ))
}

/// 008 FR-026 (contracts/schema-toml.md "rename-id"): rename-id never edits plumb.toml, so an
/// ID named by a `doc:` entry of `binds` (as the document or the document of a section), or a
/// section address a `doc:<id>#<anchor>` entry names, would leave the binding naming nothing.
/// The refusal for the first such numbering (name order), after the `registers` and `sections`
/// guards, in their wording.
fn named_by_binds(schema: &crate::schema::Schema, old_a: &Address, old: &str) -> Option<Refusal> {
    use crate::schema::BindEntry;
    let n = schema.numberings.values().find(|n| {
        n.binds.iter().any(|e| match e {
            BindEntry::Doc(id) => old_a.is_file() && id == old_a.doc_id(),
            BindEntry::Section(a) => {
                if old_a.is_file() {
                    a.doc_id() == old_a.doc_id()
                } else {
                    a == old_a
                }
            }
            BindEntry::Glob(_) | BindEntry::Type(_) => false,
        })
    })?;
    let (what, part) = if old_a.is_file() {
        ("its ID is the document of a `doc:` entry", "ID")
    } else {
        ("it is a `doc:` entry", "anchor")
    };
    Some(Refusal::arg(
        RuleCode::NumberingUnknownBind,
        old,
        format!(
            "`{old}` is named in `binds` of [numberings.{}] in plumb.toml ({what}); with a new {part} that entry would name no part of the corpus; nothing was changed",
            n.name
        ),
        &format!(
            "change the {part} in the document and in `binds` of plumb.toml by hand, then run plumb rename-id <old> <new> to rewrite the references"
        ),
    ))
}
