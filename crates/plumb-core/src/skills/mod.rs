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

/// The registry, in registry order (contracts/skills.md "Order"; 010 adds `discover` after
/// `relate`, contracts/cli.md "Shipped skill").
pub const SKILLS: [Skill; 5] = [
    Skill {
        name: "onboard",
        description: "Set up plumb in a repository: draft plumb.toml, decide the draft, give files IDs, link the documents, lock, and connect the agent. Use when a repository has markdown documentation and no plumb.toml, when plumb reports no-corpus, or when asked to set up plumb.",
        source: include_str!("onboard.md"),
    },
    Skill {
        name: "relate",
        description: "Connect the documents of a plumb knowledge base: declare hard or soft references, decide unlinked mentions, record what is not a link, and find gaps with coverage and the reference profile. Use when a document is new, when text names another document without a reference, after importing material, or when asked how documents relate.",
        source: include_str!("relate.md"),
    },
    Skill {
        name: "discover",
        description: "Find the references the text does not state: rank candidate sections with plumb related, read both ends, judge each pair with a rubric, have an independent check confirm it, then anchor and link it or record that it is not related. Use after a document is new or changed, when asked which documents should be linked, or to find missing references across a knowledge base.",
        source: include_str!("discover.md"),
    },
    Skill {
        name: "edit",
        description: "Edit the documents of a plumb knowledge base consistently: requirements before an edit, impact after it, every stale dependent updated, acknowledged or escalated, and the completion check before finishing. Use whenever you create, change, move or delete a document in a repository with plumb.toml.",
        source: include_str!("edit.md"),
    },
    Skill {
        name: "maintain",
        description: "Maintain a plumb knowledge base: catch staleness from changes made elsewhere, change plumb.toml, rename IDs, keep the lock and record files in order, upgrade plumb, run it in CI, and show the knowledge base to people. Use for work on the knowledge base as a whole rather than on one document.",
        source: include_str!("maintain.md"),
    },
];

/// FR-021's two rules: the repository skill is the authority on the schema, and an installed
/// copy is checked against the binary once per session.
pub const PREAMBLE: &str = "This skill covers plumb's workflow. If the repository has plumb's \
own skill (a skill named `plumb`, written by `plumb guide` or `plumb plugin`), it is the \
authority on document types, fields, reference types and syntax; if not, \
`plumb guide --out <file outside the repository>` writes it once `plumb.toml` exists. If you \
read this from an installed skill file, run `plumb skill --install --check` once per session; on \
exit 1 run `plumb skill --install` (on exit 5, tell the user the file it names) and read the \
skill again.";

/// `SkillResult.skills` entry.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct SkillEntry {
    pub name: String,
    pub description: String,
}

/// data-model.md `SkillResult`: the `result` of `plumb skill` (`schemas/skill.schema.json`).
/// Every member is optional; only the current mode's members are non-null (list: `skills`;
/// one skill: `name` and `body`; install: `files`, plus `check` with `--check`).
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct SkillResult {
    /// The skills in registry order (list).
    pub skills: Option<Vec<SkillEntry>>,
    /// The skill printed.
    pub name: Option<String>,
    /// Its body, byte-equal to the text output of `plumb skill <name>`.
    pub body: Option<String>,
    /// Install: every planned file, folders in byte order, then paths in byte order.
    pub files: Option<Vec<InstallFile>>,
    /// Install with `--check`: whether every installed file matches; `null` when writing.
    pub check: Option<crate::guide::CheckStatus>,
}

/// One file of an install plan (`SkillResult.files`).
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct InstallFile {
    /// Relative to the home directory, with `/` (e.g. `.agents/skills/plumb-edit/SKILL.md`).
    pub path: String,
    pub action: InstallAction,
}

/// What install did, or what `--check` found (data-model.md install `action`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum InstallAction {
    /// Install wrote the file (it was missing or differed).
    Written,
    /// The file already matched (install and `--check`).
    Unchanged,
    /// Install removed a plumb-written skill that is no longer shipped.
    Removed,
    /// `--check`: the file differs from what install writes.
    Differs,
    /// `--check`: the file is missing.
    Missing,
    /// `--check`: install would remove the file.
    Remove,
}

impl InstallAction {
    /// The name in output (`written` …).
    pub fn as_str(self) -> &'static str {
        match self {
            InstallAction::Written => "written",
            InstallAction::Unchanged => "unchanged",
            InstallAction::Removed => "removed",
            InstallAction::Differs => "differs",
            InstallAction::Missing => "missing",
            InstallAction::Remove => "remove",
        }
    }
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

/// The frontmatter key and value that mark a `SKILL.md` as plumb's (research R7).
pub const GENERATOR: &str = "plumb";

/// The installed `SKILL.md` of the skill `name` (contracts/skills.md "Installed file"):
/// frontmatter with `name: plumb-<name>`, the description and plumb's `metadata`, then the body.
pub fn install_file(name: &str, version: &str) -> Option<String> {
    let skill = get(name)?;
    Some(format!(
        "---\nname: plumb-{name}\ndescription: {}\nmetadata:\n  generator: {GENERATOR}\n  plumb-version: {}\n---\n{}",
        yaml_string(skill.description),
        yaml_string(version),
        expand(skill.source)
    ))
}

/// A double-quoted YAML string.
fn yaml_string(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if c.is_control() => out.push_str(&format!("\\u{:04X}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Whether `text` is a `SKILL.md` that plumb wrote: its frontmatter has
/// `metadata.generator: plumb` (research R7).
pub fn is_plumb_owned(text: &str) -> bool {
    let text = crate::normalize(text);
    let Some(block) = crate::parse::markdown::frontmatter_only(&text) else {
        return false;
    };
    let (root, _) = crate::parse::frontmatter::parse_frontmatter(&block.text, block.first_line);
    root.as_ref()
        .and_then(|r| r.get("metadata"))
        .and_then(|m| m.value.get("generator"))
        .and_then(|g| g.value.as_str())
        == Some(GENERATOR)
}

/// What install finds at a `<folder>/plumb-*/SKILL.md` path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Found {
    /// A regular file with this UTF-8 text.
    File(String),
    /// `SKILL.md` is not a regular UTF-8 file: a symbolic link, a folder, or not UTF-8.
    Other,
    /// The `plumb-<name>` entry itself is not a folder (a file or a symbolic link).
    NotFolder,
}

/// Why a target is refused (`skill-foreign`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ForeignKind {
    /// A regular `SKILL.md` without `metadata.generator: plumb`.
    NotPlumbs,
    /// `SKILL.md` is a symbolic link, a folder or not UTF-8.
    NotRegular,
    /// The `plumb-<name>` entry is a file or a symbolic link; its path is the entry's.
    NotFolder,
}

/// One refused target.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Foreign {
    /// Relative to the home, with `/`: the `SKILL.md`, or the `plumb-<name>` entry for
    /// [`ForeignKind::NotFolder`].
    pub path: String,
    pub kind: ForeignKind,
}

/// The install plan (research R7): every target, and every refusal, before any write.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InstallPlan {
    /// Every file, sorted by path (folders in byte order, then paths in byte order).
    pub files: Vec<InstallFile>,
    /// The text to write for each `written` file, by path.
    pub writes: Vec<(String, String)>,
    /// Targets plumb did not write (`skill-foreign`), in byte order of their paths. When any
    /// exists, nothing is written.
    pub foreign: Vec<Foreign>,
}

impl InstallPlan {
    /// `--check`: whether every file matches.
    pub fn matches(&self) -> bool {
        self.files
            .iter()
            .all(|f| f.action == InstallAction::Unchanged)
    }
}

/// Plan an install into `folders` (relative to the home, with `/`). `found` holds every
/// existing `<folder>/plumb-*/SKILL.md` (relative path → what is there); its order does not
/// matter. With `check`, the actions are the `--check` ones (`differs`, `missing`, `remove`).
pub fn plan_install(
    folders: &[&str],
    found: &[(String, Found)],
    version: &str,
    check: bool,
) -> InstallPlan {
    let found: std::collections::BTreeMap<&str, &Found> =
        found.iter().map(|(p, f)| (p.as_str(), f)).collect();
    let mut plan = InstallPlan::default();
    let mut shipped = std::collections::BTreeSet::new();
    for folder in folders {
        for skill in list() {
            let path = format!("{folder}/plumb-{}/SKILL.md", skill.name);
            let text = install_file(skill.name, version).expect("a registered skill");
            let action = match found.get(path.as_str()) {
                None if check => InstallAction::Missing,
                None => InstallAction::Written,
                Some(Found::File(t)) if is_plumb_owned(t) => {
                    if crate::normalize(t) == text {
                        InstallAction::Unchanged
                    } else if check {
                        InstallAction::Differs
                    } else {
                        InstallAction::Written
                    }
                }
                Some(f) => {
                    let (fpath, kind) = match f {
                        Found::File(_) => (path.clone(), ForeignKind::NotPlumbs),
                        Found::Other => (path.clone(), ForeignKind::NotRegular),
                        Found::NotFolder => (
                            path.trim_end_matches("/SKILL.md").to_string(),
                            ForeignKind::NotFolder,
                        ),
                    };
                    plan.foreign.push(Foreign { path: fpath, kind });
                    shipped.insert(path.clone());
                    continue;
                }
            };
            if action == InstallAction::Written {
                plan.writes.push((path.clone(), text));
            }
            shipped.insert(path.clone());
            plan.files.push(InstallFile { path, action });
        }
    }
    for (path, f) in &found {
        let in_folder = folders.iter().any(|d| {
            path.strip_prefix(d)
                .and_then(|r| r.strip_prefix("/plumb-"))
                .is_some_and(|r| r.ends_with("/SKILL.md") && !r[..r.len() - 9].contains('/'))
        });
        if !in_folder || shipped.contains(*path) {
            continue;
        }
        if let Found::File(t) = f
            && is_plumb_owned(t)
        {
            plan.files.push(InstallFile {
                path: path.to_string(),
                action: if check {
                    InstallAction::Remove
                } else {
                    InstallAction::Removed
                },
            });
        }
    }
    plan.files.sort_by(|a, b| a.path.cmp(&b.path));
    plan.foreign.sort();
    plan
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
        assert_eq!(names, ["onboard", "relate", "discover", "edit", "maintain"]);
        assert!(body("nothing").is_none());
        let onboard = body("onboard").unwrap();
        assert!(onboard.starts_with(&format!("# plumb: onboarding\n\n{PREAMBLE}\n")));
        assert!(!onboard.contains("{{"));
    }

    #[test]
    fn installed_file_has_plumbs_frontmatter_then_the_body() {
        let f = install_file("onboard", "9.8.7").unwrap();
        let head = format!(
            "---\nname: plumb-onboard\ndescription: \"{}\"\nmetadata:\n  generator: plumb\n  plumb-version: \"9.8.7\"\n---\n",
            SKILLS[0].description
        );
        assert_eq!(f, format!("{head}{}", body("onboard").unwrap()));
        assert!(is_plumb_owned(&f));
        assert!(install_file("nothing", "1").is_none());
        assert_eq!(yaml_string("a\"b\\c\u{1}"), "\"a\\\"b\\\\c\\u0001\"");
    }

    #[test]
    fn ownership_needs_metadata_generator_plumb() {
        assert!(is_plumb_owned(
            "---\nname: x\nmetadata:\n  generator: plumb\n---\n# x\n"
        ));
        assert!(is_plumb_owned(
            "---\r\nmetadata:\r\n  generator: \"plumb\"\r\n---\r\n"
        ));
        for foreign in [
            "# no frontmatter\n",
            "---\nname: plumb-edit\n---\n",
            "---\ngenerator: plumb\n---\n",
            "---\nmetadata:\n  generator: someone\n---\n",
            "---\nmetadata: plumb\n---\n",
            "---\nmetadata: [unclosed\n---\n",
        ] {
            assert!(!is_plumb_owned(foreign), "{foreign}");
        }
    }

    #[test]
    fn plan_writes_keeps_removes_and_refuses() {
        let v = "1.0.0";
        let names: Vec<&str> = list().iter().map(|s| s.name).collect();
        // Empty home: every target is written, in path order.
        let p = plan_install(&[".b", ".a"], &[], v, false);
        let mut want: Vec<String> = Vec::new();
        for d in [".a", ".b"] {
            let mut n = names.clone();
            n.sort();
            want.extend(n.iter().map(|n| format!("{d}/plumb-{n}/SKILL.md")));
        }
        assert_eq!(
            p.files.iter().map(|f| f.path.clone()).collect::<Vec<_>>(),
            want
        );
        assert!(p.files.iter().all(|f| f.action == InstallAction::Written));
        assert_eq!(p.writes.len(), want.len());
        assert!(p.foreign.is_empty());
        // Check on an empty home: every file missing.
        let c = plan_install(&[".a"], &[], v, true);
        assert!(c.files.iter().all(|f| f.action == InstallAction::Missing));
        assert!(!c.matches() && c.writes.is_empty());

        let current = install_file("onboard", v).unwrap();
        let old = install_file("onboard", "0.0.1").unwrap();
        let found = vec![
            (
                ".a/plumb-gone/SKILL.md".to_string(),
                Found::File(old.clone()),
            ),
            (
                ".a/plumb-onboard/SKILL.md".to_string(),
                Found::File(current),
            ),
            (
                ".a/plumb-mine/SKILL.md".to_string(),
                Found::File("# mine\n".into()),
            ),
            (".b/plumb-onboard/SKILL.md".to_string(), Found::File(old)),
        ];
        let p = plan_install(&[".a", ".b"], &found, v, false);
        let get = |path: &str| p.files.iter().find(|f| f.path == path).map(|f| f.action);
        assert_eq!(get(".a/plumb-gone/SKILL.md"), Some(InstallAction::Removed));
        assert_eq!(
            get(".a/plumb-onboard/SKILL.md"),
            Some(InstallAction::Unchanged)
        );
        assert_eq!(get(".a/plumb-mine/SKILL.md"), None);
        assert_eq!(
            get(".b/plumb-onboard/SKILL.md"),
            Some(InstallAction::Written)
        );
        let c = plan_install(&[".a", ".b"], &found, v, true);
        let get = |path: &str| c.files.iter().find(|f| f.path == path).map(|f| f.action);
        assert_eq!(get(".a/plumb-gone/SKILL.md"), Some(InstallAction::Remove));
        assert_eq!(
            get(".b/plumb-onboard/SKILL.md"),
            Some(InstallAction::Differs)
        );
        assert!(c.writes.is_empty());

        // A target plumb did not write: refused, listed in byte order.
        let found = vec![
            (".b/plumb-onboard/SKILL.md".to_string(), Found::Other),
            (".b/plumb-relate/SKILL.md".to_string(), Found::NotFolder),
            (
                ".a/plumb-onboard/SKILL.md".to_string(),
                Found::File("# mine\n".into()),
            ),
        ];
        for check in [false, true] {
            let p = plan_install(&[".a", ".b"], &found, v, check);
            let got: Vec<(&str, ForeignKind)> = p
                .foreign
                .iter()
                .map(|f| (f.path.as_str(), f.kind))
                .collect();
            assert_eq!(
                got,
                [
                    (".a/plumb-onboard/SKILL.md", ForeignKind::NotPlumbs),
                    (".b/plumb-onboard/SKILL.md", ForeignKind::NotRegular),
                    (".b/plumb-relate", ForeignKind::NotFolder),
                ]
            );
        }
    }
}
