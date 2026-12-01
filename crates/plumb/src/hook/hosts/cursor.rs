//! Cursor (spec 005 research R4, contracts/hosts/cursor.md): the stop adapter
//! `plumb hook cursor stop` (`followup_message`, `loop_limit` 5), the files of
//! `plumb plugin --host cursor`, the parity entries, and the marker and probe of the Claude
//! adapter's double-run guard (FR-013, research R10). No post-edit hook: Cursor's edit hook
//! cannot reach the agent (C1 gap, owner option B).

use std::path::Path;

use serde_json::{Value, json};

use super::{
    Event, EventDef, FileRequest, HookInput, HookOutput, Host, JsonField, Level, MinVersion,
    ParityEntry,
};
use plumb_core::plugin::{BlockEdit, JsonEdit, JsonOp, PluginBundle};

/// Cursor's project hook file (shared with the user).
pub const HOOKS_FILE: &str = ".cursor/hooks.json";
/// Cursor's project MCP file (shared with the user).
pub const MCP_FILE: &str = ".cursor/mcp.json";
/// What marks a stop entry in [`HOOKS_FILE`] as plumb's (contracts/hosts/cursor.md).
const ENTRY_MARKER: &str = "hook cursor ";
/// What the guard probe looks for (contracts/hosts/claude-code.md §2).
const STOP_COMMAND: &str = "hook cursor stop";
/// Cursor's follow-up cap, written explicitly (lead Q4; Cursor's documented default).
const LOOP_LIMIT: u64 = 5;

pub static HOST: Host = Host {
    id: "cursor",
    hook_name: "cursor",
    about: "Cursor adapters.",
    display: "Cursor",
    events: &[EventDef {
        event: Event::Stop,
        name: "stop",
        command: "hook cursor stop",
    }],
    parse,
    render,
    json_field: JsonField::Output,
    claude_options: false,
    files,
    parity: PARITY,
    min_versions: &[MinVersion {
        surface: "Cursor",
        version: "2.4",
        source: "spec 005 research R4 (cursor.com/changelog/2-4)",
    }],
    marker: Some("cursor_version"),
    own_stop_probe: Some(own_stop_probe),
    user_skill_dir: Some(".agents/skills"),
};

/// The stop payload must be a JSON object; `status` and `loop_count` are not read (FR-012).
fn parse(_: Event, input: &Result<String, String>) -> Result<HookInput, String> {
    let text = input.as_ref().map_err(Clone::clone)?;
    serde_json::from_str::<Value>(text)
        .ok()
        .filter(Value::is_object)
        .map(|_| HookInput::default())
        .ok_or_else(|| "the hook input is not a JSON object".to_string())
}

/// contracts/hosts/cursor.md "Output": a block (or error) → `followup_message` with the Claude
/// Code block reason; everything else → `{}` (the user text and a lone version notice have no
/// route in Cursor: gap).
fn render(_: Event, o: &HookOutput) -> Option<Value> {
    Some(match (&o.agent_text, o.block) {
        (Some(t), true) => json!({ "followup_message": t }),
        _ => json!({}),
    })
}

/// A value inside double quotes in a shell command: `"`, `\`, `$` and `` ` `` escaped.
fn dq(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        if matches!(c, '"' | '\\' | '$' | '`') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

fn keys(path: &[&str]) -> Vec<String> {
    path.iter().map(|s| s.to_string()).collect()
}

/// contracts/hosts/cursor.md "Generated files". The relative `--root` of the hook resolves
/// against `CLAUDE_PROJECT_DIR`, which Cursor sets (R9); the MCP server gets the project
/// directory from `${workspaceFolder}`.
fn files(req: &FileRequest<'_>) -> PluginBundle {
    let (root, v) = (req.root, req.version);
    let stop = json!({
        "command": format!("plumb --expect-version {v} --root \"{}\" hook cursor stop", dq(root)),
        "timeout": 60,
        "loop_limit": LOOP_LIMIT,
    });
    PluginBundle {
        files: vec![plumb_core::plugin::agents_skill(req.schema, root)],
        edits: vec![
            JsonEdit {
                path: HOOKS_FILE.into(),
                ops: vec![
                    JsonOp::Require {
                        keys: keys(&["version"]),
                        value: json!(1),
                    },
                    JsonOp::UpsertEntry {
                        keys: keys(&["hooks", "stop"]),
                        marker: ENTRY_MARKER.into(),
                        value: stop,
                    },
                ],
            },
            JsonEdit {
                path: MCP_FILE.into(),
                ops: vec![JsonOp::Set {
                    keys: keys(&["mcpServers", "plumb"]),
                    value: json!({
                        "type": "stdio",
                        "command": "plumb",
                        "args": ["--expect-version", v, "--project-dir", "${workspaceFolder}", "--root", root, "mcp"],
                    }),
                }],
            },
        ],
        blocks: vec![BlockEdit {
            path: plumb_core::plugin::AGENTS_FILE.into(),
            style: plumb_core::managed_block::Style::Markdown,
            head: plumb_core::plugin::pointer_head(root),
            lines: pointer_lines(),
        }],
    }
}

/// The Cursor lines of the `AGENTS.md` block (FR-021, FR-025): the contract's lines, then the
/// minimum version and every gap or caveat of the parity entries with its CI stand-in
/// ([`super::gap_lines`]).
fn pointer_lines() -> Vec<String> {
    POINTER_LINES
        .iter()
        .map(|l| l.to_string())
        .chain(super::gap_lines(&HOST))
        .collect()
}

/// The contract's Cursor lines of the `AGENTS.md` block (contracts/hosts/cursor.md).
pub const POINTER_LINES: [&str; 3] = [
    "Cursor: no plumb feedback after edits (Cursor's edit hook cannot reach you); run plumb impact --changed <file> and plumb requirements <id> yourself after each edit.",
    "Cursor: plumb's message for the user when you finish is not shown; when plumb check reports waiting on the user, tell the user the questions.",
    "Cursor: after 5 follow-ups in one turn Cursor lets you finish; run plumb check before finishing.",
];

/// The guard probe (research R10): `.cursor/hooks.json` below `project` parses and has a
/// `stop` entry whose `command` contains `hook cursor stop`. Unreadable or unparseable: not
/// present.
fn own_stop_probe(project: &Path) -> bool {
    std::fs::read_to_string(project.join(HOOKS_FILE))
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .and_then(|v| v["hooks"]["stop"].as_array().cloned())
        .is_some_and(|entries| {
            entries.iter().any(|e| {
                e["command"]
                    .as_str()
                    .is_some_and(|c| c.contains(STOP_COMMAND))
            })
        })
}

const HOOKS_DOC: (&str, &str) = ("https://cursor.com/docs/hooks", "2026-11-28");
const MCP_DOC: (&str, &str) = ("https://cursor.com/docs/context/mcp", "2026-11-28");
const SKILLS_DOC: (&str, &str) = ("https://cursor.com/docs/context/skills", "2026-11-28");
const RULES_DOC: (&str, &str) = ("https://cursor.com/docs/context/rules", "2026-11-28");
const CI: &str = super::CI_CHECKS;

/// contracts/parity.md "Cursor".
static PARITY: &[ParityEntry] = &[
    ParityEntry {
        capability: "C1",
        route: "none",
        level: Level::Gap,
        tests: &[],
        sources: &[HOOKS_DOC],
        gap: Some(
            "no feedback after edits: `afterFileEdit` has no output and `postToolUse` documents no edited path; the Claude Code post-edit hook in `.claude/settings.json`, if present, is also run by Cursor, and whether its text reaches the agent is unverified",
        ),
        fallback: Some(CI),
    },
    ParityEntry {
        capability: "C2",
        route: "`stop` `followup_message`",
        level: Level::Confirmed,
        tests: &[
            "host_cursor::stop_blocks_unresolved",
            "host_cursor::stop_blocks_unescalated_finding",
            "host_cursor::stop_loop_count_positive_still_blocks",
        ],
        sources: &[HOOKS_DOC],
        gap: Some(
            "Cursor lets the agent finish after 5 follow-ups in one turn (`loop_limit` 5); the behaviour on `aborted`/`error` stops and the `cursor-agent` CLI's per-event support are unverified",
        ),
        fallback: Some(CI),
    },
    ParityEntry {
        capability: "C3",
        route: "none",
        level: Level::Gap,
        tests: &[
            "host_cursor::stop_waiting_on_user_silent",
            "host_cursor::stop_caveat_silent",
        ],
        sources: &[HOOKS_DOC],
        gap: Some(
            "`stop` has no field for the user: the waiting-on-user message and the caveats are not shown",
        ),
        fallback: Some(super::CI_WAITING),
    },
    ParityEntry {
        capability: "C4",
        route: "`.cursor/mcp.json` with `${workspaceFolder}`",
        level: Level::Confirmed,
        tests: &["cli_plugin_hosts::cursor_files"],
        sources: &[MCP_DOC],
        gap: Some("the CLI asks to approve project servers"),
        fallback: None,
    },
    ParityEntry {
        capability: "C5",
        route: "`.agents/skills/plumb/SKILL.md`",
        level: Level::Confirmed,
        tests: &["cli_plugin_hosts::cursor_files"],
        sources: &[SKILLS_DOC],
        gap: Some(
            "with Claude Code's project layout also present, Cursor sees two `plumb` skills (behaviour unverified)",
        ),
        fallback: None,
    },
    ParityEntry {
        capability: "C6",
        route: "skill + `AGENTS.md` block",
        level: Level::Confirmed,
        tests: &["cli_plugin_hosts::cursor_files"],
        sources: &[SKILLS_DOC, RULES_DOC],
        gap: None,
        fallback: None,
    },
    ParityEntry {
        capability: "C7",
        route: "MCP; notice in follow-up texts",
        level: Level::Gap,
        tests: &[
            "host_cursor::version_mismatch_block",
            "host_cursor::version_mismatch_silent_not_shown",
        ],
        sources: &[HOOKS_DOC],
        gap: Some("the version notice on a silent stop is not shown"),
        fallback: Some(super::CI_PLUGIN),
    },
];
