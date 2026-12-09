//! `plumb.toml` parsing and validation. Every problem is collected (not just the first), sorted
//! by key, and reported as a schema error (exit code 3).

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use toml::{Table, Value};

use super::{AmbiguousRule, BindEntry, CaseRule, Numbering, Scope, UndefinedRule};
use super::{
    AnchorFormat, Constraint, ConstraintKind, CorpusDef, DocType, FieldDef, FieldKind, GroupKey,
    IdFormat, MentionsConfig, NameSource, RefClass, RefType, Schema, Selector, TermsDef,
    ViewConfig,
};
use crate::coverage::{Condition, Op};
use crate::model::is_slug;

/// One problem in `plumb.toml`. `key` is the dotted path of the offending key; `code` is a
/// stable machine-readable category.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct SchemaError {
    pub key: String,
    pub code: &'static str,
    pub message: String,
}

/// Parse and validate `plumb.toml`. Returns all errors, sorted, if there is any.
pub fn parse_schema(text: &str) -> Result<Schema, Vec<SchemaError>> {
    let table: Table = match toml::from_str(text) {
        Ok(t) => t,
        Err(e) => {
            return Err(vec![SchemaError {
                key: String::new(),
                code: "invalid-toml",
                message: format!("plumb.toml is not valid TOML: {}", e.message()),
            }]);
        }
    };
    let mut cx = Cx::default();
    let mut schema = cx.schema(&table);
    if cx.errors.is_empty() {
        schema.drafts = draft_lines(text, std::mem::take(&mut cx.drafts));
        // 011 research R5: the `quiet_terms` key's line, only when the list is non-empty; 012:
        // the same for `quiet_names` and `[corpus] generated`.
        if !schema.mentions.quiet_terms.is_empty()
            || !schema.mentions.quiet_names.is_empty()
            || !schema.corpus.generated.is_empty()
        {
            let lines = crate::parse::lines::LineIndex::new(text);
            let spanned = toml::de::DeTable::parse(text).ok();
            let line = |table: &str, key: &str| {
                key_line(spanned.as_ref(), &lines, &[table.to_string()], key)
            };
            if !schema.mentions.quiet_terms.is_empty() {
                schema.mentions.quiet_terms_line = line("mentions", "quiet_terms");
            }
            if !schema.mentions.quiet_names.is_empty() {
                schema.mentions.quiet_names_line = line("mentions", "quiet_names");
            }
            if !schema.corpus.generated.is_empty() {
                schema.corpus.generated_line = line("corpus", "generated");
            }
        }
        Ok(schema)
    } else {
        cx.errors.sort();
        cx.errors.dedup();
        Err(cx.errors)
    }
}

#[derive(Default)]
struct Cx {
    errors: Vec<SchemaError>,
    /// 009: the `draft` entries found, as (table key segments, question).
    drafts: Vec<(Vec<String>, String)>,
}

/// 009 research R3: the line of every `draft` key, from a second, spanned parse that runs only
/// when there is a draft entry. Entries come back in line order.
fn draft_lines(text: &str, drafts: Vec<(Vec<String>, String)>) -> Vec<super::DraftEntry> {
    if drafts.is_empty() {
        return Vec::new();
    }
    let lines = crate::parse::lines::LineIndex::new(text);
    let spanned = toml::de::DeTable::parse(text).ok();
    let line_of = |path: &[String]| key_line(spanned.as_ref(), &lines, path, "draft");
    let mut out: Vec<super::DraftEntry> = drafts
        .into_iter()
        .map(|(path, question)| super::DraftEntry {
            line: line_of(&path),
            table: path
                .iter()
                .map(|seg| super::toml_key(seg))
                .collect::<Vec<_>>()
                .join("."),
            question,
        })
        .collect();
    out.sort_by(|a, b| a.line.cmp(&b.line).then_with(|| a.table.cmp(&b.table)));
    out
}

/// The line of key `key` in the table at `path` (key segments from the root) of a spanned parse
/// of plumb.toml (009 research R3, generalized by 011 research R5): dotted keys and inline
/// tables parse to nested tables, so the same walk finds them. 1 when the parse failed or the
/// key is not found.
fn key_line(
    spanned: Option<&toml::Spanned<toml::de::DeTable<'_>>>,
    lines: &crate::parse::lines::LineIndex,
    path: &[String],
    key: &str,
) -> u32 {
    use toml::de::{DeTable, DeValue};
    let Some(root) = spanned else { return 1 };
    let mut table: &DeTable<'_> = root.get_ref();
    for seg in path {
        let next = table
            .iter()
            .find(|(k, _)| k.get_ref().as_ref() == seg.as_str())
            .and_then(|(_, v)| match v.get_ref() {
                DeValue::Table(t) => Some(t),
                _ => None,
            });
        match next {
            Some(t) => table = t,
            None => return 1,
        }
    }
    table
        .iter()
        .find(|(k, _)| k.get_ref().as_ref() == key)
        .map_or(1, |(k, _)| lines.line(k.span().start))
}

/// `doc_types.*.dir` must be a relative path that stays inside the corpus: not empty, not
/// absolute (no leading `/`, no drive letter or `\`), and no `..` segment
/// (contracts/schema-toml.md).
fn check_dir(dir: &str) -> Result<(), &'static str> {
    if dir.is_empty() {
        return Err("must not be empty");
    }
    if dir.starts_with('/') || dir.contains('\\') || dir.contains(':') {
        return Err("must be a relative path with `/` separators");
    }
    if dir.split('/').any(|seg| seg == "..") {
        return Err("must stay inside the corpus (no `..` segment)");
    }
    Ok(())
}

/// 007 `[mentions] path_roots` `dir` (contracts/schema-toml.md): one or more `/`-separated
/// segments, none empty, `.` or `..`, and none containing whitespace, `\`, `*`, `?`, `[`, `]`,
/// `:` or `#` (so no leading or trailing `/` either).
fn check_root_dir(dir: &str) -> Result<(), String> {
    for seg in dir.split('/') {
        if seg.is_empty() {
            return Err(
                "must be a directory relative to the corpus root: no leading, trailing or double `/`"
                    .to_string(),
            );
        }
        if seg == "." || seg == ".." {
            return Err(format!(
                "must be a directory below the corpus root: no `{seg}` segment"
            ));
        }
        if let Some(c) = seg
            .chars()
            .find(|c| c.is_whitespace() || matches!(c, '\\' | '*' | '?' | '[' | ']' | ':' | '#'))
        {
            return Err(format!(
                "must be a plain directory path: {} is not allowed",
                if c.is_whitespace() {
                    "whitespace".to_string()
                } else {
                    format!("`{c}`")
                }
            ));
        }
    }
    Ok(())
}

fn join(prefix: &str, key: &str) -> String {
    if prefix.is_empty() {
        key.to_string()
    } else {
        format!("{prefix}.{key}")
    }
}

impl Cx {
    fn err(&mut self, key: impl Into<String>, code: &'static str, message: impl Into<String>) {
        self.errors.push(SchemaError {
            key: key.into(),
            code,
            message: message.into(),
        });
    }

    fn unknown_keys(&mut self, prefix: &str, table: &Table, allowed: &[&str]) {
        for key in table.keys() {
            if !allowed.contains(&key.as_str()) {
                self.err(
                    join(prefix, key),
                    "unknown-key",
                    format!("unknown key `{key}`"),
                );
            }
        }
    }

    fn table<'a>(&mut self, prefix: &str, table: &'a Table, key: &str) -> Option<&'a Table> {
        match table.get(key) {
            None => None,
            Some(Value::Table(t)) => Some(t),
            Some(_) => {
                self.err(join(prefix, key), "invalid-value", "must be a table");
                None
            }
        }
    }

    fn string(&mut self, prefix: &str, table: &Table, key: &str, required: bool) -> Option<String> {
        match table.get(key) {
            None => {
                if required {
                    let code = if key == "description" {
                        "missing-description"
                    } else {
                        "missing-key"
                    };
                    let msg = if key == "description" {
                        "a description is required (FR-002)".to_string()
                    } else {
                        format!("missing required key `{key}`")
                    };
                    self.err(join(prefix, key), code, msg);
                }
                None
            }
            Some(Value::String(s)) if key == "description" && s.trim().is_empty() => {
                self.err(
                    join(prefix, key),
                    "missing-description",
                    "a description must not be empty (FR-002)",
                );
                None
            }
            Some(Value::String(s)) => Some(s.clone()),
            Some(_) => {
                self.err(join(prefix, key), "invalid-value", "must be a string");
                None
            }
        }
    }

    fn bool(&mut self, prefix: &str, table: &Table, key: &str, default: bool) -> bool {
        match table.get(key) {
            None => default,
            Some(Value::Boolean(b)) => *b,
            Some(_) => {
                self.err(join(prefix, key), "invalid-value", "must be true or false");
                default
            }
        }
    }

    fn uint(&mut self, prefix: &str, table: &Table, key: &str) -> Option<u32> {
        match table.get(key) {
            None => None,
            Some(Value::Integer(i)) if (0..=i64::from(u32::MAX)).contains(i) => Some(*i as u32),
            Some(_) => {
                self.err(
                    join(prefix, key),
                    "invalid-value",
                    "must be a non-negative integer",
                );
                None
            }
        }
    }

    fn string_list(&mut self, prefix: &str, table: &Table, key: &str) -> Option<Vec<String>> {
        match table.get(key) {
            None => None,
            Some(Value::Array(items)) => {
                let mut out = Vec::new();
                for item in items {
                    match item {
                        Value::String(s) => out.push(s.clone()),
                        _ => {
                            self.err(
                                join(prefix, key),
                                "invalid-value",
                                "must be a list of strings",
                            );
                            return None;
                        }
                    }
                }
                Some(out)
            }
            Some(_) => {
                self.err(
                    join(prefix, key),
                    "invalid-value",
                    "must be a list of strings",
                );
                None
            }
        }
    }

    /// 009 FR-007: an optional `draft` key in a table: a string that is not empty after
    /// trimming (otherwise `invalid-value` at `<prefix>.draft`). `path` is the table's key
    /// segments.
    fn draft(&mut self, prefix: &str, table: &Table, path: &[&str]) {
        match table.get("draft") {
            None => {}
            Some(Value::String(q)) if !q.trim().is_empty() => self
                .drafts
                .push((path.iter().map(|s| s.to_string()).collect(), q.clone())),
            Some(_) => self.err(
                join(prefix, "draft"),
                "invalid-value",
                "must be a non-empty string: the question to decide (delete the line once it is decided)",
            ),
        }
    }

    fn name(&mut self, key: &str, name: &str, what: &str) {
        if !is_slug(name) {
            self.err(
                key,
                "invalid-name",
                format!("{what} name `{name}` must match [a-z0-9]+(-[a-z0-9]+)*"),
            );
        }
    }

    fn schema(&mut self, root: &Table) -> Schema {
        self.unknown_keys(
            "",
            root,
            &[
                "schema_version",
                "corpus",
                "id",
                "anchor",
                "terms",
                "doc_types",
                "ref_types",
                "constraints",
                "mentions",
                "view",
                "numberings",
            ],
        );
        let version = match root.get("schema_version") {
            None => {
                self.err(
                    "schema_version",
                    "missing-key",
                    "missing required key `schema_version`",
                );
                1
            }
            Some(Value::Integer(1)) => 1,
            Some(_) => {
                self.err(
                    "schema_version",
                    "invalid-value",
                    "unsupported schema_version; expected 1",
                );
                1
            }
        };

        let corpus = match self.table("", root, "corpus") {
            None => CorpusDef {
                include: vec!["**/*.md".to_string()],
                exclude: vec![],
                generated: vec![],
                generated_line: 0,
            },
            Some(t) => {
                self.unknown_keys("corpus", t, &["include", "exclude", "generated", "draft"]);
                self.draft("corpus", t, &["corpus"]);
                CorpusDef {
                    include: self
                        .string_list("corpus", t, "include")
                        .unwrap_or_else(|| vec!["**/*.md".to_string()]),
                    exclude: self.string_list("corpus", t, "exclude").unwrap_or_default(),
                    generated: self.generated(t),
                    generated_line: 0,
                }
            }
        };

        let id = match self.table("", root, "id") {
            None => IdFormat { slug_max_len: 60 },
            Some(t) => {
                self.unknown_keys("id", t, &["slug_max_len"]);
                IdFormat {
                    slug_max_len: self.positive("id", t, "slug_max_len").unwrap_or(60),
                }
            }
        };
        let anchor = match self.table("", root, "anchor") {
            None => AnchorFormat { max_len: 40 },
            Some(t) => {
                self.unknown_keys("anchor", t, &["max_len"]);
                AnchorFormat {
                    max_len: self.positive("anchor", t, "max_len").unwrap_or(40),
                }
            }
        };

        let terms = self.table("", root, "terms").and_then(|t| {
            self.unknown_keys("terms", t, &["field", "description"]);
            let field = self.string("terms", t, "field", true);
            let description = self.string("terms", t, "description", true);
            if let Some(f) = &field
                && super::RESERVED_FIELDS.contains(&f.as_str())
            {
                self.err(
                    "terms.field",
                    "reserved-name",
                    format!("`{f}` is a reserved frontmatter key"),
                );
            }
            Some(TermsDef {
                field: field?,
                description: description?,
            })
        });

        let doc_types = self.doc_types(root, terms.as_ref());
        let ref_types = self.ref_types(root);
        let constraints = self.constraints(root, &doc_types, &ref_types);
        let mentions = self.mentions(root, terms.as_ref(), &doc_types, &ref_types);
        let view = self.view(root, terms.as_ref(), &doc_types, &ref_types);
        let numberings = self.numberings(root, &doc_types);

        Schema {
            version,
            corpus,
            id,
            anchor,
            terms,
            doc_types,
            ref_types,
            constraints,
            mentions,
            view,
            numberings,
            drafts: Vec::new(),
        }
    }

    /// 004 `[view]` (contracts/config.md). Every problem is a schema error; the returned
    /// configuration keeps the valid parts (it is only used when there is no error).
    fn view(
        &mut self,
        root: &Table,
        terms: Option<&TermsDef>,
        doc_types: &BTreeMap<String, DocType>,
        ref_types: &BTreeMap<String, RefType>,
    ) -> ViewConfig {
        let mut out = ViewConfig::default();
        let Some(t) = self.table("", root, "view") else {
            return out;
        };
        out.configured = true;
        self.unknown_keys_hinted(
            "view",
            t,
            &["title", "group_by", "exclude", "hide_ref_types"],
        );
        // The fields declared by some doc type, with their kinds.
        let mut declared: BTreeMap<&str, Vec<&FieldKind>> = BTreeMap::new();
        for d in doc_types.values() {
            for (name, f) in &d.fields {
                declared.entry(name.as_str()).or_default().push(&f.kind);
            }
        }
        let hint = |value: &str, candidates: &mut dyn Iterator<Item = &str>| {
            crate::hints::closest(value, candidates)
                .map(|s| format!(" (did you mean `{s}`?)"))
                .unwrap_or_default()
        };

        match t.get("title") {
            None => {}
            Some(Value::String(s)) if s.trim().is_empty() => {
                self.err("view.title", "invalid-value", "must not be empty");
            }
            Some(Value::String(s)) => out.title = s.clone(),
            Some(_) => self.err("view.title", "invalid-value", "must be a string"),
        }

        let group_by: Option<Vec<&Value>> = match t.get("group_by") {
            None => None,
            Some(v @ Value::String(_)) => Some(vec![v]),
            Some(Value::Array(items)) if items.iter().all(Value::is_str) => {
                if items.is_empty() {
                    self.err("view.group_by", "invalid-value", "must not be empty");
                    None
                } else {
                    Some(items.iter().collect())
                }
            }
            Some(_) => {
                self.err(
                    "view.group_by",
                    "invalid-value",
                    "must be a string or a list of strings",
                );
                None
            }
        };
        if let Some(items) = group_by {
            let mut keys: Vec<GroupKey> = Vec::new();
            for (i, item) in items.iter().enumerate() {
                let name = item.as_str().unwrap_or_default();
                let key = format!("view.group_by[{i}]");
                let parsed = match name {
                    "dir" => Some(GroupKey::Dir),
                    "type" => Some(GroupKey::Type),
                    f if terms.is_some_and(|tt| tt.field == f) => {
                        self.err(
                            &key,
                            "list-field",
                            format!("`{f}` is the terms field, a list, and cannot group documents"),
                        );
                        None
                    }
                    f => match declared.get(f) {
                        None => {
                            let h = hint(f, &mut declared.keys().copied());
                            self.err(
                                &key,
                                "unknown-field",
                                format!("field `{f}` is not declared for any doc type{h}"),
                            );
                            None
                        }
                        Some(kinds) if kinds.iter().any(|k| **k == FieldKind::StringList) => {
                            self.err(
                                &key,
                                "list-field",
                                format!(
                                    "field `{f}` is declared with kind `string-list` and cannot group documents"
                                ),
                            );
                            None
                        }
                        Some(_) => Some(GroupKey::Field(f.to_string())),
                    },
                };
                if let Some(k) = parsed {
                    if keys.contains(&k) {
                        self.err(
                            &key,
                            "duplicate",
                            format!("`{name}` is listed more than once"),
                        );
                    } else {
                        keys.push(k);
                    }
                }
            }
            if !keys.is_empty() {
                out.group_by = keys;
            }
        }

        match t.get("exclude") {
            None => {}
            Some(Value::Array(items)) => {
                for (i, item) in items.iter().enumerate() {
                    let key = format!("view.exclude[{i}]");
                    let Value::Table(e) = item else {
                        self.err(
                            &key,
                            "invalid-value",
                            "must be a table with `field` and one of `eq` or `ne`",
                        );
                        continue;
                    };
                    if let Some(c) = self.exclude_entry(&key, e, terms, &declared) {
                        out.exclude.push(c);
                    }
                }
            }
            Some(_) => self.err(
                "view.exclude",
                "invalid-value",
                "must be a list of tables such as { field = \"status\", eq = \"withdrawn\" }",
            ),
        }

        match t.get("hide_ref_types") {
            None => {}
            Some(Value::Array(items)) if items.iter().all(Value::is_str) => {
                let mut seen: BTreeSet<&str> = BTreeSet::new();
                for (i, item) in items.iter().enumerate() {
                    let name = item.as_str().unwrap_or_default();
                    let key = format!("view.hide_ref_types[{i}]");
                    if !ref_types.contains_key(name) {
                        let h = hint(name, &mut ref_types.keys().map(String::as_str));
                        self.err(
                            &key,
                            "unknown-ref-type",
                            format!("unknown reference type `{name}`{h}"),
                        );
                    } else if !seen.insert(name) {
                        self.err(
                            &key,
                            "duplicate",
                            format!("`{name}` is listed more than once"),
                        );
                    }
                }
                out.hide_ref_types = seen.into_iter().map(str::to_string).collect();
            }
            Some(_) => self.err(
                "view.hide_ref_types",
                "invalid-value",
                "must be a list of strings",
            ),
        }
        out
    }

    /// One `[view] exclude` entry: exactly `field` and one of `eq`/`ne`, all strings; the field
    /// declared by some doc type (or the terms field, as 003's field conditions); for a field
    /// that every declaring doc type declares as an enum, a value of the union of their values.
    fn exclude_entry(
        &mut self,
        key: &str,
        e: &Table,
        terms: Option<&TermsDef>,
        declared: &BTreeMap<&str, Vec<&FieldKind>>,
    ) -> Option<Condition> {
        self.unknown_keys_hinted(key, e, &["field", "eq", "ne"]);
        let strings = |cx: &mut Cx, k: &str| match e.get(k) {
            None => None,
            Some(Value::String(s)) => Some(s.clone()),
            Some(_) => {
                cx.err(join(key, k), "invalid-value", "must be a string");
                None
            }
        };
        let field = strings(self, "field");
        let eq = strings(self, "eq");
        let ne = strings(self, "ne");
        if !e.contains_key("field") {
            self.err(key, "invalid-value", "needs a `field`");
        }
        if e.contains_key("eq") == e.contains_key("ne") {
            self.err(key, "invalid-value", "needs exactly one of `eq` and `ne`");
        }
        let field = field?;
        let (op, op_key, value) = match (eq, ne) {
            (Some(v), None) => (Op::Eq, "eq", Some(v)),
            (None, Some(v)) => (Op::Ne, "ne", Some(v)),
            _ => (Op::Eq, "eq", None),
        };
        let is_terms = terms.is_some_and(|tt| tt.field == field);
        let kinds = declared.get(field.as_str());
        if kinds.is_none() && !is_terms {
            let h = crate::hints::closest(
                &field,
                declared
                    .keys()
                    .copied()
                    .chain(terms.map(|t| t.field.as_str())),
            )
            .map(|s| format!(" (did you mean `{s}`?)"))
            .unwrap_or_default();
            self.err(
                join(key, "field"),
                "unknown-field",
                format!("field `{field}` is not declared for any doc type{h}"),
            );
            return None;
        }
        let value = value?;
        // Enum-only fields: the union of the declared values.
        let enum_values: Option<BTreeSet<&str>> = kinds.filter(|_| !is_terms).and_then(|kinds| {
            kinds
                .iter()
                .map(|kind| match kind {
                    FieldKind::Enum(values) => Some(values.iter().map(String::as_str)),
                    _ => None,
                })
                .collect::<Option<Vec<_>>>()
                .map(|vs| vs.into_iter().flatten().collect())
        });
        if let Some(values) = enum_values
            && !values.contains(value.as_str())
        {
            let h = crate::hints::closest(&value, values.iter().copied())
                .map(|s| format!(" (did you mean `{s}`?)"))
                .unwrap_or_default();
            self.err(
                join(key, op_key),
                "unknown-value",
                format!("`{value}` is not a value of field `{field}`{h}"),
            );
            return None;
        }
        Some(Condition { field, op, value })
    }

    /// As [`Cx::unknown_keys`], with the closest allowed key as a suggestion.
    fn unknown_keys_hinted(&mut self, prefix: &str, table: &Table, allowed: &[&str]) {
        for key in table.keys() {
            if !allowed.contains(&key.as_str()) {
                let h = crate::hints::closest(key, allowed.iter().copied())
                    .map(|s| format!(" (did you mean `{s}`?)"))
                    .unwrap_or_default();
                self.err(
                    join(prefix, key),
                    "unknown-key",
                    format!("unknown key `{key}`{h}"),
                );
            }
        }
    }

    /// 003 `[mentions]` (contracts/syntax.md): reference types must exist, `terms` needs
    /// `[terms]`, name fields must be declared for at least one doc type, not be the terms
    /// field, and not repeat.
    fn mentions(
        &mut self,
        root: &Table,
        terms: Option<&TermsDef>,
        doc_types: &BTreeMap<String, DocType>,
        ref_types: &BTreeMap<String, RefType>,
    ) -> MentionsConfig {
        let Some(t) = self.table("", root, "mentions") else {
            return MentionsConfig::default();
        };
        self.unknown_keys(
            "mentions",
            t,
            &[
                "addresses",
                "terms",
                "names",
                "path_roots",
                "code_spans",
                "unresolved_paths",
                "quiet_terms",
                "quiet_names",
            ],
        );
        let ref_type = |cx: &mut Cx, key: &str| -> Option<String> {
            let value = cx.string("mentions", t, key, false)?;
            if ref_types.contains_key(&value) {
                return Some(value);
            }
            let hint = crate::hints::closest(&value, ref_types.keys().map(String::as_str))
                .map(|s| format!(" (did you mean `{s}`?)"))
                .unwrap_or_default();
            cx.err(
                join("mentions", key),
                "unknown-ref-type",
                format!("unknown reference type `{value}`{hint}"),
            );
            None
        };
        let addresses = ref_type(self, "addresses");
        let mut terms_type = ref_type(self, "terms");
        if t.contains_key("terms") && terms.is_none() {
            self.err(
                "mentions.terms",
                "terms-without-terms",
                "term mentions need a `[terms]` table that declares the terms field",
            );
            terms_type = None;
        }
        let declared: BTreeSet<&str> = doc_types
            .values()
            .flat_map(|d| d.fields.keys().map(String::as_str))
            .collect();
        let mut names: Vec<NameSource> = Vec::new();
        let mut headings = None;
        for (name, scope, case) in self.name_entries(t, doc_types, &mut headings) {
            if terms.is_some_and(|tt| tt.field == name) {
                self.err(
                    "mentions.names",
                    "unknown-field",
                    format!(
                        "`{name}` is the terms field, not a name field; term mentions are enabled with `mentions.terms`"
                    ),
                );
            } else if !declared.contains(name.as_str()) {
                let hint = crate::hints::closest(&name, declared.iter().copied())
                    .map(|s| format!(" (did you mean `{s}`?)"))
                    .unwrap_or_default();
                self.err(
                    "mentions.names",
                    "unknown-field",
                    format!("field `{name}` is not declared for any doc type{hint}"),
                );
            } else if names.iter().any(|n| n.field == name) {
                self.err(
                    "mentions.names",
                    "duplicate-name-field",
                    format!("field `{name}` is listed more than once"),
                );
            } else {
                names.push(NameSource {
                    field: name,
                    scope,
                    case,
                });
            }
        }
        MentionsConfig {
            addresses,
            terms: terms_type,
            names,
            path_roots: self.path_roots(t),
            headings,
            code_spans: self.bool("mentions", t, "code_spans", false),
            unresolved_paths: self.unresolved_paths(t),
            quiet_terms: self.quiet_terms(t),
            quiet_terms_line: 0,
            quiet_names: self.quiet_names(t),
            quiet_names_line: 0,
        }
    }

    /// 012 `[mentions] quiet_names` (FR-012; data-model.md `MentionsConfig.quiet_names`): a list
    /// of strings (`invalid-value`), each non-empty after whitespace collapsing
    /// (`invalid-value`), no two byte-equal (`duplicate-quiet-name`), and only with a `names`
    /// entry, a field or `{ headings = true }` (`quiet-names-without-names`). Whether an item
    /// carries each entry is a validation finding (`quiet-name.unknown`): the schema is checked
    /// before documents are read.
    fn quiet_names(&mut self, t: &Table) -> Vec<String> {
        const KEY: &str = "mentions.quiet_names";
        let Some(value) = t.get("quiet_names") else {
            return Vec::new();
        };
        let entries: Option<Vec<String>> = match value {
            Value::Array(items) => items
                .iter()
                .map(|v| v.as_str().map(str::to_string))
                .collect(),
            _ => None,
        };
        let Some(entries) = entries else {
            self.err(
                KEY,
                "invalid-value",
                "must be a list of strings, the carried name values whose mentions are not reported",
            );
            return Vec::new();
        };
        // A `names` value that is not a list has its own error; an empty list or no key names
        // nothing.
        let no_names = match t.get("names") {
            None => true,
            Some(Value::Array(a)) => a.is_empty(),
            Some(_) => false,
        };
        if no_names {
            self.err(
                KEY,
                "quiet-names-without-names",
                "quiet names need name mentions: list a name field or `{ headings = true }` in `names` of [mentions]",
            );
        }
        let mut seen = BTreeSet::new();
        for e in &entries {
            if e.split_whitespace().next().is_none() {
                self.err(
                    KEY,
                    "invalid-value",
                    "must not contain an entry that is empty after whitespace collapsing: list carried name values only",
                );
            } else if !seen.insert(e.as_str()) {
                self.err(
                    KEY,
                    "duplicate-quiet-name",
                    format!("name `{e}` is listed more than once"),
                );
            }
        }
        entries
    }

    /// 012 `[corpus] generated` (FR-040; data-model.md `CorpusDef.generated`): a list of strings
    /// (`invalid-value`), each a non-empty, well-formed glob in `[corpus]` syntax
    /// (`invalid-value`), no two byte-equal (`duplicate-generated`). Whether a glob matches a
    /// corpus file is a validation finding (`generated.unknown`).
    fn generated(&mut self, t: &Table) -> Vec<String> {
        const KEY: &str = "corpus.generated";
        let Some(value) = t.get("generated") else {
            return Vec::new();
        };
        let entries: Option<Vec<String>> = match value {
            Value::Array(items) => items
                .iter()
                .map(|v| v.as_str().map(str::to_string))
                .collect(),
            _ => None,
        };
        let Some(entries) = entries else {
            self.err(
                KEY,
                "invalid-value",
                "must be a list of strings, globs of the generated files (read, never written by plumb)",
            );
            return Vec::new();
        };
        let mut seen = BTreeSet::new();
        for e in &entries {
            if e.trim().is_empty() {
                self.err(
                    KEY,
                    "invalid-value",
                    "must not contain an empty entry: list globs of generated files",
                );
            } else if let Err(err) = globset::GlobBuilder::new(e).literal_separator(true).build() {
                self.err(KEY, "invalid-value", format!("invalid glob `{e}`: {err}"));
            } else if !seen.insert(e.as_str()) {
                self.err(
                    KEY,
                    "duplicate-generated",
                    format!("glob `{e}` is listed more than once"),
                );
            }
        }
        entries
    }

    /// 011 `[mentions] quiet_terms` (FR-024, research R5; contracts/cli.md): a list of strings
    /// (`invalid-value`), each non-empty after whitespace normalization (`invalid-value`), no two
    /// equal after `normalize_term` (`duplicate-quiet-term`), and only with `[mentions] terms`
    /// (`quiet-terms-without-terms`). Whether a document declares each entry is a validation
    /// finding (`quiet-term.unknown`): the schema is checked before documents are read.
    fn quiet_terms(&mut self, t: &Table) -> Vec<String> {
        const KEY: &str = "mentions.quiet_terms";
        let Some(value) = t.get("quiet_terms") else {
            return Vec::new();
        };
        let entries: Option<Vec<String>> = match value {
            Value::Array(items) => items
                .iter()
                .map(|v| v.as_str().map(str::to_string))
                .collect(),
            _ => None,
        };
        let Some(entries) = entries else {
            self.err(
                KEY,
                "invalid-value",
                "must be a list of strings, the declared terms whose mentions are not reported",
            );
            return Vec::new();
        };
        if !t.contains_key("terms") {
            self.err(
                KEY,
                "quiet-terms-without-terms",
                "quiet terms need term mentions: set `terms` in [mentions] to a reference type",
            );
        }
        let mut seen = BTreeSet::new();
        for e in &entries {
            let normalized = crate::validate::terms::normalize_term(e);
            if normalized.is_empty() {
                self.err(
                    KEY,
                    "invalid-value",
                    "must not contain an entry that is empty after whitespace normalization: list declared terms only",
                );
            } else if !seen.insert(normalized.clone()) {
                self.err(
                    KEY,
                    "duplicate-quiet-term",
                    format!(
                        "term `{normalized}` is listed more than once (entries are compared as declared terms are: case and whitespace ignored)"
                    ),
                );
            }
        }
        entries
    }

    /// 008 `[mentions] unresolved_paths` (contracts/schema-toml.md): `"advisory"` (default) or
    /// `"finding"`; any other value or type is `invalid-value`.
    fn unresolved_paths(&mut self, t: &Table) -> super::PathRule {
        match self
            .string("mentions", t, "unresolved_paths", false)
            .as_deref()
        {
            None | Some("advisory") => super::PathRule::Advisory,
            Some("finding") => super::PathRule::Finding,
            Some(_) => {
                self.err(
                    "mentions.unresolved_paths",
                    "invalid-value",
                    "must be \"advisory\" or \"finding\"",
                );
                super::PathRule::Advisory
            }
        }
    }

    /// 007 `[mentions] path_roots` (contracts/schema-toml.md): a non-empty list of
    /// `{ dir, description }` tables with distinct, well-formed `dir`s; sorted by `dir`. A root
    /// with an error is left out (the error is recorded).
    fn path_roots(&mut self, t: &Table) -> Vec<super::PathRoot> {
        const KEY: &str = "mentions.path_roots";
        let Some(value) = t.get("path_roots") else {
            return Vec::new();
        };
        let Value::Array(items) = value else {
            self.err(
                KEY,
                "invalid-value",
                "must be a list of `{ dir, description }` tables",
            );
            return Vec::new();
        };
        if items.is_empty() {
            self.err(
                KEY,
                "invalid-value",
                "must not be empty: declare at least one `{ dir, description }` table, or remove the key",
            );
        }
        let mut out: Vec<super::PathRoot> = Vec::new();
        for (i, item) in items.iter().enumerate() {
            let Value::Table(rt) = item else {
                self.err(
                    KEY,
                    "invalid-value",
                    "must be a list of `{ dir, description }` tables",
                );
                continue;
            };
            let key = format!("{KEY}[{i}]");
            self.unknown_keys_hinted(&key, rt, &["dir", "description"]);
            let description = self.string(&key, rt, "description", true);
            let mut dir = self.string(&key, rt, "dir", true);
            if let Some(d) = &dir {
                if let Err(reason) = check_root_dir(d) {
                    self.err(
                        join(&key, "dir"),
                        "invalid-path",
                        format!("path root `{d}` {reason}"),
                    );
                    dir = None;
                } else if out.iter().any(|r| &r.dir == d) {
                    self.err(
                        join(&key, "dir"),
                        "invalid-value",
                        format!("path root `{d}` is listed more than once"),
                    );
                    dir = None;
                }
            }
            if let (Some(dir), Some(description)) = (dir, description) {
                out.push(super::PathRoot { dir, description });
            }
        }
        out.sort_by(|a, b| a.dir.cmp(&b.dir));
        out
    }

    /// 006 FR-027 (contracts/schema-toml.md): the entries of `[mentions] names`, each a field
    /// name (003 string form: whole corpus, exact) or a table `{ field, scope?, case? }`. An
    /// entry with an error is left out (the error is recorded).
    ///
    /// 008 US4 (contracts/schema-toml.md "US4"): at most one entry `{ headings = true, scope?,
    /// case? }` sets `headings`; `headings` not `true`, with `field`, or a second one is
    /// `invalid-value`.
    fn name_entries(
        &mut self,
        t: &Table,
        doc_types: &BTreeMap<String, DocType>,
        headings: &mut Option<super::HeadingNames>,
    ) -> Vec<(String, super::Scope, super::CaseRule)> {
        const KEY: &str = "mentions.names";
        let Some(value) = t.get("names") else {
            return Vec::new();
        };
        let Value::Array(items) = value else {
            self.err(
                KEY,
                "invalid-value",
                "must be a list of field names or `{ field, scope, case }` tables",
            );
            return Vec::new();
        };
        let mut out = Vec::new();
        let mut seen_headings = false;
        for item in items {
            match item {
                Value::String(f) => {
                    out.push((f.clone(), super::Scope::All, super::CaseRule::Exact))
                }
                Value::Table(e) if e.contains_key("headings") => {
                    self.unknown_keys_hinted(KEY, e, &["headings", "field", "scope", "case"]);
                    let mut ok = true;
                    if e.get("headings") != Some(&Value::Boolean(true)) {
                        self.err(
                            KEY,
                            "invalid-value",
                            "`headings` must be `true` (remove the entry to switch heading titles off)",
                        );
                        ok = false;
                    }
                    if e.contains_key("field") {
                        self.err(
                            KEY,
                            "invalid-value",
                            "an entry is either `{ field, scope, case }` or `{ headings = true, scope, case }`, not both",
                        );
                        ok = false;
                    }
                    if seen_headings {
                        self.err(
                            KEY,
                            "invalid-value",
                            "`{ headings = true }` is listed more than once",
                        );
                        ok = false;
                    }
                    seen_headings = true;
                    let scope = match e.get("scope") {
                        None => Some(super::Scope::All),
                        Some(v) => self.scope_list(&join(KEY, "scope"), v, doc_types),
                    };
                    let case = match e.get("case") {
                        None => Some(super::CaseRule::Exact),
                        Some(v) => self.case_rule(&join(KEY, "case"), v),
                    };
                    if let (true, Some(scope), Some(case)) = (ok, scope, case)
                        && headings.is_none()
                    {
                        *headings = Some(super::HeadingNames { scope, case });
                    }
                }
                Value::Table(e) => {
                    self.unknown_keys_hinted(KEY, e, &["field", "scope", "case"]);
                    let field = self.string(KEY, e, "field", true);
                    let scope = match e.get("scope") {
                        None => Some(super::Scope::All),
                        Some(v) => self.scope_list(&join(KEY, "scope"), v, doc_types),
                    };
                    let case = match e.get("case") {
                        None => Some(super::CaseRule::Exact),
                        Some(v) => self.case_rule(&join(KEY, "case"), v),
                    };
                    if let (Some(f), Some(sc), Some(c)) = (field, scope, case) {
                        out.push((f, sc, c));
                    }
                }
                _ => self.err(
                    KEY,
                    "invalid-value",
                    "each entry must be a field name or a `{ field, scope, case }` table",
                ),
            }
        }
        out
    }

    /// 006 `[numberings.<name>]` (contracts/schema-toml.md, spec FR-030, FR-034, FR-050). An
    /// unknown register ID is not a schema error (the finding `numbering.unknown-register`).
    fn numberings(
        &mut self,
        root: &Table,
        doc_types: &BTreeMap<String, DocType>,
    ) -> BTreeMap<String, Numbering> {
        let mut out = BTreeMap::new();
        let Some(all) = self.table("", root, "numberings") else {
            return out;
        };
        for (name, value) in all {
            let key = format!("numberings.{name}");
            self.name(&key, name, "numbering");
            let Value::Table(t) = value else {
                self.err(key, "invalid-value", "must be a table");
                continue;
            };
            self.unknown_keys_hinted(
                &key,
                t,
                &[
                    "description",
                    "pattern",
                    "registers",
                    "register_types",
                    "scope",
                    "case",
                    "undefined",
                    "entries",
                    "forms",
                    "sections",
                    "binds",
                    "ambiguous",
                ],
            );
            let description = self.string(&key, t, "description", true);
            let case = match self.string(&key, t, "case", false).as_deref() {
                None | Some("exact") => CaseRule::Exact,
                Some("ignore") => CaseRule::Ignore,
                Some(_) => {
                    self.err(
                        join(&key, "case"),
                        "invalid-value",
                        "must be \"exact\" or \"ignore\"",
                    );
                    CaseRule::Exact
                }
            };
            let undefined = match self.string(&key, t, "undefined", false).as_deref() {
                None | Some("advisory") => UndefinedRule::Advisory,
                Some("finding") => UndefinedRule::Finding,
                Some(_) => {
                    self.err(
                        join(&key, "undefined"),
                        "invalid-value",
                        "must be \"advisory\" or \"finding\"",
                    );
                    UndefinedRule::Advisory
                }
            };
            // 008 FR-025.
            let ambiguous = match self.string(&key, t, "ambiguous", false).as_deref() {
                None | Some("advisory") => AmbiguousRule::Advisory,
                Some("finding") => AmbiguousRule::Finding,
                Some(_) => {
                    self.err(
                        join(&key, "ambiguous"),
                        "invalid-value",
                        "must be \"advisory\" or \"finding\"",
                    );
                    AmbiguousRule::Advisory
                }
            };
            let entries = self.bool(&key, t, "entries", false);
            let pattern = self.string(&key, t, "pattern", true);
            if let Some(p) = &pattern {
                match crate::numbering::Pattern::parse(p) {
                    Err(e) => self.err(join(&key, "pattern"), e.code(), e.to_string()),
                    Ok(parsed) => {
                        if entries && !parsed.fits_entry_key_alphabet(case) {
                            self.err(
                                join(&key, "entries"),
                                "entries-key-alphabet",
                                "with `entries = true`, keys may contain only ASCII letters, digits, `.`, `_` and `-` (they become part of `<doc-id>@<key>` addresses), but this pattern can match other characters",
                            );
                        }
                    }
                }
            }
            let registers = self.string_list(&key, t, "registers").unwrap_or_default();
            let register_types = self
                .string_list(&key, t, "register_types")
                .unwrap_or_default();
            if registers.is_empty() && register_types.is_empty() {
                self.err(
                    join(&key, "registers"),
                    "missing-key",
                    "a numbering needs at least one register: set `registers` (document IDs) or `register_types` (document types)",
                );
            }
            for ty in &register_types {
                self.known_doc_type(&join(&key, "register_types"), ty, doc_types);
            }
            let scope = self.numbering_scope(&key, t, doc_types);
            let forms = self.forms(&key, t);
            let sections = self.sections(&key, t);
            let binds = self.binds(&key, t, doc_types);
            if let (Some(description), Some(pattern)) = (description, pattern) {
                out.insert(
                    name.clone(),
                    Numbering {
                        name: name.clone(),
                        description,
                        pattern,
                        registers: registers.into_iter().collect(),
                        register_types: register_types.into_iter().collect(),
                        scope,
                        case,
                        undefined,
                        entries,
                        forms,
                        sections,
                        binds,
                        ambiguous,
                    },
                );
            }
        }
        out
    }

    /// 007 `[numberings.<name>] forms` (contracts/schema-toml.md): a non-empty list of distinct
    /// form names; the 006 default set when absent (or on an error, which is recorded).
    fn forms(&mut self, key: &str, t: &Table) -> BTreeSet<super::DefiningForm> {
        use super::DefiningForm;
        let key = join(key, "forms");
        let names = DefiningForm::ALL.map(DefiningForm::as_str).join(", ");
        let Some(value) = t.get("forms") else {
            return DefiningForm::default_set();
        };
        let Value::Array(items) = value else {
            self.err(
                key,
                "invalid-value",
                format!("must be a list of form names ({names})"),
            );
            return DefiningForm::default_set();
        };
        if items.is_empty() {
            self.err(
                key,
                "invalid-value",
                format!("must not be empty: list the forms that define keys ({names}), or remove the key"),
            );
            return DefiningForm::default_set();
        }
        let mut out = BTreeSet::new();
        let mut ok = true;
        for item in items {
            let Value::String(name) = item else {
                self.err(
                    &key,
                    "invalid-value",
                    format!("must be a list of form names ({names})"),
                );
                ok = false;
                continue;
            };
            match DefiningForm::from_name(name) {
                None => {
                    let hint =
                        crate::hints::closest(name, DefiningForm::ALL.map(DefiningForm::as_str))
                            .map(|s| format!(" (did you mean `{s}`?)"))
                            .unwrap_or_default();
                    self.err(
                        &key,
                        "invalid-value",
                        format!("unknown form `{name}`{hint}; forms are {names}"),
                    );
                    ok = false;
                }
                Some(f) => {
                    if !out.insert(f) {
                        self.err(
                            &key,
                            "invalid-value",
                            format!("form `{name}` is listed more than once"),
                        );
                        ok = false;
                    }
                }
            }
        }
        if ok { out } else { DefiningForm::default_set() }
    }

    /// 007 `[numberings.<name>] sections` (contracts/schema-toml.md): a non-empty list of
    /// distinct section addresses `<doc-id>#<anchor>`; empty (no restriction) when absent.
    /// Whether they name sections of registers is checked against the corpus
    /// (`numbering.unknown-section`), not here.
    fn sections(&mut self, key: &str, t: &Table) -> BTreeSet<crate::model::Address> {
        let key = join(key, "sections");
        let mut out = BTreeSet::new();
        let Some(value) = t.get("sections") else {
            return out;
        };
        let Value::Array(items) = value else {
            self.err(
                key,
                "invalid-value",
                "must be a list of section addresses `<doc-id>#<anchor>`",
            );
            return out;
        };
        if items.is_empty() {
            self.err(
                &key,
                "invalid-value",
                "must not be empty: list the sections `<doc-id>#<anchor>` where definitions count, or remove the key",
            );
        }
        for item in items {
            let Value::String(text) = item else {
                self.err(
                    &key,
                    "invalid-value",
                    "must be a list of section addresses `<doc-id>#<anchor>`",
                );
                continue;
            };
            match crate::model::Address::parse(text) {
                Some(a) if a.anchor().is_some() => {
                    if !out.insert(a) {
                        self.err(
                            &key,
                            "invalid-value",
                            format!("section `{text}` is listed more than once"),
                        );
                    }
                }
                _ => self.err(
                    &key,
                    "invalid-value",
                    format!(
                        "`{text}` is not a section address `<doc-id>#<anchor>` (lowercase letters, digits and single hyphens on both sides)"
                    ),
                ),
            }
        }
        out
    }

    /// 008 `[numberings.<name>] binds` (spec FR-020, contracts/schema-toml.md): a non-empty list
    /// of distinct entries, each a corpus path glob, `type:<doc_type>`, `doc:<doc-id>` or
    /// `doc:<doc-id>#<anchor>`; empty when absent. Whether an entry names part of the corpus is
    /// checked against the corpus (`numbering.unknown-bind`), not here.
    fn binds(
        &mut self,
        key: &str,
        t: &Table,
        doc_types: &BTreeMap<String, DocType>,
    ) -> Vec<BindEntry> {
        const SHAPE: &str = "must be a list of path globs, `type:<doc_type>`, `doc:<doc-id>` and `doc:<doc-id>#<anchor>` entries";
        let key = join(key, "binds");
        let mut out: Vec<BindEntry> = Vec::new();
        let Some(value) = t.get("binds") else {
            return out;
        };
        let Value::Array(items) = value else {
            self.err(key, "invalid-value", SHAPE);
            return out;
        };
        if items.is_empty() {
            self.err(
                &key,
                "invalid-value",
                "must not be empty: list the regions where this numbering's keys are meant, or remove the key",
            );
            return out;
        }
        for item in items {
            let Value::String(text) = item else {
                self.err(&key, "invalid-value", SHAPE);
                continue;
            };
            let entry = if let Some(ty) = text.strip_prefix("type:") {
                if !doc_types.contains_key(ty) {
                    let hint = crate::hints::closest(ty, doc_types.keys().map(String::as_str))
                        .map(|s| format!(" (did you mean `type:{s}`?)"))
                        .unwrap_or_default();
                    self.err(
                        &key,
                        "unknown-doc-type",
                        format!("unknown document type `{ty}`{hint}"),
                    );
                    continue;
                }
                BindEntry::Type(ty.to_string())
            } else if let Some(addr) = text.strip_prefix("doc:") {
                match crate::model::Address::parse(addr) {
                    Some(a) if a.is_file() => BindEntry::Doc(a.as_str().to_string()),
                    Some(a) if a.anchor().is_some() => BindEntry::Section(a),
                    _ => {
                        self.err(
                            &key,
                            "invalid-value",
                            format!(
                                "`{text}` is not `doc:<doc-id>` or `doc:<doc-id>#<anchor>` (lowercase letters, digits and single hyphens on both sides)"
                            ),
                        );
                        continue;
                    }
                }
            } else if let Err(e) = globset::GlobBuilder::new(text)
                .literal_separator(true)
                .build()
            {
                self.err(
                    &key,
                    "invalid-value",
                    format!("invalid glob `{text}`: {}", e.kind()),
                );
                continue;
            } else {
                BindEntry::Glob(text.clone())
            };
            if out.contains(&entry) {
                self.err(
                    &key,
                    "invalid-value",
                    format!("entry `{text}` is listed more than once"),
                );
                continue;
            }
            out.push(entry);
        }
        out
    }

    /// 006 contracts/schema-toml.md "super::Scope lists": a non-empty list of corpus path globs and
    /// `type:<doc_type>` elements (shared by names and numberings).
    fn scope_list(
        &mut self,
        key: &str,
        value: &Value,
        doc_types: &BTreeMap<String, DocType>,
    ) -> Option<super::Scope> {
        let Value::Array(items) = value else {
            self.err(
                key,
                "invalid-value",
                "must be a list of path globs and `type:<doc_type>` entries",
            );
            return None;
        };
        if items.is_empty() {
            self.err(
                key,
                "empty-scope",
                "an empty scope matches nothing; omit `scope` for the whole corpus",
            );
            return None;
        }
        let mut globs = Vec::new();
        let mut types = BTreeSet::new();
        let mut ok = true;
        for item in items {
            let Value::String(text) = item else {
                self.err(
                    key,
                    "invalid-value",
                    "must be a list of path globs and `type:<doc_type>` entries",
                );
                return None;
            };
            if let Some(ty) = text.strip_prefix("type:") {
                if doc_types.contains_key(ty) {
                    types.insert(ty.to_string());
                } else {
                    let hint = crate::hints::closest(ty, doc_types.keys().map(String::as_str))
                        .map(|s| format!(" (did you mean `type:{s}`?)"))
                        .unwrap_or_default();
                    self.err(
                        key,
                        "unknown-doc-type",
                        format!("unknown document type `{ty}`{hint}"),
                    );
                    ok = false;
                }
            } else if let Err(e) = globset::GlobBuilder::new(text)
                .literal_separator(true)
                .build()
            {
                self.err(
                    key,
                    "invalid-value",
                    format!("invalid glob `{text}`: {}", e.kind()),
                );
                ok = false;
            } else {
                globs.push(text.clone());
            }
        }
        ok.then_some(super::Scope::Listed {
            globs,
            doc_types: types,
        })
    }

    /// 006 `case`: `exact` or `ignore`.
    fn case_rule(&mut self, key: &str, value: &Value) -> Option<super::CaseRule> {
        match value.as_str() {
            Some("exact") => Some(super::CaseRule::Exact),
            Some("ignore") => Some(super::CaseRule::Ignore),
            _ => {
                self.err(key, "invalid-value", "must be `exact` or `ignore`");
                None
            }
        }
    }

    /// `unknown-doc-type` unless `ty` is a declared document type.
    fn known_doc_type(&mut self, key: &str, ty: &str, doc_types: &BTreeMap<String, DocType>) {
        if doc_types.contains_key(ty) {
            return;
        }
        let hint = crate::hints::closest(ty, doc_types.keys().map(String::as_str))
            .map(|s| format!(" (did you mean `{s}`?)"))
            .unwrap_or_default();
        self.err(
            key,
            "unknown-doc-type",
            format!("unknown doc type `{ty}`{hint}"),
        );
    }

    /// 006 scope list (contracts/schema-toml.md "Scope lists"): corpus path globs and
    /// `type:<doc_type>`; absent → the whole corpus, empty → `empty-scope`.
    fn numbering_scope(
        &mut self,
        prefix: &str,
        table: &Table,
        doc_types: &BTreeMap<String, DocType>,
    ) -> Scope {
        let Some(items) = self.string_list(prefix, table, "scope") else {
            return Scope::All;
        };
        let key = join(prefix, "scope");
        if items.is_empty() {
            self.err(
                &key,
                "empty-scope",
                "an empty scope matches no file; omit `scope` for the whole corpus",
            );
            return Scope::All;
        }
        let mut globs = Vec::new();
        let mut types = BTreeSet::new();
        for item in items {
            if let Some(ty) = item.strip_prefix("type:") {
                self.known_doc_type(&key, ty, doc_types);
                types.insert(ty.to_string());
            } else {
                globs.push(item);
            }
        }
        let scope = Scope::Listed {
            globs,
            doc_types: types,
        };
        if let Err(e) = crate::scope::CompiledScope::compile(&scope) {
            self.err(&key, "invalid-value", e);
        }
        scope
    }

    fn positive(&mut self, prefix: &str, table: &Table, key: &str) -> Option<usize> {
        match self.uint(prefix, table, key) {
            Some(0) => {
                self.err(join(prefix, key), "invalid-value", "must be at least 1");
                None
            }
            other => other.map(|v| v as usize),
        }
    }

    fn doc_types(&mut self, root: &Table, terms: Option<&TermsDef>) -> BTreeMap<String, DocType> {
        let mut out = BTreeMap::new();
        let Some(types) = self.table("", root, "doc_types") else {
            self.err(
                "doc_types",
                "missing-key",
                "at least one doc type is required",
            );
            return out;
        };
        if types.is_empty() {
            self.err(
                "doc_types",
                "missing-key",
                "at least one doc type is required",
            );
        }
        let mut prefixes: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for (name, value) in types {
            let key = format!("doc_types.{name}");
            let Value::Table(t) = value else {
                self.err(key, "invalid-value", "must be a table");
                continue;
            };
            self.unknown_keys(
                &key,
                t,
                &["description", "id_prefix", "dir", "fields", "draft"],
            );
            self.draft(&key, t, &["doc_types", name]);
            let description = self.string(&key, t, "description", true);
            let id_prefix = self.string(&key, t, "id_prefix", true);
            if let Some(p) = &id_prefix {
                if !is_slug(p) {
                    self.err(
                        join(&key, "id_prefix"),
                        "invalid-name",
                        format!("id_prefix `{p}` must match [a-z0-9]+(-[a-z0-9]+)*"),
                    );
                }
                prefixes.entry(p.clone()).or_default().push(name.clone());
            }
            let dir = self.string(&key, t, "dir", true);
            if let Some(d) = &dir
                && let Err(reason) = check_dir(d)
            {
                self.err(
                    join(&key, "dir"),
                    "invalid-path",
                    format!("dir `{d}` {reason}"),
                );
            }
            let fields = self.fields(&key, name, t, terms);
            if let (Some(description), Some(id_prefix), Some(dir)) = (description, id_prefix, dir) {
                out.insert(
                    name.clone(),
                    DocType {
                        name: name.clone(),
                        description,
                        id_prefix,
                        dir,
                        fields,
                    },
                );
            }
        }
        for (prefix, names) in prefixes {
            if names.len() > 1 {
                for name in &names {
                    self.err(
                        format!("doc_types.{name}.id_prefix"),
                        "duplicate-prefix",
                        format!(
                            "id_prefix `{prefix}` is used by more than one doc type: {}",
                            names.join(", ")
                        ),
                    );
                }
            }
        }
        out
    }

    fn fields(
        &mut self,
        key: &str,
        type_name: &str,
        t: &Table,
        terms: Option<&TermsDef>,
    ) -> BTreeMap<String, FieldDef> {
        let mut out = BTreeMap::new();
        let Some(fields) = self.table(key, t, "fields") else {
            return out;
        };
        for (fname, value) in fields {
            let fkey = format!("{key}.fields.{fname}");
            if super::RESERVED_FIELDS.contains(&fname.as_str())
                || terms.is_some_and(|tt| tt.field == *fname)
            {
                self.err(
                    &fkey,
                    "reserved-name",
                    format!("`{fname}` is a reserved frontmatter key"),
                );
            }
            let Value::Table(ft) = value else {
                self.err(fkey, "invalid-value", "must be a table");
                continue;
            };
            self.unknown_keys(
                &fkey,
                ft,
                &["description", "required", "kind", "values", "draft"],
            );
            self.draft(&fkey, ft, &["doc_types", type_name, "fields", fname]);
            let description = self.string(&fkey, ft, "description", true);
            let required = self.bool(&fkey, ft, "required", false);
            let kind_name = self.string(&fkey, ft, "kind", true);
            let values = self.string_list(&fkey, ft, "values");
            let kind = match kind_name.as_deref() {
                Some("string") => Some(FieldKind::String),
                Some("string-list") => Some(FieldKind::StringList),
                Some("date") => Some(FieldKind::Date),
                Some("enum") => match &values {
                    Some(v) if !v.is_empty() => Some(FieldKind::Enum(v.clone())),
                    _ => {
                        self.err(
                            join(&fkey, "values"),
                            "missing-key",
                            "an enum field needs a non-empty `values` list",
                        );
                        None
                    }
                },
                Some(other) => {
                    self.err(
                        join(&fkey, "kind"),
                        "invalid-value",
                        format!(
                            "unknown kind `{other}`; expected string, string-list, date or enum"
                        ),
                    );
                    None
                }
                None => None,
            };
            if values.is_some() && kind_name.as_deref() != Some("enum") {
                self.err(
                    join(&fkey, "values"),
                    "invalid-value",
                    "`values` is only allowed for kind = \"enum\"",
                );
            }
            if let (Some(description), Some(kind)) = (description, kind) {
                out.insert(
                    fname.clone(),
                    FieldDef {
                        name: fname.clone(),
                        description,
                        required,
                        kind,
                    },
                );
            }
        }
        out
    }

    fn ref_types(&mut self, root: &Table) -> BTreeMap<String, RefType> {
        let mut out = BTreeMap::new();
        let Some(types) = self.table("", root, "ref_types") else {
            self.err(
                "ref_types",
                "missing-key",
                "at least one reference type is required",
            );
            return out;
        };
        if types.is_empty() {
            self.err(
                "ref_types",
                "missing-key",
                "at least one reference type is required",
            );
        }
        for (name, value) in types {
            let key = format!("ref_types.{name}");
            self.name(&key, name, "reference type");
            if name == "anchor" {
                self.err(
                    &key,
                    "reserved-name",
                    "`anchor` is reserved for anchor markers",
                );
            }
            if name == "mention" {
                self.err(
                    &key,
                    "reserved-name",
                    "`mention` is reserved for mention markers",
                );
            }
            let Value::Table(t) = value else {
                self.err(key, "invalid-value", "must be a table");
                continue;
            };
            self.unknown_keys(
                &key,
                t,
                &["description", "class", "allow_cycles", "replaces", "draft"],
            );
            self.draft(&key, t, &["ref_types", name]);
            let description = self.string(&key, t, "description", true);
            let class = match self.string(&key, t, "class", true).as_deref() {
                Some("hard") => Some(RefClass::Hard),
                Some("soft") => Some(RefClass::Soft),
                Some(other) => {
                    self.err(
                        join(&key, "class"),
                        "invalid-value",
                        format!("unknown class `{other}`; expected hard or soft"),
                    );
                    None
                }
                None => None,
            };
            let allow_cycles = self.bool(&key, t, "allow_cycles", false);
            // 012 FR-050: `replaces` (boolean; any other value `invalid-value`).
            let replaces = self.bool(&key, t, "replaces", false);
            if let (Some(description), Some(class)) = (description, class) {
                out.insert(
                    name.clone(),
                    RefType {
                        name: name.clone(),
                        description,
                        class,
                        allow_cycles,
                        replaces,
                    },
                );
            }
        }
        out
    }

    fn constraints(
        &mut self,
        root: &Table,
        doc_types: &BTreeMap<String, DocType>,
        ref_types: &BTreeMap<String, RefType>,
    ) -> Vec<Constraint> {
        let mut out = Vec::new();
        let items = match root.get("constraints") {
            None => return out,
            Some(Value::Array(items)) => items,
            Some(_) => {
                self.err(
                    "constraints",
                    "invalid-value",
                    "must be an array of tables ([[constraints]])",
                );
                return out;
            }
        };
        let known_types: BTreeSet<&str> = doc_types.keys().map(String::as_str).collect();
        for (i, item) in items.iter().enumerate() {
            let key = format!("constraints[{i}]");
            let Value::Table(t) = item else {
                self.err(key, "invalid-value", "must be a table");
                continue;
            };
            self.unknown_keys(
                &key,
                t,
                &[
                    "description",
                    "from",
                    "to",
                    "selector",
                    "min",
                    "max",
                    "forbid",
                ],
            );
            let description = self.string(&key, t, "description", true);
            let from = self.string(&key, t, "from", true);
            let to = self.string(&key, t, "to", true);
            for (k, v) in [("from", &from), ("to", &to)] {
                if let Some(v) = v
                    && !known_types.contains(v.as_str())
                {
                    self.err(
                        join(&key, k),
                        "unknown-reference",
                        format!("unknown doc type `{v}`"),
                    );
                }
            }
            let selector = match self.string(&key, t, "selector", true) {
                None => None,
                Some(s) if s == "class:hard" => Some(Selector::Class(RefClass::Hard)),
                Some(s) if s == "class:soft" => Some(Selector::Class(RefClass::Soft)),
                Some(s) if ref_types.contains_key(&s) => Some(Selector::RefType(s)),
                Some(s) => {
                    self.err(
                        join(&key, "selector"),
                        "unknown-reference",
                        format!("unknown selector `{s}`; expected a reference type, class:hard or class:soft"),
                    );
                    None
                }
            };
            let min = self.uint(&key, t, "min");
            let max = self.uint(&key, t, "max");
            let forbid = match t.get("forbid") {
                None => None,
                Some(Value::Boolean(true)) => Some(()),
                Some(_) => {
                    self.err(
                        join(&key, "forbid"),
                        "invalid-value",
                        "forbid must be `true` when present",
                    );
                    None
                }
            };
            let present = usize::from(t.contains_key("min"))
                + usize::from(t.contains_key("max"))
                + usize::from(t.contains_key("forbid"));
            let kind = if present != 1 {
                self.err(
                    &key,
                    "constraint-shape",
                    "a constraint needs exactly one of `min`, `max` or `forbid = true`",
                );
                None
            } else if let Some(n) = min {
                Some(ConstraintKind::Min(n))
            } else if let Some(n) = max {
                Some(ConstraintKind::Max(n))
            } else {
                forbid.map(|()| ConstraintKind::Forbid)
            };
            if let (Some(description), Some(from), Some(to), Some(selector), Some(kind)) =
                (description, from, to, selector, kind)
            {
                out.push(Constraint {
                    description,
                    from,
                    to,
                    selector,
                    kind,
                });
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXAMPLE: &str = include_str!("../../../../examples/schema/plumb.toml");

    #[test]
    fn example_schema_parses() {
        let s = parse_schema(EXAMPLE).expect("example schema is valid");
        // 006 FR-008: the four example types plus `instructions` at the corpus root.
        assert_eq!(s.doc_types.len(), 5);
        assert_eq!(s.doc_types["instructions"].dir, ".");
        assert_eq!(s.ref_types["requires"].class, RefClass::Hard);
        assert!(!s.ref_types["requires"].allow_cycles);
        assert_eq!(s.constraints.len(), 2);
        assert_eq!(s.constraints[0].kind, ConstraintKind::Min(1));
        assert_eq!(s.constraints[1].selector, Selector::Class(RefClass::Hard));
        assert_eq!(s.terms.as_ref().unwrap().field, "defines");
        assert!(s.is_reserved_field("defines"));
    }

    /// The schema errors of the example schema with `corpus` text after `[corpus]` and
    /// `mentions` appended as a `[mentions]` table (`None`: none), as (key, code).
    fn errors_012(corpus: &str, mentions: Option<&str>, ref_type: &str) -> Vec<(String, String)> {
        let mut text = EXAMPLE
            .replacen("[corpus]\n", &format!("[corpus]\n{corpus}"), 1)
            .replacen(
                "[ref_types.see-also]\n",
                &format!("[ref_types.see-also]\n{ref_type}"),
                1,
            );
        if let Some(m) = mentions {
            text.push_str(&format!("\n[mentions]\n{m}"));
        }
        match parse_schema(&text) {
            Ok(_) => Vec::new(),
            Err(e) => e.into_iter().map(|e| (e.key, e.code.to_string())).collect(),
        }
    }

    /// 012 T007: `[corpus] generated` (FR-040, row G12), `[mentions] quiet_names` (FR-012, rows
    /// H15, H16, H18) and `[ref_types.<name>] replaces` (FR-050, row S12) parse with their
    /// lines, and every malformed value is its schema error.
    #[test]
    fn keys_012_parse_and_their_errors() {
        let ok = |corpus: &str, mentions: Option<&str>, rt: &str| {
            assert_eq!(
                errors_012(corpus, mentions, rt),
                Vec::new(),
                "{corpus} {mentions:?} {rt}"
            );
        };
        let err = |corpus: &str, mentions: Option<&str>, rt: &str, key: &str, code: &str| {
            assert_eq!(
                errors_012(corpus, mentions, rt),
                vec![(key.to_string(), code.to_string())],
                "{corpus} {mentions:?} {rt}"
            );
        };
        // Parsed, with the key lines.
        let text = EXAMPLE.replacen("[corpus]\n", "[corpus]\ngenerated = [\"api/**\"]\n", 1)
            + "\n[mentions]\nnames = [{ headings = true }]\nquiet_names = [\"Layout\", \"Scope\"]\n";
        let text = text.replace(
            "[ref_types.see-also]\n",
            "[ref_types.see-also]\nreplaces = true\n",
        );
        let s = parse_schema(&text).unwrap();
        assert_eq!(s.corpus.generated, ["api/**"]);
        assert_eq!(s.corpus.generated_line, 4);
        assert_eq!(s.mentions.quiet_names, ["Layout", "Scope"]);
        let line = |needle: &str| text.lines().position(|l| l.starts_with(needle)).unwrap() + 1;
        assert_eq!(s.mentions.quiet_names_line as usize, line("quiet_names"));
        assert!(s.ref_types["see-also"].replaces);
        assert!(!s.ref_types["requires"].replaces);
        let plain = parse_schema(EXAMPLE).unwrap();
        assert!(plain.corpus.generated.is_empty() && plain.corpus.generated_line == 0);
        assert!(plain.mentions.quiet_names.is_empty() && plain.mentions.quiet_names_line == 0);
        // G12.
        ok("generated = []\n", None, "");
        for bad in ["\"api/**\"", "[\"\"]", "[\"api/[\"]", "[1]", "[\"  \"]"] {
            err(
                &format!("generated = {bad}\n"),
                None,
                "",
                "corpus.generated",
                "invalid-value",
            );
        }
        err(
            "generated = [\"api/**\", \"api/**\"]\n",
            None,
            "",
            "corpus.generated",
            "duplicate-generated",
        );
        // H15: no `names` entry.
        for m in [
            "quiet_names = [\"Layout\"]\n",
            "names = []\nquiet_names = [\"Layout\"]\n",
        ] {
            err(
                "",
                Some(m),
                "",
                "mentions.quiet_names",
                "quiet-names-without-names",
            );
        }
        ok(
            "",
            Some("names = [\"title\"]\nquiet_names = [\"Layout\"]\n"),
            "",
        );
        ok(
            "",
            Some("names = [{ headings = true }]\nquiet_names = []\n"),
            "",
        );
        // H16.
        err(
            "",
            Some("names = [{ headings = true }]\nquiet_names = [\"Layout\", \"Layout\"]\n"),
            "",
            "mentions.quiet_names",
            "duplicate-quiet-name",
        );
        // Byte-equal only: another case is another entry.
        ok(
            "",
            Some("names = [{ headings = true }]\nquiet_names = [\"Layout\", \"layout\"]\n"),
            "",
        );
        // H18.
        for bad in ["\"Layout\"", "[1]", "[\"\"]", "[\"  \"]"] {
            err(
                "",
                Some(&format!(
                    "names = [{{ headings = true }}]\nquiet_names = {bad}\n"
                )),
                "",
                "mentions.quiet_names",
                "invalid-value",
            );
        }
        // S12.
        err(
            "",
            None,
            "replaces = \"yes\"\n",
            "ref_types.see-also.replaces",
            "invalid-value",
        );
        ok("", None, "replaces = false\n");
    }

    /// 012 T007: `Corpus::is_generated` matches `[corpus]` globs (`*` does not cross `/`).
    #[test]
    fn corpus_is_generated() {
        let text = EXAMPLE.replacen(
            "[corpus]\n",
            "[corpus]\ngenerated = [\"api/*.md\", \"AGENTS.md\", \"drafts/*.md\"]\n",
            1,
        );
        let c = crate::Corpus::new(parse_schema(&text).unwrap());
        let gen_ = |p: &str| c.is_generated(&crate::model::RelPath::new(p).unwrap());
        assert!(gen_("api/orders.md") && gen_("AGENTS.md"));
        // US5 review nit 7: only a corpus path is generated (`drafts/**` is excluded).
        assert!(!gen_("drafts/a.md"));
        assert!(!gen_("api/v1/orders.md") && !gen_("notes/AGENTS.md") && !gen_("notes/a.md"));
        let none = crate::Corpus::new(parse_schema(EXAMPLE).unwrap());
        assert!(!none.is_generated(&crate::model::RelPath::new("api/orders.md").unwrap()));
    }

    #[test]
    fn field_names_have_no_grammar_rule() {
        let text = EXAMPLE.replace(
            "[doc_types.rule.fields.title]",
            "[doc_types.rule.fields.effective_date]\ndescription = \"d\"\nkind = \"date\"\n[doc_types.rule.fields.title]",
        );
        let s = parse_schema(&text).expect("effective_date is a valid field name");
        assert!(s.doc_types["rule"].fields.contains_key("effective_date"));
    }

    #[test]
    fn dir_must_stay_inside_the_corpus() {
        for (dir, ok) in [
            ("rules", true),
            ("a/b", true),
            ("./rules", true),
            ("../rules", false),
            ("/abs", false),
            ("a/../../b", false),
            ("", false),
            ("C:\\x", false),
        ] {
            let text = EXAMPLE.replace("dir = \"rules\"", &format!("dir = {dir:?}"));
            let r = parse_schema(&text);
            assert_eq!(r.is_ok(), ok, "dir {dir:?}: {r:?}");
            if !ok {
                assert_eq!(r.unwrap_err()[0].code, "invalid-path");
            }
        }
    }

    /// 009 FR-007: `draft` entries in the four tables, in line order, with their table keys
    /// (quoted where not bare) and lines; the decided schema has none.
    #[test]
    fn draft_entries_in_line_order() {
        assert!(parse_schema(EXAMPLE).unwrap().drafts.is_empty());
        let text = EXAMPLE
            .replace(
                "[doc_types.rule.fields.title]\n",
                "[doc_types.rule.fields.\"Last Updated\"]\ndescription = \"d\"\nkind = \"date\"\ndraft = \"q3\"\n[doc_types.rule.fields.title]\n",
            )
            .replace(
                "exclude = [\"README.md\", \"drafts/**\", \"**/.*/**\"]\n",
                "exclude = [\"README.md\", \"drafts/**\", \"**/.*/**\"]\ndraft = \"q1\"\n",
            )
            .replace("class = \"soft\"\n\n[[constraints]]", "class = \"soft\"\ndraft = \"q4\"\n\n[[constraints]]")
            .replace("id_prefix = \"rule\"\n", "id_prefix = \"rule\"\ndraft = \"q2\"\n");
        let s = parse_schema(&text).unwrap();
        let got: Vec<(&str, u32, &str)> = s
            .drafts
            .iter()
            .map(|d| (d.table.as_str(), d.line, d.question.as_str()))
            .collect();
        assert_eq!(
            got,
            [
                ("corpus", 6, "q1"),
                ("doc_types.rule", 30, "q2"),
                ("doc_types.rule.fields.\"Last Updated\"", 35, "q3"),
                ("ref_types.see-also", 79, "q4"),
            ]
        );
    }

    #[test]
    fn collects_all_errors_sorted() {
        let errs = parse_schema("schema_version = 2\nbogus = 1\n").unwrap_err();
        let keys: Vec<&str> = errs.iter().map(|e| e.key.as_str()).collect();
        assert_eq!(keys, ["bogus", "doc_types", "ref_types", "schema_version"]);
    }
}
