//! `plumb hook claude post-edit` and `plumb hook claude stop` (US5, T090). Always exit 0:
//! errors are reported inside the payload (contracts/cli.md, never fail open).

use std::io::Write;

use plumb_core::output::{Envelope, HookResult};

use crate::Env;
use crate::cli::{ClaudeEvent, Cli, Format};
use crate::hook::{Reply, post_edit, stop};

pub fn run(
    cli: &Cli,
    env: &Env<'_>,
    event: &ClaudeEvent,
    input: &Result<String, String>,
    out: &mut dyn Write,
) -> i32 {
    let mut reply: Reply = match event {
        ClaudeEvent::PostEdit => post_edit(cli, env, input),
        ClaudeEvent::Stop => stop(cli, env, input),
    };
    if let Some(m) = crate::context::version_mismatch(cli) {
        reply.claude = Some(with_notice(reply.claude.take(), event, &m.message));
    }
    match cli.format {
        Format::Json => {
            let result = HookResult {
                claude: reply.claude.clone(),
                truncated: reply.truncated,
                omitted: reply.omitted,
                outcome: reply.outcome,
            };
            let _ = write!(
                out,
                "{}",
                Envelope::new(cli.command.name(), reply.complete, &result, reply.errors).to_json()
            );
        }
        Format::Text => {
            if let Some(payload) = &reply.claude {
                let _ = writeln!(out, "{payload}");
            }
        }
    }
    0
}

/// 002 FR-046: the version-mismatch line first in what Claude Code shows: post-edit
/// `additionalContext`, the stop `reason` (block) or `systemMessage`; on an otherwise silent
/// outcome, a payload of its own. The rest of the payload is unchanged. (The hook text cap of
/// 9,000 characters plus this line stays below Claude Code's 10,000.)
fn with_notice(
    claude: Option<serde_json::Value>,
    event: &ClaudeEvent,
    notice: &str,
) -> serde_json::Value {
    use serde_json::{Value, json};
    let prepend = |v: &mut Value| {
        if let Some(t) = v.as_str() {
            *v = Value::String(format!("{notice}\n{t}"));
        }
    };
    match (claude, event) {
        (None, ClaudeEvent::PostEdit) => json!({"hookSpecificOutput": {
            "hookEventName": "PostToolUse", "additionalContext": notice}}),
        (None, ClaudeEvent::Stop) => json!({ "systemMessage": notice }),
        (Some(mut v), _) => {
            if let Some(c) = v.pointer_mut("/hookSpecificOutput/additionalContext") {
                prepend(c);
            } else if let Some(r) = v.get_mut("reason") {
                prepend(r);
            } else if let Some(m) = v.get_mut("systemMessage") {
                prepend(m);
            } else if let Some(o) = v.as_object_mut() {
                o.insert("systemMessage".into(), Value::String(notice.to_string()));
            }
            v
        }
    }
}
