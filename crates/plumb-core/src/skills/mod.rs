//! The shipped skills (009 spec FR-020, FR-021, FR-026; contracts/skills.md; research R5):
//! workflow skills embedded in the binary, independent of any schema. Each source is a markdown
//! file of this module; a line that is exactly one of the directives `{{preamble}}`,
//! `{{workflow}}`, `{{rules}}` or `{{mention-review}}` expands to the named text, which
//! `guide.rs` uses too (one source per passage). No other templating exists.
//!
//! [`list`] and [`body`] are the only producers: `plumb skill`, the MCP `skill` tool and the
//! `docs/onboarding.md` test all call them.

/// data-model.md `Skill`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Skill {
    /// The name (`onboard` …); installed as `plumb-<name>`.
    pub name: &'static str,
    /// What the skill does and when to use it.
    pub description: &'static str,
    /// The markdown source with fragment directives.
    pub source: &'static str,
}

/// The registry, in registry order (contracts/skills.md "Order"). US3 adds `relate`, `edit` and
/// `maintain`.
pub const SKILLS: [Skill; 1] = [Skill {
    name: "onboard",
    description: "Set up plumb in a repository: draft plumb.toml, decide the draft, give files IDs, link the documents, lock, and connect the agent. Use when a repository has markdown documentation and no plumb.toml, when plumb reports no-corpus, or when asked to set up plumb.",
    source: include_str!("onboard.md"),
}];

/// FR-021's first rule (US3 adds the install check).
pub const PREAMBLE: &str = "This skill covers plumb's workflow. If the repository has plumb's \
own skill (a skill named `plumb`, written by `plumb guide` or `plumb plugin`), it is the \
authority on document types, fields, reference types and syntax; if not, \
`plumb guide --out <file outside the repository>` writes it once `plumb.toml` exists.";

/// `SkillResult.skills` entry.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct SkillEntry {
    pub name: String,
    pub description: String,
}

/// data-model.md `SkillResult`: the `result` of `plumb skill` (`schemas/skill.schema.json`).
/// Every member is optional; only the current mode's members are non-null (list: `skills`;
/// one skill: `name` and `body`).
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct SkillResult {
    /// The skills in registry order (list).
    pub skills: Option<Vec<SkillEntry>>,
    /// The skill printed.
    pub name: Option<String>,
    /// Its body, byte-equal to the text output of `plumb skill <name>`.
    pub body: Option<String>,
}

impl SkillResult {
    /// The list result.
    pub fn listing() -> SkillResult {
        SkillResult {
            skills: Some(
                list()
                    .iter()
                    .map(|s| SkillEntry {
                        name: s.name.to_string(),
                        description: s.description.to_string(),
                    })
                    .collect(),
            ),
            ..SkillResult::default()
        }
    }

    /// The result for one skill, `None` for an unknown name.
    pub fn one(name: &str) -> Option<SkillResult> {
        body(name).map(|b| SkillResult {
            name: Some(name.to_string()),
            body: Some(b),
            ..SkillResult::default()
        })
    }
}

/// Every shipped skill, in registry order.
pub fn list() -> &'static [Skill] {
    &SKILLS
}

/// The skill named `name`.
pub fn get(name: &str) -> Option<&'static Skill> {
    SKILLS.iter().find(|s| s.name == name)
}

/// The body of the skill named `name`: its source with every directive expanded.
pub fn body(name: &str) -> Option<String> {
    get(name).map(|s| expand(s.source))
}

/// The text a directive line expands to, without trailing newlines.
fn fragment(directive: &str) -> Option<String> {
    let text = match directive {
        "{{preamble}}" => PREAMBLE.to_string(),
        "{{workflow}}" => crate::guide::WORKFLOW.to_string(),
        "{{rules}}" => crate::guide::RULES.to_string(),
        "{{mention-review}}" => crate::guide::Access::Mcp
            .mention_review_steps()
            .iter()
            .map(|step| format!("- {step}"))
            .collect::<Vec<_>>()
            .join("\n"),
        _ => return None,
    };
    Some(text.trim_end_matches('\n').to_string())
}

/// Expand every directive line of `source`; every other line stays as written.
pub fn expand(source: &str) -> String {
    let mut out = String::with_capacity(source.len() * 2);
    for line in source.split_inclusive('\n') {
        let (text, end) = match line.strip_suffix('\n') {
            Some(t) => (t, "\n"),
            None => (line, ""),
        };
        match fragment(text) {
            Some(f) => {
                out.push_str(&f);
                out.push_str(end);
            }
            None => out.push_str(line),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn directives_expand_to_their_shared_text() {
        let src = "# plumb: test\n\n{{preamble}}\n\n{{workflow}}\n\n{{rules}}\n\n{{mention-review}}\ntail {{rules}}\n";
        let out = expand(src);
        let review = crate::guide::Access::Mcp.mention_review_steps();
        let want = format!(
            "# plumb: test\n\n{PREAMBLE}\n\n{}\n\n{}\n\n- {}\n- {}\n- {}\ntail {{{{rules}}}}\n",
            crate::guide::WORKFLOW.trim_end(),
            crate::guide::RULES.trim_end(),
            review[0],
            review[1],
            review[2],
        );
        assert_eq!(out, want);
        // The shipped wording names both the CLI command and the MCP tool.
        assert!(out.contains("`plumb mentions --review > review.jsonl` (MCP: `mentions`"));
    }

    #[test]
    fn a_line_that_only_contains_a_directive_expands() {
        assert_eq!(expand(" {{preamble}}\n"), " {{preamble}}\n");
        assert_eq!(expand("{{unknown}}\n"), "{{unknown}}\n");
        assert_eq!(expand("{{preamble}}"), PREAMBLE);
    }

    #[test]
    fn registry_order_and_lookup() {
        let names: Vec<&str> = list().iter().map(|s| s.name).collect();
        assert_eq!(names, ["onboard"]);
        assert!(body("nothing").is_none());
        let onboard = body("onboard").unwrap();
        assert!(onboard.starts_with(&format!("# plumb: onboarding\n\n{PREAMBLE}\n")));
        assert!(!onboard.contains("{{"));
    }
}
