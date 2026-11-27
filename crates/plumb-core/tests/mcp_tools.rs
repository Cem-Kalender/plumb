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
            "name": "stale",
            "description": "List the dependents whose dependencies changed since the baseline lock, with their status (unresolved, updated, acknowledged). Call after editing to see what must be reviewed. `address` narrows the list to one item.",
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
        }
    ]})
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
                    "enum": ["fix-error", "fix-findings", "review", "wait-on-user", "lock", "none"]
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
    assert_eq!(names, TOOL_NAMES);
    for (name, schema) in outputs {
        let command = if name == "rename_id" {
            "rename-id"
        } else {
            &name
        };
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
                "truncation"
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
        for k in ["exit_code", "guidance", "truncation"] {
            assert_eq!(props[k], extension()[k], "{name}.{k}");
        }
        assert_eq!(
            schema["required"],
            json!([
                "plumb_format",
                "command",
                "complete",
                "result",
                "errors",
                "exit_code",
                "guidance"
            ]),
            "{name}"
        );
    }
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
        ["definition", "memo", "procedure", "regulation", "rule"]
    );
    assert_eq!(
        new.input_schema["properties"]["doc_type"]["oneOf"][1]["description"],
        "An internal memo."
    );
    let base = tools(Some(&example()));
    for (a, b) in defs.iter().zip(&base) {
        if a.name != "new" {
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
