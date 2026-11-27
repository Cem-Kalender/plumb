//! The schema model (`plumb.toml`): the single source of truth (Principle II).
//! See data-model.md "Schema" and contracts/schema-toml.md.

mod parse;

use std::collections::BTreeMap;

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
}

/// 003 data-model.md `MentionsConfig` (`[mentions]`, contracts/syntax.md). Without the table
/// only address mentions are reported, with no suggested type.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MentionsConfig {
    /// `MentionsConfig.addresses`: suggested reference type for address and name mentions.
    pub addresses: Option<String>,
    /// `MentionsConfig.terms`: enables term mentions; suggested type for them.
    pub terms: Option<String>,
    /// `MentionsConfig.names`: frontmatter fields whose values name their document.
    pub names: Vec<String>,
}

/// Which files belong to the corpus (glob patterns relative to the corpus root).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CorpusDef {
    pub include: Vec<String>,
    pub exclude: Vec<String>,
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
