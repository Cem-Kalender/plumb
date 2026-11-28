//! `plumb hook <host> <event>` (002 US5, T090; spec 005 research R5): the host module parses
//! stdin, the shared hook logic (`crate::hook`) computes the texts, the host module renders
//! them. Always exit 0: errors are reported inside the output (contracts/cli.md, never fail
//! open).

use std::io::Write;

use plumb_core::output::{Envelope, HookResult, HostHookResult};

use crate::Env;
use crate::cli::{Cli, Format, HookCall};
use crate::hook::hosts::{Event, JsonField, default_host, double_run_owner};
use crate::hook::{HookOutput, post_edit, stop};

pub fn run(
    cli: &Cli,
    env: &Env<'_>,
    call: &HookCall,
    input: &Result<String, String>,
    out: &mut dyn Write,
) -> i32 {
    let (host, event) = (call.host, call.event.event);
    if event == Event::Stop
        && std::ptr::eq(host, default_host())
        && double_run_owner(input, &project_dir(cli, env)).is_some()
    {
        return silent(cli, out);
    }
    let parsed = (host.parse)(event, input);
    let mut output = match event {
        Event::PostEdit => post_edit(cli, env, parsed),
        Event::Stop => stop(cli, env, parsed),
    };
    // 002 FR-046: the version-mismatch line first in what the host shows (the hook text cap of
    // 9,000 characters plus this line stays below Claude Code's 10,000).
    if let Some(m) = crate::context::version_mismatch(cli) {
        output.apply_notice(&m.message);
    }
    let payload = (host.render)(event, &output);
    match cli.format {
        Format::Json => {
            let text = match host.json_field {
                // 002: `result.claude`, unchanged.
                JsonField::Claude => envelope(
                    cli,
                    &output,
                    HookResult {
                        claude: payload,
                        truncated: output.truncated,
                        omitted: output.omitted,
                        outcome: output.outcome,
                        silent: false,
                    },
                ),
                // Spec 005 (data-model.md "Unchanged"): `result.output`.
                JsonField::Output => envelope(
                    cli,
                    &output,
                    HostHookResult {
                        output: payload,
                        truncated: output.truncated,
                        omitted: output.omitted,
                        outcome: output.outcome,
                    },
                ),
            };
            let _ = write!(out, "{text}");
        }
        Format::Text => {
            if let Some(payload) = &payload {
                let _ = writeln!(out, "{payload}");
            }
        }
    }
    0
}

/// The project directory the guard probes: `--project-dir` (relative to the working
/// directory), else `CLAUDE_PROJECT_DIR`, else the working directory.
fn project_dir(cli: &Cli, env: &Env<'_>) -> std::path::PathBuf {
    match (&cli.project_dir, &env.claude_project_dir) {
        (Some(p), _) => crate::context::lexical(&env.cwd.join(p)),
        (None, Some(p)) => crate::context::lexical(p),
        (None, None) => env.cwd.clone(),
    }
}

/// The guarded Claude stop (FR-013): nothing printed, nothing written; with `--format json`
/// the envelope with `result.silent: true`.
fn silent(cli: &Cli, out: &mut dyn Write) -> i32 {
    if cli.format == Format::Json {
        let result = HookResult {
            claude: None,
            truncated: false,
            omitted: 0,
            outcome: None,
            silent: true,
        };
        let text = Envelope::new(cli.command.name(), true, result, Vec::new()).to_json();
        let _ = write!(out, "{text}");
    }
    0
}

fn envelope<T: serde::Serialize>(cli: &Cli, output: &HookOutput, result: T) -> String {
    Envelope::new(
        cli.command.name(),
        output.complete,
        result,
        output.errors.clone(),
    )
    .to_json()
}
