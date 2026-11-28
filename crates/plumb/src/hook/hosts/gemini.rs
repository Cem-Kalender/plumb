//! Gemini CLI (spec 005 US1, research R2, contracts/hosts/gemini.md): `plumb hook gemini
//! post-edit|stop` on the `AfterTool` and `AfterAgent` events, rendering [`HookOutput`] in
//! Gemini's documented hook output, and the files of `plumb plugin --host gemini`
//! (`.gemini/settings.json` hooks and MCP server, the shared skill, the `GEMINI.md` block).

use std::path::PathBuf;

use serde_json::{Value, json};

use plumb_core::managed_block::Style;
use plumb_core::plugin::{BlockEdit, JsonEdit, JsonOp, PluginBundle, agents_skill};

use super::{
    Event, EventDef, FileRequest, HookInput, HookOutput, Host, JsonField, Level, MinVersion,
    ParityEntry,
};

pub static HOST: Host = Host {
    id: "gemini",
    hook_name: "gemini",
    about: "Gemini CLI adapters.",
    display: "Gemini CLI",
    events: &[
        EventDef {
            event: Event::PostEdit,
            name: "post-edit",
            command: "hook gemini post-edit",
        },
        EventDef {
            event: Event::Stop,
            name: "stop",
            command: "hook gemini stop",
        },
    ],
    parse,
    render,
    json_field: JsonField::Output,
    claude_options: false,
    files,
    parity: PARITY,
    min_versions: &[
        MinVersion {
            surface: "Gemini CLI hooks (`AfterTool` `additionalContext`, `AfterAgent` retry)",
            version: "not stated",
            source: "spec 005 research R2, R17",
        },
        MinVersion {
            surface: "Gemini CLI skills (on by default)",
            version: "0.26.0",
            source: "spec 005 research R2 (docs/changelogs/index.md)",
        },
    ],
    marker: None,
    own_stop_probe: None,
};

/// The project settings file (hooks and MCP server, research R2).
pub const SETTINGS_FILE: &str = ".gemini/settings.json";
/// The instructions file with plumb's pointer block.
pub const POINTER_FILE: &str = "GEMINI.md";

/// Gemini's documented hook input (research R2, R8): post-edit `tool_input.file_path` of
/// `write_file` and `replace`, relative paths against the payload `cwd`; stop any JSON object
/// (`stop_hook_active` is not read, FR-012). The input errors are 002's texts.
fn parse(event: Event, input: &Result<String, String>) -> Result<HookInput, String> {
    let text = input.as_ref().map_err(Clone::clone)?;
    match event {
        Event::PostEdit => {
            let v = serde_json::from_str::<Value>(text)
                .map_err(|e| format!("the hook input is not JSON ({e})"))?;
            match v["tool_input"]["file_path"].as_str() {
                Some(f) => Ok(HookInput {
                    edited: vec![f.to_string()],
                    cwd: v["cwd"].as_str().map(PathBuf::from),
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

/// contracts/hosts/gemini.md "Output": post-edit text → `AfterTool` `additionalContext`; a
/// block → `decision: deny` with the reason (sent to the agent as a new prompt); a user text →
/// `systemMessage`; nothing → `{}`. The version notice of a silent outcome goes to
/// `additionalContext` (post-edit) or `systemMessage` (stop).
fn render(event: Event, o: &HookOutput) -> Option<Value> {
    if o.block {
        return Some(
            json!({"decision": "deny", "reason": o.agent_text.as_deref().unwrap_or_default()}),
        );
    }
    let text = match event {
        Event::PostEdit => o.agent_text.as_deref().or(o.notice.as_deref()).map(|t| {
            json!({"hookSpecificOutput": {"hookEventName": "AfterTool", "additionalContext": t}})
        }),
        Event::Stop => o
            .user_text
            .as_deref()
            .or(o.notice.as_deref())
            .map(|t| json!({ "systemMessage": t })),
    };
    Some(text.unwrap_or_else(|| json!({})))
}

/// `root` inside double quotes in a shell command (`"`, `\`, `$` and `` ` `` escaped).
fn quoted(root: &str) -> String {
    let mut s = String::new();
    for c in root.chars() {
        if matches!(c, '"' | '\\' | '$' | '`') {
            s.push('\\');
        }
        s.push(c);
    }
    s
}

/// The hook command of `event`: the relative `--root` resolves against `CLAUDE_PROJECT_DIR`,
/// which Gemini sets for hooks (research R9).
fn hook_command(root: &str, version: &str, event: &str) -> String {
    format!(
        "plumb --expect-version {version} --root \"{}\" hook gemini {event}",
        quoted(root)
    )
}

/// The pointer block's shared head (FR-021): the corpus root and the skill. The same two lines
/// as the `AGENTS.md` head of the other hosts (lead ruling: one head text for every pointer
/// block, `plumb_core::plugin::pointer_head` on the integration branch).
fn pointer_head(root: &str) -> Vec<String> {
    vec![
        format!(
            "The plumb corpus root is `{root}`, relative to the project directory (the repository root)."
        ),
        format!(
            "Read `{}` before creating, editing, moving or deleting knowledge base files; use the `plumb` MCP tools.",
            plumb_core::plugin::AGENTS_SKILL_FILE
        ),
    ]
}

/// This host's pointer lines (FR-021, FR-025): the conditions (contracts/hosts/gemini.md), then
/// one line per parity entry that names a gap or caveat, taken from [`PARITY`].
pub fn pointer_lines() -> Vec<String> {
    let mut lines = vec![
        "Gemini CLI: all plumb hooks deliver directly; the folder must be trusted (project hooks, MCP servers and skills are skipped in untrusted folders).".to_string(),
    ];
    for e in PARITY {
        if let Some(gap) = e.gap {
            lines.push(format!("{} ({}): {gap}.", HOST.display, e.capability));
        }
    }
    lines
}

/// contracts/hosts/gemini.md "Generated files".
fn files(req: &FileRequest<'_>) -> PluginBundle {
    let (root, v) = (req.root, req.version);
    let post = json!({"matcher": "write_file|replace", "hooks": [{
        "name": "plumb-post-edit",
        "type": "command",
        "command": hook_command(root, v, "post-edit"),
        "timeout": 30000
    }]});
    let stop = json!({"hooks": [{
        "name": "plumb-stop",
        "type": "command",
        "command": hook_command(root, v, "stop"),
        "timeout": 60000
    }]});
    let mcp = json!({
        "command": "plumb",
        "args": ["--expect-version", v, "--root", root, "mcp"]
    });
    PluginBundle {
        files: vec![agents_skill(req.schema, root)],
        edits: vec![JsonEdit {
            path: SETTINGS_FILE.to_string(),
            ops: vec![
                JsonOp::UpsertHook {
                    event: "AfterTool".into(),
                    marker: "hook gemini post-edit".into(),
                    value: post,
                },
                JsonOp::UpsertHook {
                    event: "AfterAgent".into(),
                    marker: "hook gemini stop".into(),
                    value: stop,
                },
                JsonOp::Set {
                    keys: vec!["mcpServers".into(), "plumb".into()],
                    value: mcp,
                },
            ],
        }],
        blocks: vec![BlockEdit {
            path: POINTER_FILE.to_string(),
            style: Style::Markdown,
            head: pointer_head(root),
            lines: pointer_lines(),
        }],
    }
}

const R2_HOOKS: (&str, &str) = (
    "spec 005 research R2: gemini-cli docs/hooks/reference.md, docs/hooks/index.md",
    "2026-11-28",
);
const R2_CONFIG: (&str, &str) = (
    "spec 005 research R2: gemini-cli docs/reference/configuration.md, docs/cli/trusted-folders.md",
    "2026-11-28",
);
const R2_SKILLS: (&str, &str) = (
    "spec 005 research R2: gemini-cli docs/cli/skills.md, docs/cli/creating-skills.md",
    "2026-11-28",
);
const R2_GEMINI_MD: (&str, &str) = (
    "spec 005 research R2: gemini-cli docs/cli/gemini-md.md",
    "2026-11-28",
);

/// contracts/parity.md "Gemini CLI".
static PARITY: &[ParityEntry] = &[
    ParityEntry {
        capability: "C1",
        route: "`AfterTool` (`write_file|replace`) `hookSpecificOutput.additionalContext`, appended to the tool result",
        level: Level::Confirmed,
        tests: &[
            "host_gemini::post_edit_changed_section",
            "host_gemini::post_edit_outside_corpus",
            "host_gemini::post_edit_no_lock_yet",
            "host_gemini::post_edit_input_errors",
        ],
        sources: &[R2_HOOKS],
        gap: None,
        fallback: None,
    },
    ParityEntry {
        capability: "C2",
        route: "`AfterAgent` `decision: deny` + `reason` → new prompt",
        level: Level::Confirmed,
        tests: &[
            "host_gemini::stop_blocks_unresolved",
            "host_gemini::stop_blocks_unescalated_finding",
            "host_gemini::stop_continued_still_blocks",
            "host_gemini::stop_input_error_blocks",
        ],
        sources: &[R2_HOOKS],
        gap: Some("no documented cap on repeated denied finishes"),
        fallback: None,
    },
    ParityEntry {
        capability: "C3",
        route: "`systemMessage` (user only)",
        level: Level::Confirmed,
        tests: &[
            "host_gemini::stop_waiting_on_user",
            "host_gemini::stop_caveat",
        ],
        sources: &[R2_HOOKS],
        gap: None,
        fallback: None,
    },
    ParityEntry {
        capability: "C4",
        route: "`.gemini/settings.json` `mcpServers.plumb`",
        level: Level::Confirmed,
        tests: &["cli_plugin_hosts::gemini_generates_the_hand_written_files"],
        sources: &[R2_CONFIG],
        gap: Some(
            "the MCP server's working directory is not documented, so the relative `--root` is unverified (research R9); the folder must be trusted",
        ),
        fallback: None,
    },
    ParityEntry {
        capability: "C5",
        route: "`.agents/skills/plumb/SKILL.md`",
        level: Level::Confirmed,
        tests: &["cli_plugin_hosts::gemini_generates_the_hand_written_files"],
        sources: &[R2_SKILLS],
        gap: Some("the folder must be trusted; activating the skill asks the user"),
        fallback: None,
    },
    ParityEntry {
        capability: "C6",
        route: "skill + `GEMINI.md` block",
        level: Level::Confirmed,
        tests: &["cli_plugin_hosts::gemini_generates_the_hand_written_files"],
        sources: &[R2_GEMINI_MD],
        gap: None,
        fallback: None,
    },
    ParityEntry {
        capability: "C7",
        route: "MCP; notice in hook texts / `systemMessage`",
        level: Level::Confirmed,
        tests: &[
            "host_gemini::version_mismatch_post_edit",
            "host_gemini::version_mismatch_stop_silent",
        ],
        sources: &[R2_HOOKS],
        gap: None,
        fallback: None,
    },
];
