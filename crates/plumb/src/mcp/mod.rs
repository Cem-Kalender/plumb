//! `plumb mcp` (002 US6, FR-040–FR-044): a Model Context Protocol server over stdio, written by
//! hand (research R1): JSON-RPC framing, the lifecycle, and tools that run the CLI commands.

pub mod jsonrpc;
mod ref_profile;
pub mod server;
pub mod tools;
