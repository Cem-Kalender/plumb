//! Agent guidance (US8, FR-037/FR-038): a Claude Code skill generated from the schema only.
//!
//! Every document type, field, reference type (class and cycle policy), constraint and the
//! terms field come from `plumb.toml`, with their descriptions. The rest is fixed by the
//! contracts, not by the schema: the frontmatter and marker syntax (contracts/markers.md), the
//! commands to run (contracts/cli.md), and 002's workflow with plumb's pair states and decision
//! rules 1–6 (002 FR-048–FR-051: workflow text about plumb's own states, no domain rule). No
//! document type, field or reference type is named unless the schema declares it (Principle II). Output is byte-identical for equal schemas:
//! doc types, fields and reference types in byte order of their names (`BTreeMap`), constraints
//! in their written order.

use std::fmt::Write;
use std::path::Path;

use serde::Serialize;

use crate::schema::{
    Constraint, ConstraintKind, DocType, FieldKind, RefClass, RefType, Schema, Selector,
};

/// Where `plumb guide` writes by default, relative to the corpus root (contracts/cli.md).
pub const DEFAULT_PATH: &str = ".claude/skills/plumb/SKILL.md";

/// `--check` outcome (contracts/output-json.md).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum CheckStatus {
    Match,
    Mismatch,
}

/// The `result` object of `guide` (contracts/output-json.md).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct GuideResult {
    /// The guide file, relative to the corpus root (`..` segments when an explicit `--out`
    /// lies outside it).
    pub path: String,
    /// `null` when the guide was written.
    pub check: Option<CheckStatus>,
    /// 012 FR-042: present only when the write is refused (`generated.file`: the file it would
    /// write is a corpus file matching `[corpus] generated`); exit 1, nothing written.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refused: Option<crate::edit::Refusal>,
}

/// 012 FR-042: `generated.file` when `path` (relative to the corpus root) is a corpus file of
/// `schema` matching `[corpus] generated`; read from the schema's globs only, no corpus read.
/// `named_by_user`: the path came from `--out` (the fix then names another `--out`); otherwise
/// it is [`DEFAULT_PATH`] and the fix says how to write the guide anyway.
pub fn generated_target(
    schema: &Schema,
    path: &str,
    named_by_user: bool,
) -> Option<crate::edit::Refusal> {
    let rel = crate::model::RelPath::new(path).ok()?;
    let corpus_file = crate::scope::CorpusPatterns::compile(&schema.corpus)
        .is_ok_and(|p| p.contains(rel.as_str()));
    (corpus_file && crate::generated_globs(schema).is_match(rel.as_str())).then(|| {
        let fix = if named_by_user {
            "choose another --out".to_string()
        } else {
            format!(
                "pass --out with a path that is not generated, or remove the glob matching {rel} from [corpus] generated"
            )
        };
        let mut r = crate::edit::generated_file(&rel, &fix);
        r.message =
            format!("{rel} is a generated file ([corpus] generated): plumb never writes into it");
        r
    })
}

/// Compare existing guidance with what `schema` generates for `root`. Absent guidance is a
/// mismatch; line endings and a byte-order mark are ignored (a CRLF checkout is not out of
/// date).
pub fn check(schema: &Schema, root: &CorpusRoot, existing: Option<&str>) -> CheckStatus {
    match existing {
        Some(text) if crate::normalize(text) == generate(schema, root) => CheckStatus::Match,
        _ => CheckStatus::Mismatch,
    }
}

/// How the agent reaches plumb (002 FR-048): the tools of the `plumb` MCP server when it is
/// configured (the generated plugin), the CLI otherwise (`plumb guide`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    Cli,
    Mcp,
}

/// What the corpus root in the guide is relative to (FR-031).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RootBase {
    /// The project directory: the directory that contains the guide's `.claude` directory.
    ProjectDir,
    /// The guide file's own directory (a guide written outside any `.claude` directory).
    GuideDir,
    /// The project directory, worded for every host (spec 005 research R12): the copy at
    /// `.agents/skills/plumb/SKILL.md`.
    AgentsProjectDir,
}

/// The corpus root as the guide names it (002 FR-031): a `/`-separated relative path (`.` when
/// it is the base itself) and what it is relative to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CorpusRoot {
    pub path: String,
    pub base: RootBase,
}

impl CorpusRoot {
    /// The guide at the default path below the corpus root: the root is the project directory.
    pub fn default_location() -> CorpusRoot {
        CorpusRoot {
            path: ".".to_string(),
            base: RootBase::ProjectDir,
        }
    }

    /// The corpus root `root` as seen from the guide file `guide` (both absolute, with symbolic
    /// links resolved; lexical, no filesystem access). The base is the parent of the nearest
    /// `.claude` directory above the guide file, or else the guide file's directory.
    pub fn locate(guide: &Path, root: &Path) -> CorpusRoot {
        let dir = guide.parent().unwrap_or(guide);
        let claude = dir
            .ancestors()
            .find(|a| a.file_name().is_some_and(|n| n == ".claude"));
        match claude.and_then(Path::parent) {
            Some(project) => CorpusRoot {
                path: relative_path(root, project),
                base: RootBase::ProjectDir,
            },
            None => CorpusRoot {
                path: relative_path(root, dir),
                base: RootBase::GuideDir,
            },
        }
    }
}

/// `path` relative to `base` (both absolute, normalized), `/`-separated, with `..` when outside
/// it, `.` when equal.
pub fn relative_path(path: &Path, base: &Path) -> String {
    let (p, b): (Vec<_>, Vec<_>) = (path.components().collect(), base.components().collect());
    let common = p.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let ups = std::iter::repeat_n("..".to_string(), b.len() - common);
    let downs = p[common..]
        .iter()
        .map(|c| c.as_os_str().to_string_lossy().into_owned());
    let parts: Vec<String> = ups.chain(downs).collect();
    if parts.is_empty() {
        ".".to_string()
    } else {
        parts.join("/")
    }
}

/// The corpus-root paragraph (FR-031): where the root is and from which directories plumb
/// commands work.
fn root_paragraph(s: &mut String, root: &CorpusRoot) {
    let (base, from) = match root.base {
        RootBase::ProjectDir => (
            "the project directory (the directory that contains `.claude/`)",
            "the project directory",
        ),
        RootBase::GuideDir => (
            "the directory that contains this file",
            "this file's directory",
        ),
        RootBase::AgentsProjectDir => (
            "the project directory (the repository root, the directory that contains `.agents/`)",
            "the project directory",
        ),
    };
    let _ = write!(
        s,
        "The corpus root is {}, relative to {base}. Run plumb commands from the corpus root or a \
         directory below it: plumb finds the corpus root by searching the working directory and \
         its parents for `plumb.toml`. From any other directory, pass the corpus root with \
         `--root` (relative to the working directory, or absolute)",
        code(&root.path),
    );
    if root.path == "." {
        s.push_str(".\n\n");
    } else {
        let _ = write!(
            s,
            "; from {from}, that is {}.\n\n",
            code(&format!(
                "plumb --root {} <command>",
                shell_word(&root.path)
            ))
        );
    }
}

const FRONTMATTER: &str = "\
---
name: plumb
description: Rules for the markdown knowledge base checked by plumb in this repository - \
document types, frontmatter fields, typed references, section markers, the review workflow and \
when to ask the user. Use whenever you create, edit, move, rename or delete knowledge base files.
---

# plumb knowledge base

Generated by `plumb guide` from `plumb.toml`. Do not edit this file: change `plumb.toml` and run \
`plumb guide` again.

The knowledge base (corpus) is every file below the directory containing `plumb.toml` (the \
corpus root) whose path relative to that directory matches an include pattern and no exclude \
pattern. In patterns, `*` does not cross `/` and `**` does.

";

const CLI_ACCESS: &str = "\
Run the `plumb` commands below in a shell. `plumb status` shows at any time what changed, what is \
open and the next step; `--format json` gives any command's full result.

";

/// The tool names follow contracts/mcp.md (in its order).
const MCP_ACCESS: &str = "\
The `plumb` MCP server is configured for this project: use its tools rather than the shell. Each \
command below has a tool of the same name: `status`, `check`, `validate`, `impact`, \
`requirements`, `stale`, `ack`, `escalate`, `new`, `link`, `rename_id` (for `rename-id`) and \
`lock`. A tool takes the command's arguments as named parameters (`ack` and `escalate` take \
`dependent` and `dependency` for `<dependent> --on <dependency>`; `escalate` takes a `finding` \
object with `path`, `rule` and `value` for `--finding`) and returns the command's JSON \
result with the next step in `guidance`. The `status` tool shows at any time what changed, what \
is open and the next step. If the tools are not available, run the `plumb` commands in a shell \
instead.

";

/// The workflow with plumb's pair states (002 FR-049); the commands follow 002 contracts/cli.md.
pub(crate) const WORKFLOW: &str = "\
## Workflow

A dependent is a file or section with a hard reference; the target is its dependency. When a \
dependency changes after `plumb.lock` was written, the pair (dependent, dependency) is stale and \
has one of these states:

- `unresolved`: not reviewed yet. It blocks completion.
- `updated`: the dependent was changed too; plumb counts it as reviewed.
- `acknowledged`: reviewed and still correct as written, recorded in `plumb.acks` with a reason.
- `escalated`: the decision belongs to the user, recorded in `plumb.escalations` with a \
question. It does not block you, but nothing is locked until the user decides.
- passed-on: acknowledging a dependent passes the review on to its own hard dependents. \
`plumb stale` reports each as a pair \"reviewed because its dependency <origin> changed\", with \
the origin's old and new text. It takes the same states.

Steps:

1. Before changing a document or section, run `plumb requirements <id or address>` (what it \
must stay consistent with, with their text) and `plumb impact <id or address>` (what depends on \
it). Apply decision rule 1.
2. After editing, run `plumb validate` and fix every finding. Each finding names the file, line, \
rule and a fix. If only the user can decide a finding (in a file you touched), escalate it: \
`plumb escalate --finding <path> --rule <rule> --value <value> --question \"<question>\"`.
3. Run `plumb stale`. For every unresolved pair, compare the dependency's old and new text and \
its requirements with the dependent, then do one of:
   - update the dependent;
   - acknowledge it, only if it still holds as written (rule 4): \
`plumb ack <dependent> --on <dependency> --reason \"<why it still holds>\"`, adding \
`--caveat \"<doubt>\"` when it is unaffected by this change but questionable anyway;
   - escalate it, when the decision belongs to the user (rules 2 and 3): \
`plumb escalate <dependent> --on <dependency> --question \"<question>\"`.

   For a passed-on pair, name its origin: add `--origin <origin>` to `plumb ack` or \
`plumb escalate`, as in the command `plumb stale` shows. Review the passed-on pairs that your \
acknowledgements create in the same way.
4. Run `plumb check`, the completion check:
   - complete (exit 0): run `plumb lock` to record the reviewed state in `plumb.lock` and \
`plumb.snapshot`.
   - waiting on the user (exit 6): every open item is escalated. Finish and tell the user the \
questions; do not lock.
   - blocked (exit 1): go back to step 2 or 3 for the items it lists.
   - input or schema errors (exit 5 or 3): fix what the errors name, then run `plumb check` again.

`plumb.snapshot` is plumb's record of the texts as of the last lock, not live content: when a \
search finds text in it, read the corpus file instead, and never edit it by hand.

Prefer these commands over editing by hand:

- `plumb new <type> --title \"<title>\"` creates a file of a document type in its directory, \
with an ID generated from the title.
- `plumb link <source> <reference type> <target>` adds a reference.
- `plumb rename-id <old> <new>` renames an ID or section address everywhere.

";

/// Decision rules 1–4 and the fixed part of rule 5 (002 FR-050).
pub(crate) const RULES: &str = "\
## Decision rules

1. Before changing a document or section, read its requirements \
(`plumb requirements <id or address>`). If the intended change contradicts one of them, do not \
edit: ask the user first.
2. If a changed dependency itself looks wrong (for example, it now contradicts its own \
requirements, which `plumb stale` shows with the pair), do not carry the change into the \
dependent and do not acknowledge: escalate the pair with a question that names the \
contradiction.
3. Do not revert someone else's change without the user's decision, even if it looks wrong: \
escalate the affected pairs instead.
4. Acknowledge only when the dependent still holds as written, with a reason that says why: what \
changed and why the dependent is unaffected. Never acknowledge to get past `plumb check`. If the \
dependent is unaffected but you doubt it for another reason, acknowledge with \
`--caveat \"<doubt>\"`; if you cannot tell whether it still holds, escalate.
5. Choose a hard reference type when the source's content derives from the target (a number, a \
condition, a step order), so a change in the target must be reviewed; choose a soft type when \
the source only mentions or points to the target. Add it with \
`plumb link <source> <reference type> <target>`.
";

const FRONTMATTER_SYNTAX: &str = "\
## Frontmatter

Every file starts with YAML frontmatter between `---` lines, beginning at the first byte:

```yaml
---
id: <id>
type: <document type>
<field>: <value>
refs:
  <reference type>:
    - <target id>
    - <target id>#<anchor>
---
```

";

const MARKERS: &str = "\
The YAML is restricted: a single document, no anchors, aliases or tags, no duplicate keys, no \
complex keys.

## Sections and markers

A heading of level 2 to 6 becomes a section, addressed as `<id>#<anchor>`, when an anchor \
marker follows it. References from a section are markers in the same block:

```markdown
## <heading>
<!-- plumb:anchor <anchor> -->
<!-- plumb:<reference type> <target id> -->
<!-- plumb:<reference type> <target id>#<anchor> -->

<text>
```

- The marker block starts on the first non-blank line after the heading and contains only \
marker lines and blank lines. Each marker is alone on its line.
";

/// 003 FR-033 / contracts/syntax.md: the mention marker, both scopes, and why an inline marker
/// never starts a line (a line that starts with an HTML comment is an HTML block).
const MENTION_MARKERS: &str = "\
- A mention marker `<!-- plumb:mention <target id> -->` or \
`<!-- plumb:mention <target id>#<anchor> -->` records that the text names the target without \
depending on it; it is not a reference. Written inline after text in a paragraph, heading, list \
item or table row, it covers the mentions in that block; as a line in a heading's marker block, \
it covers the section and its subsections.
- Never start a line of text with an inline mention marker: a line that starts with an HTML \
comment is an HTML block, where the marker is misplaced (`marker.misplaced` if alone on the \
line, `marker.malformed` if text follows). Write it after text on the line.
";

/// 003 FR-030 and FR-031 (contracts/guide.md): fixed workflow text about plumb's own commands
/// and the graph JSON (Principle II: no document or reference type is named). The "Scripting
/// against the graph" heading and first paragraph, which depend on the access, sit between
/// [`IMPORT`] and [`GRAPH_FIELDS`].
const IMPORT: &str = "\
## Importing existing material

1. For a structured source (a catalogue, a table, a numbered document), write a conversion \
script that creates the files with frontmatter, markers and references; do not write many files \
by hand. If scripts cannot run here, convert by hand in small batches: run `plumb validate` \
after each batch, do step 3 by hand against the source, and say in your report that you converted \
by hand.
2. Run the script, then `plumb validate` and fix every finding (in the script, then re-run it).
3. Compare the declared references with the source: count references per type and list missing \
or extra ones from `plumb graph --format json` (see \"Scripting against the graph\").
4. Run `plumb ref-profile`: look for unexpected (source type → target type) pairs and propose \
the suggested constraints to the user; plumb never adds them itself.
5. Run `plumb check`, then `plumb lock`.

";

const GRAPH_FIELDS: &str = "\
- `result.nodes[]`: `address`, `kind` (`file` or `section`), `doc_type`, `path`, `line`, \
`parent` (the containing node), `fields` (frontmatter values of a file node; `null` for \
sections);
- `result.edges[]`: `from`, `to`, `type`, `class` (`hard` or `soft`), `path`, `line`;
- a section has its file's `doc_type`; its `fields` is `null`: read the fields from its file \
node (follow `parent` to the node whose `kind` is `file`); containment is `parent`, not an edge;
- references with findings are missing (`complete` is `false`): fix findings first.

";

impl Access {
    /// The mention-review steps of the onboarding (006 FR-047), without list numbers: review,
    /// decide, apply. One source for the repository skill (which numbers them 2-4) and the
    /// shipped skills (009 FR-026, contracts/skills.md `{{mention-review}}`, which use the
    /// [`Access::Mcp`] wording: it names both the CLI command and the MCP tool).
    pub fn mention_review_steps(self) -> [String; 3] {
        let (review, apply) = match self {
            Access::Mcp => (
                " (MCP: `mentions` with `review: true`)",
                " (MCP: `mentions_apply` with the decisions)",
            ),
            Access::Cli => ("", ""),
        };
        [
            format!(
                "Run `plumb mentions --review > review.jsonl`{review}: one line per suggestion, \
                 with `\"decision\": null`."
            ),
            "Decide every line: `\"decision\": \"accept\"` with a `\"type\"` (a reference type) \
             when the text depends on or refers to the named item, hard or soft by decision rule \
             5; otherwise `\"decision\": \"reject\"` with a `\"reason\"`. Never reject to silence \
             a real dependency. A line you leave out stays undecided."
                .to_string(),
            format!(
                "Run `plumb mentions --apply review.jsonl`{apply}. When any line is refused \
                 nothing is written: fix the listed lines and apply again. Applying the same file \
                 again changes nothing. A `plumb.notlinks` record left unused by a reject and a \
                 later accept of the same mention is removed by `plumb notlink --prune`."
            ),
        ]
    }
}

/// 009 FR-026: the one sentence the repository skill's onboarding section gains, pointing to the
/// shipped onboarding skill. The section is otherwise unchanged.
pub const ONBOARD_POINTER: &str = "For setting plumb up from a repository without `plumb.toml`, \
run `plumb skill onboard` (MCP: the `skill` tool) for the steps.";

/// 006 FR-047 (contracts/mcp.md "Guide sections" 1, 2 and 4): onboarding an existing
/// knowledge base with the review workflow, not-a-link records, and plumb's block in
/// instruction files. Fixed text (Principle II); the MCP guide adds the tool names. Steps 2-4
/// are [`Access::mention_review_steps`], shared with the shipped skills (009 FR-026).
fn onboarding(s: &mut String, access: Access) {
    let notlink = match access {
        Access::Mcp => " (MCP: `notlink`)",
        Access::Cli => "",
    };
    let [review, decide, apply] = access.mention_review_steps();
    let _ = write!(
        s,
        "## Onboarding an existing knowledge base\n\n\
         {ONBOARD_POINTER}\n\n\
         1. Include the instruction files (`CLAUDE.md`, `AGENTS.md`, `GEMINI.md` and the like) in \
         the knowledge base: like every document they need frontmatter with an ID and a type.\n\
         2. {review}\n\
         3. {decide}\n\
         4. {apply}\n\
         5. Run `plumb validate`, then `plumb lock`.\n\n\
         ## Not a link\n\n\
         For one mention that is not a link, run `plumb notlink <from> <to> --text <text> --reason \
         <why>`{notlink} with `from`, `to` and `text` as `plumb mentions` lists them. The record \
         in `plumb.notlinks` applies while that mention exists; after edits, `plumb notlink \
         --prune` removes the records that no longer apply.\n\n\
         ## plumb's block in instruction files\n\n\
         `plumb plugin` keeps a block in instruction files between `<!-- >>> plumb … >>> -->` and \
         `<!-- <<< plumb <<< -->`. Never edit between plumb's markers: write your own text above \
         the block, and keep the frontmatter first in the file.\n\n"
    );
}

/// 004 FR-038 (contracts/config.md "Guidance"): the fixed paragraph about `plumb view`,
/// independent of the schema's values; it closes the "Scripting against the graph" section.
const VIEW: &str = "\
**Seeing the whole knowledge base.** `plumb view` writes one self-contained HTML file \
(`plumb-view.html`, or `--out <path>`) that shows the knowledge base as a graph for the human \
owner: groups (folders by default) zoomed out, documents and their declared references zoomed \
in. It is for people, not for you: use `plumb graph --format json`, `requirements`, `impact` and \
`coverage` for questions. Grouping, hidden documents and hidden reference types are set in the \
optional `[view]` table of `plumb.toml` (`title`, `group_by`, `exclude`, `hide_ref_types`); \
never infer categories yourself — if the owner wants a grouping the schema does not have, \
propose a field.

";

/// What a mention can name under `schema` (003 contracts/guide.md): documents and sections,
/// plus configured names with `[mentions] names` and defined terms with `[mentions] terms`.
fn mention_kinds(schema: &Schema) -> String {
    let m = &schema.mentions;
    let mut kinds = vec!["document", "section"];
    if !m.names.is_empty() {
        kinds.push("configured name");
    }
    // 008 US4 (contracts/cli.md "Guide text"): with `{ headings = true }`.
    if m.headings.is_some() {
        kinds.push("section title");
    }
    if m.terms.is_some() {
        kinds.push("defined term");
    }
    // 006: with numberings, citations of defined keys are mentions too.
    if !schema.numberings.is_empty() {
        kinds.push("numbered key");
    }
    let last = kinds.pop().expect("at least two kinds");
    format!("a {} or {last}", kinds.join(", "))
}

/// 003 FR-034 (contracts/guide.md "How to reach plumb"): the three whole-corpus question tools
/// (MCP) or commands (CLI), one line each with when to use it.
fn question_tools(s: &mut String, schema: &Schema, access: Access) {
    let (what, coverage, mentions, profile, impact, requirements) = match access {
        Access::Mcp => (
            "tools",
            "`coverage`",
            "`mentions`",
            "`ref_profile` (for `ref-profile`)",
            "`impact`",
            "`requirements`",
        ),
        Access::Cli => (
            "commands",
            "`plumb coverage`",
            "`plumb mentions`",
            "`plumb ref-profile`",
            "`plumb impact`",
            "`plumb requirements`",
        ),
    };
    let _ = write!(
        s,
        "Three more {what} answer questions about the whole knowledge base in one call:\n\n\
         - {coverage}: answers \"which X have no path to (or from) any Y\" (X and Y by document \
         type, node kind and field values, over the reference types you choose). Use it for \
         coverage questions instead of many {impact} or {requirements} calls.\n\
         - {mentions}: lists text that names {} without a declared reference (see \"Unlinked \
         mentions\"). Advisory: it never blocks.\n\
         - {profile}: shows which (source type → target type) pairs occur per reference type, \
         with counts and examples, and suggests constraints to propose to the user. Use it \
         before writing or reviewing constraints, and after importing material. It never \
         writes.\n\n",
        mention_kinds(schema)
    );
}

/// 003 FR-032 and FR-033 (contracts/guide.md): what plumb's results cover, and how to handle an
/// unlinked mention, naming the configured mention reference types (`[mentions]`), if any.
fn scope_and_mentions(s: &mut String, schema: &Schema, access: Access) {
    // The tool name only where the MCP server is configured; the CLI guide names the command.
    let tool = match access {
        Access::Mcp => " (MCP: `mentions`)",
        Access::Cli => "",
    };
    let _ = write!(
        s,
        "## What plumb's results cover\n\n\
         `impact`, `requirements` and `coverage` follow declared references only, and `stale` \
         follows declared hard references only (soft references never make anything stale). \
         plumb never flags a dependency that nobody declared. Text that names {} without a \
         declared reference is listed by `plumb mentions`{tool}; never tell the user that plumb \
         will flag an undeclared dependent.{}{}{}{}\n\n",
        mention_kinds(schema),
        // 008 US4 (contracts/cli.md "Guide text"): with `code_spans = true`.
        if schema.mentions.code_spans {
            " A code span that holds exactly an ID, a key, a name or a term counts as text naming \
             it."
        } else {
            ""
        },
        quiet_terms_sentence(&schema.mentions.quiet_terms),
        // 012 FR-014: with `{ headings = true }`, FR-010's title rule.
        if schema.mentions.headings.is_some() {
            " A section title names its section only when no other heading of the corpus \
             (anchored or not) has the same title; a title that several headings share names \
             nothing."
        } else {
            ""
        },
        quiet_names_sentence(&schema.mentions.quiet_names)
    );
    // 012 FR-045: the generated files, only when `[corpus] generated` is set.
    if !schema.corpus.generated.is_empty() {
        let globs: Vec<String> = schema.corpus.generated.iter().map(|g| code(g)).collect();
        let _ = write!(
            s,
            "## Generated files\n\n\
             Files matching {} (`[corpus] generated` in plumb.toml) are generated by another \
             tool: plumb reads them (their IDs, definitions, references and mentions count) and \
             never writes into them, and you never edit them, because a regeneration overwrites \
             the edit. Change the source they are generated from, then regenerate. plumb refuses \
             to write into them (`generated.file`: `link`, `anchor`, `mentions --apply`, \
             `rename-id`, `new`, `plugin`, `guide`; `adopt` skips them); a mention in one is \
             recorded as not a link (`plumb notlink`) or declared in the source. A plumb marker \
             in a generated file is the finding `generated.marker` (a regeneration drops it), and \
             a glob that matches no corpus file is `generated.unknown`.\n\n",
            globs.join(", ")
        );
    }
    let m = &schema.mentions;
    let mut usual = Vec::new();
    if let Some(t) = &m.addresses {
        usual.push(format!(
            "{} for IDs{}",
            code(t),
            if m.names.is_empty() { "" } else { " and names" }
        ));
    }
    if let Some(t) = &m.terms {
        usual.push(format!("{} for defined terms", code(t)));
    }
    let usually = if usual.is_empty() {
        String::new()
    } else {
        format!("; usually {}", usual.join(", "))
    };
    // The MCP guide names the `link` tool and its parameters where the CLI guide names the
    // command.
    let link = match access {
        Access::Mcp => " with the `link` tool (`source`, `ref_type`, `target`)",
        Access::Cli => ": `plumb link <source> <type> <target>`",
    };
    let _ = write!(
        s,
        "## Unlinked mentions\n\n\
         After an edit plumb lists text that names an item without a declared reference. For \
         each one:\n\n\
         - If the text depends on the named item or refers to it, declare the reference{link}. \
         Choose hard or soft by decision rule 5{usually}.\n\
         - Otherwise mark it as a plain mention in the text itself, in the same paragraph: \
         `<!-- plumb:mention <target> -->`, or once for a whole section as a line in the \
         section's marker block.\n\
         - Never mark a mention to silence a real dependency. Mentions never block finishing.\n\n"
    );
}

/// 011 FR-024 (research R6; contracts/cli.md "`[mentions] quiet_terms`"): the quiet terms, as
/// written, each in backticks, joined with `, ` and ` and ` before the last; empty without any.
fn quiet_terms_sentence(quiet: &[String]) -> String {
    let named: Vec<String> = quiet.iter().map(|q| code(q)).collect();
    match named.as_slice() {
        [] => String::new(),
        [one] => format!(
            " Mentions of the term {one} are not reported (`[mentions] quiet_terms`); it remains a \
             defined term."
        ),
        [init @ .., last] => format!(
            " Mentions of the terms {} and {last} are not reported (`[mentions] quiet_terms`); they \
             remain defined terms.",
            init.join(", ")
        ),
    }
}

/// 012 FR-014: the quiet names (`[mentions] quiet_names`), as written, each in backticks, joined
/// with `, ` and ` and ` before the last; empty without any.
fn quiet_names_sentence(quiet: &[String]) -> String {
    let named: Vec<String> = quiet.iter().map(|q| code(q)).collect();
    match named.as_slice() {
        [] => String::new(),
        [one] => format!(
            " Mentions of the name {one} are not reported (`[mentions] quiet_names`); it remains a \
             name."
        ),
        [init @ .., last] => format!(
            " Mentions of the names {} and {last} are not reported (`[mentions] quiet_names`); \
             they remain names.",
            init.join(", ")
        ),
    }
}

/// 008 FR-014 (contracts/cli.md "Guide text"): only with `[mentions] unresolved_paths =
/// "finding"`, directly after "Unlinked mentions": unresolved and ambiguous paths are
/// validation errors, and how to fix them.
fn file_paths(s: &mut String, schema: &Schema) {
    if schema.mentions.unresolved_paths != crate::schema::PathRule::Finding {
        return;
    }
    s.push_str(
        "## File paths\n\n\
         A file path that names no file of the knowledge base (`path.unresolved`), or that names \
         this file itself first and another file further out (`path.ambiguous`), is a \
         validation error. Correct the path, write it from the root with `/` or relative to the \
         file with `./`, or name the meant document with a mention marker in the same block: \
         `<!-- plumb:mention <id> -->`. ",
    );
    s.push_str(PATH_CHOICE);
    s.push_str("\n\n");
}

/// 012 FR-034: how a path's other readings are shown and how a marker chooses (the guide's
/// "File paths" and "Paths in sub-projects" sections).
const PATH_CHOICE: &str = "A path mention lists the other files its readings name \
     (`other_candidates`); a mention marker in the same block naming one of them, or any file \
     whose path ends with the written path, selects it (this also resolves an unresolved path).";

/// 007 FR-032 (research R8; contracts/cli.md "Guide text"): only when `[mentions] path_roots`
/// is declared, how a path in a sub-project resolves and the roots (sorted by `dir`, the
/// description as written).
fn paths_in_sub_projects(s: &mut String, schema: &Schema) {
    let roots = &schema.mentions.path_roots;
    if roots.is_empty() {
        return;
    }
    s.push_str(
        "## Paths in sub-projects\n\n\
         A file path written in a file below one of these directories is resolved relative to \
         the file's own directory first, then relative to the directory listed below, then relative \
         to the knowledge base root (a leading `/` means the root only). Write paths the way \
         the sub-project's own files do. ",
    );
    s.push_str(PATH_CHOICE);
    s.push_str("\n\n");
    for r in roots {
        let _ = writeln!(s, "- {}: {}", code(&r.dir), item_text(&r.description, 2));
    }
    s.push('\n');
}

const REF_TYPES_INTRO: &str = "\
## Reference types

A hard reference means the source depends on the target: when the target changes, the source \
may have to change, and `plumb stale` and `plumb impact` report it. A soft reference is \
informational: `plumb stale` ignores it and `plumb impact` shows it only with `--soft`.

";

/// The skill file for `schema`, naming the corpus root `root` (FR-031), for CLI access (what
/// `plumb guide` writes).
pub fn generate(schema: &Schema, root: &CorpusRoot) -> String {
    generate_for(schema, root, Access::Cli)
}

/// The skill file for `schema`, naming the corpus root `root` and how plumb is reached
/// (002 FR-048).
pub fn generate_for(schema: &Schema, root: &CorpusRoot, access: Access) -> String {
    let mut s = String::from(FRONTMATTER);
    let globs = |patterns: &[String]| -> String {
        if patterns.is_empty() {
            "none".to_string()
        } else {
            patterns
                .iter()
                .map(|p| code(p))
                .collect::<Vec<_>>()
                .join(", ")
        }
    };
    let _ = writeln!(s, "- Include: {}", globs(&schema.corpus.include));
    let _ = writeln!(s, "- Exclude: {}\n", globs(&schema.corpus.exclude));
    s.push_str("## How to reach plumb\n\n");
    root_paragraph(&mut s, root);
    s.push_str(match access {
        Access::Cli => CLI_ACCESS,
        Access::Mcp => MCP_ACCESS,
    });
    question_tools(&mut s, schema, access);
    s.push_str(WORKFLOW);
    rules(&mut s, schema);
    scope_and_mentions(&mut s, schema, access);
    file_paths(&mut s, schema);
    paths_in_sub_projects(&mut s, schema);
    s.push_str(IMPORT);
    onboarding(&mut s, access);
    // contracts/guide.md "Scripting against the graph": no MCP tool returns the graph.
    s.push_str(
        "## Scripting against the graph\n\n\
         Use `requirements`, `impact` and `coverage` first; they answer closure and coverage \
         questions in one call. For other questions, script against `plumb graph --format json`",
    );
    s.push_str(match access {
        Access::Cli => ":\n\n",
        Access::Mcp => "; no tool returns the graph, so this needs a shell:\n\n",
    });
    s.push_str(GRAPH_FIELDS);
    s.push_str(VIEW);
    s.push_str(FRONTMATTER_SYNTAX);
    let _ = writeln!(
        s,
        "- `id` (required): `<id prefix>-<slug>`, with the ID prefix of the document type. The \
         slug is lowercase letters and digits in groups joined by single hyphens \
         (`[a-z0-9]+(-[a-z0-9]+)*`), at most {} bytes. Every ID is unique.",
        schema.id.slug_max_len
    );
    s.push_str("- `type` (required): one of the document types below.\n");
    s.push_str(
        "- `refs` (optional): references from the whole file, a map from reference type to a \
         list of targets: `<id>` for a file, `<id>#<anchor>` for a section.\n",
    );
    if let Some(terms) = &schema.terms {
        let _ = writeln!(
            s,
            "- {} (optional, list of strings): {} A term (compared ignoring case and \
             whitespace) may be defined in one file only.",
            code(&terms.field),
            item_text(&terms.description, 2),
        );
    }
    s.push_str("- Any other key must be a field of the document type.\n\n");
    s.push_str(MARKERS);
    let _ = writeln!(
        s,
        "- A heading has at most one anchor marker, and needs one if it has reference markers. \
         An anchor follows the slug rule, has at most {} bytes and is unique within its file.",
        schema.anchor.max_len
    );
    s.push_str(
        "- Only top-level headings form sections; a heading inside a blockquote, list or other \
         container does not. A marker anywhere else, or under a level-1 heading, is an error: \
         put references from the whole file in the frontmatter `refs`.\n\
         - Every HTML comment that starts with `plumb:` must be a valid marker. Comments in code \
         spans and code blocks are not markers.\n",
    );
    s.push_str(MENTION_MARKERS);
    s.push_str("\n## Document types\n");
    for t in schema.doc_types.values() {
        doc_type(&mut s, t);
    }
    s.push('\n');
    s.push_str(REF_TYPES_INTRO);
    let mut first = true;
    for r in schema.ref_types.values() {
        if !first {
            s.push('\n');
        }
        first = false;
        ref_type(&mut s, r);
    }
    if !schema.constraints.is_empty() {
        s.push_str(
            "\n## Constraints\n\nReferences are counted across the frontmatter and all section \
             markers of a document.\n\n",
        );
        for c in &schema.constraints {
            constraint(&mut s, c);
        }
    }
    numbered_items(&mut s, schema, access);
    s
}

/// 006 FR-030–FR-035 (contracts/mcp.md "Guide sections" 3): the "Numbered items" section, only
/// when the schema declares numberings: how keys are defined and cited, then per numbering its
/// description, pattern, registers, scope and whether undefined citations are findings.
fn numbered_items(s: &mut String, schema: &Schema, access: Access) {
    if schema.numberings.is_empty() {
        return;
    }
    let (mentions, notlink) = match access {
        Access::Mcp => ("`mentions`", "the `notlink` tool"),
        Access::Cli => ("`plumb mentions`", "`plumb notlink`"),
    };
    let _ = write!(
        s,
        "\n## Numbered items\n\n\
         Registers number their items with keys. A register defines a key by a table row whose \
         first cell starts with it, a top-level list item that starts with it, or a heading of \
         level 2 to 6 that starts with it. Cite an item in prose by its key as the register writes \
         it (a whole token, not inside a longer word). {mentions} lists a citation of a defined \
         key as a `key` mention of the section or file that defines it (declare the reference or \
         mark it, as for any mention), and a citation of a key that no register defines as an \
         undefined citation. Never cite a key you have not seen defined; when a key is missing, \
         ask the user whether to define it in the register or correct the citation.\n"
    );
    // 006 US6: how to address one entry, only when a numbering enables entries.
    if let Some(n) = schema.numberings.values().find(|n| n.entries) {
        let example = n
            .registers
            .iter()
            .next()
            .map_or("<register id>", String::as_str);
        let _ = write!(
            s,
            "\nWith entries, each table row and list item that defines a key is its own item, an \
             entry, addressed as `<register id>@<key>` with the key exactly as the register \
             writes it (for example {}). Use that address wherever an address is accepted: \
             references in frontmatter and markers, requirements, impact, link, ack and \
             rename-id; a change to the row or item is a change of the entry (and of the \
             sections and file that contain it), so only the entry's dependents become stale. An \
             entry declares its own references with a marker inside its row or item (`plumb \
             link <register id>@<key> <reference type> <target>` writes it).{} A key defined by \
             a heading is never an entry: address the heading's section (`<id>#<anchor>`). \
             {mentions} lists a citation of an entry's key as a `key` mention of the entry; in \
             the graph JSON an entry is a node of `kind` `entry` whose `parent` is the section or \
             file that contains it.\n",
            code(&format!("{example}@<key>")),
            // 007 US2 (contracts/cli.md "Guide text"): only with emphasis-line entries.
            if schema.numberings.values().any(|n| {
                n.entries && n.forms.contains(&crate::schema::DefiningForm::EmphasisLine)
            }) {
                " For an entry defined by an emphasized line (under a bold title line, the line \
                 after it), write the marker inline on that line or anywhere inline in the \
                 entry's text; plumb link writes it at the end of the emphasized line."
            } else {
                ""
            }
        );
    }
    for n in schema.numberings.values() {
        let mut registers: Vec<String> = n.registers.iter().map(|r| code(r)).collect();
        registers.extend(
            n.register_types
                .iter()
                .map(|t| format!("documents of type {}", code(t))),
        );
        let scope = match &n.scope {
            crate::schema::Scope::All => "the whole knowledge base".to_string(),
            crate::schema::Scope::Listed { globs, doc_types } => globs
                .iter()
                .map(|g| code(g))
                .chain(
                    doc_types
                        .iter()
                        .map(|t| format!("documents of type {}", code(t))),
                )
                .collect::<Vec<_>>()
                .join(", "),
        };
        let case = match n.case {
            crate::schema::CaseRule::Exact => "letter case as written",
            crate::schema::CaseRule::Ignore => "any letter case",
        };
        let undefined = match n.undefined {
            crate::schema::UndefinedRule::Advisory => format!(
                "advisory; record an intentional one (a reserved number) with {notlink} and a reason"
            ),
            crate::schema::UndefinedRule::Finding => "validation findings (`citation.undefined`): \
                 define the key in a register or correct the citation; they cannot be recorded as \
                 not a link"
                .to_string(),
        };
        let _ = write!(
            s,
            "\n### {}\n\n{}\n\n- Pattern: {} ({case})\n- Registers: {}\n- Cited from: {scope}\n\
             - Undefined citations: {undefined}\n",
            code(&n.name),
            paragraph(&n.description),
            code(&n.pattern),
            registers.join(", "),
        );
        // 008 FR-027 (contracts/cli.md "Guide text"): only with `ambiguous = "finding"`.
        if n.ambiguous == crate::schema::AmbiguousRule::Finding {
            s.push_str(
                "- A citation that matches several definitions is a validation error; write the \
                 entry or section address.\n",
            );
        }
        if n.entries {
            let register = n
                .registers
                .iter()
                .next()
                .map_or("<register id>", String::as_str);
            // 007 US2 (contracts/cli.md "Guide text"): with `emphasis-line`, the entry forms
            // the numbering lists; 0.1.2's text otherwise.
            let list = if n.forms.contains(&crate::schema::DefiningForm::EmphasisLine) {
                let names: Vec<&str> = n
                    .forms
                    .iter()
                    .filter_map(|f| match f {
                        crate::schema::DefiningForm::TableRow => Some("table rows"),
                        crate::schema::DefiningForm::ListItem => Some("list items"),
                        crate::schema::DefiningForm::Heading => None,
                        crate::schema::DefiningForm::EmphasisLine => Some(
                            "emphasized lines (each with its bold title line, if any, and its text up to the next heading or definition)",
                        ),
                    })
                    .collect();
                match names.split_last() {
                    Some((last, [])) => (*last).to_string(),
                    Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
                    None => String::new(),
                }
            } else {
                "table rows and list items".to_string()
            };
            let _ = writeln!(
                s,
                "- Entries: {list}, addressed as {}",
                code(&format!("{register}@<key>"))
            );
        }
        // 007 US1 (contracts/cli.md "Guide text"): declared forms and sections only.
        if n.forms != crate::schema::DefiningForm::default_set() {
            let forms: Vec<String> = n
                .forms
                .iter()
                .map(|f| {
                    let what = match f {
                        crate::schema::DefiningForm::TableRow => {
                            "a table row whose first cell starts with the key"
                        }
                        crate::schema::DefiningForm::ListItem => {
                            "a top-level list item that starts with it"
                        }
                        crate::schema::DefiningForm::Heading => {
                            "a heading of level 2 to 6 that starts with it"
                        }
                        crate::schema::DefiningForm::EmphasisLine => {
                            "a paragraph that starts with emphasized text that starts with it, or whose first line is a bold title and whose second line starts with such emphasized text"
                        }
                    };
                    format!("{} ({what})", code(f.as_str()))
                })
                .collect();
            let _ = writeln!(
                s,
                "- Defined by: {}. A key at the start of any other block is a citation.",
                forms.join("; ")
            );
        }
        if !n.sections.is_empty() {
            let sections: Vec<String> = n.sections.iter().map(|a| code(a.as_str())).collect();
            let _ = writeln!(
                s,
                "- Definitions only in: {}. A key elsewhere in those registers is a citation.",
                sections.join(", ")
            );
        }
        // 012 FR-025: the local-label rule, in every numbering's section.
        let _ = writeln!(
            s,
            "- Own labels: in a document that is a register of no numbering and in this \
             numbering's scope, a key that starts a top-level table row (not a header row), a \
             top-level list item or a heading of level 2 to 6 is that document's own label, and \
             no occurrence of it in that document is a citation ({mentions} lists it in \
             `local_keys`); to cite this numbering's keys there, bind the document in `binds`."
        );
        // 008 FR-027: the numbering's last line, only with `binds`.
        if !n.binds.is_empty() {
            let mut binds: Vec<String> = n.binds.iter().map(|e| e.as_written()).collect();
            binds.sort();
            let binds: Vec<String> = binds.iter().map(|e| code(e)).collect();
            let _ = writeln!(
                s,
                "- Binds: {}. In these regions this numbering's keys are the ones meant; the \
                 nearest binding wins.",
                binds.join(", ")
            );
        }
    }
}

/// The decision rules (002 FR-050): rule 5 lists the reference types from the schema, hard
/// before soft, each class in byte order of the names; rule 6 names the hard type when the
/// schema has exactly one, and says it applies once a hard type exists when there is none.
fn rules(s: &mut String, schema: &Schema) {
    s.push_str(RULES);
    let of_class = |class: RefClass| -> Vec<&RefType> {
        schema
            .ref_types
            .values()
            .filter(|r| r.class == class)
            .collect()
    };
    let (hard, soft) = (of_class(RefClass::Hard), of_class(RefClass::Soft));
    for (class, types) in [(RefClass::Hard, &hard), (RefClass::Soft, &soft)] {
        if types.is_empty() {
            let _ = writeln!(
                s,
                "   - {}: none defined in `plumb.toml`{}.",
                if class == RefClass::Hard {
                    "Hard"
                } else {
                    "Soft"
                },
                if class == RefClass::Hard {
                    ", so no reference makes a dependency"
                } else {
                    ""
                }
            );
        }
        for r in types.iter() {
            let _ = writeln!(
                s,
                "   - {} ({}): {}",
                code(&r.name),
                class.as_str(),
                item_text(&r.description, 5)
            );
        }
    }
    s.push_str(
        "6. When a section states a value derived from another section (a number, a date, a \
         condition computed from it), declare a hard reference from that section to the section \
         it derives from",
    );
    let hard_type = match hard.as_slice() {
        [] => None,
        [only] => Some(shell_word(&only.name)),
        _ => Some("<hard reference type>".to_string()),
    };
    match hard_type {
        Some(t) => {
            let _ = write!(
                s,
                " ({}), so a change to the source is flagged for review.\n\n",
                code(&format!("plumb link <id>#<anchor> {t} <id>#<anchor>"))
            );
        }
        None => s.push_str(
            ", so a change to the source is flagged for review. This rule applies once \
             `plumb.toml` defines a hard reference type.\n\n",
        ),
    }
}

fn doc_type(s: &mut String, t: &DocType) {
    let _ = write!(
        s,
        "\n### {}\n\n{}\n\n- ID: {}\n- Directory: {} ({})\n",
        code(&t.name),
        paragraph(&t.description),
        code(&format!("{}-<slug>", t.id_prefix)),
        code(&t.dir),
        code(&format!(
            "plumb new {} --title \"<title>\"",
            shell_word(&t.name)
        )),
    );
    if t.fields.is_empty() {
        s.push_str("- Fields: none\n");
        return;
    }
    s.push_str("- Fields:\n");
    for f in t.fields.values() {
        let kind = match &f.kind {
            FieldKind::String => "string".to_string(),
            FieldKind::StringList => "list of strings".to_string(),
            FieldKind::Date => "date `YYYY-MM-DD`".to_string(),
            FieldKind::Enum(values) => format!(
                "one of {}",
                values
                    .iter()
                    .map(|v| code(v))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        };
        let _ = writeln!(
            s,
            "  - {} ({}, {kind}): {}",
            code(&f.name),
            if f.required { "required" } else { "optional" },
            item_text(&f.description, 4),
        );
    }
}

fn ref_type(s: &mut String, r: &RefType) {
    let _ = write!(
        s,
        "### {} ({})\n\n{}\n\n",
        code(&r.name),
        r.class.as_str(),
        paragraph(&r.description)
    );
    match (r.class, r.allow_cycles) {
        (RefClass::Soft, _) => {
            s.push_str("- Cycles: not checked (soft references are informational).\n");
        }
        (RefClass::Hard, false) => {
            let _ = writeln!(
                s,
                "- Cycles: not allowed. A cycle of dependencies (hard references, and sections \
                 within their files) that includes a {} reference is an error.",
                code(&r.name)
            );
        }
        (RefClass::Hard, true) => s.push_str(
            "- Cycles: allowed for this type. A cycle that also includes a reference of a type \
             that does not allow cycles is still an error.\n",
        ),
    }
    // 012 FR-055: the replacing role.
    if r.replaces {
        let _ = writeln!(
            s,
            "- Replaces: a {} reference states that its source replaces its target. The target, \
             and everything inside it, is superseded: a hard reference to it is the error \
             `ref.superseded` (point the reference to a replacement, or remove it); `impact`, \
             `requirements` and `graph` list its replacements as `superseded_by`. A withdrawn \
             item without a successor is declared by this reference from the item that \
             withdrew it; plumb reads no status from words or table columns.",
            code(&r.name)
        );
    }
}

fn constraint(s: &mut String, c: &Constraint) {
    let (from, to) = (code(&c.from), code(&c.to));
    let refs = |n: u32| {
        let noun = if n == 1 { "reference" } else { "references" };
        match &c.selector {
            Selector::RefType(name) => format!("{} {noun}", code(name)),
            Selector::Class(class) => format!("{} {noun}", class.as_str()),
        }
    };
    let rule = match c.kind {
        ConstraintKind::Min(n) => {
            format!(
                "{from} documents need at least {n} {} to {to} documents.",
                refs(n)
            )
        }
        ConstraintKind::Max(n) => {
            format!(
                "{from} documents may have at most {n} {} to {to} documents.",
                refs(n)
            )
        }
        ConstraintKind::Forbid => {
            format!(
                "{from} documents must not have {} to {to} documents.",
                refs(2)
            )
        }
    };
    let _ = writeln!(s, "- {}\n  - {rule}", item_text(&c.description, 2));
}

/// A description as a paragraph: trimmed, without trailing whitespace on any line.
fn paragraph(text: &str) -> String {
    text.trim()
        .lines()
        .map(str::trim_end)
        .collect::<Vec<_>>()
        .join("\n")
}

/// A description inside a list item: continuation lines indented by `indent` spaces so they
/// stay in the item.
fn item_text(text: &str, indent: usize) -> String {
    let pad = " ".repeat(indent);
    paragraph(text)
        .lines()
        .enumerate()
        .map(|(i, l)| {
            if i == 0 || l.is_empty() {
                l.to_string()
            } else {
                format!("{pad}{}", l.trim_start())
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// A markdown code span for any text: the fence is one backtick longer than the longest run of
/// backticks inside; padded with spaces when the text starts or ends with a backtick.
fn code(text: &str) -> String {
    let longest = text.split(|c| c != '`').map(str::len).max().unwrap_or(0);
    let fence = "`".repeat(longest + 1);
    if text.starts_with('`') || text.ends_with('`') {
        format!("{fence} {text} {fence}")
    } else {
        format!("{fence}{text}{fence}")
    }
}

/// `word` as one POSIX shell word: unquoted when it is plain, single-quoted otherwise.
pub fn shell_word(word: &str) -> String {
    let plain = !word.is_empty()
        && word
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_./".contains(&b));
    if plain {
        word.to_string()
    } else {
        format!("'{}'", word.replace('\'', r"'\''"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relative_paths() {
        let r = |p: &str, b: &str| relative_path(Path::new(p), Path::new(b));
        assert_eq!(r("/a/b/c.md", "/a"), "b/c.md");
        assert_eq!(r("/a/.claude/x.md", "/a/kb"), "../.claude/x.md");
        assert_eq!(r("/x/y.md", "/a/b"), "../../x/y.md");
        assert_eq!(r("/a", "/a"), ".");
    }

    #[test]
    fn code_spans_hold_any_text() {
        assert_eq!(code("rule"), "`rule`");
        assert_eq!(code("odd`name"), "``odd`name``");
        assert_eq!(code("a``b"), "```a``b```");
        assert_eq!(code("`x"), "`` `x ``");
    }

    /// 011 FR-024: a quiet term with a backtick is one code span (a longer fence), not a broken
    /// one.
    #[test]
    fn quiet_terms_with_backticks_stay_code_spans() {
        assert_eq!(
            quiet_terms_sentence(&["Batch".to_string()]),
            " Mentions of the term `Batch` are not reported (`[mentions] quiet_terms`); it remains \
             a defined term."
        );
        assert_eq!(
            quiet_terms_sentence(&["odd`term".to_string(), "`x".to_string(), "Lot".to_string()]),
            " Mentions of the terms ``odd`term``, `` `x `` and `Lot` are not reported (`[mentions] \
             quiet_terms`); they remain defined terms."
        );
    }

    #[test]
    fn shell_words_are_quoted_when_needed() {
        assert_eq!(shell_word("procedure"), "procedure");
        assert_eq!(shell_word("odd`name"), "'odd`name'");
        assert_eq!(shell_word("it's"), r"'it'\''s'");
        assert_eq!(shell_word("two words"), "'two words'");
        assert_eq!(shell_word(""), "''");
    }

    #[test]
    fn list_item_descriptions_keep_continuation_lines_in_the_item() {
        assert_eq!(
            item_text("  first \n second\n\nthird ", 4),
            "first\n    second\n\n    third"
        );
    }

    #[cfg(feature = "json-schema")]
    #[test]
    fn guide_result_has_a_json_schema() {
        let schema =
            serde_json::to_string(&schemars::schema_for!(crate::output::Envelope<GuideResult>))
                .unwrap();
        for needle in ["GuideResult", "CheckStatus", "mismatch"] {
            assert!(schema.contains(needle), "guide schema lacks {needle}");
        }
    }
}
