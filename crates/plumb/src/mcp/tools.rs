//! Tool calls (002 FR-042, FR-042a; research R11; contracts/mcp.md "Results"). Each tool runs
//! the CLI command it stands for, through the same argument parser and command functions, with
//! `--format json` (and the text rendering of the same run for write tools, `Cli::text_copy`;
//! read-only tools render text in a second run). The result:
//!
//! - `structuredContent`: the CLI's JSON envelope plus `exit_code`, `guidance` and, when lists
//!   were cut, `truncation`. Lists are narrowed by `path`/`address`, capped by `limit`, and cut
//!   at whole entries, in order, until the compact serialization has at most [`JSON_CAP`]
//!   characters; every cut list gets its count in an `omitted` object next to it.
//! - `content[0]`: the CLI's text rendering of the same entries, then the truncation notice and
//!   the guidance, capped at [`crate::hook::CAP`] characters with 001's truncation notice. It
//!   never says anything `structuredContent` lacks.
//! - `content[1]`: `structuredContent`, serialized (compact).
//! - `isError`: exit codes 2, 3 and 5 only.

use std::ffi::OsString;
use std::sync::Mutex;

use clap::Parser;
use serde_json::{Map, Value, json};

use super::jsonrpc::RpcError;
use super::server::Ctx;
use crate::cli::Cli;
use crate::hook::{CAP as TEXT_CAP, MAX_LINE};
use crate::render;

/// The cap on the serialized `structuredContent` (FR-042a): below Claude Code's 50,000-character
/// threshold above which it moves results to a file.
pub const JSON_CAP: usize = 40_000;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Str,
    /// A list of strings (003 `coverage.via`, `mentions.targets`).
    StrList,
    Bool,
    Limit,
    /// `{path, rule, value}`, all strings (escalate's `finding`).
    Finding,
    /// 003 `coverage.from`/`to`: `{doc_types?: [string], kind?: string, where?: [{field, op,
    /// value}]}` with `op` `=` or `!=`.
    Selector,
    /// An integer of at least 1 (`coverage.max_depth`).
    Count,
    /// 006 `mentions_apply.decisions`: at least one `{from, to, text, decision, type?,
    /// reason?}`, strings, `decision` `accept` or `reject` (never null).
    Decisions,
}

/// Whether a list's entries are the first blocks of the text output: one line per entry plus
/// its continuation lines, which start with two spaces.
#[derive(Clone, Copy, PartialEq, Eq)]
enum TextMap {
    Always,
    /// Edit commands print their edits only when there are no errors.
    WhenNoErrors,
    /// Not in the text output (`validate`'s cycles).
    Never,
    /// 006: the entries follow one first line when the list is not empty (the review file's
    /// header, the refusal line of `mentions --apply`).
    AfterHeader,
    /// As `Always`, but advisory: over the text cap, these entries are dropped (from the end)
    /// before any entry of the other lists (012: `mentions` entries, so the unresolved and
    /// ambiguous paths and undefined citations after them stay in the text).
    Advisory,
}

/// A list inside `result` that may be narrowed and cut: `result.<parent…>.<key>`.
struct ListRef {
    parent: &'static [&'static str],
    key: &'static str,
    text: TextMap,
}

const fn list(key: &'static str, text: TextMap) -> ListRef {
    ListRef {
        parent: &[],
        key,
        text,
    }
}

struct Spec {
    name: &'static str,
    /// The CLI command name (envelope `command`).
    command: &'static str,
    params: &'static [(&'static str, Kind, bool)],
    write: bool,
    lists: &'static [ListRef],
    /// How to narrow the call, for the guidance when lists were cut.
    narrow: &'static str,
    /// The text output is not entries first (status, check): when lists were narrowed or cut,
    /// the text drops every entry line naming an address or path that the cut result lacks.
    filter_text: bool,
}

const SPECS: [Spec; 20] = [
    Spec {
        name: "status",
        command: "status",
        params: &[("address", Kind::Str, false), ("limit", Kind::Limit, false)],
        write: false,
        lists: &[
            list("changed", TextMap::Never),
            list("review", TextMap::Never),
            list("escalated_pairs", TextMap::Never),
            list("escalated_findings", TextMap::Never),
            list("caveats", TextMap::Never),
            list("inert_escalations", TextMap::Never),
            list("touched_findings", TextMap::Never),
        ],
        narrow: "call status with `address` or `limit`",
        filter_text: true,
    },
    Spec {
        name: "check",
        command: "check",
        params: &[("address", Kind::Str, false), ("limit", Kind::Limit, false)],
        write: false,
        lists: &[
            list("unresolved", TextMap::Never),
            list("findings", TextMap::Never),
            list("escalated_pairs", TextMap::Never),
            list("escalated_findings", TextMap::Never),
            list("new_caveats", TextMap::Never),
        ],
        narrow: "call check with `address` or `limit`",
        filter_text: true,
    },
    Spec {
        name: "requirements",
        command: "requirements",
        params: &[
            ("target", Kind::Str, true),
            ("soft", Kind::Bool, false),
            ("limit", Kind::Limit, false),
        ],
        write: false,
        lists: &[
            list("items", TextMap::Always),
            list("direct", TextMap::Always),
            list("transitive", TextMap::Always),
            list("soft", TextMap::Always),
            list("cycles", TextMap::Always),
            list("mentions", TextMap::Always),
        ],
        narrow: "call requirements with a narrower `target` or with `limit`",
        filter_text: false,
    },
    Spec {
        name: "escalate",
        command: "escalate",
        params: &[
            ("dependent", Kind::Str, false),
            ("dependency", Kind::Str, false),
            ("origin", Kind::Str, false),
            ("finding", Kind::Finding, false),
            ("question", Kind::Str, true),
        ],
        write: true,
        lists: &[
            list("added", TextMap::Always),
            list("pruned", TextMap::Always),
        ],
        narrow: "run the command below",
        filter_text: false,
    },
    Spec {
        name: "validate",
        command: "validate",
        params: &[("path", Kind::Str, false), ("limit", Kind::Limit, false)],
        write: false,
        lists: &[
            list("findings", TextMap::Always),
            list("cycles", TextMap::Never),
        ],
        narrow: "call validate with `path` or `limit`",
        filter_text: false,
    },
    Spec {
        name: "impact",
        command: "impact",
        params: &[
            ("target", Kind::Str, true),
            ("changed", Kind::Bool, false),
            ("soft", Kind::Bool, false),
            ("limit", Kind::Limit, false),
        ],
        write: false,
        lists: &[
            list("changed", TextMap::Always),
            list("direct", TextMap::Always),
            list("transitive", TextMap::Always),
            list("soft", TextMap::Always),
            list("cycles", TextMap::Always),
            list("mentions", TextMap::Always),
        ],
        narrow: "call impact with a narrower `target` or with `limit`",
        filter_text: false,
    },
    Spec {
        name: "stale",
        command: "stale",
        params: &[("address", Kind::Str, false), ("limit", Kind::Limit, false)],
        write: false,
        lists: &[list("entries", TextMap::Always)],
        narrow: "call stale with `address` or `limit`",
        filter_text: false,
    },
    Spec {
        name: "ack",
        command: "ack",
        params: &[
            ("dependent", Kind::Str, true),
            ("dependency", Kind::Str, true),
            ("origin", Kind::Str, false),
            ("reason", Kind::Str, true),
            ("caveat", Kind::Str, false),
        ],
        write: true,
        lists: &[
            list("added", TextMap::Always),
            list("pruned", TextMap::Always),
        ],
        narrow: "run the command below",
        filter_text: false,
    },
    Spec {
        name: "new",
        command: "new",
        params: &[
            ("doc_type", Kind::Str, true),
            ("title", Kind::Str, true),
            ("id", Kind::Str, false),
        ],
        write: true,
        lists: &[list("edits", TextMap::WhenNoErrors)],
        narrow: "run the command below",
        filter_text: false,
    },
    Spec {
        name: "link",
        command: "link",
        params: &[
            ("source", Kind::Str, true),
            ("ref_type", Kind::Str, true),
            ("target", Kind::Str, true),
        ],
        write: true,
        lists: &[list("edits", TextMap::WhenNoErrors)],
        narrow: "run the command below",
        filter_text: false,
    },
    Spec {
        name: "rename_id",
        command: "rename-id",
        params: &[("old", Kind::Str, true), ("new", Kind::Str, true)],
        write: true,
        lists: &[list("edits", TextMap::WhenNoErrors)],
        narrow: "run the command below",
        filter_text: false,
    },
    // 010 US1 (FR-007): `plumb anchor`.
    Spec {
        name: "anchor",
        command: "anchor",
        params: &[
            ("scope", Kind::Str, true),
            ("heading", Kind::Str, true),
            ("line", Kind::Count, false),
            ("anchor", Kind::Str, false),
            ("dry_run", Kind::Bool, false),
        ],
        write: true,
        lists: &[],
        narrow: "run the command below",
        filter_text: false,
    },
    Spec {
        name: "lock",
        command: "lock",
        params: &[],
        write: true,
        lists: &[
            ListRef {
                parent: &["refused_by"],
                key: "unresolved",
                text: TextMap::Always,
            },
            ListRef {
                parent: &["refused_by"],
                key: "findings",
                text: TextMap::Always,
            },
            list("untouched", TextMap::Always),
        ],
        narrow: "run the command below",
        filter_text: false,
    },
    Spec {
        name: "coverage",
        command: "coverage",
        params: &[
            ("from", Kind::Selector, true),
            ("to", Kind::Selector, true),
            ("via", Kind::StrList, false),
            ("direction", Kind::Str, false),
            ("max_depth", Kind::Count, false),
            ("covered", Kind::Bool, false),
            ("limit", Kind::Limit, false),
        ],
        write: false,
        // The text starts with a header line, so entries are matched by address (`filter_text`).
        lists: &[
            list("uncovered", TextMap::Never),
            list("covered", TextMap::Never),
        ],
        narrow: "call coverage with narrower selectors or with `limit`",
        filter_text: true,
    },
    // 003 (contracts/mcp.md "New tools").
    Spec {
        name: "mentions",
        command: "mentions",
        params: &[
            ("targets", Kind::StrList, false),
            ("touched", Kind::Bool, false),
            ("all", Kind::Bool, false),
            ("review", Kind::Bool, false),
            ("limit", Kind::Limit, false),
        ],
        write: false,
        lists: &[
            // 012: open mentions are advisory; over the text cap they go before the other lists.
            list("entries", TextMap::Advisory),
            list("unused_markers", TextMap::Always),
            list("ambiguous_names", TextMap::Always),
            list("undefined", TextMap::Always),
            list("ambiguous_keys", TextMap::Always),
            // 008 FR-005: one text line per ambiguous path.
            list("ambiguous_paths", TextMap::Always),
            // 008 FR-012: one text line per unresolved path.
            list("unresolved_paths", TextMap::Always),
            list("unused_notlinks", TextMap::Always),
            // 006: `review: true` (the review file: its header, then one line per entry).
            list("lines", TextMap::AfterHeader),
        ],
        narrow: "call mentions with `targets`, `touched` or `limit`",
        filter_text: false,
    },
    // 006 (contracts/mcp.md): `mentions --apply -` with the review file built from `decisions`.
    Spec {
        name: "mentions_apply",
        command: "mentions",
        params: &[("decisions", Kind::Decisions, true)],
        write: true,
        lists: &[
            list("edits", TextMap::WhenNoErrors),
            ListRef {
                parent: &["refused"],
                key: "lines",
                text: TextMap::AfterHeader,
            },
        ],
        narrow: "run the command below",
        filter_text: false,
    },
    // 006 (contracts/mcp.md): `from`, `to`, `text`, `reason`; or `prune`; or `normalize`.
    Spec {
        name: "notlink",
        command: "notlink",
        params: &[
            ("from", Kind::Str, false),
            ("to", Kind::Str, false),
            ("text", Kind::Str, false),
            ("reason", Kind::Str, false),
            ("prune", Kind::Bool, false),
            ("normalize", Kind::Bool, false),
            // 010 US3: `--related`.
            ("related", Kind::Bool, false),
        ],
        write: true,
        lists: &[
            list("added", TextMap::Always),
            list("pruned", TextMap::Always),
        ],
        narrow: "run the command below",
        filter_text: false,
    },
    // 010 US3 (contracts/cli.md "MCP tools"): `subject` or `all: true`; both or neither is
    // the command's own `related.usage` (exit 2). `limit` cuts `entries` or `pairs`.
    Spec {
        name: "related",
        command: "related",
        params: &[
            ("subject", Kind::Str, false),
            ("all", Kind::Bool, false),
            ("limit", Kind::Limit, false),
        ],
        write: false,
        lists: &[
            list("entries", TextMap::Always),
            list("pairs", TextMap::Always),
        ],
        narrow: "call related with a larger `limit`",
        filter_text: false,
    },
    // 010 US4 (contracts/cli.md "MCP tools"): `targets` narrows to documents; `segments` is cut
    // by the result cap like every list.
    Spec {
        name: "sections",
        command: "sections",
        params: &[("targets", Kind::StrList, false)],
        write: false,
        lists: &[list("segments", TextMap::Always)],
        narrow: "call sections with fewer `targets`",
        filter_text: false,
    },
    // 003 US3: the profile is cut by its own rule (pairs inside each reference type, then
    // whole suggestions): `super::ref_profile`.
    Spec {
        name: "ref_profile",
        command: "ref-profile",
        params: &[("ref_type", Kind::Str, false)],
        write: false,
        lists: &[],
        narrow: "call ref_profile with `ref_type`",
        filter_text: false,
    },
];

/// 009 FR-040: the `skill` tool. Its argument is checked like every tool's; it needs no corpus
/// and runs `plumb skill <name>` (contracts/mcp.md "Tool `skill`").
const SKILL_SPEC: Spec = Spec {
    name: "skill",
    command: "skill",
    params: &[("name", Kind::Str, true)],
    write: false,
    lists: &[],
    narrow: "call skill with another `name`",
    filter_text: false,
};

/// The `skill` tool call: no corpus root is resolved.
fn skill_call(ctx: &Ctx<'_, '_>, args: &Map<String, Value>) -> Value {
    let mismatch = crate::context::version_mismatch(ctx.cli);
    let a = match check(&SKILL_SPEC, args) {
        Ok(a) => a,
        Err(b) => return bad_argument(&SKILL_SPEC, &b, mismatch.as_ref()),
    };
    let name = a.str("name").unwrap_or_default();
    if plumb_core::skills::get(name).is_none() {
        let names: Vec<&str> = plumb_core::skills::list().iter().map(|s| s.name).collect();
        let b = bad(
            "name",
            format!(
                "argument `name` must be one of: {} (found `{name}`)",
                names.join(", ")
            ),
        );
        return bad_argument(&SKILL_SPEC, &b, mismatch.as_ref());
    }
    let argv: Vec<OsString> = vec![
        "plumb".into(),
        "--format=json".into(),
        "skill".into(),
        name.into(),
    ];
    let r = run(ctx, argv, false, "");
    let envelope = serde_json::from_slice::<Value>(&r.stdout)
        .unwrap_or_else(|_| usage_envelope("skill", &String::from_utf8_lossy(&r.stderr)));
    skill_result(r.code, envelope, mismatch.as_ref())
}

/// The `skill` tool result (contracts/mcp.md): `structuredContent` is the envelope plus
/// `exit_code` and `guidance` (and the version notice first); `content[0]` is the whole body,
/// uncapped (a body has no entries that could be dropped), preceded only by the version-mismatch
/// line.
fn skill_result(
    code: i32,
    envelope: Value,
    mismatch: Option<&crate::context::VersionMismatch>,
) -> Value {
    let body = envelope["result"]["body"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    let mut sc = envelope;
    sc["exit_code"] = json!(code);
    sc["guidance"] = json!({"kind": "none", "message": "Follow the skill.", "command": null});
    let mut text = body;
    if let Some(m) = mismatch {
        if let Value::Object(rest) = sc {
            let mut first = Map::new();
            first.insert(
                "version_mismatch".into(),
                json!({"message": m.message, "expected": m.expected, "running": m.running}),
            );
            first.extend(rest);
            sc = Value::Object(first);
        }
        text = format!("{}\n{text}", m.message);
    }
    json!({
        "content": [
            {"type": "text", "text": text},
            {"type": "text", "text": sc.to_string()},
        ],
        "structuredContent": sc,
        "isError": matches!(code, 2 | 3 | 5),
    })
}

/// Checked arguments of one call.
struct Args<'a>(&'a Map<String, Value>);

impl Args<'_> {
    fn str(&self, k: &str) -> Option<&str> {
        self.0.get(k).and_then(Value::as_str)
    }
    fn flag(&self, k: &str) -> bool {
        self.0.get(k).and_then(Value::as_bool).unwrap_or(false)
    }
    fn limit(&self) -> Option<usize> {
        self.0
            .get("limit")
            .and_then(Value::as_u64)
            .map(|n| usize::try_from(n).unwrap_or(usize::MAX))
    }
}

/// An argument problem: the argument and what is wrong. Reported as a tool result with
/// `isError: true` (MCP 2025-11-25: input validation errors are tool execution errors, so the
/// model sees them), never as a JSON-RPC error.
struct BadArgument {
    /// Names the argument.
    message: String,
}

fn bad(_argument: &str, message: String) -> BadArgument {
    BadArgument { message }
}

/// Unknown arguments, wrong types, missing required arguments and (escalate) a wrong
/// combination are [`BadArgument`]s. Values are not checked against the schema's enums here:
/// the command refuses an unknown document or reference type itself, with a suggestion, and
/// runs with the current schema (FR-043).
fn check<'a>(spec: &Spec, args: &'a Map<String, Value>) -> Result<Args<'a>, BadArgument> {
    for (k, v) in args {
        let Some((_, kind, _)) = spec.params.iter().find(|(n, _, _)| n == k) else {
            return Err(bad(
                k,
                format!("tool `{}` has no argument `{k}`", spec.name),
            ));
        };
        let ok = match kind {
            Kind::Str => v.is_string(),
            Kind::StrList => v.as_array().is_some_and(|a| a.iter().all(Value::is_string)),
            Kind::Bool => v.is_boolean(),
            Kind::Limit => v.as_u64().is_some_and(|n| n >= 1),
            Kind::Finding => v.as_object().is_some_and(|o| {
                o.len() == 3
                    && ["path", "rule", "value"]
                        .iter()
                        .all(|f| o.get(*f).is_some_and(Value::is_string))
            }),
            Kind::Selector => v.as_object().is_some_and(selector_ok),
            Kind::Count => v.as_u64().is_some_and(|n| n >= 1),
            Kind::Decisions => v
                .as_array()
                .is_some_and(|a| !a.is_empty() && a.iter().all(decision_ok)),
        };
        if !ok {
            let want = match kind {
                Kind::Str => "a string",
                Kind::StrList => "an array of strings",
                Kind::Bool => "a boolean",
                Kind::Limit => "an integer of at least 1",
                Kind::Finding => "an object with exactly the strings `path`, `rule` and `value`",
                Kind::Selector => {
                    "an object with optional `doc_types` (array of strings), `kind` (`file`, `section` or `any`) and `where` (array of objects with exactly the strings `field` (a name without `=`), `op` (`=` or `!=`) and `value`)"
                }
                Kind::Count => "an integer of at least 1",
                Kind::Decisions => {
                    "a non-empty array of objects with the strings `from`, `to`, `text` and `decision` (`accept` or `reject`, never null), and optionally the strings `type` and `reason`"
                }
            };
            return Err(bad(k, format!("argument `{k}` must be {want}")));
        }
        // `via: []` follows nothing (an argument error); `targets: []` is the whole corpus.
        if *kind == Kind::StrList && k == "via" && v.as_array().is_some_and(Vec::is_empty) {
            return Err(bad(
                k,
                format!(
                    "argument `{k}` must name at least one reference type or class; omit it to follow `class:hard`"
                ),
            ));
        }
    }
    for (k, _, required) in spec.params {
        if *required && !args.contains_key(*k) {
            return Err(bad(k, format!("missing required argument `{k}`")));
        }
    }
    // 006: `review` and `all` are exclusive, as `--review` and `--all` (exit 2).
    if spec.name == "mentions"
        && [("review"), ("all")]
            .iter()
            .all(|k| args.get(*k).and_then(Value::as_bool).unwrap_or(false))
    {
        return Err(bad(
            "review",
            "give `review: true` or `all: true`, not both".into(),
        ));
    }
    if spec.name == "notlink" {
        let has = |k: &str| args.contains_key(k);
        let on = |k: &str| args.get(k).and_then(Value::as_bool).unwrap_or(false);
        // 010 US3: `related: true` records a pair without `text`.
        let record: &[&str] = if on("related") {
            &["from", "to", "reason"]
        } else {
            &["from", "to", "text", "reason"]
        };
        let any = on("related") || record.iter().any(|k| has(k));
        let modes = usize::from(any) + usize::from(on("prune")) + usize::from(on("normalize"));
        if modes != 1 {
            return Err(bad(
                "prune",
                "give `from`, `to`, `text` and `reason` (one record), or `from`, `to`, `reason` and `related: true`, or `prune: true`, or `normalize: true`".into(),
            ));
        }
        if on("related") && has("text") {
            return Err(bad(
                "text",
                "`text` does not apply with `related: true`".into(),
            ));
        }
        if any && let Some(k) = record.iter().find(|k| !has(k)) {
            return Err(bad(k, format!("missing required argument `{k}`")));
        }
    }
    if spec.name == "escalate" {
        let has = |k: &str| args.contains_key(k);
        let pair = has("dependent") || has("dependency") || has("origin");
        if pair && has("finding") {
            return Err(bad(
                "finding",
                "give either `dependent` and `dependency` (a stale pair) or `finding`, not both"
                    .into(),
            ));
        }
        if !has("finding") {
            for k in ["dependent", "dependency"] {
                if !has(k) {
                    return Err(bad(
                        k,
                        format!(
                            "missing argument `{k}`: give `dependent` and `dependency` (a stale pair) or `finding`"
                        ),
                    ));
                }
            }
        }
    }
    Ok(Args(args))
}

/// One `mentions_apply` decision (contracts/mcp.md): the key strings, `decision` `accept` or
/// `reject`, optional string `type` and `reason`, nothing else.
fn decision_ok(v: &Value) -> bool {
    v.as_object().is_some_and(|o| {
        ["from", "to", "text"]
            .iter()
            .all(|k| o.get(*k).is_some_and(Value::is_string))
            && matches!(
                o.get("decision").and_then(Value::as_str),
                Some("accept" | "reject")
            )
            && o.iter().all(|(k, v)| match k.as_str() {
                "from" | "to" | "text" | "decision" => true,
                "type" | "reason" => v.is_string(),
                _ => false,
            })
    })
}

/// The review file `mentions_apply` passes to `mentions --apply -`: the header, then one line
/// per decision, in the given order.
fn review_file(a: &Args<'_>) -> String {
    let mut s = String::from(plumb_core::review::REVIEW_HEADER);
    s.push('\n');
    for d in
        a.0.get("decisions")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
    {
        s.push_str(&d.to_string());
        s.push('\n');
    }
    s
}

/// A `coverage` selector object (contracts/mcp.md): only `doc_types`, `kind` and `where`, of
/// the right shapes. Type names and field names are checked by the command (refusals with
/// suggestions), as for `new` and `link`.
fn selector_ok(o: &Map<String, Value>) -> bool {
    o.iter().all(|(k, v)| match k.as_str() {
        "doc_types" => v.as_array().is_some_and(|a| a.iter().all(Value::is_string)),
        "kind" => matches!(v.as_str(), Some("file" | "section" | "entry" | "any")),
        "where" => v.as_array().is_some_and(|a| {
            a.iter().all(|c| {
                c.as_object().is_some_and(|c| {
                    c.len() == 3
                        && c.get("field")
                            .and_then(Value::as_str)
                            .is_some_and(|f| !f.contains('='))
                        && c.get("value").is_some_and(Value::is_string)
                        && matches!(c.get("op").and_then(Value::as_str), Some("=" | "!="))
                })
            })
        }),
        _ => false,
    })
}

/// The `coverage` options of a selector (`from` or `to`): `--from=<types>` always (an empty
/// list selects every type), then the kind and the conditions.
fn selector_args(name: &str, v: Option<&Value>) -> Vec<String> {
    let empty = Map::new();
    let o = v.and_then(Value::as_object).unwrap_or(&empty);
    let types: Vec<&str> = o
        .get("doc_types")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    let mut out = vec![format!("--{name}={}", types.join(","))];
    if let Some(k) = o.get("kind").and_then(Value::as_str) {
        out.push(format!("--{name}-kind={k}"));
    }
    for c in o
        .get("where")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        // The unambiguous forms, split at the first `=`: a value may contain `!=` or `=`.
        let f = |k: &str| c[k].as_str().unwrap_or_default();
        let form = if f("op") == "!=" { "ne" } else { "eq" };
        out.push(format!(
            "--{name}-where-{form}={}={}",
            f("field"),
            f("value")
        ));
    }
    out
}

/// A word of a shell command line, single-quoted when it contains anything but
/// `[A-Za-z0-9#/._:=@+-]`.
fn shell_word(s: &str) -> String {
    let plain = !s.is_empty()
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || "#/._:=@+-".contains(c));
    if plain {
        s.to_string()
    } else {
        format!("'{}'", s.replace('\'', "'\\''"))
    }
}

/// The CLI arguments after the global options, and the CLI command that returns everything.
fn command_line(spec: &Spec, a: &Args<'_>) -> (Vec<String>, String) {
    let s = |k: &str| a.str(k).unwrap_or_default().to_string();
    let (argv, words): (Vec<String>, Vec<String>) = match spec.name {
        "validate" => (vec!["validate".into()], vec!["validate".into()]),
        "impact" => {
            let mut argv = vec!["impact".to_string()];
            let mut words = argv.clone();
            for flag in ["changed", "soft"] {
                if a.flag(flag) {
                    argv.push(format!("--{flag}"));
                    words.push(format!("--{flag}"));
                }
            }
            argv.extend(["--".to_string(), s("target")]);
            words.push(shell_word(&s("target")));
            (argv, words)
        }
        "stale" => (vec!["stale".into()], vec!["stale".into()]),
        "status" => (vec!["status".into()], vec!["status".into()]),
        "check" => (vec!["check".into()], vec!["check".into()]),
        "requirements" => {
            let mut argv = vec!["requirements".to_string()];
            let mut words = argv.clone();
            if a.flag("soft") {
                argv.push("--soft".into());
                words.push("--soft".into());
            }
            argv.extend(["--".to_string(), s("target")]);
            words.push(shell_word(&s("target")));
            (argv, words)
        }
        "escalate" => {
            let mut argv = vec!["escalate".to_string()];
            match a.0.get("finding") {
                Some(f) => {
                    let f = |k: &str| f[k].as_str().unwrap_or_default().to_string();
                    argv.extend([
                        format!("--finding={}", f("path")),
                        format!("--rule={}", f("rule")),
                        format!("--value={}", f("value")),
                        format!("--question={}", s("question")),
                    ]);
                }
                None => {
                    argv.push(format!("--on={}", s("dependency")));
                    if let Some(origin) = a.str("origin") {
                        argv.push(format!("--origin={origin}"));
                    }
                    argv.extend([
                        format!("--question={}", s("question")),
                        "--".to_string(),
                        s("dependent"),
                    ]);
                }
            }
            // Lists the escalations with their questions.
            (argv, vec!["status".into()])
        }
        "ack" => {
            let mut argv = vec!["ack".to_string(), format!("--on={}", s("dependency"))];
            if let Some(origin) = a.str("origin") {
                argv.push(format!("--origin={origin}"));
            }
            argv.push(format!("--reason={}", s("reason")));
            if let Some(caveat) = a.str("caveat") {
                argv.push(format!("--caveat={caveat}"));
            }
            argv.extend(["--".to_string(), s("dependent")]);
            // Lists the acknowledgements: what `ack` reports.
            (argv, vec!["stale".into()])
        }
        "notlink" => {
            let argv = if a.flag("prune") {
                vec!["notlink".to_string(), "--prune".to_string()]
            } else if a.flag("normalize") {
                vec!["notlink".to_string(), "--normalize".to_string()]
            } else if a.flag("related") {
                vec![
                    "notlink".to_string(),
                    "--related".to_string(),
                    format!("--reason={}", s("reason")),
                    "--".to_string(),
                    s("from"),
                    s("to"),
                ]
            } else {
                vec![
                    "notlink".to_string(),
                    format!("--text={}", s("text")),
                    format!("--reason={}", s("reason")),
                    "--".to_string(),
                    s("from"),
                    s("to"),
                ]
            };
            // Lists the records and the mentions they dismiss.
            (argv, vec!["mentions".into(), "--all".into()])
        }
        "new" => {
            let mut argv = vec!["new".to_string(), format!("--title={}", s("title"))];
            if let Some(id) = a.str("id") {
                argv.push(format!("--id={id}"));
            }
            argv.extend(["--".to_string(), s("doc_type")]);
            (argv, vec!["validate".into()])
        }
        "link" => (
            vec![
                "link".into(),
                "--".into(),
                s("source"),
                s("ref_type"),
                s("target"),
            ],
            vec!["validate".into()],
        ),
        "rename_id" => (
            vec!["rename-id".into(), "--".into(), s("old"), s("new")],
            vec!["validate".into()],
        ),
        "anchor" => {
            let mut argv = vec!["anchor".to_string()];
            if let Some(n) = a.0.get("line").and_then(Value::as_u64) {
                argv.push(format!("--line={n}"));
            }
            if let Some(x) = a.str("anchor") {
                argv.push(format!("--anchor={x}"));
            }
            if a.flag("dry_run") {
                argv.push("--dry-run".to_string());
            }
            argv.extend(["--".to_string(), s("scope"), s("heading")]);
            (argv, vec!["validate".into()])
        }
        "lock" => (vec!["lock".into()], vec!["lock".into(), "--check".into()]),
        "coverage" => {
            let mut opts = selector_args("from", a.0.get("from"));
            opts.extend(selector_args("to", a.0.get("to")));
            for v in
                a.0.get("via")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
            {
                opts.push(format!("--via={}", v.as_str().unwrap_or_default()));
            }
            if let Some(d) = a.str("direction") {
                opts.push(format!("--direction={d}"));
            }
            if let Some(n) = a.0.get("max_depth").and_then(Value::as_u64) {
                opts.push(format!("--max-depth={n}"));
            }
            if a.flag("covered") {
                opts.push("--covered".into());
            }
            let mut words = vec!["coverage".to_string()];
            for o in &opts {
                match o.split_once('=') {
                    Some((k, v)) if k.starts_with("--") => {
                        words.push(k.to_string());
                        words.push(shell_word(v));
                    }
                    _ => words.push(o.clone()),
                }
            }
            let mut argv = vec!["coverage".to_string()];
            argv.extend(opts);
            (argv, words)
        }
        "mentions_apply" => (
            vec!["mentions".into(), "--apply".into(), "-".into()],
            vec!["mentions".into(), "--apply".into(), "<file>".into()],
        ),
        "mentions" => {
            let mut argv = vec!["mentions".to_string()];
            for flag in ["touched", "all", "review"] {
                if a.flag(flag) {
                    argv.push(format!("--{flag}"));
                }
            }
            let mut words = argv.clone();
            argv.push("--".to_string());
            for t in
                a.0.get("targets")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
            {
                argv.push(t.to_string());
                words.push(shell_word(t));
            }
            (argv, words)
        }
        "sections" => {
            let mut argv = vec!["sections".to_string()];
            let mut words = argv.clone();
            argv.push("--".to_string());
            for t in
                a.0.get("targets")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
            {
                // The printed command ends its options with `--` too, before the first target.
                if words.len() == 1 {
                    words.push("--".to_string());
                }
                argv.push(t.to_string());
                words.push(shell_word(t));
            }
            (argv, words)
        }
        "related" => {
            let mut argv = vec!["related".to_string()];
            let mut words = argv.clone();
            if a.flag("all") {
                argv.push("--all".into());
                words.push("--all".into());
            }
            if let Some(subject) = a.str("subject") {
                argv.extend(["--".to_string(), subject.to_string()]);
                words.extend(["--".to_string(), shell_word(subject)]);
            }
            (argv, words)
        }
        "ref_profile" => {
            let mut argv = vec!["ref-profile".to_string()];
            let mut words = argv.clone();
            if let Some(t) = a.str("ref_type") {
                argv.push(format!("--ref-type={t}"));
                words.extend(["--ref-type".to_string(), shell_word(t)]);
            }
            (argv, words)
        }
        other => unreachable!("no tool `{other}`"),
    };
    (argv, format!("plumb {}", words.join(" ")))
}

/// One command run: exit code, stdout, stderr, and the text copy (write tools).
struct Run {
    code: i32,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
    text: Option<Vec<u8>>,
}

fn run(ctx: &Ctx<'_, '_>, argv: Vec<OsString>, text_copy: bool, input: &str) -> Run {
    let mut cli = match Cli::try_parse_from(argv) {
        Ok(c) => c,
        Err(e) => {
            return Run {
                code: crate::exit::Exit::Usage.code(),
                stdout: Vec::new(),
                stderr: e.render().to_string().into_bytes(),
                text: None,
            };
        }
    };
    if text_copy {
        cli.text_copy = Some(Mutex::new(Vec::new()));
    }
    let env = ctx.env;
    let go = |cli: &Cli| {
        let (mut o, mut e) = (Vec::new(), Vec::new());
        let code = crate::dispatch(cli, env, &Ok(input.to_string()), &mut o, &mut e);
        (code, o, e)
    };
    let (code, stdout, stderr) = match &ctx.pool {
        Some(pool) => pool.install(|| go(&cli)),
        None => go(&cli),
    };
    let text = cli
        .text_copy
        .take()
        .map(|m| m.into_inner().unwrap_or_else(|p| p.into_inner()));
    Run {
        code,
        stdout,
        stderr,
        text,
    }
}

/// Run a tool. An unknown tool is `-32602`; everything else, including bad arguments and a
/// corpus root that cannot be resolved (FR-044), is a tool result.
pub fn call(ctx: &Ctx<'_, '_>, name: &str, args: &Map<String, Value>) -> Result<Value, RpcError> {
    if name == SKILL_SPEC.name {
        return Ok(skill_call(ctx, args));
    }
    let Some(spec) = SPECS.iter().find(|s| s.name == name) else {
        return Err(RpcError::invalid_params(
            "name",
            format!("Invalid params: unknown tool `{name}`"),
        ));
    };
    let mismatch = crate::context::version_mismatch(ctx.cli);
    let a = match check(spec, args) {
        Ok(a) => a,
        Err(b) => return Ok(bad_argument(spec, &b, mismatch.as_ref())),
    };
    let (tail, full_command) = command_line(spec, &a);
    let argv = |root: Option<&std::path::Path>, format: &str| {
        let mut v: Vec<OsString> = vec!["plumb".into()];
        if let Some(r) = root {
            let mut o = OsString::from("--root=");
            o.push(r.as_os_str());
            v.push(o);
        }
        v.push(format!("--format={format}").into());
        v.extend(tail.iter().map(OsString::from));
        v
    };
    let (code, json, text) = match ctx.root() {
        // The root error, rendered by the command's own exit-3 path (`emit_errors`).
        Err(e) => match Cli::try_parse_from(argv(None, "json")) {
            Ok(mut cli) => {
                cli.text_copy = Some(Mutex::new(Vec::new()));
                let mut o = Vec::new();
                let code = crate::emit_errors(&cli, &mut o, vec![*e]);
                let t = cli
                    .text_copy
                    .take()
                    .map(|m| m.into_inner().unwrap_or_else(|p| p.into_inner()))
                    .unwrap_or_default();
                (code, o, t)
            }
            Err(clap) => (2, Vec::new(), clap.render().to_string().into_bytes()),
        },
        Ok(root) => {
            // 006: `mentions_apply` passes its decisions as the review file on stdin.
            let input = if spec.name == "mentions_apply" {
                review_file(&a)
            } else {
                String::new()
            };
            let r = run(ctx, argv(Some(&root), "json"), spec.write, &input);
            let text = match r.text {
                Some(t) => t,
                None if spec.write => Vec::new(),
                None if r.stdout.is_empty() => r.stderr.clone(),
                None => {
                    let t = run(ctx, argv(Some(&root), "text"), false, "");
                    if t.stdout.is_empty() {
                        t.stderr
                    } else {
                        t.stdout
                    }
                }
            };
            let text = if text.is_empty() {
                r.stderr.clone()
            } else {
                text
            };
            (r.code, r.stdout, text)
        }
    };
    let envelope = match serde_json::from_slice::<Value>(&json) {
        Ok(v @ Value::Object(_)) => v,
        // No JSON (a usage error): the error as an envelope, like exit 3's.
        _ => usage_envelope(spec.command, &String::from_utf8_lossy(&text)),
    };
    Ok(result(
        spec,
        &a,
        code,
        envelope,
        &String::from_utf8_lossy(&text),
        &full_command,
        mismatch.as_ref(),
    ))
}

/// A [`BadArgument`] as a tool result: the envelope of a usage error (exit 2, `result: null`,
/// one error of kind `usage` with code `invalid-argument`), `isError: true`.
fn bad_argument(
    spec: &Spec,
    b: &BadArgument,
    mismatch: Option<&crate::context::VersionMismatch>,
) -> Value {
    let mut e = plumb_core::output::OutputError::new("usage", b.message.clone());
    e.code = Some("invalid-argument".into());
    let text = render::error_line(&e);
    let env = plumb_core::output::Envelope::new(spec.command, false, Value::Null, vec![e]);
    let envelope = serde_json::to_value(&env).expect("envelopes serialize");
    let no_args = Map::new();
    let args = Args(&no_args);
    result(spec, &args, 2, envelope, &text, "", mismatch)
}

fn usage_envelope(command: &str, message: &str) -> Value {
    let mut e = plumb_core::output::OutputError::new("usage", message.trim_end().to_string());
    e.path = None;
    let env = plumb_core::output::Envelope::new(command, false, Value::Null, vec![e]);
    serde_json::to_value(&env).expect("envelopes serialize")
}

pub(super) fn chars(v: &Value) -> usize {
    v.to_string().chars().count()
}

/// The parent object of a list, if `result` has it.
fn parent_mut<'v>(result: &'v mut Value, path: &[&str]) -> Option<&'v mut Map<String, Value>> {
    let mut cur = result;
    for p in path {
        cur = cur.get_mut(*p)?;
    }
    cur.as_object_mut()
}

fn parent<'v>(result: &'v Value, path: &[&str]) -> Option<&'v Map<String, Value>> {
    let mut cur = result;
    for p in path {
        cur = cur.get(*p)?;
    }
    cur.as_object()
}

/// Whether `entry` stays under the narrowing arguments.
fn keep(spec: &Spec, a: &Args<'_>, list: &ListRef, entry: &Value) -> bool {
    match (spec.name, list.key) {
        ("validate", "findings") => match a.str("path") {
            None => true,
            Some(p) => {
                let p = p.trim_start_matches("./").trim_end_matches('/');
                let path = entry["path"].as_str().unwrap_or_default();
                p.is_empty() || path == p || path.starts_with(&format!("{p}/"))
            }
        },
        ("stale" | "status" | "check", _) => match a.str("address") {
            None => true,
            Some(addr) => {
                // 006 US6: a file ID also includes its entries (`<id>@<key>`).
                let inside = |x: &str| {
                    x == addr
                        || x.starts_with(&format!("{addr}#"))
                        || x.starts_with(&format!("{addr}@"))
                };
                // The addresses of an entry: its own fields, or those of the one object it
                // wraps (an inert pair escalation).
                let fields = |o: &Map<String, Value>| -> Vec<String> {
                    ["dependent", "dependency", "address"]
                        .iter()
                        .filter_map(|k| o.get(*k).and_then(Value::as_str).map(str::to_string))
                        .collect()
                };
                let mut found = entry.as_object().map(fields).unwrap_or_default();
                if found.is_empty()
                    && let Some(o) = entry.as_object()
                {
                    for v in o.values() {
                        if let Some(inner) = v.as_object() {
                            found.extend(fields(inner));
                        }
                    }
                }
                // Entries without an address (findings) are kept.
                found.is_empty() || found.iter().any(|x| inside(x))
            }
        },
        _ => true,
    }
}

/// data-model.md `NextStep` for the 001-command tools: a fixed rule from the exit code and the
/// result (contracts/mcp.md: `guidance` on every tool result).
fn guidance(spec: &Spec, code: i32, envelope: &Value) -> (&'static str, String, Option<String>) {
    let r = &envelope["result"];
    let len = |k: &str| r[k].as_array().map_or(0, Vec::len);
    let tool = spec.name;
    match code {
        2 => (
            "fix-error",
            format!(
                "The {tool} call could not run: correct the arguments as `errors` says, then call {tool} again."
            ),
            None,
        ),
        3 => (
            "fix-error",
            format!(
                "Fix the schema or corpus-root error in `errors` (each says how), then call {tool} again."
            ),
            None,
        ),
        5 => (
            "fix-error",
            format!(
                "Some input could not be read or written: fix the errors in `errors`, then call {tool} again."
            ),
            None,
        ),
        4 => (
            "lock",
            "There is no baseline: no plumb.lock exists yet. Call lock to create one.".into(),
            Some("plumb lock".into()),
        ),
        _ if spec.name == "status" && r["next_step"].is_object() => (
            match r["next_step"]["kind"].as_str().unwrap_or("none") {
                "fix-error" => "fix-error",
                "decide-schema" => "decide-schema",
                "adopt" => "adopt",
                "fix-findings" => "fix-findings",
                "review" => "review",
                "wait-on-user" => "wait-on-user",
                "link-mentions" => "link-mentions",
                "lock" => "lock",
                _ => "none",
            },
            r["next_step"]["message"]
                .as_str()
                .unwrap_or_default()
                .to_string(),
            r["next_step"]["command"].as_str().map(str::to_string),
        ),
        _ => match spec.name {
            "status" => ("none", "Nothing to do.".into(), None),
            "check" if code == 6 => (
                "wait-on-user",
                "Waiting on the user: every open item is escalated. Finish and tell the user the questions; do not lock.".into(),
                None,
            ),
            "check" if code == 1 => (
                "review",
                "Blocked: resolve each listed item (update the dependent, acknowledge it only when it still holds as written, or escalate it when the decision belongs to the user; fix the listed findings), then call check again.".into(),
                Some("plumb check".into()),
            ),
            "check" => (
                "lock",
                "Complete: nothing is open. Call lock to record the reviewed state.".into(),
                Some("plumb lock".into()),
            ),
            "requirements" if code == 1 => (
                "fix-error",
                "The target was refused: correct it as `result.refused.fix` says, then call requirements again.".into(),
                None,
            ),
            "requirements" if len("direct") + len("transitive") + len("soft") == 0 => (
                "none",
                "The target has no requirements.".into(),
                None,
            ),
            "requirements" => (
                "review",
                "Keep the change consistent with each listed requirement. If the intended change contradicts one of them, do not edit: ask the user first.".into(),
                None,
            ),
            "escalate" if code == 1 => (
                "fix-error",
                "The escalation was refused: see `result.refused`.".into(),
                None,
            ),
            "escalate" => (
                "wait-on-user",
                "Escalated in plumb.escalations. It does not block you; when you finish, tell the user the question. Nothing is locked until the user decides.".into(),
                None,
            ),
            "validate" if code == 1 => (
                "fix-findings",
                "Fix each finding as its `fix` says, then call validate again.".into(),
                Some("plumb validate".into()),
            ),
            "validate" => ("none", "No findings.".into(), None),
            "impact" if code == 1 => (
                "fix-error",
                "The target was refused: correct it as `result.refused.fix` says, then call impact again.".into(),
                None,
            ),
            "impact" if len("direct") + len("transitive") + len("soft") == 0 => (
                "none",
                "Nothing depends on the target.".into(),
                None,
            ),
            "impact" => (
                "review",
                "After changing the target, review each listed dependent: update it, or acknowledge it with ack when it still holds as written.".into(),
                None,
            ),
            "stale" if code == 1 => (
                "review",
                "Review each unresolved dependent: update it, or acknowledge it with ack when it still holds as written.".into(),
                Some("plumb stale".into()),
            ),
            "stale" => ("none", "Nothing is unresolved.".into(), None),
            "ack" if code == 1 => (
                "fix-error",
                "The acknowledgement was refused: see `result.refused`.".into(),
                None,
            ),
            "ack" => ("none", "Acknowledged in plumb.acks.".into(), None),
            "notlink" if code == 1 => (
                "fix-error",
                "The not-a-link record was refused: see `result.refused`.".into(),
                None,
            ),
            "notlink" => ("none", "Done; plumb.notlinks is up to date.".into(), None),
            "related" if code == 1 => (
                "fix-error",
                "No such subject: see `result.refused.hint`, then call related again with a document ID, a section address or a corpus file path.".into(),
                None,
            ),
            "related" if len("entries") + len("pairs") == 0 => {
                ("none", "No candidates to judge.".into(), None)
            }
            "related" => (
                "review",
                "Judge each entry by the skill `discover` (read both texts): link a real dependency with link (run `anchor_command` first when `address` is null), reject the others with notlink `related: true` and a reason.".into(),
                None,
            ),
            "sections" if code == 1 => (
                "fix-error",
                "No such document: see `result.refused.hint`, then call sections again with document IDs or corpus file paths.".into(),
                None,
            ),
            "sections" => (
                "none",
                "Index each segment's `prose` by its `address` (or `within` and `heading` when `address` is null) in your retriever; judge what it returns by the skill `discover`, then link it with link (run `anchor_command` first when `address` is null).".into(),
                None,
            ),
            "anchor" if code == 1 => (
                "fix-error",
                "The anchor call was refused: see `result.refused` (its `hint`, or the command per heading in `candidates`), then call anchor again.".into(),
                None,
            ),
            "anchor" if r["dry_run"] == true && r["already_anchored"] == true => (
                "none",
                "Dry run: the heading is already anchored; `result.address` is the section's address and nothing would be written.".into(),
                None,
            ),
            "anchor" if r["dry_run"] == true => (
                "none",
                "Dry run: nothing was written. Read `result.mention_changes` (every mention the anchor would add, remove or change), then call anchor again without `dry_run` to write the marker.".into(),
                None,
            ),
            "anchor" if r["created"] == true => (
                "none",
                "Anchored: `result.address` is the section's address; use it with link.".into(),
                None,
            ),
            "anchor" => (
                "none",
                "Already anchored: `result.address` is the section's address; nothing was written.".into(),
                None,
            ),
            "new" | "link" | "rename_id" if code == 1 => (
                "fix-error",
                format!(
                    "The {tool} call was refused: correct it as `result.refused.fix` says, then call {tool} again."
                ),
                None,
            ),
            "new" if len("fill_in") + len("constraints") > 0 => (
                "fix-findings",
                "Fill in what `fill_in` lists and meet what `constraints` lists in the new file, then call validate.".into(),
                Some("plumb validate".into()),
            ),
            "new" | "link" | "rename_id" if len("edits") == 0 => {
                ("none", "Nothing to change.".into(), None)
            }
            "new" | "link" | "rename_id" => ("none", "Written: see `result.edits`.".into(), None),
            // Refused only by escalated items (no unresolved pair, no finding): nothing to
            // review, the user decides (as `check` with exit 6).
            "lock"
                if code == 1
                    && r["refused_by"]["unresolved"].as_array().is_some_and(Vec::is_empty)
                    && r["refused_by"]["findings"].as_array().is_some_and(Vec::is_empty) =>
            {
                (
                    "wait-on-user",
                    "The lock was refused: every open item is escalated and waits on the user's decision. Finish and tell the user the questions; do not lock.".into(),
                    None,
                )
            }
            "lock" if code == 1 => (
                "review",
                "The lock was refused: review the unresolved dependents (update them, or ack them when they still hold) and fix the findings in touched files, then call lock again.".into(),
                Some("plumb stale".into()),
            ),
            "lock" => (
                "none",
                "Locked: plumb.lock records the reviewed baseline.".into(),
                None,
            ),
            "coverage" if code == 1 => (
                "fix-error",
                "The query was refused: correct the selector as `result.refused.fix` says, then call coverage again.".into(),
                None,
            ),
            "coverage" if r["uncovered_count"].as_u64().unwrap_or(0) > 0 => (
                "none",
                "The uncovered items are the answer (`result.uncovered`).".into(),
                None,
            ),
            "coverage" => (
                "none",
                "Every selected node is covered: there are no uncovered items.".into(),
                None,
            ),
            // 003 (contracts/mcp.md "Guidance").
            "mentions" if code == 1 => (
                "fix-error",
                "A target was refused: correct it as `result.refused.fix` says, then call mentions again.".into(),
                None,
            ),
            "mentions"
                if r["counts"]["unlinked"].as_u64().unwrap_or(0) > 0
                    || open_advisory_undefined(r)
                    || r["counts"]["unresolved_paths"].as_u64().unwrap_or(0) > 0
                    || r["counts"]["ambiguous_paths"].as_u64().unwrap_or(0) > 0 =>
            {
                let mut message = String::new();
                if r["counts"]["unlinked"].as_u64().unwrap_or(0) > 0 {
                    message.push_str("For each unlinked mention: declare the reference (`link_command`, or the link tool) when the text depends on or refers to the named item, otherwise mark it as a plain mention (`marker`) or record that it is not a link (`notlink_command`, or the notlink tool). Mentions are advisory: they never block. ");
                }
                // 006 FR-034, FR-035: open undefined citations of advisory numberings.
                if open_advisory_undefined(r) {
                    message.push_str("For each undefined citation (`undefined`): define the key in a register or correct the citation, or record an intentional one (a reserved number) as not a link (`notlink_command`, or the notlink tool); it is advisory. ");
                }
                // 008 FR-012, FR-013: open unresolved paths.
                if r["counts"]["unresolved_paths"].as_u64().unwrap_or(0) > 0 {
                    message.push_str("For each unresolved path (`unresolved_paths`): correct the path (`hint` is the one corpus file other than the mentioning file whose path ends with the written path, else the closest corpus path, and may be `null`; `matches` lists two or three files other than the mentioning file that end with it, to choose from) or create the file; record one meant as written as not a link (`notlink_command`, or the notlink tool) unless it is `null` (unresolved paths are then validation errors). ");
                }
                // 008 FR-005: ambiguous paths (never review lines, so the review sentence below
                // needs another open item).
                if r["counts"]["ambiguous_paths"].as_u64().unwrap_or(0) > 0 {
                    message.push_str("For each ambiguous path (`ambiguous_paths`, it names the mentioning file first and another file further out): write the path from the corpus root with `/` or relative to the file with `./`, or put a mention marker naming the meant document in the same block; it is advisory unless `unresolved_paths` is `\"finding\"` (then `path.ambiguous` is a validation error). ");
                }
                // 011 FR-021: common terms (only with open term mentions).
                if r["common_terms"].as_array().is_some_and(|c| !c.is_empty()) {
                    message.push_str("Terms in `common_terms` have open mentions in more than √N of the N documents, too often to review one by one: to stop reporting their mentions, add them to `[mentions] quiet_terms` in plumb.toml (they stay defined terms); plumb never does this on its own. ");
                }
                if r["counts"]["unlinked"].as_u64().unwrap_or(0) > 0
                    || open_advisory_undefined(r)
                    || r["counts"]["unresolved_paths"].as_u64().unwrap_or(0) > 0
                {
                    message.push_str("To decide many at once: call mentions with `review: true`, then mentions_apply with your decisions.");
                }
                let message = message.trim_end().to_string();
                ("link-mentions", message, Some("plumb mentions".into()))
            }
            "mentions" if r["lines"].as_array().is_some_and(|l| !l.is_empty()) => (
                "link-mentions",
                format!(
                    "Decide every line: `accept` with a `type` when the text depends on or refers to the named item (hard or soft by decision rule 5), `reject` with a `reason` otherwise; never reject to silence a real dependency.{} Then call mentions_apply with the decisions (`from`, `to`, `text` as listed).",
                    if r["lines"].as_array().is_some_and(|l| l.iter().any(|x| x["kind"] == "undefined")) {
                        " Lines of kind `undefined` (a key no register defines) can only be rejected, with a reason, when the citation is intentional; otherwise define the key or correct the citation."
                    } else {
                        ""
                    }
                    .to_string()
                        // 008 FR-013.
                        + if r["lines"].as_array().is_some_and(|l| l.iter().any(|x| x["kind"] == "unresolved")) {
                            " Lines of kind `unresolved` (a path that names no file) can only be rejected, with a reason, when the path is meant as written; otherwise correct the path."
                        } else {
                            ""
                        }
                ),
                Some("plumb mentions --review".into()),
            ),
            "mentions" if r["lines"].is_array() => (
                "none",
                "No suggestions to review.".into(),
                None,
            ),
            "mentions_apply" if code == 1 => (
                "fix-review",
                "Refused, nothing was written: fix every line in `result.refused.lines` (line n is item n-1 of `decisions`; line 1 is the header), then call mentions_apply again with all decisions.".into(),
                None,
            ),
            "mentions_apply" => (
                "none",
                "Applied: the accepted references are declared and the rejections recorded in plumb.notlinks. Call validate, then lock.".into(),
                None,
            ),
            "mentions" => ("none", "No unlinked mentions.".into(), None),
            "ref_profile" if code == 1 => (
                "fix-error",
                "The reference type was refused: correct it as `result.refused.fix` says, then call ref_profile again.".into(),
                None,
            ),
            "ref_profile" if len("suggestions") == 0 => (
                "none",
                "No constraints to suggest. plumb never changes plumb.toml.".into(),
                None,
            ),
            "ref_profile" => (
                "none",
                "The suggestions are text to propose to the user for plumb.toml; plumb never applies them.".into(),
                None,
            ),
            other => unreachable!("no tool `{other}`"),
        },
    }
}

/// 006 contracts/mcp.md "Guidance": whether a `mentions` result lists an open undefined
/// citation of an advisory numbering (one with a `notlink_command`).
fn open_advisory_undefined(r: &Value) -> bool {
    r["undefined"].as_array().is_some_and(|u| {
        u.iter()
            .any(|c| c["status"] == "open" && c["notlink_command"].is_string())
    })
}

/// Build the tool result from the CLI's envelope and text.
fn result(
    spec: &Spec,
    a: &Args<'_>,
    code: i32,
    envelope: Value,
    cli_text: &str,
    full_command: &str,
    mismatch: Option<&crate::context::VersionMismatch>,
) -> Value {
    let (kind, mut message, command) = guidance(spec, code, &envelope);
    // 003 FR-026 (contracts/mcp.md "Guidance"): impact, requirements, coverage and stale say
    // what their result covers, in the fixed sentence of their text output, whenever there is a
    // result (not for an argument, schema or input error before the command ran, nor for a
    // refused target or selector).
    let has_result = envelope["result"].is_object() && envelope["result"]["refused"].is_null();
    match spec.name {
        "impact" | "requirements" | "coverage" if has_result => {
            message.push(' ');
            message.push_str(render::DECLARED_ONLY);
        }
        "stale" if has_result => {
            message.push(' ');
            message.push_str(render::DECLARED_HARD_ONLY);
        }
        _ => {}
    }
    // 003 (contracts/mcp.md "Guidance"): impact and requirements say when they list unlinked
    // mentions.
    if matches!(spec.name, "impact" | "requirements")
        && let Some(n) = envelope["result"]["mentions"]
            .as_array()
            .map(Vec::len)
            .filter(|n| *n > 0)
    {
        message.push_str(&format!(
            " {} listed in `mentions` (advisory): link each one or mark it as a plain mention.",
            render::plural(n, "unlinked mention", "unlinked mentions")
        ));
    }
    if spec.name == "ref_profile" && envelope["result"]["ref_types"].is_array() {
        let g = super::ref_profile::Guidance {
            kind,
            message,
            command,
            narrow: spec.narrow,
        };
        return super::ref_profile::result(code, envelope, cli_text, full_command, &g, mismatch);
    }
    let lists: Vec<Vec<Value>> = spec
        .lists
        .iter()
        .map(|l| {
            parent(&envelope["result"], l.parent)
                .and_then(|p| p.get(l.key))
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default()
        })
        .collect();
    let mut kept: Vec<Vec<usize>> = spec
        .lists
        .iter()
        .zip(&lists)
        .map(|(l, entries)| {
            (0..entries.len())
                .filter(|&i| keep(spec, a, l, &entries[i]))
                .collect()
        })
        .collect();
    let narrowed = kept.iter().zip(&lists).any(|(k, l)| k.len() != l.len());
    let mut omitted = vec![0usize; lists.len()];
    if let Some(limit) = a.limit() {
        for (k, o) in kept.iter_mut().zip(&mut omitted) {
            if k.len() > limit {
                *o += k.len() - limit;
                k.truncate(limit);
            }
        }
    }
    let assemble = |kept: &[Vec<usize>], omitted: &[usize]| -> Value {
        let mut sc = envelope.clone();
        let total: usize = omitted.iter().sum();
        if let Some(result) = sc.get_mut("result") {
            for ((l, entries), (k, o)) in
                spec.lists.iter().zip(&lists).zip(kept.iter().zip(omitted))
            {
                // Only lists: a list that is `null` (coverage's `covered` when not requested) stays
                // as it is.
                if let Some(p) = parent_mut(result, l.parent)
                    && p.get(l.key).is_some_and(Value::is_array)
                {
                    p.insert(
                        l.key.to_string(),
                        Value::Array(k.iter().map(|&i| entries[i].clone()).collect()),
                    );
                    if *o > 0 {
                        let om = p
                            .entry("omitted")
                            .or_insert_with(|| Value::Object(Map::new()));
                        if let Value::Object(om) = om {
                            om.insert(l.key.to_string(), json!(o));
                        }
                    }
                }
            }
        }
        let mut msg = message.clone();
        if total > 0 {
            msg.push_str(&format!(
                " Lists were cut ({}, see `truncation`): {} to narrow the result, or run `{full_command}` for everything.",
                render::plural(total, "more entry", "more entries"),
                spec.narrow
            ));
        }
        sc["exit_code"] = json!(code);
        sc["guidance"] = json!({"kind": kind, "message": msg, "command": command});
        if total > 0 {
            sc["truncation"] =
                json!({"truncated": true, "omitted": total, "full_command": full_command});
        }
        if let Some(m) = mismatch
            && let Value::Object(rest) = sc
        {
            // FR-046: the first field, so the model reads it before the result.
            let mut first = Map::new();
            first.insert(
                "version_mismatch".into(),
                json!({"message": m.message, "expected": m.expected, "running": m.running}),
            );
            first.extend(rest);
            return Value::Object(first);
        }
        sc
    };
    let mut sc = assemble(&kept, &omitted);
    if chars(&sc) > JSON_CAP {
        // Size every kept entry once; fill the lists in order against the worst-case skeleton
        // (all lists empty, every count at its maximum), so the result fits by construction.
        let worst: Vec<usize> = kept
            .iter()
            .zip(&omitted)
            .map(|(k, o)| k.len() + o)
            .collect();
        let none = vec![Vec::new(); lists.len()];
        let mut used = chars(&assemble(&none, &worst));
        let mut fitted: Vec<Vec<usize>> = none;
        'fill: for (li, k) in kept.iter().enumerate() {
            for &i in k {
                let cost =
                    lists[li][i].to_string().chars().count() + usize::from(!fitted[li].is_empty());
                if used + cost > JSON_CAP {
                    break 'fill;
                }
                used += cost;
                fitted[li].push(i);
            }
        }
        for ((o, k), f) in omitted.iter_mut().zip(&kept).zip(&fitted) {
            *o += k.len() - f.len();
        }
        kept = fitted;
        sc = assemble(&kept, &omitted);
    }
    let total: usize = omitted.iter().sum();
    let serialized = sc.to_string();
    let mut text = text_rendering(
        spec,
        &envelope,
        &lists,
        &kept,
        narrowed || total > 0,
        total,
        cli_text,
        full_command,
        &sc["guidance"],
        mismatch.map_or(0, |m| m.message.chars().count() + 1),
    );
    if let Some(m) = mismatch {
        // FR-046: the mismatch line first; the text cap leaves room for it.
        text = format!("{}\n{text}", m.message);
    }
    json!({
        "content": [
            {"type": "text", "text": text},
            {"type": "text", "text": serialized},
        ],
        "structuredContent": sc,
        "isError": matches!(code, 2 | 3 | 5),
    })
}

/// The data a text line names: addresses, IDs, paths and rule codes (tokens with `#` or `/`,
/// or lowercase words joined by hyphens or dots).
fn named(line: &str) -> Vec<&str> {
    line.split(|c: char| c.is_whitespace() || "`'\"(),;[]".contains(c))
        .map(|t| t.trim_end_matches(['.', ':', '…']))
        // `path:line` names the path.
        .map(|t| match t.rsplit_once(':') {
            Some((p, n)) if !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()) => p,
            _ => t,
        })
        .filter(|t| {
            t.contains('#')
                || t.contains('@')
                || t.contains('/')
                || (t.len() > 2
                    && (t.contains('-') || t.contains('.'))
                    && t.chars()
                        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "-.".contains(c))
                    && t.chars().next().is_some_and(|c| c.is_ascii_lowercase()))
        })
        .collect()
}

/// The CLI text without the entries the cut result lacks: an entry is a line starting with
/// `- ` or two spaces, with the lines below it indented further (status and check text). An
/// entry is kept only when one kept list entry accounts for it: the first thing the line names
/// (see [`named`]) is that entry's own address or path ([`identity`]) and everything else it
/// names occurs in that entry. Guidance and other entries do not count, so a line about an
/// address outside the narrowing is dropped even when the guidance or a kept entry mentions it.
/// Lines naming nothing (counts, commands) are kept.
fn filter_entry_lines(cli_text: &str, kept: &[&Value]) -> Vec<String> {
    let kept: Vec<(Option<String>, String)> = kept
        .iter()
        .map(|e| (identity(e).map(str::to_string), e.to_string()))
        .collect();
    let lines: Vec<&str> = cli_text.lines().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let l = lines[i];
        let indent = if l.starts_with("- ") {
            0
        } else if l.starts_with("  ") {
            l.len() - l.trim_start().len()
        } else {
            out.push(l.to_string());
            i += 1;
            continue;
        };
        let mut j = i + 1;
        while j < lines.len()
            && lines[j].starts_with("  ")
            && lines[j].len() - lines[j].trim_start().len() > indent
        {
            j += 1;
        }
        let names: Vec<&str> = named(lines[i]);
        let accounted = match names.split_first() {
            None => true,
            Some((first, rest)) => kept.iter().any(|(id, data)| {
                id.as_deref() == Some(*first) && rest.iter().all(|n| occurs(data, n))
            }),
        };
        if accounted {
            out.extend(lines[i..j].iter().map(|s| s.to_string()));
        }
        i = j;
    }
    out
}

/// The address or path a list entry is about: its `dependent`, `address` or `path`, or that of
/// the object it wraps (an inert escalation), searched level by level.
fn identity(entry: &Value) -> Option<&str> {
    let mut level = vec![entry];
    while !level.is_empty() {
        for o in level.iter().filter_map(|v| v.as_object()) {
            for k in ["dependent", "address", "path"] {
                if let Some(s) = o.get(k).and_then(Value::as_str) {
                    return Some(s);
                }
            }
        }
        level = level
            .iter()
            .filter_map(|v| v.as_object())
            .flat_map(|o| o.values().filter(|v| v.is_object()))
            .collect();
    }
    None
}

/// Whether `name` occurs in `data` as a whole name (not as part of a longer address or path).
fn occurs(data: &str, name: &str) -> bool {
    // A name may end a sentence (`.` after it), never continue with another part.
    let before = |c: char| c.is_ascii_alphanumeric() || "#-./_".contains(c);
    let after = |c: char| c.is_ascii_alphanumeric() || "#-/_".contains(c);
    data.match_indices(name).any(|(at, _)| {
        !data[..at].chars().next_back().is_some_and(before)
            && !data[at + name.len()..].chars().next().is_some_and(after)
    })
}

pub(super) fn clip(line: &str) -> String {
    if line.chars().count() <= MAX_LINE {
        line.to_string()
    } else {
        let mut s: String = line.chars().take(MAX_LINE - 1).collect();
        s.push('…');
        s
    }
}

/// 001's truncation notice (hook contract; `crate::hook::cap`).
pub(super) fn notice(omitted: usize, full_command: &str) -> String {
    format!(
        "plumb: list truncated, {} omitted. Full list: {full_command}",
        render::plural(omitted, "more entry", "more entries")
    )
}

/// `content[0]`: the CLI text of the kept entries (each entry a block: one line plus its
/// continuation lines indented by two spaces, first in the text output), the rest of the CLI
/// text, the truncation notice and the guidance; capped at 9,000 characters by dropping whole
/// entries from the end (counted in the notice).
#[allow(clippy::too_many_arguments)]
fn text_rendering(
    spec: &Spec,
    envelope: &Value,
    lists: &[Vec<Value>],
    kept: &[Vec<usize>],
    cut: bool,
    omitted: usize,
    cli_text: &str,
    full_command: &str,
    guidance: &Value,
    head: usize,
) -> String {
    // `head` characters go in front (the version-mismatch line).
    let cap = TEXT_CAP - head;
    let filtered;
    let lines: Vec<&str> = if spec.filter_text && cut {
        let entries: Vec<&Value> = lists
            .iter()
            .zip(kept)
            .flat_map(|(l, k)| k.iter().map(|&i| &l[i]))
            .collect();
        filtered = filter_entry_lines(cli_text, &entries);
        filtered.iter().map(String::as_str).collect()
    } else {
        cli_text.lines().collect()
    };
    let no_errors = envelope["errors"].as_array().is_none_or(Vec::is_empty);
    let mapped: Vec<bool> = spec
        .lists
        .iter()
        .map(|l| match l.text {
            TextMap::Always => true,
            TextMap::WhenNoErrors => no_errors,
            TextMap::Never => false,
            TextMap::AfterHeader | TextMap::Advisory => true,
        })
        .collect();
    // 006: a non-empty `AfterHeader` list's entries follow the text's first line, which stays.
    let header = spec
        .lists
        .iter()
        .zip(lists)
        .any(|(l, v)| l.text == TextMap::AfterHeader && !v.is_empty());
    let head: Vec<String> = if header {
        lines.first().map(|l| l.to_string()).into_iter().collect()
    } else {
        Vec::new()
    };
    let n: usize = lists
        .iter()
        .zip(&mapped)
        .filter(|(_, m)| **m)
        .map(|(l, _)| l.len())
        .sum();
    // The text lists each entry as a block: its line, then its continuation lines, which start
    // with two spaces (e.g. a passed-on pair's old-text line, render.rs). The first `n` blocks
    // are the entries of the mapped lists, in list order.
    let mut blocks: Vec<Vec<String>> = Vec::new();
    let mut at = head.len();
    while blocks.len() < n && at < lines.len() {
        let mut b = vec![lines[at].to_string()];
        at += 1;
        while at < lines.len() && lines[at].starts_with("  ") {
            b.push(lines[at].to_string());
            at += 1;
        }
        blocks.push(b);
    }
    // Each entry block with whether its list is advisory (`TextMap::Advisory`).
    let (mut entries, tail): (Vec<(bool, Vec<String>)>, Vec<String>) = if blocks.len() == n {
        let mut entries = Vec::new();
        let mut first = 0;
        for (((l, k), m), r) in lists.iter().zip(kept).zip(&mapped).zip(spec.lists) {
            if !m {
                continue;
            }
            let advisory = r.text == TextMap::Advisory;
            if cut {
                entries.extend(k.iter().map(|&i| (advisory, blocks[first + i].clone())));
            } else {
                entries.extend(
                    blocks[first..first + l.len()]
                        .iter()
                        .map(|b| (advisory, b.clone())),
                );
            }
            first += l.len();
        }
        (entries, lines[at..].iter().map(|s| s.to_string()).collect())
    } else if cut {
        // The text does not list the entries as blocks (never expected): keep none of them,
        // so the text cannot say more than `structuredContent`.
        (Vec::new(), Vec::new())
    } else {
        (
            lines[head.len()..]
                .iter()
                .map(|s| (false, vec![s.to_string()]))
                .collect(),
            Vec::new(),
        )
    };
    let mut next = format!(
        "plumb: next step ({}): {}",
        guidance["kind"].as_str().unwrap_or_default(),
        guidance["message"].as_str().unwrap_or_default()
    );
    if let Some(c) = guidance["command"].as_str() {
        next.push_str(&format!(" (`{c}`)"));
    }
    let compose = |entries: &[(bool, Vec<String>)], omitted: usize| {
        let mut all: Vec<String> = head.clone();
        all.extend(entries.iter().flat_map(|e| e.1.iter().cloned()));
        all.extend(tail.iter().cloned());
        if omitted > 0 {
            all.push(notice(omitted, full_command));
        }
        all.push(next.clone());
        all.join("\n")
    };
    let whole = compose(&entries, omitted);
    if whole.chars().count() <= cap {
        return whole;
    }
    // Over the cap: every line clipped, whole entries (blocks) kept in order while they fit,
    // the entries of advisory lists only after every other entry fits (012); kept entries stay
    // in text order.
    let fixed: Vec<String> = tail.iter().map(|t| clip(t)).collect();
    let head: Vec<String> = head.iter().map(|t| clip(t)).collect();
    let next = clip(&next);
    let total = omitted + entries.len();
    let reserve = notice(total, full_command).chars().count() + 1;
    let mut used: usize = fixed
        .iter()
        .chain(&head)
        .map(|l| l.chars().count() + 1)
        .sum::<usize>()
        + next.chars().count()
        + reserve;
    let clipped: Vec<(bool, Vec<String>)> = entries
        .drain(..)
        .map(|(a, e)| (a, e.iter().map(|l| clip(l)).collect()))
        .collect();
    let mut keep = vec![false; clipped.len()];
    for pass in [false, true] {
        let mut fits = true;
        for (i, (a, e)) in clipped.iter().enumerate() {
            if *a != pass {
                continue;
            }
            let cost: usize = e.iter().map(|l| l.chars().count() + 1).sum();
            if used + cost > cap {
                fits = false;
                break;
            }
            used += cost;
            keep[i] = true;
        }
        if !fits {
            break;
        }
    }
    let mut kept_lines = head;
    let mut kept_entries = 0;
    for ((_, e), k) in clipped.into_iter().zip(keep) {
        if k {
            kept_lines.extend(e);
            kept_entries += 1;
        }
    }
    let dropped = total - omitted - kept_entries;
    let mut all = kept_lines;
    all.extend(fixed);
    all.push(notice(omitted + dropped, full_command));
    all.push(next);
    let text = all.join("\n");
    if text.chars().count() > cap {
        text.chars().take(cap).collect()
    } else {
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 009 contracts/mcp.md: the `skill` tool is exempt from 002's caps: a body longer than the
    /// 9,000-character text cap (and the JSON cap) comes back whole in `content[0]` and in
    /// `structuredContent`.
    #[test]
    fn skill_result_is_never_capped() {
        let body = format!("# plumb: big\n\n{}\n", "word ".repeat(10_000));
        assert!(body.chars().count() > JSON_CAP);
        let envelope = json!({
            "plumb_format": 1, "command": "skill", "complete": true,
            "result": {"skills": null, "name": "big", "body": body}, "errors": []
        });
        let r = skill_result(0, envelope, None);
        assert_eq!(r["content"][0]["text"], body);
        assert_eq!(r["structuredContent"]["result"]["body"], body);
        assert!(r.get("truncation").is_none());
        assert_eq!(r["structuredContent"]["guidance"]["kind"], "none");
        assert_eq!(r["isError"], false);
    }
}
