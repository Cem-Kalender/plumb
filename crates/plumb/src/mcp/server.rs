//! The `plumb mcp` lifecycle (002 FR-040, FR-043, FR-044; research R1; contracts/mcp.md
//! "Transport and lifecycle", "Methods"): synchronous, one message at a time, until stdin
//! closes (exit 0). stdout carries protocol messages only.

use std::io::{BufRead, BufReader, Read, Write};
use std::path::PathBuf;

use plumb_core::mcp_tools::{schema_hash, tools_list};
use plumb_core::output::OutputError;
use serde_json::{Value, json};

use super::jsonrpc::{
    Incoming, METHOD_NOT_FOUND, RpcError, error_response, notification, parse, response,
};
use crate::Env;
use crate::cli::Cli;
use crate::context::InvocationContext;
use crate::exit::Exit;
use crate::fs::SCHEMA_FILE;

/// The pinned protocol version, answered whatever the client requests (research R1).
pub const PROTOCOL_VERSION: &str = "2025-11-25";

/// The fixed sentences of `initialize.instructions` when the root resolves to a corpus (002
/// contracts/mcp.md, plus 003 contracts/mcp.md: coverage, and what impact, requirements and
/// stale cover; plus 009 FR-041: the `skill` tool).
pub const INSTRUCTIONS: &str = "Before changing an item of the knowledge base, call `requirements` to see what it must stay consistent with. Before you finish, call `check` and resolve what it reports. For 'which X have no path to any Y' questions call coverage; impact, requirements and stale cover declared references only. The `skill` tool returns plumb's workflow skills (onboard, relate, discover, edit, maintain).";

/// `initialize.instructions` when the root resolves to no corpus (009 FR-041,
/// contracts/mcp.md).
pub const NO_CORPUS_INSTRUCTIONS: &str = "No plumb.toml was found in the project directory or its parents (or at --root), so plumb is not set up there. Call the `skill` tool with {\"name\": \"onboard\"} and follow it; its first command is `plumb init`, which drafts plumb.toml from the repository layout. Restart this MCP server after `plumb init`.";

/// What a tool call runs with: the server's options and environment.
pub struct Ctx<'a, 'e> {
    pub cli: &'a Cli,
    pub env: &'a Env<'e>,
    pub pool: Option<rayon::ThreadPool>,
}

impl Ctx<'_, '_> {
    /// The corpus root, resolved for every call (FR-043, FR-044): `--root` against the project
    /// directory (`--project-dir`, else `CLAUDE_PROJECT_DIR`, else the start directory).
    pub fn root(&self) -> Result<PathBuf, Box<OutputError>> {
        InvocationContext::new(self.cli, self.env).resolve_root()
    }

    /// The hash of the current `plumb.toml` and its schema (`None` when it cannot be read or
    /// has errors).
    fn schema_state(&self) -> (Option<String>, Option<plumb_core::schema::Schema>) {
        let Ok(root) = self.root() else {
            return (None, None);
        };
        match std::fs::read(root.join(SCHEMA_FILE)) {
            Ok(bytes) => {
                let text = String::from_utf8_lossy(&bytes);
                (
                    Some(schema_hash(&text)),
                    plumb_core::schema::parse_schema(&plumb_core::normalize(&text)).ok(),
                )
            }
            Err(_) => (None, None),
        }
    }
}

/// Run the server until stdin closes. Returns 0 on end of input, 5 if stdin or stdout fails.
pub fn run(
    cli: &Cli,
    env: &Env<'_>,
    stdin: &mut dyn Read,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let pool = match env.threads {
        Some(n) => match rayon::ThreadPoolBuilder::new().num_threads(n).build() {
            Ok(p) => Some(p),
            Err(e) => {
                let _ = writeln!(err, "plumb mcp: cannot start thread pool: {e}");
                return Exit::Input.code();
            }
        },
        None => None,
    };
    let ctx = Ctx { cli, env, pool };
    let mut server = Server { listed: None };
    let mut reader = BufReader::new(stdin);
    let mut line = Vec::new();
    loop {
        line.clear();
        match reader.read_until(b'\n', &mut line) {
            Ok(0) => return Exit::Ok.code(),
            Ok(_) => {}
            Err(e) => {
                let _ = writeln!(err, "plumb mcp: cannot read stdin: {}", e.kind());
                return Exit::Input.code();
            }
        }
        while matches!(line.last(), Some(b'\n' | b'\r')) {
            line.pop();
        }
        if line.iter().all(u8::is_ascii_whitespace) {
            continue;
        }
        for msg in server.handle(&ctx, &line) {
            if writeln!(out, "{msg}").and_then(|()| out.flush()).is_err() {
                let _ = writeln!(err, "plumb mcp: cannot write stdout");
                return Exit::Input.code();
            }
        }
    }
}

struct Server {
    /// The schema hash the client's current tool list was built from; `None` until `tools/list`
    /// was answered (the inner `None`: no readable `plumb.toml`).
    listed: Option<Option<String>>,
}

impl Server {
    /// The messages to send for one incoming line, in order.
    fn handle(&mut self, ctx: &Ctx<'_, '_>, line: &[u8]) -> Vec<String> {
        let (id, method, params) = match parse(line) {
            Incoming::Request { id, method, params } => (id, method, params),
            Incoming::Notification { .. } => return Vec::new(),
            Incoming::Invalid { id, error } => return vec![error_response(&id, &error)],
        };
        let mut sent = Vec::new();
        let result = match method.as_str() {
            // 009 FR-041: the root is resolved at every `initialize`, as for a tool call.
            "initialize" => Ok(json!({
                "protocolVersion": PROTOCOL_VERSION,
                "capabilities": {"tools": {"listChanged": true}},
                "serverInfo": {"name": "plumb", "version": env!("CARGO_PKG_VERSION")},
                "instructions": if ctx.root().is_ok() { INSTRUCTIONS } else { NO_CORPUS_INSTRUCTIONS },
            })),
            "ping" => Ok(json!({})),
            "tools/list" => {
                let (hash, schema) = ctx.schema_state();
                self.listed = Some(hash);
                Ok(tools_list(schema.as_ref()))
            }
            "tools/call" => {
                // FR-043: a schema change since the client's tool list is announced before the
                // call runs (with the new schema); announced once per change.
                if let Some(listed) = &self.listed {
                    let (hash, _) = ctx.schema_state();
                    if *listed != hash {
                        sent.push(notification("notifications/tools/list_changed"));
                        self.listed = Some(hash);
                    }
                }
                call(ctx, params)
            }
            other => Err(RpcError::new(
                METHOD_NOT_FOUND,
                format!("Method not found: {other}"),
            )),
        };
        sent.push(match result {
            Ok(r) => response(&id, r),
            Err(e) => error_response(&id, &e),
        });
        sent
    }
}

/// `tools/call` params: `{"name": <tool>, "arguments": {…}}` (`arguments` optional).
fn call(ctx: &Ctx<'_, '_>, params: Option<Value>) -> Result<Value, RpcError> {
    let Some(Value::Object(mut p)) = params else {
        return Err(RpcError::invalid_params(
            "params",
            "Invalid params: `params` must be an object with `name` and `arguments`",
        ));
    };
    let name = match p.remove("name") {
        Some(Value::String(n)) => n,
        _ => {
            return Err(RpcError::invalid_params(
                "name",
                "Invalid params: `name` must be a tool name",
            ));
        }
    };
    let args = match p.remove("arguments") {
        None | Some(Value::Null) => serde_json::Map::new(),
        Some(Value::Object(a)) => a,
        Some(_) => {
            return Err(RpcError::invalid_params(
                "arguments",
                "Invalid params: `arguments` must be an object",
            ));
        }
    };
    super::tools::call(ctx, &name, &args)
}
