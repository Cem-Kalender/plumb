//! `plumb.toml` parsing and validation. Every problem is collected (not just the first), sorted
//! by key, and reported as a schema error (exit code 3).

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use toml::{Table, Value};

use super::{
    AnchorFormat, Constraint, ConstraintKind, CorpusDef, DocType, FieldDef, FieldKind, IdFormat,
    MentionsConfig, RefClass, RefType, Schema, Selector, TermsDef,
};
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
    let schema = cx.schema(&table);
    if cx.errors.is_empty() {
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
            },
            Some(t) => {
                self.unknown_keys("corpus", t, &["include", "exclude"]);
                CorpusDef {
                    include: self
                        .string_list("corpus", t, "include")
                        .unwrap_or_else(|| vec!["**/*.md".to_string()]),
                    exclude: self.string_list("corpus", t, "exclude").unwrap_or_default(),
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
        self.unknown_keys("mentions", t, &["addresses", "terms", "names"]);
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
        let mut names: Vec<String> = Vec::new();
        for name in self.string_list("mentions", t, "names").unwrap_or_default() {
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
            } else if names.contains(&name) {
                self.err(
                    "mentions.names",
                    "duplicate-name-field",
                    format!("field `{name}` is listed more than once"),
                );
            } else {
                names.push(name);
            }
        }
        MentionsConfig {
            addresses,
            terms: terms_type,
            names,
        }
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
            self.unknown_keys(&key, t, &["description", "id_prefix", "dir", "fields"]);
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
            let fields = self.fields(&key, t, terms);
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
            self.unknown_keys(&fkey, ft, &["description", "required", "kind", "values"]);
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
            self.unknown_keys(&key, t, &["description", "class", "allow_cycles"]);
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
            if let (Some(description), Some(class)) = (description, class) {
                out.insert(
                    name.clone(),
                    RefType {
                        name: name.clone(),
                        description,
                        class,
                        allow_cycles,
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
        assert_eq!(s.doc_types.len(), 4);
        assert_eq!(s.ref_types["requires"].class, RefClass::Hard);
        assert!(!s.ref_types["requires"].allow_cycles);
        assert_eq!(s.constraints.len(), 2);
        assert_eq!(s.constraints[0].kind, ConstraintKind::Min(1));
        assert_eq!(s.constraints[1].selector, Selector::Class(RefClass::Hard));
        assert_eq!(s.terms.as_ref().unwrap().field, "defines");
        assert!(s.is_reserved_field("defines"));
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

    #[test]
    fn collects_all_errors_sorted() {
        let errs = parse_schema("schema_version = 2\nbogus = 1\n").unwrap_err();
        let keys: Vec<&str> = errs.iter().map(|e| e.key.as_str()).collect();
        assert_eq!(keys, ["bogus", "doc_types", "ref_types", "schema_version"]);
    }
}
