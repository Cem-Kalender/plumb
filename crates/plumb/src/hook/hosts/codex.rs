//! Codex CLI (spec 005 US2, research R1/R8, contracts/hosts/codex.md): `plumb hook codex
//! post-edit|stop` translate Codex's `PostToolUse` and `Stop` payloads into the shared hook logic
//! and render its result in Codex's documented JSON; `plumb plugin --host codex` plans
//! `.codex/hooks.json`, the `.codex/config.toml` managed block, the shared skill and the
//! `AGENTS.md` pointer lines.
//!
//! Post-edit feedback (C1) follows the documented route but is **unverified**: `PostToolUse` is
//! documented for `apply_patch`, while open issues report it not firing (research R1).

use std::collections::BTreeSet;
use std::path::PathBuf;

use serde_json::{Value, json};

use super::{
    Event, EventDef, FileRequest, HookInput, HookOutput, Host, JsonField, Level, MinVersion,
    ParityEntry,
};
use plumb_core::managed_block::Style;
use plumb_core::plugin::{BlockEdit, JsonEdit, JsonOp, PluginBundle};

pub static HOST: Host = Host {
    id: "codex",
    hook_name: "codex",
    about: "Codex CLI adapters.",
    display: "Codex CLI",
    events: &[
        EventDef {
            event: Event::PostEdit,
            name: "post-edit",
            command: "hook codex post-edit",
        },
        EventDef {
            event: Event::Stop,
            name: "stop",
            command: "hook codex stop",
        },
    ],
    parse,
    render,
    json_field: JsonField::Output,
    claude_options: false,
    files,
    parity: PARITY,
    min_versions: &[MinVersion {
        surface: "Codex CLI",
        version: "0.124.0",
        source: "spec 005 research R1, R17",
    }],
    marker: None,
    own_stop_probe: None,
};

/// The project's Codex hook configuration (shared JSON).
pub const HOOKS_FILE: &str = ".codex/hooks.json";
/// The project's Codex configuration (plumb's managed block, `#` markers).
pub const CONFIG_FILE: &str = ".codex/config.toml";
/// The contract's Codex lines of the `AGENTS.md` block (contracts/hosts/codex.md "Pointer
/// lines"), plus the condition of research R9 (the hook command needs git and a POSIX shell).
pub const POINTER_LINES: [&str; 4] = [
    "Codex CLI: post-edit feedback is unverified — PostToolUse for apply_patch is documented but reported not to fire; run plumb impact --changed <file> after an edit if you see no plumb text.",
    "Codex CLI: whether plumb's messages for the user are shown is unverified.",
    "Codex CLI: the project and each plumb hook must be trusted (/hooks), and trusted again after plumb plugin regenerates them.",
    "Codex CLI: the hooks need git and a POSIX shell (the project directory comes from git rev-parse --show-toplevel).",
];

/// The Codex lines of the `AGENTS.md` block (FR-021, FR-025): [`POINTER_LINES`], then the
/// minimum version and every gap or caveat of the parity entries with its CI stand-in
/// ([`super::gap_lines`]).
fn pointer_lines() -> Vec<String> {
    POINTER_LINES
        .iter()
        .map(|l| l.to_string())
        .chain(super::gap_lines(&HOST))
        .collect()
}

/// The edited paths of an `apply_patch` patch (research R8; grammar of
/// `codex-rs/apply-patch/src/parser.rs`): the paths of `*** Add File: `, `*** Update File: ` and
/// `*** Move to: ` header lines (trimmed), in order of first appearance, each once. A moved file
/// gives only its target; a deleted file gives nothing (neither exists after the edit). Hunk
/// lines are never read as headers: in an added file every line starting with `+`, in an updated
/// file every line starting with ` `, `+` or `-` belongs to the hunk.
pub fn patch_paths(patch: &str) -> Vec<String> {
    #[derive(PartialEq)]
    enum In {
        Nothing,
        Add,
        Update,
    }
    let mut state = In::Nothing;
    // An updated path not yet emitted: a `*** Move to: ` right after it replaces it.
    let mut pending: Option<String> = None;
    let mut out: Vec<String> = Vec::new();
    let mut seen = BTreeSet::new();
    let mut emit = |p: String, out: &mut Vec<String>| {
        if !p.is_empty() && seen.insert(p.clone()) {
            out.push(p);
        }
    };
    for raw in patch.lines() {
        let raw = raw.strip_suffix('\r').unwrap_or(raw);
        let hunk_line = match state {
            In::Add => raw.starts_with('+'),
            In::Update => raw.starts_with([' ', '+', '-']),
            In::Nothing => false,
        };
        if hunk_line {
            if let Some(p) = pending.take() {
                emit(p, &mut out);
            }
            continue;
        }
        let line = raw.trim();
        if let Some(p) = line.strip_prefix("*** Move to: ") {
            if pending.take().is_some() {
                emit(p.trim().to_string(), &mut out);
            }
            continue;
        }
        if let Some(p) = pending.take() {
            emit(p, &mut out);
        }
        if let Some(p) = line.strip_prefix("*** Add File: ") {
            state = In::Add;
            emit(p.trim().to_string(), &mut out);
        } else if let Some(p) = line.strip_prefix("*** Update File: ") {
            state = In::Update;
            pending = Some(p.trim().to_string());
        } else if line.starts_with("*** Delete File: ") || line == "*** End Patch" {
            state = In::Nothing;
        }
    }
    if let Some(p) = pending.take() {
        emit(p, &mut out);
    }
    out
}

/// Codex's documented hook input: post-edit `tool_input.command` as the patch text (a string;
/// otherwise nothing to say), relative paths against the payload `cwd`; stop any JSON object
/// (`stop_hook_active` is not read, FR-012).
fn parse(event: Event, input: &Result<String, String>) -> Result<HookInput, String> {
    let text = input.as_ref().map_err(Clone::clone)?;
    match event {
        Event::PostEdit => {
            let v = serde_json::from_str::<Value>(text)
                .map_err(|e| format!("the hook input is not JSON ({e})"))?;
            if !v.is_object() {
                return Err("the hook input is not a JSON object".into());
            }
            Ok(HookInput {
                edited: v["tool_input"]["command"]
                    .as_str()
                    .map(patch_paths)
                    .unwrap_or_default(),
                cwd: v["cwd"].as_str().map(PathBuf::from),
            })
        }
        Event::Stop => serde_json::from_str::<Value>(text)
            .ok()
            .filter(Value::is_object)
            .map(|_| HookInput::default())
            .ok_or_else(|| "the hook input is not a JSON object".to_string()),
    }
}

/// contracts/hosts/codex.md "Output": one JSON object, `{}` when there is nothing to say. Post-edit
/// text (or a lone version notice) → `additionalContext`; a block → `decision: block` with the
/// reason; a user text (or a lone notice on a stop) → `systemMessage`.
fn render(event: Event, o: &HookOutput) -> Option<Value> {
    if o.block {
        return Some(
            json!({"decision": "block", "reason": o.agent_text.as_deref().unwrap_or_default()}),
        );
    }
    let text = match event {
        Event::PostEdit => o.agent_text.as_deref().or(o.notice.as_deref()).map(|t| {
            json!({"hookSpecificOutput": {"hookEventName": "PostToolUse", "additionalContext": t}})
        }),
        Event::Stop => o
            .user_text
            .as_deref()
            .or(o.notice.as_deref())
            .map(|t| json!({ "systemMessage": t })),
    };
    Some(text.unwrap_or_else(|| json!({})))
}

/// `s` inside double quotes in a POSIX shell command (`"`, `\`, `$` and `` ` `` escaped).
fn dquote(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        if matches!(c, '"' | '\\' | '$' | '`') {
            out.push('\\');
        }
        out.push(c);
    }
    out.push('"');
    out
}

/// The hook command of `event`: the project directory from git (research R9), the corpus root
/// relative to it.
fn hook_command(root: &str, version: &str, event: &str) -> String {
    format!(
        "plumb --expect-version {version} --project-dir \"$(git rev-parse --show-toplevel)\" --root {} hook codex {event}",
        dquote(root)
    )
}

/// A TOML basic string.
fn toml_str(s: &str) -> String {
    toml::Value::String(s.to_string()).to_string()
}

/// contracts/hosts/codex.md "Generated files".
fn files(req: &FileRequest<'_>) -> PluginBundle {
    let post = json!({"matcher": "apply_patch|Edit|Write", "hooks": [{
        "type": "command",
        "command": hook_command(req.root, req.version, "post-edit"),
        "timeout": 30,
        "additionalContextLimit": 9000
    }]});
    let stop = json!({"hooks": [{
        "type": "command",
        "command": hook_command(req.root, req.version, "stop"),
        "timeout": 60
    }]});
    let args = ["--expect-version", req.version, "--root", req.root, "mcp"]
        .iter()
        .map(|a| toml_str(a))
        .collect::<Vec<_>>()
        .join(", ");
    PluginBundle {
        files: vec![plumb_core::plugin::agents_skill(req.schema, req.root)],
        edits: vec![JsonEdit {
            path: HOOKS_FILE.into(),
            ops: vec![
                JsonOp::UpsertHook {
                    event: "PostToolUse".into(),
                    marker: "hook codex post-edit".into(),
                    value: post,
                },
                JsonOp::UpsertHook {
                    event: "Stop".into(),
                    marker: "hook codex stop".into(),
                    value: stop,
                },
            ],
        }],
        blocks: vec![
            BlockEdit {
                path: CONFIG_FILE.into(),
                style: Style::Hash,
                head: vec![
                    "[mcp_servers.plumb]".into(),
                    format!("command = {}", toml_str("plumb")),
                    format!("args = [{args}]"),
                ],
                lines: Vec::new(),
            },
            BlockEdit {
                path: plumb_core::plugin::AGENTS_FILE.into(),
                style: Style::Markdown,
                head: plumb_core::plugin::pointer_head(req.root),
                lines: pointer_lines(),
            },
        ],
    }
}

const HOOKS_DOC: (&str, &str) = ("https://learn.chatgpt.com/docs/hooks", "2026-11-28");
const PARSER: (&str, &str) = (
    "https://github.com/openai/codex/blob/main/codex-rs/apply-patch/src/parser.rs",
    "2026-11-28",
);
const ISSUES: (&str, &str) = (
    "https://github.com/openai/codex/issues/26751, https://github.com/openai/codex/issues/26729",
    "2026-11-28",
);
const MCP_DOC: (&str, &str) = (
    "https://learn.chatgpt.com/docs/extend/mcp?surface=cli",
    "2026-11-28",
);
const SKILLS_DOC: (&str, &str) = ("https://learn.chatgpt.com/docs/build-skills", "2026-11-28");
const AGENTS_DOC: (&str, &str) = (
    "https://learn.chatgpt.com/docs/agent-configuration/agents-md",
    "2026-11-28",
);

/// The fallback of every Codex gap (contracts/parity.md, docs/ci.md).
const CI: &str = "plumb validate, plumb stale --baseline <target branch lock>, plumb lock --check";

/// contracts/parity.md "Codex CLI".
static PARITY: &[ParityEntry] = &[
    ParityEntry {
        capability: "C1",
        route: "`PostToolUse` (`apply_patch|Edit|Write`) `hookSpecificOutput.additionalContext`, `additionalContextLimit: 9000`",
        level: Level::Unverified,
        tests: &[
            "host_codex::post_edit_patch_update",
            "host_codex::post_edit_patch_two_files_order",
            "host_codex::post_edit_patch_add_and_move",
        ],
        sources: &[HOOKS_DOC, PARSER, ISSUES],
        gap: Some(
            "unverified: issues 26751 (open) and 26729 report PostToolUse not firing for apply_patch; when it does not fire the agent gets no feedback after edits (e2e: tests/e2e/hosts/codex/run.sh)",
        ),
        fallback: Some(
            "plumb validate, plumb stale --baseline <target branch lock>, plumb lock --check; before that, the guide's own steps (plumb impact, plumb requirements) and the stop check",
        ),
    },
    ParityEntry {
        capability: "C2",
        route: "`Stop` `decision: block` + `reason` → continuation prompt",
        level: Level::Confirmed,
        tests: &[
            "host_codex::stop_blocks_unresolved",
            "host_codex::stop_continued_still_blocks",
        ],
        sources: &[HOOKS_DOC],
        gap: Some("no documented cap on consecutive continuations; the user can interrupt"),
        fallback: Some(CI),
    },
    ParityEntry {
        capability: "C3",
        route: "`Stop` `systemMessage`",
        level: Level::Unverified,
        tests: &[
            "host_codex::stop_waiting_on_user",
            "host_codex::stop_caveat",
        ],
        sources: &[HOOKS_DOC],
        gap: Some(
            "unverified: whether systemMessage is shown to the user (e2e: tests/e2e/hosts/codex/run.sh)",
        ),
        fallback: Some("plumb stale (exit 6 while items wait on the user)"),
    },
    ParityEntry {
        capability: "C4",
        route: "`.codex/config.toml` `[mcp_servers.plumb]` (plumb's managed block)",
        level: Level::Confirmed,
        tests: &["cli_plugin_hosts::codex_golden"],
        sources: &[MCP_DOC],
        gap: Some(
            "the server's working directory is not documented (relative --root, unverified); trusted projects only",
        ),
        fallback: Some(CI),
    },
    ParityEntry {
        capability: "C5",
        route: "`.agents/skills/plumb/SKILL.md`",
        level: Level::Confirmed,
        tests: &["cli_plugin_hosts::codex_golden"],
        sources: &[SKILLS_DOC],
        gap: None,
        fallback: None,
    },
    ParityEntry {
        capability: "C6",
        route: "the skill + the `AGENTS.md` block",
        level: Level::Confirmed,
        tests: &["cli_plugin_hosts::codex_golden"],
        sources: &[SKILLS_DOC, AGENTS_DOC],
        gap: Some("32 KiB combined AGENTS.md cap (project_doc_max_bytes)"),
        fallback: None,
    },
    ParityEntry {
        capability: "C7",
        route: "MCP `status`, `guidance`; the version notice in hook texts and `systemMessage`",
        level: Level::Confirmed,
        tests: &[
            "host_codex::version_mismatch_post_edit",
            "host_codex::version_mismatch_stop_silent",
        ],
        sources: &[HOOKS_DOC],
        gap: None,
        fallback: None,
    },
];

#[cfg(test)]
mod tests {
    use super::{PARITY, POINTER_LINES, patch_paths, pointer_lines};

    /// FR-025: the `AGENTS.md` lines state every gap of the Codex parity entries, one line
    /// each with its CI stand-in (or that there is none), the minimum version, and the
    /// conditions (trust, git and a POSIX shell).
    #[test]
    fn pointer_lines_state_every_gap() {
        let lines = pointer_lines();
        let mut gaps = 0;
        for e in PARITY {
            let Some(g) = e.gap else { continue };
            gaps += 1;
            let line = format!("Codex CLI ({}): {g}; ", e.capability);
            let found: Vec<&String> = lines.iter().filter(|l| l.starts_with(&line)).collect();
            assert_eq!(found.len(), 1, "{line}");
            match e.fallback {
                Some(f) => assert!(found[0].ends_with(&format!(
                    "; CI stand-in: {}.",
                    f.strip_prefix("CI: ").unwrap_or(f)
                ))),
                None => assert!(found[0].ends_with("; no CI stand-in.")),
            }
        }
        assert_eq!(gaps, 5, "C1, C2, C3, C4, C6");
        assert!(lines.contains(&"Codex CLI: minimum version: Codex CLI 0.124.0.".to_string()));
        for condition in [
            "trusted again after plumb plugin regenerates them",
            "need git and a POSIX shell",
        ] {
            assert!(lines.iter().any(|l| l.contains(condition)), "{condition}");
        }
        assert_eq!(lines.len(), POINTER_LINES.len() + 1 + 5);
    }

    fn paths(patch: &str) -> Vec<String> {
        patch_paths(patch)
    }

    #[test]
    fn update_add_and_order_of_first_appearance() {
        let p = "*** Begin Patch\n*** Update File: b.md\n@@\n-x\n+y\n*** Add File: a.md\n+new\n*** Update File: b.md\n@@\n-y\n+z\n*** End Patch\n";
        assert_eq!(paths(p), ["b.md", "a.md"]);
    }

    #[test]
    fn headers_are_trimmed() {
        let p = "  *** Begin Patch\r\n\t*** Update File:   kb/x.md  \r\n@@\r\n-a\r\n+b\r\n  *** End Patch  \r\n";
        assert_eq!(paths(p), ["kb/x.md"]);
    }

    #[test]
    fn move_gives_the_target_only() {
        let p = "*** Begin Patch\n*** Update File: old.md\n*** Move to: new.md\n@@\n-a\n+b\n*** End Patch\n";
        assert_eq!(paths(p), ["new.md"]);
        // A move without hunks.
        let p = "*** Begin Patch\n*** Update File: old.md\n*** Move to: new.md\n*** End Patch\n";
        assert_eq!(paths(p), ["new.md"]);
        // `Move to` not right after an update: no path (the patch is malformed).
        let p = "*** Begin Patch\n*** Add File: a.md\n+x\n*** Move to: b.md\n*** End Patch\n";
        assert_eq!(paths(p), ["a.md"]);
    }

    #[test]
    fn deletions_give_nothing() {
        let p = "*** Begin Patch\n*** Delete File: gone.md\n*** End Patch\n";
        assert!(paths(p).is_empty());
        let p = "*** Begin Patch\n*** Delete File: gone.md\n*** Update File: kept.md\n@@\n-a\n+b\n*** End Patch\n";
        assert_eq!(paths(p), ["kept.md"]);
    }

    #[test]
    fn hunk_lines_are_never_headers() {
        // In an updated file: context, added and removed lines that look like headers.
        let p = "*** Begin Patch\n*** Update File: a.md\n@@\n *** Add File: ctx.md\n-*** Update File: removed.md\n+*** Add File: added.md\n+*** Move to: moved.md\n*** End Patch\n";
        assert_eq!(paths(p), ["a.md"]);
        // In an added file: every `+` line.
        let p = "*** Begin Patch\n*** Add File: a.md\n+*** Update File: fake.md\n+*** Delete File: a.md\n*** End Patch\n";
        assert_eq!(paths(p), ["a.md"]);
        // An indented header after an added file's lines is a header again.
        let p = "*** Begin Patch\n*** Add File: a.md\n+x\n  *** Update File: b.md\n@@\n-a\n+b\n*** End Patch\n";
        assert_eq!(paths(p), ["a.md", "b.md"]);
    }

    #[test]
    fn no_header_gives_nothing() {
        assert!(paths("").is_empty());
        assert!(paths("ls -la\n").is_empty());
        assert!(paths("*** Begin Patch\n*** End Patch\n").is_empty());
        assert!(paths("*** Update File: \n").is_empty());
    }
}
