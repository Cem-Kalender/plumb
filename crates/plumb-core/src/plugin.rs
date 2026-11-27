//! The generated Claude Code integration (002 FR-045–FR-047; contracts/plugin.md; research R10;
//! data-model.md `PluginBundle`): whole files plumb owns, and edits of JSON files it shares with
//! the user (only plumb's keys). Produced from the schema, the corpus root relative to the
//! project directory and the plumb version only, so `plumb plugin --check` compares like
//! `guide --check`. IO-free: the CLI reads, checks and writes (`settings.rs`).
//!
//! Two layouts (the interactive part of spike T001 is still open; contracts/plugin.md):
//!
//! - `plugin` (default): a plugin directory (`--out`, default `.claude/plumb`) with
//!   `.claude-plugin/plugin.json`, `hooks/hooks.json`, `.mcp.json` and `skills/plumb/SKILL.md`;
//!   with `--project` also the repository marketplace `.claude-plugin/marketplace.json` and the
//!   project settings keys that enable it for everyone.
//! - `project` (FR-045b fallback): the same hooks in the project `.claude/settings.json`, the
//!   MCP server in the project `.mcp.json`, the guide in `.claude/skills/plumb/SKILL.md`.

use serde::Serialize;
use serde_json::{Value, json};

use crate::guide::{Access, CorpusRoot, RootBase, generate_for};
use crate::schema::Schema;

/// The default plugin directory, relative to the project directory.
pub const DEFAULT_OUT: &str = ".claude/plumb";
/// The repository marketplace's fixed name (no machine-dependent names).
pub const MARKETPLACE: &str = "plumb-local";
/// The project settings file (never user-level settings, FR-045c).
pub const SETTINGS_FILE: &str = ".claude/settings.json";
/// The project MCP configuration (`project` layout).
pub const PROJECT_MCP_FILE: &str = ".mcp.json";
/// The repository marketplace file (`plugin` layout with `--project`).
pub const MARKETPLACE_FILE: &str = ".claude-plugin/marketplace.json";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    Plugin,
    Project,
}

impl Layout {
    pub fn as_str(self) -> &'static str {
        match self {
            Layout::Plugin => "plugin",
            Layout::Project => "project",
        }
    }
}

/// What to generate.
#[derive(Clone, Debug)]
pub struct PluginRequest<'a> {
    pub schema: &'a Schema,
    /// The corpus root relative to the project directory, `/`-separated, `.` for the project
    /// directory itself.
    pub root: &'a str,
    /// The plumb version written into every command (`--expect-version`, FR-046).
    pub version: &'a str,
    pub layout: Layout,
    /// `plugin` layout: the plugin directory relative to the project directory.
    pub out: &'a str,
    /// `plugin` layout: also the marketplace and the settings keys that enable the plugin.
    pub project: bool,
}

/// A file plumb owns entirely.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PluginFile {
    /// Relative to the project directory.
    pub path: String,
    pub content: String,
}

/// One change to a JSON file shared with the user. Only these keys are plumb's; everything
/// else in the file is kept.
#[derive(Clone, Debug, PartialEq)]
pub enum JsonOp {
    /// Set the value at the key path (objects created as needed).
    Set { keys: Vec<String>, value: Value },
    /// Set the value at the key path only if the key is absent.
    Default { keys: Vec<String>, value: Value },
    /// In the array at the key path, replace the element whose `"name"` is `name` (or append).
    UpsertNamed {
        keys: Vec<String>,
        name: String,
        value: Value,
    },
    /// In the array `hooks.<event>`, drop the matcher groups whose every hook is a plumb hook
    /// command containing `marker`, then append `value`.
    UpsertHook {
        event: String,
        marker: String,
        value: Value,
    },
}

/// The edits of one shared JSON file.
#[derive(Clone, Debug, PartialEq)]
pub struct JsonEdit {
    /// Relative to the project directory.
    pub path: String,
    pub ops: Vec<JsonOp>,
}

/// data-model.md `PluginBundle`.
#[derive(Clone, Debug, PartialEq)]
pub struct PluginBundle {
    pub files: Vec<PluginFile>,
    pub edits: Vec<JsonEdit>,
}

/// The `result` of `plumb plugin` (contracts/plugin.md).
#[derive(Clone, Debug, Default, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct PluginResult {
    /// `plugin` or `project`.
    pub layout: String,
    /// `match` / `mismatch` with `--check`, otherwise `null`.
    pub check: Option<String>,
    /// Every generated file and edited JSON file, in the order written.
    pub paths: Vec<PluginPath>,
    pub refused: Option<PluginRefusal>,
}

/// One generated or edited path and what happened to it.
#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct PluginPath {
    /// Relative to the project directory.
    pub path: String,
    /// `file` (owned by plumb) or `keys` (plumb's keys in a shared JSON file).
    pub kind: String,
    /// Writing: `written` or `unchanged`. `--check`: `match`, `missing` or `differs`.
    pub state: String,
}

/// Why nothing was generated.
#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct PluginRefusal {
    /// `root-outside-project`, `plugin-in-corpus` or `marketplace-name`.
    pub code: String,
    pub message: String,
    pub fix: String,
}

/// `${CLAUDE_PROJECT_DIR}/<root>` for use inside double quotes in a shell command (`"`, `\`,
/// `$` and `` ` `` escaped), or as a plain argument.
fn root_arg(root: &str, quoted: bool) -> String {
    let joined = if root == "." {
        "${CLAUDE_PROJECT_DIR}".to_string()
    } else {
        format!("${{CLAUDE_PROJECT_DIR}}/{root}")
    };
    if !quoted {
        return joined;
    }
    let (head, rest) = joined.split_at("${CLAUDE_PROJECT_DIR}".len());
    let mut s = head.to_string();
    for c in rest.chars() {
        if matches!(c, '"' | '\\' | '$' | '`') {
            s.push('\\');
        }
        s.push(c);
    }
    s
}

/// The hook command of `event` (`post-edit` or `stop`).
pub fn hook_command(root: &str, version: &str, event: &str) -> String {
    format!(
        "plumb --expect-version {version} --root \"{}\" hook claude {event}",
        root_arg(root, true)
    )
}

fn pretty(v: &Value) -> String {
    let mut s = serde_json::to_string_pretty(v).expect("JSON values serialize");
    s.push('\n');
    s
}

fn keys(path: &[&str]) -> Vec<String> {
    path.iter().map(|s| s.to_string()).collect()
}

/// The PostToolUse and Stop matcher groups.
fn hook_groups(root: &str, version: &str) -> (Value, Value) {
    (
        json!({"matcher": "Edit|Write|MultiEdit", "hooks": [
            {"type": "command", "command": hook_command(root, version, "post-edit"), "timeout": 30}
        ]}),
        json!({"hooks": [
            {"type": "command", "command": hook_command(root, version, "stop"), "timeout": 60}
        ]}),
    )
}

/// The MCP server entry.
fn mcp_server(root: &str, version: &str) -> Value {
    json!({
        "command": "plumb",
        "args": ["--expect-version", version, "--root", root_arg(root, false), "mcp"]
    })
}

/// Generate the bundle.
pub fn bundle(req: &PluginRequest<'_>) -> PluginBundle {
    let (post, stop) = hook_groups(req.root, req.version);
    let guide = generate_for(
        req.schema,
        &CorpusRoot {
            path: req.root.to_string(),
            base: RootBase::ProjectDir,
        },
        Access::Mcp,
    );
    let description = format!(
        "plumb for the corpus at `{}`: post-edit and stop hooks, the schema guide and the MCP tools. Generated by plumb plugin {}; do not edit.",
        req.root, req.version
    );
    match req.layout {
        Layout::Plugin => {
            let out = req.out.trim_end_matches('/');
            let at = |p: &str| format!("{out}/{p}");
            let files = vec![
                PluginFile {
                    path: at(".claude-plugin/plugin.json"),
                    content: pretty(&json!({
                        "name": "plumb",
                        "version": req.version,
                        "description": description,
                    })),
                },
                PluginFile {
                    path: at(".mcp.json"),
                    content: pretty(
                        &json!({"mcpServers": {"plumb": mcp_server(req.root, req.version)}}),
                    ),
                },
                PluginFile {
                    path: at("hooks/hooks.json"),
                    content: pretty(&json!({"hooks": {"PostToolUse": [post], "Stop": [stop]}})),
                },
                PluginFile {
                    path: at("skills/plumb/SKILL.md"),
                    content: guide,
                },
            ];
            let edits = if req.project {
                vec![
                    JsonEdit {
                        path: MARKETPLACE_FILE.to_string(),
                        ops: vec![
                            JsonOp::Default {
                                keys: keys(&["name"]),
                                value: json!(MARKETPLACE),
                            },
                            JsonOp::Default {
                                keys: keys(&["owner"]),
                                value: json!({"name": "plumb"}),
                            },
                            JsonOp::Default {
                                keys: keys(&["metadata", "description"]),
                                value: json!("Plugins of this repository."),
                            },
                            JsonOp::UpsertNamed {
                                keys: keys(&["plugins"]),
                                name: "plumb".into(),
                                value: json!({
                                    "name": "plumb",
                                    "source": format!("./{out}"),
                                    "description": description,
                                }),
                            },
                        ],
                    },
                    JsonEdit {
                        path: SETTINGS_FILE.to_string(),
                        ops: vec![
                            JsonOp::Set {
                                keys: keys(&["extraKnownMarketplaces", MARKETPLACE]),
                                value: json!({"source": {"source": "directory", "path": "."}}),
                            },
                            JsonOp::Set {
                                keys: vec!["enabledPlugins".into(), format!("plumb@{MARKETPLACE}")],
                                value: json!(true),
                            },
                        ],
                    },
                ]
            } else {
                Vec::new()
            };
            PluginBundle { files, edits }
        }
        Layout::Project => PluginBundle {
            files: vec![PluginFile {
                path: crate::guide::DEFAULT_PATH.to_string(),
                content: guide,
            }],
            edits: vec![
                JsonEdit {
                    path: PROJECT_MCP_FILE.to_string(),
                    ops: vec![JsonOp::Set {
                        keys: keys(&["mcpServers", "plumb"]),
                        value: mcp_server(req.root, req.version),
                    }],
                },
                JsonEdit {
                    path: SETTINGS_FILE.to_string(),
                    ops: vec![
                        JsonOp::UpsertHook {
                            event: "PostToolUse".into(),
                            marker: "hook claude post-edit".into(),
                            value: post,
                        },
                        JsonOp::UpsertHook {
                            event: "Stop".into(),
                            marker: "hook claude stop".into(),
                            value: stop,
                        },
                    ],
                },
            ],
        },
    }
}

/// Whether `group` (a hook matcher group) holds only plumb hook commands containing `marker`.
fn is_plumb_group(group: &Value, marker: &str) -> bool {
    group["hooks"].as_array().is_some_and(|hooks| {
        !hooks.is_empty()
            && hooks.iter().all(|h| {
                h["command"]
                    .as_str()
                    .is_some_and(|c| c.starts_with("plumb ") && c.contains(marker))
            })
    })
}

fn object_at<'v>(
    root: &'v mut serde_json::Map<String, Value>,
    keys: &[String],
) -> Result<&'v mut serde_json::Map<String, Value>, String> {
    let mut cur = root;
    let mut seen = String::new();
    for k in keys {
        if !seen.is_empty() {
            seen.push('.');
        }
        seen.push_str(k);
        cur = cur
            .entry(k.clone())
            .or_insert_with(|| Value::Object(Default::default()))
            .as_object_mut()
            .ok_or_else(|| format!("`{seen}` is not a JSON object"))?;
    }
    Ok(cur)
}

/// Apply `ops` to the top-level object `doc`. Errors name the key that has an unexpected
/// type (plumb never replaces a user value of another type).
pub fn apply_ops(doc: &mut serde_json::Map<String, Value>, ops: &[JsonOp]) -> Result<(), String> {
    for op in ops {
        match op {
            JsonOp::Set { keys, value } | JsonOp::Default { keys, value } => {
                let (last, parents) = keys.split_last().expect("key paths are not empty");
                let o = object_at(doc, parents)?;
                if matches!(op, JsonOp::Set { .. }) || !o.contains_key(last) {
                    o.insert(last.clone(), value.clone());
                }
            }
            JsonOp::UpsertNamed { keys, name, value } => {
                let (last, parents) = keys.split_last().expect("key paths are not empty");
                let o = object_at(doc, parents)?;
                let arr = o
                    .entry(last.clone())
                    .or_insert_with(|| Value::Array(Vec::new()))
                    .as_array_mut()
                    .ok_or_else(|| format!("`{}` is not a JSON array", keys.join(".")))?;
                match arr.iter_mut().find(|v| v["name"] == json!(name)) {
                    Some(slot) => *slot = value.clone(),
                    None => arr.push(value.clone()),
                }
            }
            JsonOp::UpsertHook {
                event,
                marker,
                value,
            } => {
                let hooks = object_at(doc, &["hooks".to_string()])?;
                let arr = hooks
                    .entry(event.clone())
                    .or_insert_with(|| Value::Array(Vec::new()))
                    .as_array_mut()
                    .ok_or_else(|| format!("`hooks.{event}` is not a JSON array"))?;
                arr.retain(|g| !is_plumb_group(g, marker));
                arr.push(value.clone());
            }
        }
    }
    Ok(())
}

/// The new text of a shared JSON file: `existing` (`None`: absent) with `ops` applied, as
/// 2-space pretty JSON with a final newline (key order kept, research R10/R14). Errors: not
/// valid JSON, not an object, or a key of an unexpected type.
pub fn edit_json(existing: Option<&str>, ops: &[JsonOp]) -> Result<String, String> {
    let mut doc = match existing {
        None => serde_json::Map::new(),
        Some(text) => match serde_json::from_str::<Value>(text) {
            Ok(Value::Object(o)) => o,
            Ok(_) => return Err("not a JSON object".into()),
            Err(e) => return Err(format!("not valid JSON ({e})")),
        },
    };
    apply_ops(&mut doc, ops)?;
    Ok(pretty(&Value::Object(doc)))
}
