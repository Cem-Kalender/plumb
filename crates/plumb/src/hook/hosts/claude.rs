//! Claude Code (the reference host, spec 005 research R0, contracts/hosts/claude-code.md): the
//! 002 adapters `plumb hook claude post-edit|stop`, rendering [`HookOutput`] as exactly the JSON
//! of 002 (FR-024), and the 002 files of `plumb plugin`.

use serde_json::{Value, json};

use super::{
    Event, EventDef, FileRequest, HookInput, HookOutput, Host, JsonField, Level, MinVersion,
    ParityEntry,
};

pub static HOST: Host = Host {
    id: "claude-code",
    hook_name: "claude",
    about: "Claude Code adapters.",
    display: "Claude Code",
    events: &[
        EventDef {
            event: Event::PostEdit,
            name: "post-edit",
            command: "hook claude post-edit",
        },
        EventDef {
            event: Event::Stop,
            name: "stop",
            command: "hook claude stop",
        },
    ],
    parse,
    render,
    json_field: JsonField::Claude,
    claude_options: true,
    files,
    parity: PARITY,
    min_versions: &[MinVersion {
        surface: "Claude Code",
        version: "2.1.143",
        source: "spec 005 research R0",
    }],
    marker: None,
    own_stop_probe: None,
    user_skill_dir: Some(".claude/skills"),
};

/// Claude Code's documented hook input: post-edit `tool_input.file_path` (relative paths
/// against the process working directory, as in 002); stop any JSON object.
fn parse(event: Event, input: &Result<String, String>) -> Result<HookInput, String> {
    let text = input.as_ref().map_err(Clone::clone)?;
    match event {
        Event::PostEdit => {
            let v = serde_json::from_str::<Value>(text)
                .map_err(|e| format!("the hook input is not JSON ({e})"))?;
            match v["tool_input"]["file_path"].as_str() {
                Some(f) => Ok(HookInput {
                    edited: vec![f.to_string()],
                    cwd: None,
                }),
                None => Err("the hook input has no tool_input.file_path".into()),
            }
        }
        Event::Stop => serde_json::from_str::<Value>(text)
            .ok()
            .filter(Value::is_object)
            .map(|_| HookInput::default())
            .ok_or_else(|| "the hook input is not a JSON object".to_string()),
    }
}

fn post_context(text: &str) -> Value {
    json!({"hookSpecificOutput": {"hookEventName": "PostToolUse", "additionalContext": text}})
}

/// contracts/hosts/claude-code.md §1: post-edit text → `additionalContext`; a block →
/// `decision: block` with the reason; a user text → `systemMessage`; nothing → nothing. The
/// version notice of a silent outcome goes to `additionalContext` (post-edit) or
/// `systemMessage` (stop), as in 002.
fn render(event: Event, o: &HookOutput) -> Option<Value> {
    if o.block {
        return Some(
            json!({"decision": "block", "reason": o.agent_text.as_deref().unwrap_or_default()}),
        );
    }
    match event {
        Event::PostEdit => o
            .agent_text
            .as_deref()
            .or(o.notice.as_deref())
            .map(post_context),
        Event::Stop => o
            .user_text
            .as_deref()
            .or(o.notice.as_deref())
            .map(|t| json!({ "systemMessage": t })),
    }
}

/// The 002 bundle, unchanged.
fn files(req: &FileRequest<'_>) -> plumb_core::plugin::PluginBundle {
    plumb_core::plugin::bundle(&plumb_core::plugin::PluginRequest {
        schema: req.schema,
        root: req.root,
        version: req.version,
        layout: req.layout,
        out: req.out,
        project: req.project,
    })
}

const R0: (&str, &str) = (
    "spec 005 research R0 (002 research R7, R10, R11; docs/hooks.md)",
    "2026-11-28",
);

/// contracts/parity.md "Claude Code".
static PARITY: &[ParityEntry] = &[
    ParityEntry {
        capability: "C1",
        route: "`PostToolUse` `hookSpecificOutput.additionalContext`",
        level: Level::Confirmed,
        tests: &["hooks.rs", "hook_cap.rs"],
        sources: &[R0],
        gap: None,
        fallback: None,
    },
    ParityEntry {
        capability: "C2",
        route: "`Stop` `decision: block` + `reason`; host cap on consecutive blocks",
        level: Level::Confirmed,
        tests: &["hooks.rs"],
        sources: &[R0],
        gap: Some("host cap (docs/hooks.md)"),
        fallback: Some(super::CI_CHECKS),
    },
    ParityEntry {
        capability: "C3",
        route: "`Stop` `systemMessage`",
        level: Level::Confirmed,
        tests: &["hooks.rs"],
        sources: &[R0],
        gap: Some("interactive rendering unverified (002)"),
        fallback: Some(super::CI_WAITING),
    },
    ParityEntry {
        capability: "C4",
        route: "`.mcp.json` / plugin `.mcp.json`",
        level: Level::Confirmed,
        tests: &["mcp.rs", "cli_plugin::project_layout"],
        sources: &[R0],
        gap: Some(
            "project layout: `${CLAUDE_PROJECT_DIR}` is not expanded in a project `.mcp.json` (Claude Code 2.1.332), so the entry has the relative `--root`, resolved against `CLAUDE_PROJECT_DIR` or the server's working directory (unverified which)",
        ),
        fallback: None,
    },
    ParityEntry {
        capability: "C5",
        route: "`.claude/skills/plumb/SKILL.md` / plugin skill",
        level: Level::Confirmed,
        tests: &["cli_plugin.rs"],
        sources: &[R0],
        gap: None,
        fallback: None,
    },
    ParityEntry {
        capability: "C6",
        route: "the skill",
        level: Level::Confirmed,
        tests: &["cli_guide.rs"],
        sources: &[R0],
        gap: None,
        fallback: None,
    },
    ParityEntry {
        capability: "C7",
        route: "MCP `status`, `guidance`; notice in every hook text",
        level: Level::Confirmed,
        tests: &["mcp.rs", "hooks.rs"],
        sources: &[R0],
        gap: None,
        fallback: None,
    },
];
