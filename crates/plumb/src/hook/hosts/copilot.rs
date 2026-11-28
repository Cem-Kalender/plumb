//! GitHub Copilot (spec 005 US3, contracts/hosts/copilot.md, research R3): `plumb hook copilot
//! stop` for `agentStop` (Copilot CLI, VS Code agent mode on the Copilot harness), and the files
//! of `plumb plugin --host copilot`. Stop only: Copilot's hook input does not document the edited
//! file, so there is no post-edit hook (C1 gap, R8); `agentStop` has no field for the user (C3
//! gap). The marker and probe let the Claude Code adapter stay silent when Copilot also runs
//! `.claude/settings.json` (contracts/hosts/claude-code.md §2, R10).

use std::path::Path;

use serde_json::{Value, json};

use super::{
    Event, EventDef, FileRequest, HookInput, HookOutput, Host, JsonField, Level, MinVersion,
    ParityEntry,
};

pub static HOST: Host = Host {
    id: "copilot",
    hook_name: "copilot",
    about: "GitHub Copilot adapter (agentStop).",
    display: "GitHub Copilot",
    events: &[EventDef {
        event: Event::Stop,
        name: "stop",
        command: "hook copilot stop",
    }],
    parse,
    render,
    json_field: JsonField::Output,
    claude_options: false,
    files,
    parity: PARITY,
    min_versions: &[
        MinVersion {
            surface: "Copilot CLI",
            version: "1.0.72",
            source: "spec 005 research R3, R17 (github/copilot-cli changelog)",
        },
        MinVersion {
            surface: "VS Code (Copilot harness)",
            version: "1.143 (unverified for hooks)",
            source: "spec 005 research R3, R17 (VS Code release notes)",
        },
    ],
    marker: Some("timestamp"),
    own_stop_probe: Some(own_stop_hook_present),
};

/// The hook file plumb owns.
const HOOK_FILE: &str = ".github/hooks/plumb.json";
/// The MCP configuration Copilot CLI reads besides Claude Code's root `.mcp.json`.
const MCP_FILE: &str = ".github/mcp.json";
/// What the stop command of [`HOOK_FILE`] contains.
const STOP_COMMAND: &str = "hook copilot stop";

/// The stop check needs nothing from the payload: any JSON object (camelCase or PascalCase
/// format); `stop_hook_active` is not read (FR-012).
fn parse(_: Event, input: &Result<String, String>) -> Result<HookInput, String> {
    let text = input.as_ref().map_err(Clone::clone)?;
    serde_json::from_str::<Value>(text)
        .ok()
        .filter(Value::is_object)
        .map(|_| HookInput::default())
        .ok_or_else(|| "the hook input is not a JSON object".to_string())
}

/// A block → `decision: block` with the Claude Code reason; anything else → `{}` (the message
/// for the user and a notice without a block reason have no route: C3, C7 gaps).
fn render(_: Event, o: &HookOutput) -> Option<Value> {
    Some(if o.block {
        json!({"decision": "block", "reason": o.agent_text.as_deref().unwrap_or_default()})
    } else {
        json!({})
    })
}

/// research R10: `.github/hooks/plumb.json` below `project_dir` parses and has an `agentStop`
/// entry whose command (`bash`, `powershell` or `command`, the documented fields) contains
/// `hook copilot stop`. Unreadable or unparseable: not present.
fn own_stop_hook_present(project_dir: &Path) -> bool {
    let Ok(text) = std::fs::read_to_string(project_dir.join(HOOK_FILE)) else {
        return false;
    };
    let Ok(v) = serde_json::from_str::<Value>(&text) else {
        return false;
    };
    v["hooks"]["agentStop"].as_array().is_some_and(|entries| {
        entries.iter().any(|e| {
            ["bash", "powershell", "command"]
                .iter()
                .any(|k| e[k].as_str().is_some_and(|c| c.contains(STOP_COMMAND)))
        })
    })
}

/// `s` for use inside double quotes in a POSIX shell command.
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

fn pretty(v: &Value) -> String {
    let mut s = serde_json::to_string_pretty(v).expect("JSON values serialize");
    s.push('\n');
    s
}

/// The Copilot lines of the `AGENTS.md` block (FR-021, FR-025): the contract's lines, then the
/// minimum versions and every gap or caveat of the parity entries with its CI stand-in
/// ([`super::gap_lines`]).
fn pointer_lines() -> Vec<String> {
    // FR-025: the minimum versions and every gap with its CI stand-in (shared format).
    POINTER_LINES
        .iter()
        .map(|l| l.to_string())
        .chain(super::gap_lines(&HOST))
        .collect()
}

/// The contract's Copilot lines of the `AGENTS.md` block (contracts/hosts/copilot.md "Pointer
/// lines").
pub const POINTER_LINES: [&str; 3] = [
    "GitHub Copilot: no plumb feedback after edits (Copilot's hook input does not name the edited file); run plumb impact --changed <file> and plumb requirements <id> yourself after each edit.",
    "GitHub Copilot: plumb's message for the user when you finish is not shown; when plumb check reports waiting on the user, tell the user the questions.",
    "GitHub Copilot in VS Code: the MCP server in .github/mcp.json and the skill in .agents/skills are unverified there; the folder must be trusted.",
];

/// contracts/hosts/copilot.md "Generated files": the hook file (owned), `.github/mcp.json`
/// (plumb's key), the skill, the `AGENTS.md` block. Root `.mcp.json` stays Claude Code's.
fn files(req: &FileRequest<'_>) -> plumb_core::plugin::PluginBundle {
    use plumb_core::plugin::{BlockEdit, JsonEdit, JsonOp, PluginBundle, PluginFile, agents_skill};
    let command = format!(
        "plumb --expect-version {} --project-dir \"$(git rev-parse --show-toplevel)\" --root \"{}\" {STOP_COMMAND}",
        req.version,
        dq(req.root)
    );
    let hooks = json!({"version": 1, "hooks": {"agentStop": [
        {"type": "command", "bash": command, "timeoutSec": 60}
    ]}});
    let server = json!({
        "type": "local",
        "command": "plumb",
        "args": ["--expect-version", req.version, "--root", req.root, "mcp"],
        "tools": ["*"]
    });
    PluginBundle {
        files: vec![
            PluginFile {
                path: HOOK_FILE.into(),
                content: pretty(&hooks),
            },
            agents_skill(req.schema, req.root),
        ],
        edits: vec![JsonEdit {
            path: MCP_FILE.into(),
            ops: vec![JsonOp::Set {
                keys: vec!["mcpServers".into(), "plumb".into()],
                value: server,
            }],
        }],
        blocks: vec![BlockEdit {
            path: plumb_core::plugin::AGENTS_FILE.into(),
            style: plumb_core::managed_block::Style::Markdown,
            head: plumb_core::plugin::pointer_head(req.root),
            lines: pointer_lines(),
        }],
    }
}

const HOOKS_REF: (&str, &str) = (
    "https://docs.github.com/en/copilot/reference/hooks-reference",
    "2026-11-28",
);
const VSCODE_HOOKS: (&str, &str) = (
    "https://code.visualstudio.com/docs/copilot/customization/hooks",
    "2026-11-28",
);
const ADD_MCP: (&str, &str) = (
    "https://docs.github.com/en/copilot/how-tos/copilot-cli/customize-copilot/add-mcp-servers",
    "2026-11-28",
);
const SKILLS: (&str, &str) = (
    "https://docs.github.com/en/copilot/how-tos/copilot-cli/customize-copilot/create-skills",
    "2026-11-28",
);
const INSTRUCTIONS: (&str, &str) = (
    "https://docs.github.com/en/copilot/how-tos/copilot-cli/customize-copilot/add-custom-instructions",
    "2026-11-28",
);
const CHANGELOG: (&str, &str) = (
    "https://github.com/github/copilot-cli (changelog.md)",
    "2026-11-28",
);

const CI: &str =
    "the CI checks of docs/ci.md (plumb validate, plumb stale --baseline, plumb lock --check)";

/// contracts/parity.md "GitHub Copilot".
static PARITY: &[ParityEntry] = &[
    ParityEntry {
        capability: "C1",
        route: "none",
        level: Level::Gap,
        tests: &[],
        sources: &[HOOKS_REF],
        gap: Some(
            "no feedback after edits: the hook input does not document the edited file (the `edit`/`create` arguments), so no post-edit hook is generated; the Claude Code post-edit hook in `.claude/settings.json`, if present, is also run by Copilot, and whether its text reaches the agent is unverified",
        ),
        fallback: Some(
            "the guide's steps (plumb impact --changed, plumb requirements), the stop check, and the CI checks of docs/ci.md",
        ),
    },
    ParityEntry {
        capability: "C2",
        route: "`agentStop` `decision: block` + `reason` → another agent turn",
        level: Level::Confirmed,
        tests: &[
            "host_copilot::stop_blocks_unresolved",
            "host_copilot::stop_blocks_unescalated_finding",
            "host_copilot::stop_continued_still_blocks",
        ],
        sources: &[HOOKS_REF, VSCODE_HOOKS, CHANGELOG],
        gap: Some(
            "Copilot ends the turn after 8 consecutive blocks (CLI 1.0.72); hooks are in preview in VS Code and the block semantics there are unverified; only the `bash` command is generated (no `powershell`: Windows not covered)",
        ),
        fallback: None,
    },
    ParityEntry {
        capability: "C3",
        route: "none",
        level: Level::Gap,
        tests: &[],
        sources: &[HOOKS_REF],
        gap: Some(
            "`agentStop` has no field for the user: the waiting-on-user message and the caveats are not shown",
        ),
        fallback: Some(
            "the guide tells the agent to tell the user the questions; CI (`plumb stale` exit 6)",
        ),
    },
    ParityEntry {
        capability: "C4",
        route: "`.github/mcp.json` `mcpServers.plumb`",
        level: Level::Confirmed,
        tests: &["cli_plugin_hosts::copilot_files"],
        sources: &[ADD_MCP, CHANGELOG],
        gap: Some(
            "Copilot CLI ≥ 1.0.61; `.github/mcp.json` in VS Code unverified; the server's working directory (relative `--root`) unverified; project servers only in a trusted folder",
        ),
        fallback: Some(CI),
    },
    ParityEntry {
        capability: "C5",
        route: "`.agents/skills/plumb/SKILL.md`",
        level: Level::Confirmed,
        tests: &["cli_plugin_hosts::copilot_files"],
        sources: &[SKILLS],
        gap: Some("`.agents/skills` in VS Code unverified"),
        fallback: Some(CI),
    },
    ParityEntry {
        capability: "C6",
        route: "the skill + the `AGENTS.md` block",
        level: Level::Confirmed,
        tests: &["cli_plugin_hosts::copilot_files"],
        sources: &[INSTRUCTIONS],
        gap: None,
        fallback: None,
    },
    ParityEntry {
        capability: "C7",
        route: "MCP `status`, `guidance`; the notice in block reasons",
        level: Level::Confirmed,
        tests: &[
            "host_copilot::version_mismatch_block",
            "host_copilot::version_mismatch_silent_not_shown",
        ],
        sources: &[HOOKS_REF],
        gap: Some("the version notice on a silent stop is not shown"),
        fallback: Some(CI),
    },
];
