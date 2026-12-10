//! MCP tool definitions (002 FR-040, FR-041, FR-043; research R12; data-model.md `ToolDef`;
//! contracts/mcp.md "Tools"). Fixed text per tool plus the schema-derived parts: `new.doc_type`
//! and `link.ref_type` are `oneOf` lists of `{const, description}` built from the schema's
//! document and reference types (reference types add their class). Output schemas are the
//! committed `schemas/<command>.schema.json` extended by `exit_code`, `guidance` and
//! `truncation` (contracts/mcp.md "Results"). Byte-identical for the same schema and plumb
//! version; IO-free (the committed schemas are compiled in).

use serde_json::{Map, Value, json};

use crate::schema::{RefClass, Schema};

/// Every tool, in the contract's order (contracts/mcp.md "Tools").
pub const TOOL_NAMES: [&str; 21] = [
    "status",
    "check",
    "validate",
    "impact",
    "requirements",
    "stale",
    "ack",
    "escalate",
    "new",
    "link",
    "rename_id",
    "lock",
    "coverage",
    "mentions",
    "mentions_apply",
    "notlink",
    "ref_profile",
    // 010 US1 (FR-007).
    "anchor",
    // 010 US3 (FR-030–FR-037).
    "related",
    // 010 US4 (FR-040–FR-042).
    "sections",
    // 009 FR-040: last, with or without a schema.
    "skill",
];

/// data-model.md `ToolDef`.
#[derive(Clone, Debug, PartialEq)]
pub struct ToolDef {
    pub name: &'static str,
    pub description: &'static str,
    pub input_schema: Value,
    pub output_schema: Value,
}

impl ToolDef {
    /// The MCP `Tool` object: `name`, `description`, `inputSchema`, `outputSchema`.
    pub fn to_json(&self) -> Value {
        json!({
            "name": self.name,
            "description": self.description,
            "inputSchema": self.input_schema,
            "outputSchema": self.output_schema,
        })
    }
}

/// The hash the tool list is cached with (FR-043): BLAKE3 over `plumb.toml`'s normalized
/// content (`\r\n` → `\n`, leading BOM removed), as 64 hex characters. Never written to output.
pub fn schema_hash(toml_text: &str) -> String {
    blake3::hash(crate::normalize(toml_text).as_bytes())
        .to_hex()
        .to_string()
}

/// 009 FR-040: the `skill` tool's description.
pub const SKILL_DESCRIPTION: &str = "Returns one of plumb's workflow skills, the same text as `plumb skill <name>`. Call it with `onboard` when there is no plumb.toml or a tool reports no-corpus: it sets plumb up in the repository. `edit` covers changing documents consistently, `relate` linking them, `discover` finding the links the text does not state, and `maintain` schema changes, upgrades and CI. Needs no corpus and reads no file.";

const LIMIT: &str = "At most this many entries per list; the entries left out are counted in `omitted`, and `truncation` says so.";

fn limit() -> Value {
    json!({"type": "integer", "minimum": 1, "description": LIMIT})
}

fn address() -> Value {
    string(
        "Only entries whose dependent, dependency or address is this address or lies inside it (a file ID includes its sections); entries without an address are kept.",
    )
}

fn string(description: &str) -> Value {
    json!({"type": "string", "description": description})
}

fn boolean(description: &str) -> Value {
    json!({"type": "boolean", "description": description})
}

/// An input schema: an object with exactly these properties.
fn object(properties: Vec<(&str, Value)>, required: &[&str]) -> Value {
    let mut props = Map::new();
    for (k, v) in properties {
        props.insert(k.to_string(), v);
    }
    let mut o = Map::new();
    o.insert("type".into(), json!("object"));
    o.insert("properties".into(), Value::Object(props));
    if !required.is_empty() {
        o.insert("required".into(), json!(required));
    }
    o.insert("additionalProperties".into(), json!(false));
    Value::Object(o)
}

/// `doc_type`: restricted to the schema's document types, each with its description. Without a
/// usable schema (it has errors) the parameter is a plain string and the tool reports the
/// schema errors.
fn doc_type(schema: Option<&Schema>) -> Value {
    let mut v = string("The document type (from the schema).");
    if let Some(s) = schema {
        let one_of: Vec<Value> = s
            .doc_types
            .values()
            .map(|d| json!({"const": d.name, "description": d.description}))
            .collect();
        v["oneOf"] = Value::Array(one_of);
    }
    v
}

/// `ref_type`: restricted to the schema's reference types, each with its description and class.
fn ref_type(schema: Option<&Schema>) -> Value {
    let mut v = string("The reference type (from the schema).");
    if let Some(s) = schema {
        let one_of: Vec<Value> = s
            .ref_types
            .values()
            .map(|r| {
                let class = match r.class {
                    RefClass::Hard => " Hard: changes to the target must be reviewed.",
                    RefClass::Soft => " Soft: informational.",
                };
                json!({"const": r.name, "description": format!("{}{class}", r.description)})
            })
            .collect();
        v["oneOf"] = Value::Array(one_of);
    }
    v
}

/// 003 `coverage`: a selector of nodes (contracts/mcp.md), document types restricted to the
/// schema's, each with its description.
fn selector(description: &str, schema: Option<&Schema>) -> Value {
    let mut item = doc_type(schema);
    if let Some(o) = item.as_object_mut() {
        o.remove("description");
    }
    json!({
        "type": "object",
        "description": description,
        "properties": {
            "doc_types": {
                "type": "array",
                "description": "Document types (none or absent: every type).",
                "items": item
            },
            "kind": {
                "type": "string",
                "enum": ["file", "section", "any"],
                "description": "Node kind (default `any`)."
            },
            "where": {
                "type": "array",
                "description": "Field conditions on the document's frontmatter, all of which must hold; a section has its file's fields. `=`: the value (for a list field: the list contains it); `!=`: not so. A missing field never satisfies `=` and always satisfies `!=`. Field names are not checked here: an unknown one is refused with a suggestion.",
                "items": {
                    "type": "object",
                    "properties": {
                        "field": {"type": "string"},
                        "op": {"type": "string", "enum": ["=", "!="]},
                        "value": {"type": "string"}
                    },
                    "required": ["field", "op", "value"],
                    "additionalProperties": false
                }
            }
        },
        "additionalProperties": false
    })
}

/// 003 `coverage.via`: the schema's reference types (as [`ref_type`]) and the two classes.
fn via(schema: Option<&Schema>) -> Value {
    let mut item = ref_type(schema);
    if let Some(o) = item.as_object_mut() {
        o.remove("description");
        if let Some(Value::Array(one_of)) = o.get_mut("oneOf") {
            one_of
                .push(json!({"const": "class:hard", "description": "Every hard reference type."}));
            one_of
                .push(json!({"const": "class:soft", "description": "Every soft reference type."}));
        }
    }
    json!({
        "type": "array",
        "description": "The reference types to follow, besides containment (union; default `[\"class:hard\"]`). Selected soft types are followed transitively.",
        "items": item
    })
}

/// The committed output schema of a command (`schemas/<command>.schema.json`).
fn committed(command: &str) -> &'static str {
    match command {
        "status" => include_str!("../../../schemas/status.schema.json"),
        "check" => include_str!("../../../schemas/check.schema.json"),
        "requirements" => include_str!("../../../schemas/requirements.schema.json"),
        "escalate" => include_str!("../../../schemas/escalate.schema.json"),
        "validate" => include_str!("../../../schemas/validate.schema.json"),
        "impact" => include_str!("../../../schemas/impact.schema.json"),
        "stale" => include_str!("../../../schemas/stale.schema.json"),
        "ack" => include_str!("../../../schemas/ack.schema.json"),
        "new" => include_str!("../../../schemas/new.schema.json"),
        "link" => include_str!("../../../schemas/link.schema.json"),
        "rename-id" => include_str!("../../../schemas/rename-id.schema.json"),
        "lock" => include_str!("../../../schemas/lock.schema.json"),
        "coverage" => include_str!("../../../schemas/coverage.schema.json"),
        "mentions" => include_str!("../../../schemas/mentions.schema.json"),
        "mentions-review" => include_str!("../../../schemas/mentions-review.schema.json"),
        "mentions-apply" => include_str!("../../../schemas/mentions-apply.schema.json"),
        "notlink" => include_str!("../../../schemas/notlink.schema.json"),
        "ref-profile" => include_str!("../../../schemas/ref-profile.schema.json"),
        "skill" => include_str!("../../../schemas/skill.schema.json"),
        "anchor" => include_str!("../../../schemas/anchor.schema.json"),
        // 010 US3: generated by `plumb-related` (crates/plumb-related/tests/json_schema.rs).
        "related" => include_str!("../../../schemas/related.schema.json"),
        "sections" => include_str!("../../../schemas/sections.schema.json"),
        other => unreachable!("no committed schema for `{other}`"),
    }
}

/// The MCP-only fields of `structuredContent` (contracts/mcp.md "Results"), as JSON
/// Schema properties.
pub fn result_extension() -> Value {
    json!({
        "exit_code": {
            "description": "The exit code the equivalent CLI command returns.",
            "type": "integer",
            "minimum": 0
        },
        "guidance": {
            "description": "The next step: what to do with this result.",
            "type": "object",
            "properties": {
                "kind": {
                    "type": "string",
                    "enum": ["fix-error", "decide-schema", "adopt", "fix-findings", "review", "wait-on-user", "link-mentions", "fix-review", "lock", "none"]
                },
                "message": {"type": "string"},
                "command": {"type": ["string", "null"]}
            },
            "required": ["kind", "message", "command"]
        },
        "truncation": {
            "description": "Present only when lists were cut (by `limit` or the 40,000-character cap): the number of entries left out (per list in an `omitted` object next to the list) and the command that returns everything.",
            "type": "object",
            "properties": {
                "truncated": {"type": "boolean"},
                "omitted": {"type": "integer", "minimum": 0},
                "full_command": {"type": "string"}
            },
            "required": ["truncated", "omitted", "full_command"]
        },
        "version_mismatch": {
            "description": "Present only when the running plumb differs from the version the plugin was generated for (`--expect-version`): the notice, and both versions.",
            "type": "object",
            "properties": {
                "message": {"type": "string"},
                "expected": {"type": "string"},
                "running": {"type": "string"}
            },
            "required": ["message", "expected", "running"]
        }
    })
}

/// The output schema: the committed envelope schema; `result` may also be `null` (a run that
/// produced no result, exit 3: `schemas/error.schema.json`); plus [`result_extension`], with
/// `exit_code` and `guidance` required.
pub fn output_schema(command: &str) -> Value {
    let mut s: Value = serde_json::from_str(committed(command)).expect("committed schemas parse");
    let props = s["properties"]
        .as_object_mut()
        .expect("envelope schemas have properties");
    let result = props.get("result").cloned().unwrap_or(Value::Null);
    props.insert(
        "result".into(),
        json!({"anyOf": [result, {"type": "null"}]}),
    );
    if let Value::Object(ext) = result_extension() {
        for (k, v) in ext {
            props.insert(k, v);
        }
    }
    if let Some(Value::Array(req)) = s.get_mut("required") {
        req.push(json!("exit_code"));
        req.push(json!("guidance"));
    }
    // 006 (contracts/mcp.md): the `mentions` tool with `review: true` returns the result of
    // `mentions --review`, so its `result` may also be that one.
    if command == "mentions" {
        let review: Value =
            serde_json::from_str(committed("mentions-review")).expect("committed schemas parse");
        if let Some(Value::Array(any)) = s["properties"]["result"].get_mut("anyOf") {
            any.insert(1, review["properties"]["result"].clone());
        }
        if let (Some(Value::Object(defs)), Some(Value::Object(more))) =
            (s.get_mut("$defs"), review.get("$defs"))
        {
            for (k, v) in more {
                defs.entry(k.clone()).or_insert_with(|| v.clone());
            }
        }
    }
    s
}

/// The tool definitions of [`TOOL_NAMES`], in that order. `schema` is the corpus schema, or
/// `None` when it cannot be read or has errors.
pub fn tools(schema: Option<&Schema>) -> Vec<ToolDef> {
    TOOL_NAMES.iter().map(|n| tool(n, schema)).collect()
}

/// The `tools/list` result: `{"tools": [...]}`.
pub fn tools_list(schema: Option<&Schema>) -> Value {
    json!({"tools": tools(schema).iter().map(ToolDef::to_json).collect::<Vec<_>>()})
}

/// The `mentions` tool description (contracts/mcp.md): what a mention can name is derived from
/// the schema's `[mentions]` as in the guide (documents and sections; configured names with
/// `names`, defined terms with `terms`); without a schema, every kind plumb can report.
fn mentions_description(schema: Option<&Schema>) -> &'static str {
    macro_rules! text {
        ($kinds:literal) => {
            concat!(
                "Lists text that names ",
                $kinds,
                " without a declared reference. For each one: declare the reference with `link` \
                 when the text depends on or refers to it; otherwise mark it as a plain mention \
                 with the given marker, or record that it is not a link with `notlink`. Advisory: \
                 never blocks."
            )
        };
    }
    let (names, terms) = match schema {
        Some(s) => (!s.mentions.names.is_empty(), s.mentions.terms.is_some()),
        None => (true, true),
    };
    match (names, terms) {
        (false, false) => text!("a document or section"),
        (true, false) => text!("a document, section or configured name"),
        (false, true) => text!("a document, section or defined term"),
        (true, true) => text!("a document, section, configured name or defined term"),
    }
}

fn tool(name: &'static str, schema: Option<&Schema>) -> ToolDef {
    let (description, input_schema, command) = match name {
        "status" => (
            "The overview at any time: what changed since the last lock, what needs review, what waits on the user, the caveats, and the next step (in `guidance`). Call when you start and whenever you are unsure what to do next. `address` narrows the lists to one item.",
            object(vec![("address", address()), ("limit", limit())], &[]),
            "status",
        ),
        "check" => (
            "The completion check, read-only: complete, waiting on the user, or blocked with the items to resolve. Call before you finish. Blocked: update each listed dependent, acknowledge it only when it still holds as written, or escalate it when the decision belongs to the user; fix the listed findings. Waiting on the user: finish and tell the user the questions; do not lock. Complete: call lock.",
            object(vec![("address", address()), ("limit", limit())], &[]),
            "check",
        ),
        "requirements" => (
            "Call before changing a section: lists what it must stay consistent with, with the text of each direct requirement. If the intended change contradicts one of them, do not edit: ask the user first.",
            object(
                vec![
                    (
                        "target",
                        string(
                            "A file ID, a section address (`<id>#<anchor>`) or a corpus-relative file path.",
                        ),
                    ),
                    (
                        "soft",
                        boolean("Also list the direct soft (informational) targets."),
                    ),
                    ("limit", limit()),
                ],
                &["target"],
            ),
            "requirements",
        ),
        "validate" => (
            "Report every finding in the corpus: schema fields, IDs, anchors, references, cycles and constraints, each with its fix. Call after editing to check your changes. `path` narrows the findings to a file or directory.",
            object(
                vec![
                    (
                        "path",
                        string(
                            "Only findings in this corpus-relative file, or in the files below this directory.",
                        ),
                    ),
                    ("limit", limit()),
                ],
                &[],
            ),
            "validate",
        ),
        "impact" => (
            "List what depends on a file ID, section address or file: the items to review if it changes. Call before changing an item to see what the change affects. With `changed`, compares the file with the baseline lock and reports only the items whose content changed.",
            object(
                vec![
                    (
                        "target",
                        string(
                            "A file ID, a section address (`<id>#<anchor>`) or a corpus-relative file path.",
                        ),
                    ),
                    (
                        "changed",
                        boolean(
                            "Compare the target file with the baseline lock; only the items whose content changed count as changed.",
                        ),
                    ),
                    (
                        "soft",
                        boolean("Also list the direct soft (informational) referrers."),
                    ),
                    ("limit", limit()),
                ],
                &["target"],
            ),
            "impact",
        ),
        "stale" => (
            "List the dependents whose dependencies changed since the baseline lock, with their status (unresolved, updated, acknowledged, escalated). Call after editing to see what must be reviewed. `address` narrows the list to one item.",
            object(
                vec![
                    (
                        "address",
                        string(
                            "Only entries whose dependent or dependency is this address or lies inside it (a file ID includes its sections).",
                        ),
                    ),
                    ("limit", limit()),
                ],
                &[],
            ),
            "stale",
        ),
        "ack" => (
            "Acknowledge that a stale dependent still holds after its dependency changed, with the reason; written to plumb.acks. Only when the dependent still holds as written. Never to get past `check`.",
            object(
                vec![
                    ("dependent", string("The stale dependent's address.")),
                    (
                        "dependency",
                        string("The changed dependency's address (CLI `--on`)."),
                    ),
                    (
                        "origin",
                        string(
                            "For a passed-on pair: its origin (`passed_on.origin` in stale), needed when several origins passed it on (CLI `--origin`).",
                        ),
                    ),
                    (
                        "reason",
                        string("Why the dependent still holds as written."),
                    ),
                    (
                        "caveat",
                        string(
                            "Something the user should know although no change is needed; shown to the user until the acknowledgement is pruned. Non-empty when given (CLI `--caveat`).",
                        ),
                    ),
                ],
                &["dependent", "dependency", "reason"],
            ),
            "ack",
        ),
        "escalate" => (
            "Record a question for the user in plumb.escalations, about a stale pair (`dependent`, `dependency`, `origin` for a passed-on pair) or a validation finding (`finding`). When the decision belongs to the user: a change contradicts a requirement, a dependency change looks wrong, or it would revert someone else's change. Escalated items do not block you, but nothing is locked until the user decides.",
            object(
                vec![
                    (
                        "dependent",
                        string(
                            "The stale dependent's address (with `dependency`; not with `finding`).",
                        ),
                    ),
                    (
                        "dependency",
                        string("The changed dependency's address (CLI `--on`)."),
                    ),
                    (
                        "origin",
                        string(
                            "For a passed-on pair: its origin (`passed_on.origin` in stale), needed when several origins passed it on (CLI `--origin`).",
                        ),
                    ),
                    (
                        "finding",
                        json!({
                            "type": "object",
                            "description": "A validation finding in a file you changed, as `validate` reports it (not with `dependent`).",
                            "properties": {
                                "path": {"type": "string", "description": "The finding's corpus-relative path."},
                                "rule": {"type": "string", "description": "The finding's rule code."},
                                "value": {"type": "string", "description": "The finding's value."}
                            },
                            "required": ["path", "rule", "value"],
                            "additionalProperties": false
                        }),
                    ),
                    ("question", string("The question for the user (non-empty).")),
                ],
                &["question"],
            ),
            "escalate",
        ),
        "new" => (
            "Create a document of a schema document type, with a valid ID and frontmatter, in the type's directory. Call instead of writing a new file by hand; then fill in what the result lists.",
            object(
                vec![
                    ("doc_type", doc_type(schema)),
                    ("title", string("The document's title.")),
                    (
                        "id",
                        string("The ID to use (default: derived from the type and title)."),
                    ),
                ],
                &["doc_type", "title"],
            ),
            "new",
        ),
        "link" => (
            "Insert a typed reference from a file or section to a target. Call instead of writing the reference by hand. The reference type decides whether changes to the target must be reviewed.",
            object(
                vec![
                    (
                        "source",
                        string("The file ID or section address that gets the reference."),
                    ),
                    ("ref_type", ref_type(schema)),
                    (
                        "target",
                        string("The referenced file ID or section address."),
                    ),
                ],
                &["source", "ref_type", "target"],
            ),
            "link",
        ),
        "rename_id" => (
            "Rename a file ID or section address and update every reference to it. Call instead of renaming by hand.",
            object(
                vec![
                    ("old", string("The current file ID or section address.")),
                    ("new", string("The new file ID or section address.")),
                ],
                &["old", "new"],
            ),
            "rename-id",
        ),
        "lock" => (
            "Write plumb.lock: record the current state as the reviewed baseline. Refused while dependents are unresolved or touched files have findings. Call when the change is reviewed and complete.",
            object(vec![], &[]),
            "lock",
        ),
        "coverage" => (
            "Answers 'which X have no path to (or from) any Y' in one call: X and Y by document type, node kind and frontmatter field values, over the reference types you choose. Use it for coverage questions instead of many impact or requirements calls. Covers declared references only.",
            object(
                vec![
                    (
                        "from",
                        selector(
                            "X: the nodes to check (an empty object selects every node).",
                            schema,
                        ),
                    ),
                    (
                        "to",
                        selector(
                            "Y: the nodes that cover (an empty object selects every node). A Y node in X's own document never covers it.",
                            schema,
                        ),
                    ),
                    ("via", via(schema)),
                    (
                        "direction",
                        json!({
                            "type": "string",
                            "enum": ["upstream", "downstream"],
                            "description": "`upstream` (default): X's references lead to Y, as requirements. `downstream`: Y's references lead to X, as impact."
                        }),
                    ),
                    (
                        "max_depth",
                        json!({
                            "type": "integer",
                            "minimum": 1,
                            "description": "At most this many references on a path (1 = direct references only; default: any length)."
                        }),
                    ),
                    (
                        "covered",
                        boolean(
                            "Also list the covered X nodes, each with its nearest Y node (ties by address) and the path to it.",
                        ),
                    ),
                    ("limit", limit()),
                ],
                &["from", "to"],
            ),
            "coverage",
        ),
        "mentions" => (
            mentions_description(schema),
            object(
                vec![
                    (
                        "targets",
                        json!({
                            "type": "array",
                            "items": {"type": "string"},
                            "description": "Only mentions in these files (corpus-relative paths), documents (IDs) or sections (`<id>#<anchor>`), their sections included."
                        }),
                    ),
                    (
                        "touched",
                        boolean("Only mentions in files changed since the baseline lock."),
                    ),
                    (
                        "all",
                        boolean(
                            "Also list linked, marked and dismissed (not a link) mentions, unused mention markers and unused not-a-link records.",
                        ),
                    ),
                    (
                        "review",
                        boolean(
                            "Return the suggestions as review lines (`result.lines`, one per suggestion key, `decision` null) to decide and pass to `mentions_apply`. Not with `all`.",
                        ),
                    ),
                    ("limit", limit()),
                ],
                &[],
            ),
            "mentions",
        ),
        "mentions_apply" => (
            "Applies your reviewed decisions on suggestions from `mentions` with `review: true`: each `accept` (with a reference type) declares the reference, each `reject` (with a reason) records that the text is not a link. Nothing is linked without an accept. Refused as a whole when any item is invalid or out of date.",
            object(
                vec![(
                    "decisions",
                    json!({
                        "type": "array",
                        "minItems": 1,
                        "description": "One item per decided suggestion; `from`, `to` and `text` exactly as the review line has them. Suggestions without an item stay as they are.",
                        "items": object(
                            vec![
                                ("from", string("The mentioning item (`from` of the review line).")),
                                ("to", string("The mentioned item (`to` of the review line).")),
                                ("text", string("The matched text (`text` of the review line).")),
                                (
                                    "decision",
                                    json!({
                                        "type": "string",
                                        "enum": ["accept", "reject"],
                                        "description": "`accept`: declare the reference (needs `type`); `reject`: the text is not a link (needs `reason`)."
                                    }),
                                ),
                                (
                                    "type",
                                    string("For `accept`: the reference type to declare (a reference type of plumb.toml; the suggested type is never taken implicitly)."),
                                ),
                                ("reason", string("For `reject`: why the text is not a link.")),
                            ],
                            &["from", "to", "text", "decision"],
                        ),
                    }),
                )],
                &["decisions"],
            ),
            "mentions-apply",
        ),
        "notlink" => (
            "Records that one mention is not a link, with a reason, so it is no longer suggested. Give `from`, `to` and `text` exactly as `mentions` lists the mention (`source`, `target`, `text`) and the `reason`; or `from`, `to`, `reason` and `related: true` to reject a `related` candidate; or `prune: true` to remove the records that no longer apply after edits; or `normalize: true` to sort plumb.notlinks after a merge. Never to silence a real dependency: link it instead.",
            object(
                vec![
                    (
                        "from",
                        string("The mentioning item (`source` in mentions)."),
                    ),
                    (
                        "to",
                        string(
                            "The mentioned item (`target` in mentions); `path:` for an unresolved path (a path that names no file).",
                        ),
                    ),
                    (
                        "text",
                        string("The mention's text, exactly as `text` in mentions."),
                    ),
                    ("reason", string("Why the text is not a link.")),
                    (
                        "prune",
                        boolean("Remove the records that no longer apply to a mention."),
                    ),
                    (
                        "normalize",
                        boolean("Rewrite plumb.notlinks in canonical form (after a merge)."),
                    ),
                    // 010 US3 (FR-024, research R9).
                    (
                        "related",
                        boolean(
                            "Record that `from` and `to` (two addresses that resolve) are not related, with `reason` and without `text`, so `related` no longer lists the pair (either order).",
                        ),
                    ),
                ],
                &[],
            ),
            "notlink",
        ),
        "ref_profile" => (
            "Shows which (source type → target type) pairs occur per reference type, with counts and examples, and suggests constraints to copy into plumb.toml. Use before writing or reviewing constraints, and after importing material. Never writes.",
            object(
                vec![("ref_type", {
                    let mut v = ref_type(schema);
                    v["description"] =
                        Value::from("Only this reference type (default: every reference type).");
                    v
                })],
                &[],
            ),
            "ref-profile",
        ),
        // 010 US1 (FR-007): the CLI's `plumb anchor`.
        "anchor" => (
            "Gives a section an address: the heading with this text in the scope gets an anchor marker, its name derived from the heading text (or `anchor`). Call before linking to or from a section that has no anchor, instead of writing the marker by hand. An existing anchor is reported, never changed; when several headings in the scope have the text, the call is refused with one command per heading (`line`). The result's `mention_changes` lists every mention the anchor adds, removes or changes; not-a-link decisions are kept.",
            object(
                vec![
                    (
                        "scope",
                        string(
                            "A corpus file path, a document ID or a section address `<id>#<anchor>` that contains the heading.",
                        ),
                    ),
                    (
                        "heading",
                        string("The heading text, byte for byte (a code span as its content)."),
                    ),
                    (
                        "line",
                        json!({
                            "type": "integer",
                            "minimum": 1,
                            "description": "The line the heading starts on, when several headings in the scope have the text."
                        }),
                    ),
                    (
                        "anchor",
                        string(
                            "The anchor to use as given (needed when the heading has a letter or digit outside ASCII, or none at all).",
                        ),
                    ),
                    (
                        "dry_run",
                        boolean(
                            "Plan, validate and report the mention changes, but write nothing.",
                        ),
                    ),
                ],
                &["scope", "heading"],
            ),
            "anchor",
        ),
        // 010 US3 (FR-030–FR-037): the CLI's `plumb related`.
        "related" => (
            "Lists where to read: the sections of other documents most related to `subject` (shared rare words, keys and terms, shared references, unmet schema constraints), each with its reasons, best first; pairs already linked, rejected with `notlink` `related: true`, or joined by an open or marked mention (decide those with `mentions` first) are left out (counted in `excluded`). Advisory: a reading list, never a link. Judge each entry by the skill `discover`, then link it with `link` (run its `anchor_command` first when `address` is null) or reject it with `notlink` (`related: true`). `all: true` instead of `subject` ranks the strongest unlinked document pairs of the corpus. Never writes.",
            object(
                vec![
                    (
                        "subject",
                        string(
                            "A document ID, a section address `<id>#<anchor>` or a corpus file path.",
                        ),
                    ),
                    (
                        "all",
                        boolean(
                            "Rank document pairs across the whole corpus instead (no `subject`).",
                        ),
                    ),
                    ("limit", limit()),
                ],
                &[],
            ),
            "related",
        ),
        // 010 US4 (FR-040–FR-042): the CLI's `plumb sections`.
        "sections" => (
            "Exports every section of the documents with an ID (or of `targets`) for an external retriever, such as a host's semantic search or a local embedding model: each with its `address` (or `within` and the `anchor_command` that gives it one), heading path, lines, `prose` (the text `related` ranks) and `signals` (references in and out, mentions, keys, terms). Index `prose` by `address`; judge what the retriever returns by the skill `discover`, then link it with `link`. Files without an ID are listed in `skipped`. Never writes.",
            object(
                vec![(
                    "targets",
                    json!({
                        "type": "array",
                        "items": {"type": "string"},
                        "description": "Only these documents: IDs or corpus-relative file paths."
                    }),
                )],
                &[],
            ),
            "sections",
        ),
        "skill" => (
            SKILL_DESCRIPTION,
            object(
                vec![("name", {
                    let names: Vec<&str> = crate::skills::list().iter().map(|s| s.name).collect();
                    json!({
                        "type": "string",
                        "enum": names,
                        "description": "The skill to return (plumb skill <name>)."
                    })
                })],
                &["name"],
            ),
            "skill",
        ),
        other => unreachable!("unknown tool `{other}`"),
    };
    let mut input_schema = input_schema;
    if entries_enabled(schema) {
        entry_addresses(name, &mut input_schema);
    }
    ToolDef {
        name,
        description,
        input_schema,
        output_schema: output_schema(command),
    }
}

/// 006 US6: whether the schema has a numbering with `entries = true`.
fn entries_enabled(schema: Option<&Schema>) -> bool {
    schema.is_some_and(|s| s.numberings.values().any(|n| n.entries))
}

/// 006 US6 (contracts/mcp.md): with entries enabled, the address parameters of the tools that
/// accept entry addresses say so, and coverage selectors offer the node kind `entry`.
fn entry_addresses(tool: &str, input: &mut Value) {
    const NOTE: &str = " An entry address `<id>@<key>` (one table row or list item of a register, for example `register-decisions@ADR-12`) is accepted too.";
    const PARAMS: [&str; 8] = [
        "target",
        "address",
        "dependent",
        "dependency",
        "origin",
        "source",
        "old",
        "new",
    ];
    let accepts = [
        "link",
        "impact",
        "requirements",
        "stale",
        "ack",
        "escalate",
        "rename_id",
        "status",
        "check",
    ];
    let Some(props) = input.get_mut("properties").and_then(Value::as_object_mut) else {
        return;
    };
    for (k, v) in props.iter_mut() {
        if accepts.contains(&tool)
            && PARAMS.contains(&k.as_str())
            && let Some(Value::String(d)) = v.get_mut("description")
        {
            d.push_str(NOTE);
        }
        if tool == "coverage"
            && let Some(Value::Array(kinds)) = v.pointer_mut("/properties/kind/enum")
        {
            kinds.insert(2, Value::from("entry"));
        }
    }
}
