//! Tool-definition goldens (002 T064, FR-041, research R12, data-model.md `ToolDef`): the
//! `tools/list` result for the 001-command tools on the example schema, written by hand. The
//! output schemas are checked against the committed `schemas/` files plus the hand-written
//! MCP extension below.

use std::path::Path;

use plumb_core::mcp_tools::{TOOL_NAMES, schema_hash, tools, tools_list};
use plumb_core::schema::parse_schema;
use serde_json::{Value, json};

fn example() -> plumb_core::schema::Schema {
    parse_schema(include_str!("../../../examples/schema/plumb.toml")).unwrap()
}

const LIMIT: &str = "At most this many entries per list; the entries left out are counted in `omitted`, and `truncation` says so.";

/// The expected `tools/list` result without the `outputSchema` of each tool.
fn expected_inputs() -> Value {
    json!({"tools": [
        {
            "name": "status",
            "description": "The overview at any time: what changed since the last lock, what needs review, what waits on the user, the caveats, and the next step (in `guidance`). Call when you start and whenever you are unsure what to do next. `address` narrows the lists to one item.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "address": {"type": "string", "description": "Only entries whose dependent, dependency or address is this address or lies inside it (a file ID includes its sections); entries without an address are kept."},
                    "limit": {"type": "integer", "minimum": 1, "description": LIMIT}
                },
                "additionalProperties": false
            }
        },
        {
            "name": "check",
            "description": "The completion check, read-only: complete, waiting on the user, or blocked with the items to resolve. Call before you finish. Blocked: update each listed dependent, acknowledge it only when it still holds as written, or escalate it when the decision belongs to the user; fix the listed findings. Waiting on the user: finish and tell the user the questions; do not lock. Complete: call lock.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "address": {"type": "string", "description": "Only entries whose dependent, dependency or address is this address or lies inside it (a file ID includes its sections); entries without an address are kept."},
                    "limit": {"type": "integer", "minimum": 1, "description": LIMIT}
                },
                "additionalProperties": false
            }
        },
        {
            "name": "validate",
            "description": "Report every finding in the corpus: schema fields, IDs, anchors, references, cycles and constraints, each with its fix. Call after editing to check your changes. `path` narrows the findings to a file or directory.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": {"type": "string", "description": "Only findings in this corpus-relative file, or in the files below this directory."},
                    "limit": {"type": "integer", "minimum": 1, "description": LIMIT}
                },
                "additionalProperties": false
            }
        },
        {
            "name": "impact",
            "description": "List what depends on a file ID, section address or file: the items to review if it changes. Call before changing an item to see what the change affects. With `changed`, compares the file with the baseline lock and reports only the items whose content changed.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "target": {"type": "string", "description": "A file ID, a section address (`<id>#<anchor>`) or a corpus-relative file path."},
                    "changed": {"type": "boolean", "description": "Compare the target file with the baseline lock; only the items whose content changed count as changed."},
                    "soft": {"type": "boolean", "description": "Also list the direct soft (informational) referrers."},
                    "limit": {"type": "integer", "minimum": 1, "description": LIMIT}
                },
                "required": ["target"],
                "additionalProperties": false
            }
        },
        {
            "name": "requirements",
            "description": "Call before changing a section: lists what it must stay consistent with, with the text of each direct requirement. If the intended change contradicts one of them, do not edit: ask the user first.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "target": {"type": "string", "description": "A file ID, a section address (`<id>#<anchor>`) or a corpus-relative file path."},
                    "soft": {"type": "boolean", "description": "Also list the direct soft (informational) targets."},
                    "limit": {"type": "integer", "minimum": 1, "description": LIMIT}
                },
                "required": ["target"],
                "additionalProperties": false
            }
        },
        {
            "name": "stale",
            "description": "List the dependents whose dependencies changed since the baseline lock, with their status (unresolved, updated, acknowledged, escalated). Call after editing to see what must be reviewed. `address` narrows the list to one item.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "address": {"type": "string", "description": "Only entries whose dependent or dependency is this address or lies inside it (a file ID includes its sections)."},
                    "limit": {"type": "integer", "minimum": 1, "description": LIMIT}
                },
                "additionalProperties": false
            }
        },
        {
            "name": "ack",
            "description": "Acknowledge that a stale dependent still holds after its dependency changed, with the reason; written to plumb.acks. Only when the dependent still holds as written. Never to get past `check`.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "dependent": {"type": "string", "description": "The stale dependent's address."},
                    "dependency": {"type": "string", "description": "The changed dependency's address (CLI `--on`)."},
                    "origin": {"type": "string", "description": "For a passed-on pair: its origin (`passed_on.origin` in stale), needed when several origins passed it on (CLI `--origin`)."},
                    "reason": {"type": "string", "description": "Why the dependent still holds as written."},
                    "caveat": {"type": "string", "description": "Something the user should know although no change is needed; shown to the user until the acknowledgement is pruned. Non-empty when given (CLI `--caveat`)."}
                },
                "required": ["dependent", "dependency", "reason"],
                "additionalProperties": false
            }
        },
        {
            "name": "escalate",
            "description": "Record a question for the user in plumb.escalations, about a stale pair (`dependent`, `dependency`, `origin` for a passed-on pair) or a validation finding (`finding`). When the decision belongs to the user: a change contradicts a requirement, a dependency change looks wrong, or it would revert someone else's change. Escalated items do not block you, but nothing is locked until the user decides.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "dependent": {"type": "string", "description": "The stale dependent's address (with `dependency`; not with `finding`)."},
                    "dependency": {"type": "string", "description": "The changed dependency's address (CLI `--on`)."},
                    "origin": {"type": "string", "description": "For a passed-on pair: its origin (`passed_on.origin` in stale), needed when several origins passed it on (CLI `--origin`)."},
                    "finding": {
                        "type": "object",
                        "description": "A validation finding in a file you changed, as `validate` reports it (not with `dependent`).",
                        "properties": {
                            "path": {"type": "string", "description": "The finding's corpus-relative path."},
                            "rule": {"type": "string", "description": "The finding's rule code."},
                            "value": {"type": "string", "description": "The finding's value."}
                        },
                        "required": ["path", "rule", "value"],
                        "additionalProperties": false
                    },
                    "question": {"type": "string", "description": "The question for the user (non-empty)."}
                },
                "required": ["question"],
                "additionalProperties": false
            }
        },
        {
            "name": "new",
            "description": "Create a document of a schema document type, with a valid ID and frontmatter, in the type's directory. Call instead of writing a new file by hand; then fill in what the result lists.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "doc_type": {
                        "type": "string",
                        "description": "The document type (from the schema).",
                        "oneOf": [
                            {"const": "definition", "description": "The single authoritative definition of one or more terms."},
                            {"const": "instructions", "description": "Agent instruction file (CLAUDE.md, AGENTS.md, GEMINI.md). Points agents to the documents they must read; plumb plugin may append its block at the end, below your text."},
                            {"const": "procedure", "description": "Step-by-step instructions that carry out rules."},
                            {"const": "regulation", "description": "External law or regulation, quoted or summarized. Use for text the organization does not control."},
                            {"const": "rule", "description": "An internal rule that implements one or more regulations."}
                        ]
                    },
                    "title": {"type": "string", "description": "The document's title."},
                    "id": {"type": "string", "description": "The ID to use (default: derived from the type and title)."}
                },
                "required": ["doc_type", "title"],
                "additionalProperties": false
            }
        },
        {
            "name": "link",
            "description": "Insert a typed reference from a file or section to a target. Call instead of writing the reference by hand. The reference type decides whether changes to the target must be reviewed.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "source": {"type": "string", "description": "The file ID or section address that gets the reference."},
                    "ref_type": {
                        "type": "string",
                        "description": "The reference type (from the schema).",
                        "oneOf": [
                            {"const": "requires", "description": "The source is only correct if the target stays as it is. Use when a change in the target may require changing the source. Hard: changes to the target must be reviewed."},
                            {"const": "see-also", "description": "Related reading. Informational. Soft: informational."},
                            {"const": "uses-term", "description": "The source uses a term defined by the target. Informational. Soft: informational."}
                        ]
                    },
                    "target": {"type": "string", "description": "The referenced file ID or section address."}
                },
                "required": ["source", "ref_type", "target"],
                "additionalProperties": false
            }
        },
        {
            "name": "rename_id",
            "description": "Rename a file ID or section address and update every reference to it. Call instead of renaming by hand.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "old": {"type": "string", "description": "The current file ID or section address."},
                    "new": {"type": "string", "description": "The new file ID or section address."}
                },
                "required": ["old", "new"],
                "additionalProperties": false
            }
        },
        {
            "name": "lock",
            "description": "Write plumb.lock: record the current state as the reviewed baseline. Refused while dependents are unresolved or touched files have findings. Call when the change is reviewed and complete.",
            "inputSchema": {"type": "object", "properties": {}, "additionalProperties": false}
        },
        {
            "name": "coverage",
            "description": "Answers 'which X have no path to (or from) any Y' in one call: X and Y by document type, node kind and frontmatter field values, over the reference types you choose. Use it for coverage questions instead of many impact or requirements calls. Covers declared references only.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "from": selector("X: the nodes to check (an empty object selects every node)."),
                    "to": selector("Y: the nodes that cover (an empty object selects every node). A Y node in X's own document never covers it."),
                    "via": {
                        "type": "array",
                        "description": "The reference types to follow, besides containment (union; default `[\"class:hard\"]`). Selected soft types are followed transitively.",
                        "items": {
                            "type": "string",
                            "oneOf": [
                                {"const": "requires", "description": "The source is only correct if the target stays as it is. Use when a change in the target may require changing the source. Hard: changes to the target must be reviewed."},
                                {"const": "see-also", "description": "Related reading. Informational. Soft: informational."},
                                {"const": "uses-term", "description": "The source uses a term defined by the target. Informational. Soft: informational."},
                                {"const": "class:hard", "description": "Every hard reference type."},
                                {"const": "class:soft", "description": "Every soft reference type."}
                            ]
                        }
                    },
                    "direction": {
                        "type": "string",
                        "enum": ["upstream", "downstream"],
                        "description": "`upstream` (default): X's references lead to Y, as requirements. `downstream`: Y's references lead to X, as impact."
                    },
                    "max_depth": {
                        "type": "integer",
                        "minimum": 1,
                        "description": "At most this many references on a path (1 = direct references only; default: any length)."
                    },
                    "covered": {"type": "boolean", "description": "Also list the covered X nodes, each with its nearest Y node (ties by address) and the path to it."},
                    "limit": {"type": "integer", "minimum": 1, "description": LIMIT}
                },
                "required": ["from", "to"],
                "additionalProperties": false
            }
        },
        {
            "name": "mentions",
            "description": "Lists text that names a document or section without a declared reference. For each one: declare the reference with `link` when the text depends on or refers to it; otherwise mark it as a plain mention with the given marker, or record that it is not a link with `notlink`. Advisory: never blocks.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "targets": {
                        "type": "array",
                        "items": {"type": "string"},
                        "description": "Only mentions in these files (corpus-relative paths), documents (IDs) or sections (`<id>#<anchor>`), their sections included."
                    },
                    "touched": {"type": "boolean", "description": "Only mentions in files changed since the baseline lock."},
                    "all": {"type": "boolean", "description": "Also list linked, marked and dismissed (not a link) mentions, unused mention markers and unused not-a-link records."},
                    "review": {"type": "boolean", "description": "Return the suggestions as review lines (`result.lines`, one per suggestion key, `decision` null) to decide and pass to `mentions_apply`. Not with `all`."},
                    "limit": {"type": "integer", "minimum": 1, "description": "At most this many entries per list; the entries left out are counted in `omitted`, and `truncation` says so."}
                },
                "additionalProperties": false
            }
        },
        {
            "name": "mentions_apply",
            "description": "Applies your reviewed decisions on suggestions from `mentions` with `review: true`: each `accept` (with a reference type) declares the reference, each `reject` (with a reason) records that the text is not a link. Nothing is linked without an accept. Refused as a whole when any item is invalid or out of date.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "decisions": {
                        "type": "array",
                        "minItems": 1,
                        "description": "One item per decided suggestion; `from`, `to` and `text` exactly as the review line has them. Suggestions without an item stay as they are.",
                        "items": {
                            "type": "object",
                            "properties": {
                                "from": {"type": "string", "description": "The mentioning item (`from` of the review line)."},
                                "to": {"type": "string", "description": "The mentioned item (`to` of the review line)."},
                                "text": {"type": "string", "description": "The matched text (`text` of the review line)."},
                                "decision": {"type": "string", "enum": ["accept", "reject"], "description": "`accept`: declare the reference (needs `type`); `reject`: the text is not a link (needs `reason`)."},
                                "type": {"type": "string", "description": "For `accept`: the reference type to declare (a reference type of plumb.toml; the suggested type is never taken implicitly)."},
                                "reason": {"type": "string", "description": "For `reject`: why the text is not a link."}
                            },
                            "required": ["from", "to", "text", "decision"],
                            "additionalProperties": false
                        }
                    }
                },
                "required": ["decisions"],
                "additionalProperties": false
            }
        },
        {
            "name": "notlink",
            "description": "Records that one mention is not a link, with a reason, so it is no longer suggested. Give `from`, `to` and `text` exactly as `mentions` lists the mention (`source`, `target`, `text`) and the `reason`; or `from`, `to`, `reason` and `related: true` to reject a `related` candidate; or `prune: true` to remove the records that no longer apply after edits; or `normalize: true` to sort plumb.notlinks after a merge. Never to silence a real dependency: link it instead.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "from": {"type": "string", "description": "The mentioning item (`source` in mentions)."},
                    "to": {"type": "string", "description": "The mentioned item (`target` in mentions); `path:` for an unresolved path (a path that names no file)."},
                    "text": {"type": "string", "description": "The mention's text, exactly as `text` in mentions."},
                    "reason": {"type": "string", "description": "Why the text is not a link."},
                    "prune": {"type": "boolean", "description": "Remove the records that no longer apply to a mention."},
                    "normalize": {"type": "boolean", "description": "Rewrite plumb.notlinks in canonical form (after a merge)."},
                    "related": {"type": "boolean", "description": "Record that `from` and `to` (two addresses that resolve) are not related, with `reason` and without `text`, so `related` no longer lists the pair (either order)."}
                },
                "additionalProperties": false
            }
        },
        {
            "name": "ref_profile",
            "description": "Shows which (source type → target type) pairs occur per reference type, with counts and examples, and suggests constraints to copy into plumb.toml. Use before writing or reviewing constraints, and after importing material. Never writes.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "ref_type": {
                        "type": "string",
                        "description": "Only this reference type (default: every reference type).",
                        "oneOf": [
                            {"const": "requires", "description": "The source is only correct if the target stays as it is. Use when a change in the target may require changing the source. Hard: changes to the target must be reviewed."},
                            {"const": "see-also", "description": "Related reading. Informational. Soft: informational."},
                            {"const": "uses-term", "description": "The source uses a term defined by the target. Informational. Soft: informational."}
                        ]
                    }
                },
                "additionalProperties": false
            }
        },
        {
            "name": "anchor",
            "description": "Gives a section an address: the heading with this text in the scope gets an anchor marker, its name derived from the heading text (or `anchor`). Call before linking to or from a section that has no anchor, instead of writing the marker by hand. An existing anchor is reported, never changed; when several headings in the scope have the text, the call is refused with one command per heading (`line`). The result's `mention_changes` lists every mention the anchor adds, removes or changes; not-a-link decisions are kept.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "scope": {"type": "string", "description": "A corpus file path, a document ID or a section address `<id>#<anchor>` that contains the heading."},
                    "heading": {"type": "string", "description": "The heading text, byte for byte (a code span as its content)."},
                    "line": {"type": "integer", "minimum": 1, "description": "The line the heading starts on, when several headings in the scope have the text."},
                    "anchor": {"type": "string", "description": "The anchor to use as given (needed when the heading has a letter or digit outside ASCII, or none at all)."},
                    "dry_run": {"type": "boolean", "description": "Plan, validate and report the mention changes, but write nothing."}
                },
                "required": ["scope", "heading"],
                "additionalProperties": false
            }
        },
        {
            "name": "related",
            "description": "Lists where to read: the sections of other documents most related to `subject` (shared rare words, keys and terms, shared references, unmet schema constraints), each with its reasons, best first; pairs already linked, rejected with `notlink` `related: true`, or joined by an open or marked mention (decide those with `mentions` first) are left out (counted in `excluded`). Advisory: a reading list, never a link. Judge each entry by the skill `discover`, then link it with `link` (run its `anchor_command` first when `address` is null) or reject it with `notlink` (`related: true`). `all: true` instead of `subject` ranks the strongest unlinked document pairs of the corpus. Never writes.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "subject": {"type": "string", "description": "A document ID, a section address `<id>#<anchor>` or a corpus file path."},
                    "all": {"type": "boolean", "description": "Rank document pairs across the whole corpus instead (no `subject`)."},
                    "limit": {"type": "integer", "minimum": 1, "description": "At most this many entries per list; the entries left out are counted in `omitted`, and `truncation` says so."}
                },
                "additionalProperties": false
            }
        },
        {
            "name": "sections",
            "description": "Exports every section of the documents with an ID (or of `targets`) for an external retriever, such as a host's semantic search or a local embedding model: each with its `address` (or `within` and the `anchor_command` that gives it one), heading path, lines, `prose` (the text `related` ranks) and `signals` (references in and out, mentions, keys, terms). Index `prose` by `address`; judge what the retriever returns by the skill `discover`, then link it with `link`. Files without an ID are listed in `skipped`. Never writes.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "targets": {
                        "type": "array",
                        "items": {"type": "string"},
                        "description": "Only these documents: IDs or corpus-relative file paths."
                    }
                },
                "additionalProperties": false
            }
        },
        {
            "name": "skill",
            "description": "Returns one of plumb's workflow skills, the same text as `plumb skill <name>`. Call it with `onboard` when there is no plumb.toml or a tool reports no-corpus: it sets plumb up in the repository. `edit` covers changing documents consistently, `relate` linking them, `discover` finding the links the text does not state, and `maintain` schema changes, upgrades and CI. Needs no corpus and reads no file.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "name": {
                        "type": "string",
                        "enum": ["onboard", "relate", "discover", "edit", "maintain"],
                        "description": "The skill to return (plumb skill <name>)."
                    }
                },
                "required": ["name"],
                "additionalProperties": false
            }
        }
    ]})
}

/// A `coverage` selector on the example schema (contracts/mcp.md), written by hand.
fn selector(description: &str) -> Value {
    json!({
        "type": "object",
        "description": description,
        "properties": {
            "doc_types": {
                "type": "array",
                "description": "Document types (none or absent: every type).",
                "items": {
                    "type": "string",
                    "oneOf": [
                        {"const": "definition", "description": "The single authoritative definition of one or more terms."},
                        {"const": "instructions", "description": "Agent instruction file (CLAUDE.md, AGENTS.md, GEMINI.md). Points agents to the documents they must read; plumb plugin may append its block at the end, below your text."},
                        {"const": "procedure", "description": "Step-by-step instructions that carry out rules."},
                        {"const": "regulation", "description": "External law or regulation, quoted or summarized. Use for text the organization does not control."},
                        {"const": "rule", "description": "An internal rule that implements one or more regulations."}
                    ]
                }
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

/// The MCP extension of every output schema (contracts/mcp.md "Results"), written by hand.
fn extension() -> Value {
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

/// The committed `schemas/<command>.schema.json`.
fn committed(command: &str) -> Value {
    let p = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../schemas")
        .join(format!("{command}.schema.json"));
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

#[test]
fn tools_list_on_the_example_schema() {
    let mut got = tools_list(Some(&example()));
    let mut outputs = Vec::new();
    for t in got["tools"].as_array_mut().unwrap() {
        outputs.push((
            t["name"].as_str().unwrap().to_string(),
            t.as_object_mut().unwrap().remove("outputSchema").unwrap(),
        ));
    }
    assert_eq!(got, expected_inputs());
    // Key order is part of the bytes clients see.
    assert_eq!(
        serde_json::to_string(&got).unwrap(),
        serde_json::to_string(&expected_inputs()).unwrap()
    );
    let names: Vec<&str> = outputs.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(
        names,
        [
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
            "anchor",
            "related",
            "sections",
            "skill"
        ]
    );
    assert_eq!(names, TOOL_NAMES);
    for (name, schema) in outputs {
        let command = match name.as_str() {
            "rename_id" => "rename-id",
            "ref_profile" => "ref-profile",
            "mentions_apply" => "mentions-apply",
            other => other,
        };
        if name == "mentions" {
            // 006: `review: true` returns `mentions --review`'s result: one more alternative,
            // and its definitions.
            let review = committed("mentions-review");
            assert_eq!(
                schema["properties"]["result"],
                json!({"anyOf": [base_result(&committed(command)), review["properties"]["result"], {"type": "null"}]})
            );
            for (k, v) in review["$defs"].as_object().unwrap() {
                assert_eq!(&schema["$defs"][k], v, "mentions $defs.{k}");
            }
            for (k, v) in committed(command)["$defs"].as_object().unwrap() {
                assert_eq!(&schema["$defs"][k], v, "mentions $defs.{k}");
            }
            continue;
        }
        let base = committed(command);
        // Every key of the committed schema is kept, in order, except `result` (which may
        // also be null) and the three added properties.
        assert_eq!(
            schema.as_object().unwrap().keys().collect::<Vec<_>>(),
            base.as_object().unwrap().keys().collect::<Vec<_>>(),
            "{name}"
        );
        assert_eq!(schema["$defs"], base["$defs"], "{name}");
        assert_eq!(schema["title"], base["title"], "{name}");
        let props = schema["properties"].as_object().unwrap();
        let keys: Vec<&str> = props.keys().map(String::as_str).collect();
        assert_eq!(
            keys,
            [
                "plumb_format",
                "command",
                "complete",
                "result",
                "errors",
                "exit_code",
                "guidance",
                "truncation",
                "version_mismatch"
            ],
            "{name}"
        );
        for k in ["plumb_format", "command", "complete", "errors"] {
            assert_eq!(props[k], base["properties"][k], "{name}.{k}");
        }
        assert_eq!(
            props["result"],
            json!({"anyOf": [base["properties"]["result"], {"type": "null"}]}),
            "{name}"
        );
        for k in ["exit_code", "guidance", "truncation", "version_mismatch"] {
            assert_eq!(props[k], extension()[k], "{name}.{k}");
        }
        // The committed required list (check's `result` is optional: `null` on input errors)
        // plus `exit_code` and `guidance`.
        let mut required = base["required"].as_array().unwrap().clone();
        required.extend([json!("exit_code"), json!("guidance")]);
        assert_eq!(schema["required"], Value::Array(required), "{name}");
    }
}

fn base_result(base: &Value) -> Value {
    base["properties"]["result"].clone()
}

/// Byte-identical for the same schema and plumb version.
#[test]
fn tool_list_is_byte_identical() {
    let a = serde_json::to_string(&tools_list(Some(&example()))).unwrap();
    let b = serde_json::to_string(&tools_list(Some(&example()))).unwrap();
    assert_eq!(a, b);
}

/// A different schema changes the enums (R12): a new document type appears in `new.doc_type`
/// with its description, and nothing else changes.
#[test]
fn enums_follow_the_schema() {
    let toml = format!(
        "{}\n[doc_types.memo]\ndescription = \"An internal memo.\"\nid_prefix = \"memo\"\ndir = \"memos\"\n",
        include_str!("../../../examples/schema/plumb.toml")
    );
    let schema = parse_schema(&toml).unwrap();
    let defs = tools(Some(&schema));
    let new = defs.iter().find(|t| t.name == "new").unwrap();
    let consts: Vec<&str> = new.input_schema["properties"]["doc_type"]["oneOf"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v["const"].as_str().unwrap())
        .collect();
    assert_eq!(
        consts,
        [
            "definition",
            "instructions",
            "memo",
            "procedure",
            "regulation",
            "rule"
        ]
    );
    assert_eq!(
        new.input_schema["properties"]["doc_type"]["oneOf"][2]["description"],
        "An internal memo."
    );
    // 003: `coverage` selects document types from the same enum.
    let coverage = defs.iter().find(|t| t.name == "coverage").unwrap();
    for side in ["from", "to"] {
        assert_eq!(
            coverage.input_schema["properties"][side]["properties"]["doc_types"]["items"]["oneOf"],
            new.input_schema["properties"]["doc_type"]["oneOf"],
            "{side}"
        );
    }
    let base = tools(Some(&example()));
    for (a, b) in defs.iter().zip(&base) {
        if a.name != "new" && a.name != "coverage" {
            assert_eq!(a, b, "{}", a.name);
        }
    }
}

/// Without a usable schema the type parameters are plain strings (no `oneOf`).
#[test]
fn without_a_schema_the_type_parameters_are_plain_strings() {
    let defs = tools(None);
    let new = defs.iter().find(|t| t.name == "new").unwrap();
    assert_eq!(
        new.input_schema["properties"]["doc_type"],
        json!({"type": "string", "description": "The document type (from the schema)."})
    );
    let link = defs.iter().find(|t| t.name == "link").unwrap();
    assert_eq!(
        link.input_schema["properties"]["ref_type"],
        json!({"type": "string", "description": "The reference type (from the schema)."})
    );
    let coverage = defs.iter().find(|t| t.name == "coverage").unwrap();
    assert_eq!(
        coverage.input_schema["properties"]["from"]["properties"]["doc_types"]["items"],
        json!({"type": "string"})
    );
    assert_eq!(
        coverage.input_schema["properties"]["via"]["items"],
        json!({"type": "string"})
    );
    let profile = defs.iter().find(|t| t.name == "ref_profile").unwrap();
    assert_eq!(
        profile.input_schema["properties"]["ref_type"],
        json!({"type": "string", "description": "Only this reference type (default: every reference type)."})
    );
}

/// The cache key of the tool list: content changes change it, CRLF and a BOM do not.
#[test]
fn schema_hash_is_over_normalized_content() {
    let toml = include_str!("../../../examples/schema/plumb.toml");
    let h = schema_hash(toml);
    assert_eq!(h.len(), 64);
    assert_eq!(
        schema_hash(&format!("\u{feff}{}", toml.replace('\n', "\r\n"))),
        h
    );
    assert_ne!(schema_hash(&format!("{toml}\n")), h);
    // The BLAKE3 test vector of the empty input: the hash is BLAKE3, not another function.
    assert_eq!(
        schema_hash(""),
        "af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262"
    );
}

/// 003 (contracts/mcp.md, Principle II): the `mentions` description names what a mention can
/// name under the schema's `[mentions]`, as the guide does: documents and sections, configured
/// names only with `names`, defined terms only with `terms`; without a schema, every kind. No
/// tool description names a document type, field or domain example.
#[test]
fn mentions_description_follows_the_schema() {
    let base = include_str!("../../../examples/schema/plumb.toml");
    let tail = " without a declared reference. For each one: declare the reference with `link` when the text depends on or refers to it; otherwise mark it as a plain mention with the given marker, or record that it is not a link with `notlink`. Advisory: never blocks.";
    let description = |schema: Option<&plumb_core::schema::Schema>| {
        tools(schema)
            .into_iter()
            .find(|t| t.name == "mentions")
            .unwrap()
            .description
    };
    let with = |table: &str| parse_schema(&format!("{base}\n[mentions]\n{table}")).unwrap();
    for (table, kinds) in [
        ("", "a document or section"),
        ("addresses = \"see-also\"\n", "a document or section"),
        (
            "names = [\"title\"]\n",
            "a document, section or configured name",
        ),
        (
            "terms = \"uses-term\"\n",
            "a document, section or defined term",
        ),
        (
            "names = [\"title\"]\nterms = \"uses-term\"\n",
            "a document, section, configured name or defined term",
        ),
    ] {
        assert_eq!(
            description(Some(&with(table))),
            format!("Lists text that names {kinds}{tail}"),
            "{table}"
        );
    }
    assert_eq!(
        description(None),
        format!("Lists text that names a document, section, configured name or defined term{tail}")
    );
    let schema = example();
    for t in tools(Some(&schema)) {
        for word in schema
            .doc_types
            .keys()
            .chain(schema.ref_types.keys())
            .map(String::as_str)
            .chain(["regulation", "procedure"])
        {
            assert!(
                !t.description.to_lowercase().contains(word),
                "`{}` names `{word}`: {}",
                t.name,
                t.description
            );
        }
    }
}
