//! `plumb hook claude post-edit` and `plumb hook claude stop` (US5, T090). Always exit 0:
//! errors are reported inside the payload (contracts/cli.md, never fail open).

use std::io::Write;

use plumb_core::output::Envelope;
use serde::Serialize;

use crate::Env;
use crate::cli::{ClaudeEvent, Cli, Format};
use crate::hook::{Reply, post_edit, stop};

#[derive(Serialize)]
struct HookResult<'a> {
    claude: &'a Option<serde_json::Value>,
    truncated: bool,
    omitted: usize,
}

pub fn run(
    cli: &Cli,
    env: &Env<'_>,
    event: &ClaudeEvent,
    input: &Result<String, String>,
    out: &mut dyn Write,
) -> i32 {
    let reply: Reply = match event {
        ClaudeEvent::PostEdit => post_edit(cli, &env.cwd, env.lister, input),
        ClaudeEvent::Stop => stop(cli, &env.cwd, env.lister, input),
    };
    match cli.format {
        Format::Json => {
            let result = HookResult {
                claude: &reply.claude,
                truncated: reply.truncated,
                omitted: reply.omitted,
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
