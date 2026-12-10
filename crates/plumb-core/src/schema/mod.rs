//! The schema model (`plumb.toml`): the single source of truth (Principle II).
//! See data-model.md "Schema" and contracts/schema-toml.md.

mod parse;

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

pub use parse::{SchemaError, parse_schema};

/// Parsed and validated `plumb.toml` (data-model.md `Schema`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Schema {
    pub version: u32,
    pub corpus: CorpusDef,
    pub id: IdFormat,
    pub anchor: AnchorFormat,
    pub terms: Option<TermsDef>,
    pub doc_types: BTreeMap<String, DocType>,
    pub ref_types: BTreeMap<String, RefType>,
    pub constraints: Vec<Constraint>,
    /// 003 `[mentions]` (data-model.md `MentionsConfig`); the default when the table is absent.
    pub mentions: MentionsConfig,
    /// 004 `[view]` (data-model.md `ViewConfig`); the default when the table is absent.
    pub view: ViewConfig,
    /// 006 `[numberings.<name>]` by name (data-model.md `Schema.numberings`); empty without
    /// the table.
    pub numberings: BTreeMap<String, Numbering>,
    /// 009 data-model.md `Schema.drafts`: every `draft` entry, in line order (FR-007). Read by
    /// `validate` only.
    pub drafts: Vec<DraftEntry>,
}

/// 009 data-model.md `DraftEntry`: a `draft = "<question>"` key in `[corpus]`,
/// `[doc_types.<t>]`, `[doc_types.<t>.fields.<f>]` or `[ref_types.<r>]`: a spot that needs the
/// agent's judgment until the line is removed (spec FR-007).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DraftEntry {
    /// The dotted table key, each segment as a TOML key (quoted when it is not a bare key), e.g.
    /// `doc_types.decisions` or `doc_types.decisions.fields."Last Updated"`.
    pub table: String,
    /// The line of the `draft` key in `plumb.toml`.
    pub line: u32,
    /// The question (the string as written).
    pub question: String,
}

/// `key` as written in a TOML table name: bare when it consists of ASCII letters, digits, `_`
/// and `-` only, otherwise a basic string (009 contracts/draft-toml.md).
pub fn toml_key(key: &str) -> String {
    if !key.is_empty()
        && key
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        key.to_string()
    } else {
        toml_string(key)
    }
}

/// `text` as a TOML basic string (quoted; `\`, `"` and control characters escaped).
pub fn toml_string(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            c if c.is_control() => out.push_str(&format!("\\u{:04X}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// 004 data-model.md `ViewConfig` (`[view]`, contracts/config.md): how `plumb view` names,
/// groups and filters the knowledge base.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ViewConfig {
    /// `ViewConfig.title`: non-empty after trimming; default [`ViewConfig::DEFAULT_TITLE`].
    pub title: String,
    /// `ViewConfig.group_by`: grouping keys tried in order; non-empty, no duplicates; default
    /// `[Dir]`.
    pub group_by: Vec<GroupKey>,
    /// `ViewConfig.exclude`: a document is hidden when any selector matches (FR-013); in
    /// configuration order.
    pub exclude: Vec<ExcludeSelector>,
    /// `ViewConfig.hide_ref_types`: reference types of the schema, sorted, no duplicates.
    pub hide_ref_types: Vec<String>,
    /// `ViewConfig.configured`: whether a `[view]` table was present.
    pub configured: bool,
}

impl ViewConfig {
    /// The title of a view without a configured one.
    pub const DEFAULT_TITLE: &'static str = "Knowledge graph";
}

impl Default for ViewConfig {
    fn default() -> ViewConfig {
        ViewConfig {
            title: ViewConfig::DEFAULT_TITLE.to_string(),
            group_by: vec![GroupKey::Dir],
            exclude: Vec::new(),
            hide_ref_types: Vec::new(),
            configured: false,
        }
    }
}

/// data-model.md `GroupKey`: `dir` (the file's folder), `type` (the declared document type) or
/// a frontmatter field. `dir` and `type` are keywords: a field named `dir` cannot be a key.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum GroupKey {
    Dir,
    Type,
    Field(String),
}

impl GroupKey {
    /// The key as written in `plumb.toml` (`dir`, `type` or the field name).
    pub fn as_str(&self) -> &str {
        match self {
            GroupKey::Dir => "dir",
            GroupKey::Type => "type",
            GroupKey::Field(f) => f,
        }
    }
}

/// data-model.md `ExcludeSelector`: `{ field, op, value }` with 003's field-condition meaning
/// (`coverage::Condition`, research R7).
pub type ExcludeSelector = crate::coverage::Condition;

/// 003 data-model.md `MentionsConfig` (`[mentions]`, contracts/syntax.md). Without the table
/// only address mentions are reported, with no suggested type.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MentionsConfig {
    /// `MentionsConfig.addresses`: suggested reference type for address and name mentions.
    pub addresses: Option<String>,
    /// `MentionsConfig.terms`: enables term mentions; suggested type for them.
    pub terms: Option<String>,
    /// `MentionsConfig.names`: frontmatter fields whose values name their document, with
    /// where they are matched and how case is compared (006 FR-027; the 003 string form is a
    /// [`NameSource`] with scope [`Scope::All`] and case [`CaseRule::Exact`]).
    pub names: Vec<NameSource>,
    /// 007 `MentionsConfig.path_roots`: sub-project directories that path mentions in files
    /// below them resolve against (contracts/schema-toml.md); sorted by `dir`, empty by
    /// default.
    pub path_roots: Vec<PathRoot>,
    /// 008 FR-014 `MentionsConfig.unresolved_paths`: whether unresolved and ambiguous paths are
    /// validation findings (`"finding"`) or listed only (`"advisory"`, the default).
    pub unresolved_paths: PathRule,
    /// 008 US4 (FR-030): the `{ headings = true, scope?, case? }` entry of `names`: anchored
    /// sections carry their heading title as a name. `None` without such an entry. Kept apart
    /// from the field sources of `names`, which it never changes.
    pub headings: Option<HeadingNames>,
    /// 008 US4 (FR-033): `code_spans = true`: a code span holding exactly an ID, key, name or
    /// term is a mention.
    pub code_spans: bool,
    /// 011 `MentionsConfig.quiet_terms` (FR-024): declared terms whose mentions are not reported,
    /// as written, in file order; empty by default. Matched as declared terms are
    /// (`validate::terms::normalize_term`); needs `terms`.
    pub quiet_terms: Vec<String>,
    /// 011 `MentionsConfig.quiet_terms_line` (research R5): the line of the `quiet_terms` key in
    /// plumb.toml, from the spanned parse; set (non-zero) only when `quiet_terms` is non-empty.
    pub quiet_terms_line: u32,
    /// 012 data-model.md `MentionsConfig.quiet_names` (FR-012): carried name values whose
    /// mentions are not reported, as written, in file order; empty by default. Needs a `names`
    /// entry (a field or `{ headings = true }`).
    pub quiet_names: Vec<String>,
    /// 012 `MentionsConfig.quiet_names_line`: the line of the `quiet_names` key in plumb.toml,
    /// from the spanned parse; set (non-zero) only when `quiet_names` is non-empty.
    pub quiet_names_line: u32,
}

/// 008 US4 data-model.md `NameSource::Headings`: where heading titles are matched and how case
/// is compared (006's `scope` and `case`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HeadingNames {
    pub scope: Scope,
    pub case: CaseRule,
}

/// 008 data-model.md `PathRule` (`[mentions] unresolved_paths`, spec FR-014).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PathRule {
    /// Unresolved and ambiguous paths are advisory mention output only.
    #[default]
    Advisory,
    /// They are also the findings `path.unresolved` and `path.ambiguous`.
    Finding,
}

/// 007 data-model.md `PathRoot` (`[mentions] path_roots`): a directory of the corpus whose
/// files write paths relative to it, and the required description (Principle II).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PathRoot {
    /// One or more `/`-separated segments, no leading or trailing `/`.
    pub dir: String,
    pub description: String,
}

impl MentionsConfig {
    /// The name fields, in configuration order.
    pub fn name_fields(&self) -> impl Iterator<Item = &str> {
        self.names.iter().map(|n| n.field.as_str())
    }
}

/// 006 data-model.md `NameSource`: a name field, the files where its values are matched, and
/// the case rule.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NameSource {
    pub field: String,
    pub scope: Scope,
    pub case: CaseRule,
}

impl NameSource {
    /// The 003 string form: whole corpus, exact.
    pub fn exact(field: &str) -> NameSource {
        NameSource {
            field: field.to_string(),
            scope: Scope::All,
            case: CaseRule::Exact,
        }
    }
}

/// 006 data-model.md `Scope` (contracts/schema-toml.md "Scope lists"): the mentioning files a
/// name source or numbering applies to. Compiled by [`crate::scope`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Scope {
    /// No `scope` key: the whole corpus.
    #[default]
    All,
    /// A file is in scope when its corpus path matches one of `globs` (`[corpus]` glob syntax)
    /// or its document type is one of `doc_types` (`type:<doc_type>`).
    Listed {
        globs: Vec<String>,
        doc_types: BTreeSet<String>,
    },
}

/// 006 data-model.md `CaseRule`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CaseRule {
    /// Byte-exact (the default).
    #[default]
    Exact,
    /// Names: 001 term normalization on both sides; numbering keys: ASCII case folding only,
    /// never Unicode-aware (research R6).
    Ignore,
}

/// 006 data-model.md `Numbering` (`[numberings.<name>]`, contracts/schema-toml.md). `pattern`
/// is the validated subset, compiled by [`crate::numbering`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Numbering {
    pub name: String,
    pub description: String,
    pub pattern: String,
    /// Document IDs that define keys (an unknown one is the finding
    /// `numbering.unknown-register`).
    pub registers: BTreeSet<String>,
    /// Document types whose documents define keys.
    pub register_types: BTreeSet<String>,
    pub scope: Scope,
    pub case: CaseRule,
    pub undefined: UndefinedRule,
    /// US6: table-row and list-item definitions are entries.
    pub entries: bool,
    /// 007 `Numbering.forms`: the block forms that can define keys; default
    /// [`DefiningForm::DEFAULT`] when the key is absent.
    pub forms: BTreeSet<DefiningForm>,
    /// 007 `Numbering.sections`: section addresses `<doc-id>#<anchor>`; for a register named
    /// by one of them, only blocks inside a named section define keys. Empty: no restriction.
    pub sections: BTreeSet<crate::model::Address>,
    /// 008 `Numbering.binds` (FR-020): the regions where this numbering's keys are the ones
    /// meant, in the order written; empty when the key is absent.
    pub binds: Vec<BindEntry>,
    /// 008 `Numbering.ambiguous` (FR-025).
    pub ambiguous: AmbiguousRule,
}

/// 008 data-model.md `BindEntry`: one entry of `binds`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BindEntry {
    /// A corpus path glob (`[corpus]` glob syntax).
    Glob(String),
    /// `type:<doc_type>`: the documents of a declared type.
    Type(String),
    /// `doc:<doc-id>`: one document.
    Doc(String),
    /// `doc:<doc-id>#<anchor>`: one section.
    Section(crate::model::Address),
}

impl BindEntry {
    /// The entry as written in `plumb.toml`.
    pub fn as_written(&self) -> String {
        match self {
            BindEntry::Glob(g) => g.clone(),
            BindEntry::Type(t) => format!("type:{t}"),
            BindEntry::Doc(id) => format!("doc:{id}"),
            BindEntry::Section(a) => format!("doc:{a}"),
        }
    }
}

/// 008 `Numbering.ambiguous` (FR-025).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AmbiguousRule {
    /// Ambiguous citations are listed only (006).
    #[default]
    Advisory,
    /// Ambiguous citations with a candidate of this numbering are `citation.ambiguous`
    /// findings.
    Finding,
}

/// 007 data-model.md `DefiningForm`: a block form that can define a key in a register. The
/// declaration order is the order of contracts/schema-toml.md (and of the guide).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DefiningForm {
    /// A top-level table row (not the header row) whose first cell starts with the key.
    TableRow,
    /// A top-level list item whose first paragraph starts with the key.
    ListItem,
    /// A heading of level 2–6 that starts with the key.
    Heading,
    /// A top-level paragraph whose first inline element is emphasis or strong emphasis whose
    /// text starts with the key, or (0.1.4) whose first line starts with strong emphasis (a
    /// title) and whose second line starts with such emphasis (opt-in).
    EmphasisLine,
}

impl DefiningForm {
    /// Every form, in contract order.
    pub const ALL: [DefiningForm; 4] = [
        DefiningForm::TableRow,
        DefiningForm::ListItem,
        DefiningForm::Heading,
        DefiningForm::EmphasisLine,
    ];

    /// The forms of a numbering without `forms` (006/FR-031).
    pub const DEFAULT: [DefiningForm; 3] = [
        DefiningForm::TableRow,
        DefiningForm::ListItem,
        DefiningForm::Heading,
    ];

    /// The default set as a [`BTreeSet`].
    pub fn default_set() -> BTreeSet<DefiningForm> {
        DefiningForm::DEFAULT.into_iter().collect()
    }

    /// The name as written in `plumb.toml`.
    pub fn as_str(self) -> &'static str {
        match self {
            DefiningForm::TableRow => "table-row",
            DefiningForm::ListItem => "list-item",
            DefiningForm::Heading => "heading",
            DefiningForm::EmphasisLine => "emphasis-line",
        }
    }

    /// The form named `name` in `plumb.toml`, if any.
    pub fn from_name(name: &str) -> Option<DefiningForm> {
        DefiningForm::ALL.into_iter().find(|f| f.as_str() == name)
    }
}

/// 006 `Numbering.undefined` (FR-034).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UndefinedRule {
    /// Undefined citations are advisory output only.
    #[default]
    Advisory,
    /// Undefined citations are also `citation.undefined` findings.
    Finding,
}

/// Which files belong to the corpus (glob patterns relative to the corpus root).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CorpusDef {
    pub include: Vec<String>,
    pub exclude: Vec<String>,
    /// 012 data-model.md `CorpusDef.generated` (FR-040): globs of generated files (read, never
    /// written by plumb), as written, in file order; empty by default.
    pub generated: Vec<String>,
    /// 012 `CorpusDef.generated_line`: the line of the `generated` key in plumb.toml, from the
    /// spanned parse; set (non-zero) only when `generated` is non-empty.
    pub generated_line: u32,
}

/// data-model.md `IdFormat`: ID = `<id_prefix>-<slug>`, slug at most `slug_max_len` bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IdFormat {
    pub slug_max_len: usize,
}

/// data-model.md `AnchorFormat`: anchors follow the slug grammar, at most `max_len` bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AnchorFormat {
    pub max_len: usize,
}

/// data-model.md `TermsDef`: the frontmatter field that declares terms.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TermsDef {
    pub field: String,
    pub description: String,
}

/// data-model.md `DocType`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DocType {
    pub name: String,
    pub description: String,
    /// Unique across doc types.
    pub id_prefix: String,
    /// Where `plumb new` creates files of this type.
    pub dir: String,
    pub fields: BTreeMap<String, FieldDef>,
}

/// data-model.md `FieldDef`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldDef {
    pub name: String,
    pub description: String,
    pub required: bool,
    pub kind: FieldKind,
}

/// data-model.md `FieldDef.kind`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FieldKind {
    String,
    StringList,
    /// `YYYY-MM-DD`.
    Date,
    Enum(Vec<String>),
}

/// data-model.md `RefType`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RefType {
    pub name: String,
    pub description: String,
    pub class: RefClass,
    /// Default `false`: cycles through this type are errors (FR-018a).
    pub allow_cycles: bool,
    /// 012 data-model.md `RefType.replaces` (FR-050): a resolved reference of this type states
    /// that its source replaces its target. Default `false`.
    pub replaces: bool,
}

/// data-model.md `RefType.class`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum RefClass {
    Hard,
    Soft,
}

impl RefClass {
    pub fn as_str(self) -> &'static str {
        match self {
            RefClass::Hard => "hard",
            RefClass::Soft => "soft",
        }
    }
}

/// data-model.md `Constraint`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Constraint {
    pub description: String,
    pub from: String,
    pub to: String,
    pub selector: Selector,
    pub kind: ConstraintKind,
}

/// data-model.md `Constraint.selector`: a reference type name or a class.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Selector {
    RefType(String),
    Class(RefClass),
}

/// data-model.md `Constraint.kind`: exactly one of `min`, `max`, `forbid`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConstraintKind {
    Min(u32),
    Max(u32),
    Forbid,
}

/// Frontmatter keys that no doc type may declare as a field (contracts/schema-toml.md).
pub const RESERVED_FIELDS: [&str; 3] = ["id", "type", "refs"];

impl Schema {
    /// Names reserved for frontmatter: `id`, `type`, `refs` and the terms field.
    pub fn is_reserved_field(&self, name: &str) -> bool {
        RESERVED_FIELDS.contains(&name) || self.terms.as_ref().is_some_and(|t| t.field == name)
    }
}
