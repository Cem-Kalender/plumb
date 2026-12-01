//! Frontmatter, field, ID and type rules (FR-009; data-model.md `FieldDef.kind`,
//! `FieldDef.required`, `IdFormat.slug_max_len`, `DocType.id_prefix`).
//!
//! Document-level findings without a natural line (a missing key, a missing required field)
//! are reported at line 1, the opening `---` of the frontmatter.

use std::collections::BTreeMap;

use super::finding::{Issue, RuleCode};
use super::suggest::Slot;
use super::{Hint, Pending};
use crate::model::{Location, is_slug};
use crate::parse::frontmatter::YamlNode;
use crate::parse::{Document, RawScalar};
use crate::schema::{DocType, FieldKind, Schema};

pub fn check(docs: &[Document], schema: &Schema, out: &mut Vec<Pending>) {
    for (i, d) in docs.iter().enumerate() {
        let Some(root) = &d.frontmatter else { continue };
        let at = |issue: Issue| issue.at(&d.path);

        match &d.raw_id {
            RawScalar::Scalar(_) => {} // format checked below, once the type is known
            RawScalar::Absent => out.push(Pending::plain(at(Issue::new(
                RuleCode::IdMissing,
                1,
                "",
                "the frontmatter has no `id`",
                "add `id: <prefix>-<slug>` with the prefix of the document type",
            )))),
            RawScalar::Null => out.push(Pending::plain(at(Issue::new(
                RuleCode::IdMissing,
                d.id_line,
                "",
                "`id` is empty",
                "write `id: <prefix>-<slug>`",
            )))),
            RawScalar::NotScalar(kind) => out.push(Pending::plain(at(Issue::new(
                RuleCode::IdFormat,
                d.id_line,
                *kind,
                format!("`id` must be a single value, found {kind}"),
                "write `id: <prefix>-<slug>` on one line",
            )))),
        }

        let known = || {
            schema
                .doc_types
                .keys()
                .cloned()
                .collect::<Vec<_>>()
                .join(", ")
        };
        let doc_type: Option<&DocType> = match &d.raw_type {
            RawScalar::Absent | RawScalar::Null => {
                let (line, message) = if d.raw_type == RawScalar::Absent {
                    (1, "the frontmatter has no `type`")
                } else {
                    (d.type_line, "`type` is empty")
                };
                out.push(Pending::plain(at(Issue::new(
                    RuleCode::TypeMissing,
                    line,
                    "",
                    message,
                    format!("add `type: <doc-type>`; known types: {}", known()),
                ))));
                None
            }
            RawScalar::NotScalar(kind) => {
                out.push(Pending::plain(at(Issue::new(
                    RuleCode::TypeUnknown,
                    d.type_line,
                    *kind,
                    format!("`type` must be a single value, found {kind}"),
                    format!("write `type: <doc-type>`; known types: {}", known()),
                ))));
                None
            }
            RawScalar::Scalar(t) => match schema.doc_types.get(t) {
                Some(dt) => Some(dt),
                None => {
                    out.push(
                        Pending::new(
                            at(Issue::new(
                                RuleCode::TypeUnknown,
                                d.type_line,
                                t.as_str(),
                                format!("unknown document type `{t}`"),
                                format!("use one of the types in plumb.toml: {}", known()),
                            )),
                            Pending::closest(t, schema.doc_types.keys().cloned()),
                        )
                        .in_slot(Slot::DocType { doc: i }),
                    );
                    None
                }
            },
        };

        // Terms field shape (FR-036): the parser lists every value that is not a term.
        if let Some(terms) = &schema.terms {
            for bad in &d.invalid_terms {
                out.push(Pending::plain(at(Issue::new(
                    RuleCode::FieldInvalid,
                    bad.line,
                    bad.found,
                    format!(
                        "`{}` must be a list of terms; found {}",
                        terms.field, bad.found
                    ),
                    format!("write `{}:` followed by `- <term>` items", terms.field),
                ))));
            }
        }

        let Some(dt) = doc_type else { continue };

        if let Some(id) = d.raw_id.as_str()
            && let Some(problem) = id_problem(id, dt, schema)
        {
            let fixed = suggested_id(id, dt);
            out.push(Pending::new(
                at(Issue::new(
                    RuleCode::IdFormat,
                    d.id_line,
                    id,
                    problem,
                    format!(
                        "use `{}-<slug>` with a slug of lowercase letters, digits and single hyphens, at most {} characters",
                        dt.id_prefix, schema.id.slug_max_len
                    ),
                )),
                fixed.map_or(Hint::None, Hint::Exact),
            )
            .in_slot(Slot::Id { doc: i }));
        }

        let YamlNode::Map { entries, .. } = root else {
            continue;
        };
        let mut present: BTreeMap<&str, &YamlNode> = BTreeMap::new();
        for e in entries {
            if schema.is_reserved_field(&e.key) {
                continue;
            }
            present.entry(e.key.as_str()).or_insert(&e.value);
            match dt.fields.get(&e.key) {
                None => out.push(Pending::new(
                    at(Issue::new(
                        RuleCode::FieldUnknown,
                        e.key_line,
                        e.key.as_str(),
                        format!("field `{}` is not declared for type `{}`", e.key, dt.name),
                        format!(
                            "remove it, or declare it under [doc_types.{}.fields] in plumb.toml",
                            dt.name
                        ),
                    )),
                    Pending::closest(&e.key, dt.fields.keys().cloned()),
                )
                .in_slot(Slot::Field {
                    doc: i,
                    old: e.key.clone(),
                })),
                Some(fd) => {
                    if matches!(e.value, YamlNode::Null { .. }) {
                        continue; // reported as missing below when required
                    }
                    if let Some(why) = kind_problem(&e.value, &fd.kind) {
                        let hint = match (&fd.kind, e.value.as_str()) {
                            (FieldKind::Enum(values), Some(v)) => {
                                Pending::closest(v, values.iter().cloned())
                            }
                            _ => Hint::None,
                        };
                        out.push(Pending::new(
                            at(Issue::new(
                                RuleCode::FieldInvalid,
                                e.value.line(),
                                shown(&e.value),
                                format!("field `{}`: {why}", e.key),
                                format!("give `{}` a valid value ({})", e.key, kind_text(&fd.kind)),
                            )),
                            hint,
                        ));
                    }
                }
            }
        }
        for (name, fd) in &dt.fields {
            if !fd.required {
                continue;
            }
            let line = match present.get(name.as_str()) {
                None => 1,
                Some(YamlNode::Null { line }) => *line,
                Some(_) => continue,
            };
            out.push(Pending::plain(at(Issue::new(
                RuleCode::FieldMissing,
                line,
                name.as_str(),
                format!("required field `{name}` of type `{}` is missing", dt.name),
                format!("add `{name}: …` ({})", kind_text(&fd.kind)),
            ))));
        }
    }

    // id.duplicate: one finding per file, each listing the others.
    let mut by_id: BTreeMap<&str, Vec<&Document>> = BTreeMap::new();
    for d in docs {
        if let Some(id) = &d.id {
            by_id.entry(id.as_str()).or_default().push(d);
        }
    }
    for (id, group) in by_id {
        if group.len() < 2 {
            continue;
        }
        for d in &group {
            let mut f = Issue::new(
                RuleCode::IdDuplicate,
                d.id_line,
                id,
                format!("ID `{id}` is declared by {} files", group.len()),
                "give each document its own ID (plumb rename-id renames an ID everywhere)",
            )
            .at(&d.path);
            f.related = group
                .iter()
                .filter(|o| o.path != d.path)
                .map(|o| Location {
                    path: o.path.clone(),
                    line: o.id_line,
                })
                .collect();
            out.push(Pending::plain(f));
        }
    }
}

pub(crate) fn id_problem(id: &str, dt: &DocType, schema: &Schema) -> Option<String> {
    let Some(slug) = id.strip_prefix(&format!("{}-", dt.id_prefix)) else {
        return Some(format!(
            "ID `{id}` must start with `{}-` (the prefix of type `{}`)",
            dt.id_prefix, dt.name
        ));
    };
    if !is_slug(slug) {
        return Some(format!(
            "ID `{id}`: the slug must be lowercase letters, digits and single hyphens"
        ));
    }
    if slug.len() > schema.id.slug_max_len {
        return Some(format!(
            "ID `{id}`: the slug is longer than {} characters",
            schema.id.slug_max_len
        ));
    }
    None
}

/// The slug form of `id` under the type's prefix, or `None` when nothing but the prefix
/// survives slugging (`rule-é` must not become `rule-rule`). Whether it is acceptable (format,
/// not yet declared) is checked with every other suggestion ([`Slot::Id`]).
fn suggested_id(id: &str, dt: &DocType) -> Option<String> {
    let slug = crate::hints::slugify(id);
    let rest = slug
        .strip_prefix(&format!("{}-", dt.id_prefix))
        .unwrap_or(if slug == dt.id_prefix { "" } else { &slug });
    (!rest.is_empty())
        .then(|| format!("{}-{rest}", dt.id_prefix))
        .filter(|c| c != id)
}

fn is_string_list(v: &YamlNode) -> bool {
    match v {
        YamlNode::Null { .. } => true,
        YamlNode::Seq { items, .. } => items.iter().all(|i| matches!(i, YamlNode::Scalar { .. })),
        _ => false,
    }
}

/// The offending value as shown in a finding: the scalar text, or the kind of node.
fn shown(v: &YamlNode) -> String {
    v.as_str()
        .map_or_else(|| v.kind_name().to_string(), str::to_string)
}

fn kind_text(kind: &FieldKind) -> String {
    match kind {
        FieldKind::String => "a single value".into(),
        FieldKind::StringList => "a list of values".into(),
        FieldKind::Date => "a date YYYY-MM-DD".into(),
        FieldKind::Enum(values) => format!("one of: {}", values.join(", ")),
    }
}

pub(crate) fn kind_problem(v: &YamlNode, kind: &FieldKind) -> Option<String> {
    match kind {
        FieldKind::String => match v {
            YamlNode::Scalar { .. } => None,
            other => Some(format!(
                "expected a single value, found {}",
                other.kind_name()
            )),
        },
        FieldKind::StringList => (!is_string_list(v))
            .then(|| format!("expected a list of values, found {}", v.kind_name())),
        FieldKind::Date => match v.as_str() {
            Some(s) if is_date(s) => None,
            Some(s) => Some(format!("`{s}` is not a valid date YYYY-MM-DD")),
            None => Some(format!("expected a date, found {}", v.kind_name())),
        },
        FieldKind::Enum(values) => match v.as_str() {
            Some(s) if values.iter().any(|x| x == s) => None,
            Some(s) => Some(format!("`{s}` is not one of: {}", values.join(", "))),
            None => Some(format!("expected one value, found {}", v.kind_name())),
        },
    }
}

/// `YYYY-MM-DD` with a real calendar day (leap years included).
pub(crate) fn is_date(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return false;
    }
    let num = |r: std::ops::Range<usize>| -> Option<u32> {
        s.get(r)
            .filter(|x| x.bytes().all(|c| c.is_ascii_digit()))?
            .parse()
            .ok()
    };
    let (Some(y), Some(m), Some(d)) = (num(0..4), num(5..7), num(8..10)) else {
        return false;
    };
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let days = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return false,
    };
    (1..=days).contains(&d)
}

#[cfg(test)]
mod tests {
    use super::is_date;

    #[test]
    fn dates() {
        for ok in ["2024-02-29", "2023-12-31", "2000-02-29"] {
            assert!(is_date(ok), "{ok}");
        }
        for bad in [
            "2024-13-01",
            "2023-02-29",
            "1900-02-29",
            "2024-1-01",
            "abcd-ef-gh",
            "",
        ] {
            assert!(!is_date(bad), "{bad}");
        }
    }
}
