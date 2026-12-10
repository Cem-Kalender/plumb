//! Findings and their stable rule codes (contracts/findings.md, data-model.md `Finding`).

use serde::{Serialize, Serializer};

use crate::model::{Location, RelPath};

/// Stable rule codes. Codes are only ever added, never renamed or reused (Principle IV).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RuleCode {
    FileEncoding,
    FrontmatterMissing,
    FrontmatterMalformed,
    FrontmatterUnsupported,
    FrontmatterDuplicateKey,
    FieldMissing,
    FieldInvalid,
    FieldUnknown,
    IdMissing,
    IdFormat,
    IdDuplicate,
    TypeMissing,
    TypeUnknown,
    RefUnknownTarget,
    RefAmbiguousTarget,
    RefDeletedTarget,
    RefUnknownAnchor,
    RefUnknownType,
    RefMalformed,
    RefSelf,
    MarkerMalformed,
    MarkerMisplaced,
    MarkerLevel1,
    AnchorFormat,
    AnchorMultiple,
    AnchorRequired,
    AnchorDuplicate,
    ConstraintMin,
    ConstraintMax,
    ConstraintForbid,
    Cycle,
    TermDuplicate,
    AcksNotCanonical,
    AcksConflict,
    AcksMalformed,
    EscalationsNotCanonical,
    EscalationsConflict,
    EscalationsMalformed,
    /// 006 FR-004: a `plumb:` marker inside plumb's managed block (not read).
    MarkerInManagedBlock,
    /// 006 FR-005: damaged managed-block markers.
    ManagedBlockDamaged,
    /// 006 FR-031: a key defined twice in one register.
    NumberingDuplicate,
    /// 006 FR-030: a numbering's register ID names no document.
    NumberingUnknownRegister,
    /// 006 FR-034: an undefined citation of a numbering with `undefined = "finding"`.
    CitationUndefined,
    /// 007 FR-003: a `sections` address of a numbering names no section of one of its
    /// registers.
    NumberingUnknownSection,
    /// 007 FR-022: a `[mentions] path_roots` directory contains no corpus file.
    PathRootUnknown,
    /// 009 FR-007: a `draft` entry of `plumb.toml` that is not decided yet.
    SchemaDraft,
    /// 008 FR-024: a `binds` entry of a numbering names no part of the corpus.
    NumberingUnknownBind,
    /// 008 FR-025: an ambiguous key citation with a candidate of a numbering with
    /// `ambiguous = "finding"`.
    CitationAmbiguous,
    /// 008 FR-014: a path naming no corpus file, with `unresolved_paths = "finding"`.
    PathUnresolved,
    /// 008 FR-014: a path whose nearest file is the mentioning file while a farther reading
    /// names another (a self tie), with `unresolved_paths = "finding"`.
    PathAmbiguous,
    /// 011 FR-024: a `[mentions] quiet_terms` entry that no document declares.
    QuietTermUnknown,
    /// 012 FR-012: a `[mentions] quiet_names` entry that no item carries under any `names`
    /// source's case rule.
    QuietNameUnknown,
    /// 012 FR-043: a plumb marker inside a file matched by `[corpus] generated`.
    GeneratedMarker,
    /// 012 FR-044: a `[corpus] generated` glob that matches no corpus file.
    GeneratedUnknown,
    /// 012 FR-052: a hard reference to a superseded node (the target of a resolved reference
    /// whose type has `replaces = true`).
    RefSuperseded,
    /// 012 FR-042: a write into a generated file. A refusal code only (`Refusal.rule`,
    /// `AnchorRefusal.rule`, the review line refusal, the plugin batch and `plumb guide`), never
    /// a validation finding.
    GeneratedFile,
}

impl RuleCode {
    pub const ALL: [RuleCode; 56] = [
        RuleCode::FileEncoding,
        RuleCode::FrontmatterMissing,
        RuleCode::FrontmatterMalformed,
        RuleCode::FrontmatterUnsupported,
        RuleCode::FrontmatterDuplicateKey,
        RuleCode::FieldMissing,
        RuleCode::FieldInvalid,
        RuleCode::FieldUnknown,
        RuleCode::IdMissing,
        RuleCode::IdFormat,
        RuleCode::IdDuplicate,
        RuleCode::TypeMissing,
        RuleCode::TypeUnknown,
        RuleCode::RefUnknownTarget,
        RuleCode::RefAmbiguousTarget,
        RuleCode::RefDeletedTarget,
        RuleCode::RefUnknownAnchor,
        RuleCode::RefUnknownType,
        RuleCode::RefMalformed,
        RuleCode::RefSelf,
        RuleCode::MarkerMalformed,
        RuleCode::MarkerMisplaced,
        RuleCode::MarkerLevel1,
        RuleCode::AnchorFormat,
        RuleCode::AnchorMultiple,
        RuleCode::AnchorRequired,
        RuleCode::AnchorDuplicate,
        RuleCode::ConstraintMin,
        RuleCode::ConstraintMax,
        RuleCode::ConstraintForbid,
        RuleCode::Cycle,
        RuleCode::TermDuplicate,
        RuleCode::AcksNotCanonical,
        RuleCode::AcksConflict,
        RuleCode::AcksMalformed,
        RuleCode::EscalationsNotCanonical,
        RuleCode::EscalationsConflict,
        RuleCode::EscalationsMalformed,
        RuleCode::MarkerInManagedBlock,
        RuleCode::ManagedBlockDamaged,
        RuleCode::NumberingDuplicate,
        RuleCode::NumberingUnknownRegister,
        RuleCode::CitationUndefined,
        RuleCode::NumberingUnknownSection,
        RuleCode::PathRootUnknown,
        RuleCode::SchemaDraft,
        // 008 US3.
        RuleCode::NumberingUnknownBind,
        RuleCode::CitationAmbiguous,
        RuleCode::PathUnresolved,
        RuleCode::PathAmbiguous,
        // 011 US3.
        RuleCode::QuietTermUnknown,
        // 012.
        RuleCode::QuietNameUnknown,
        RuleCode::GeneratedMarker,
        RuleCode::GeneratedUnknown,
        RuleCode::RefSuperseded,
        RuleCode::GeneratedFile,
    ];

    /// The code as written in output, e.g. `ref.unknown-target`.
    pub fn as_str(self) -> &'static str {
        match self {
            RuleCode::FileEncoding => "file.encoding",
            RuleCode::FrontmatterMissing => "frontmatter.missing",
            RuleCode::FrontmatterMalformed => "frontmatter.malformed",
            RuleCode::FrontmatterUnsupported => "frontmatter.unsupported",
            RuleCode::FrontmatterDuplicateKey => "frontmatter.duplicate-key",
            RuleCode::FieldMissing => "field.missing",
            RuleCode::FieldInvalid => "field.invalid",
            RuleCode::FieldUnknown => "field.unknown",
            RuleCode::IdMissing => "id.missing",
            RuleCode::IdFormat => "id.format",
            RuleCode::IdDuplicate => "id.duplicate",
            RuleCode::TypeMissing => "type.missing",
            RuleCode::TypeUnknown => "type.unknown",
            RuleCode::RefUnknownTarget => "ref.unknown-target",
            RuleCode::RefAmbiguousTarget => "ref.ambiguous-target",
            RuleCode::RefDeletedTarget => "ref.deleted-target",
            RuleCode::RefUnknownAnchor => "ref.unknown-anchor",
            RuleCode::RefUnknownType => "ref.unknown-type",
            RuleCode::RefMalformed => "ref.malformed",
            RuleCode::RefSelf => "ref.self",
            RuleCode::MarkerMalformed => "marker.malformed",
            RuleCode::MarkerMisplaced => "marker.misplaced",
            RuleCode::MarkerLevel1 => "marker.level1",
            RuleCode::AnchorFormat => "anchor.format",
            RuleCode::AnchorMultiple => "anchor.multiple",
            RuleCode::AnchorRequired => "anchor.required",
            RuleCode::AnchorDuplicate => "anchor.duplicate",
            RuleCode::ConstraintMin => "constraint.min",
            RuleCode::ConstraintMax => "constraint.max",
            RuleCode::ConstraintForbid => "constraint.forbid",
            RuleCode::Cycle => "cycle",
            RuleCode::TermDuplicate => "term.duplicate",
            RuleCode::AcksNotCanonical => "acks.not-canonical",
            RuleCode::AcksConflict => "acks.conflict",
            RuleCode::AcksMalformed => "acks.malformed",
            RuleCode::EscalationsNotCanonical => "escalations.not-canonical",
            RuleCode::EscalationsConflict => "escalations.conflict",
            RuleCode::EscalationsMalformed => "escalations.malformed",
            RuleCode::MarkerInManagedBlock => "marker.in-managed-block",
            RuleCode::ManagedBlockDamaged => "managed-block.damaged",
            RuleCode::NumberingDuplicate => "numbering.duplicate",
            RuleCode::NumberingUnknownRegister => "numbering.unknown-register",
            RuleCode::CitationUndefined => "citation.undefined",
            RuleCode::NumberingUnknownSection => "numbering.unknown-section",
            RuleCode::PathRootUnknown => "path-root.unknown",
            RuleCode::SchemaDraft => "schema.draft",
            RuleCode::NumberingUnknownBind => "numbering.unknown-bind",
            RuleCode::CitationAmbiguous => "citation.ambiguous",
            RuleCode::PathUnresolved => "path.unresolved",
            RuleCode::PathAmbiguous => "path.ambiguous",
            RuleCode::QuietTermUnknown => "quiet-term.unknown",
            RuleCode::QuietNameUnknown => "quiet-name.unknown",
            RuleCode::GeneratedMarker => "generated.marker",
            RuleCode::GeneratedUnknown => "generated.unknown",
            RuleCode::RefSuperseded => "ref.superseded",
            RuleCode::GeneratedFile => "generated.file",
        }
    }

    /// Parse a code from its string form.
    pub fn from_str_code(code: &str) -> Option<RuleCode> {
        RuleCode::ALL.into_iter().find(|c| c.as_str() == code)
    }
}

#[cfg(feature = "json-schema")]
impl schemars::JsonSchema for RuleCode {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "RuleCode".into()
    }

    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        let codes: Vec<&str> = RuleCode::ALL.iter().map(|c| c.as_str()).collect();
        schemars::json_schema!({ "type": "string", "enum": codes })
    }
}

impl Serialize for RuleCode {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.as_str())
    }
}

/// A problem found in a file whose location is known before the path is attached
/// (used by the parser; converted to [`Finding`] per document).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Issue {
    pub rule: RuleCode,
    pub line: u32,
    pub value: String,
    pub message: String,
    pub fix: String,
}

impl Issue {
    pub fn new(
        rule: RuleCode,
        line: u32,
        value: impl Into<String>,
        message: impl Into<String>,
        fix: impl Into<String>,
    ) -> Issue {
        Issue {
            rule,
            line,
            value: value.into(),
            message: message.into(),
            fix: fix.into(),
        }
    }

    pub fn at(self, path: &RelPath) -> Finding {
        Finding {
            rule: self.rule,
            path: path.clone(),
            line: self.line,
            value: self.value,
            message: self.message,
            fix: self.fix,
            suggestion: None,
            related: Vec::new(),
            escalation_question: None,
        }
    }
}

/// A validation finding (data-model.md `Finding`). `fix` is always present (FR-010);
/// `suggestion` is a deterministic hint added after findings are final (Principle I).
/// All findings are errors.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct Finding {
    pub rule: RuleCode,
    pub path: RelPath,
    pub line: u32,
    pub value: String,
    pub message: String,
    pub fix: String,
    /// Omitted from JSON when absent (contracts/findings.md: "present when").
    #[serde(skip_serializing_if = "Option::is_none")]
    pub suggestion: Option<String>,
    pub related: Vec<Location>,
    /// 002 (FR-004b): the question of the escalation for this finding's (path, rule, value), or
    /// `null`. An escalated finding is still a finding: counts and exit codes are unchanged.
    pub escalation_question: Option<String>,
}

impl Finding {
    /// Sort key: (`path`, `line`, `rule`, `value`) — data-model.md `Finding`.
    pub fn sort_key(&self) -> (&RelPath, u32, &'static str, &str) {
        (&self.path, self.line, self.rule.as_str(), &self.value)
    }
}

/// Sort findings into their canonical output order.
pub fn sort_findings(findings: &mut [Finding]) {
    findings.sort_by(|a, b| {
        a.sort_key()
            .cmp(&b.sort_key())
            .then_with(|| a.message.cmp(&b.message))
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_round_trip_and_are_unique() {
        let mut seen = std::collections::BTreeSet::new();
        for c in RuleCode::ALL {
            assert!(seen.insert(c.as_str()), "duplicate code {}", c.as_str());
            assert_eq!(RuleCode::from_str_code(c.as_str()), Some(c));
        }
    }

    #[test]
    fn sort_uses_rule_string_not_enum_order() {
        let p = RelPath::new("a.md").unwrap();
        let mut v = vec![
            Issue::new(RuleCode::RefSelf, 3, "x", "m", "f").at(&p),
            Issue::new(RuleCode::AnchorFormat, 3, "x", "m", "f").at(&p),
            Issue::new(RuleCode::Cycle, 2, "x", "m", "f").at(&p),
        ];
        sort_findings(&mut v);
        let codes: Vec<&str> = v.iter().map(|f| f.rule.as_str()).collect();
        assert_eq!(codes, ["cycle", "anchor.format", "ref.self"]);
    }

    #[test]
    fn suggestion_is_omitted_when_absent() {
        let p = RelPath::new("a.md").unwrap();
        let mut f = Issue::new(RuleCode::RefSelf, 1, "x", "m", "f").at(&p);
        assert!(!serde_json::to_string(&f).unwrap().contains("suggestion"));
        f.suggestion = Some("y".into());
        assert!(
            serde_json::to_string(&f)
                .unwrap()
                .contains("\"suggestion\":\"y\"")
        );
    }
}
