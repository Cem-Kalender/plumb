//! `plumb new <type> --title <text> [--id <id>]` (FR-034, research R6).
//!
//! The ID is `<id_prefix>-<slug>`: the slug comes from the title (lowercase ASCII letters and
//! digits kept, every other run of characters one hyphen, trimmed) and is cut at the last hyphen
//! within `id.slug_max_len` (or at the limit when there is no hyphen). The file is
//! `<dir>/<slug>.md`. Every required field is written: `title` holds the title when the type
//! declares it; the others are left empty and listed in `fill_in`. Refused (nothing written)
//! when the type is unknown, the slug is empty, `--id` is not valid for the type, or the ID
//! already exists — never with an added suffix.

use super::{Edit, EditPlan, FileEdit, NewInfo, Refusal, yaml_scalar};
use crate::Corpus;
use crate::hints::{closest, slugify};
use crate::model::RelPath;
use crate::parse::RawScalar;
use crate::schema::ConstraintKind;
use crate::validate::fields::id_problem;
use crate::validate::finding::RuleCode;

/// The R6 slug of `title`, at most `max` characters.
pub(crate) fn slug(title: &str, max: usize) -> String {
    let s = slugify(title);
    if s.len() <= max {
        return s;
    }
    match s[..=max].rfind('-') {
        Some(p) if p > 0 => s[..p].to_string(),
        _ => s[..max].trim_end_matches('-').to_string(),
    }
}

pub fn new_doc(corpus: &Corpus, doc_type: &str, title: &str, id: Option<&str>) -> Edit {
    if let Some(e) = Edit::input_errors(corpus) {
        return e;
    }
    let schema = &corpus.schema;
    let Some(dt) = schema.doc_types.get(doc_type) else {
        let r = Refusal::arg(
            RuleCode::TypeUnknown,
            doc_type,
            format!("unknown document type `{doc_type}`"),
            "use one of the document types in plumb.toml",
        )
        .suggest(closest(
            doc_type,
            schema.doc_types.keys().map(String::as_str),
        ));
        return Edit::refused(r);
    };
    let id = match id {
        Some(id) => id.to_string(),
        None => {
            let s = slug(title, schema.id.slug_max_len);
            if s.is_empty() {
                return Edit::refused(Refusal::arg(
                    RuleCode::IdFormat,
                    "",
                    format!("the title `{title}` has no ASCII letter or digit to build an ID from"),
                    "pass --id <prefix>-<slug>",
                ));
            }
            format!("{}-{s}", dt.id_prefix)
        }
    };
    if let Some(problem) = id_problem(&id, dt, schema) {
        return Edit::refused(Refusal::arg(
            RuleCode::IdFormat,
            &id,
            problem,
            "pass --id <prefix>-<slug> in the schema's format",
        ));
    }
    let parsed = corpus.parse();
    if let Some(d) = parsed
        .documents
        .iter()
        .find(|d| d.raw_id == RawScalar::Scalar(id.clone()))
    {
        return Edit::refused(Refusal::at(
            RuleCode::IdDuplicate,
            &d.path,
            d.id_line,
            &id,
            format!(
                "the ID `{id}` already exists in `{}`; plumb never adds a suffix",
                d.path
            ),
            "pass --id with another ID",
        ));
    }
    let slug_part = &id[dt.id_prefix.len() + 1..];
    // 006 research R16: `dir = "."` is the corpus root.
    let path = if dt.dir == "." {
        RelPath::new(&format!("{slug_part}.md"))
    } else {
        RelPath::new(&format!("{}/{slug_part}.md", dt.dir))
    }
    .expect("dir and slug are valid");
    // 012 FR-042: never create a generated file.
    if corpus.is_generated(&path) {
        return Edit::refused(super::generated_file(
            &path,
            "create the document in the source the generated files come from, or use a document type whose files are not generated",
        ));
    }

    let mut text = format!("---\nid: {id}\ntype: {doc_type}\n");
    let mut fill_in = Vec::new();
    if dt.fields.contains_key("title") {
        text.push_str(&format!("title: {}\n", yaml_scalar(title)));
    }
    for (name, f) in &dt.fields {
        if f.required && name != "title" {
            text.push_str(&format!("{name}:\n"));
            fill_in.push(name.clone());
        }
    }
    let heading: String = title
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let heading = heading.trim();
    text.push_str(&format!(
        "---\n# {}\n",
        if heading.is_empty() {
            id.as_str()
        } else {
            heading
        }
    ));
    let constraints = schema
        .constraints
        .iter()
        .filter(|c| c.from == doc_type && matches!(c.kind, ConstraintKind::Min(m) if m > 0))
        .map(|c| c.description.clone())
        .collect();
    let mut e = Edit::planned(EditPlan {
        files: vec![FileEdit {
            path,
            kind: "create",
            before: String::new(),
            edits: vec![super::ByteEdit {
                start: 0,
                end: 0,
                text,
            }],
            raw: false,
        }],
        ..EditPlan::default()
    });
    e.new = Some(NewInfo {
        id: Some(id),
        fill_in,
        constraints,
    });
    e
}

#[cfg(test)]
mod tests {
    use super::slug;

    #[test]
    fn slugs() {
        assert_eq!(slug("Late fees", 60), "late-fees");
        assert_eq!(slug("abc-def-ghi", 7), "abc-def");
        assert_eq!(slug("abc-def-ghi", 8), "abc-def");
        assert_eq!(slug("abcdefghij", 4), "abcd");
        assert_eq!(slug("€", 60), "");
    }
}
