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
/// The skill every host other than Claude Code reads (spec 005 research R13).
pub const AGENTS_SKILL_FILE: &str = ".agents/skills/plumb/SKILL.md";

/// The instructions file of Codex, Copilot and Cursor with plumb's managed block (spec 005
/// research R13).
pub const AGENTS_FILE: &str = "AGENTS.md";

/// The lines every pointer block starts with (spec 005 FR-021): the corpus root and the skill.
/// The hosts' own lines (gaps, conditions) follow.
pub fn pointer_head(root: &str) -> Vec<String> {
    vec![
        format!(
            "The plumb corpus root is `{root}`, relative to the project directory (the repository root)."
        ),
        format!(
            "Read `{AGENTS_SKILL_FILE}` before creating, editing, moving or deleting knowledge base files; use the `plumb` MCP tools."
        ),
    ]
}

/// The guide at [`AGENTS_SKILL_FILE`]: the existing guide with MCP access and the host-neutral
/// wording of the project directory (spec 005 research R12).
pub fn agents_skill(schema: &Schema, root: &str) -> PluginFile {
    PluginFile {
        path: AGENTS_SKILL_FILE.to_string(),
        content: generate_for(
            schema,
            &CorpusRoot {
                path: root.to_string(),
                base: RootBase::AgentsProjectDir,
            },
            Access::Mcp,
        ),
    }
}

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
    /// Set the value at the key path when the key is absent; a different existing value is an
    /// error (spec 005: Cursor's `.cursor/hooks.json` `version`, which must be 1).
    Require { keys: Vec<String>, value: Value },
    /// In the flat array at the key path (spec 005: Cursor's `hooks.<event>`), replace in place
    /// the first entry whose `command` starts with `plumb ` and contains `marker` (or append).
    UpsertEntry {
        keys: Vec<String>,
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

/// plumb's managed block in a file shared with the user (spec 005 research R13): the lines every
/// host shares (`head`) and each selected host's own lines.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlockEdit {
    /// Relative to the project directory.
    pub path: String,
    pub style: crate::managed_block::Style,
    pub head: Vec<String>,
    pub lines: Vec<String>,
}

impl BlockEdit {
    /// The block's content: the head, then the hosts' lines.
    pub fn block(&self) -> crate::managed_block::ManagedBlock {
        crate::managed_block::ManagedBlock {
            style: self.style,
            content: self.head.iter().chain(&self.lines).cloned().collect(),
        }
    }
}

/// data-model.md `PluginBundle` (spec 005: plus managed blocks).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PluginBundle {
    pub files: Vec<PluginFile>,
    pub edits: Vec<JsonEdit>,
    pub blocks: Vec<BlockEdit>,
}

/// The bundles of several hosts as one (spec 005 data-model.md "Generated files"), each path
/// planned once, in the order of first appearance: an owned file once (the first host's
/// content; hosts sharing a path generate the same file); a shared JSON file's operations in
/// host order; a managed block with the first host's head and every host's lines in host
/// order. One bundle is returned unchanged.
pub fn merge(bundles: Vec<PluginBundle>) -> PluginBundle {
    let mut out = PluginBundle::default();
    for b in bundles {
        for f in b.files {
            if !out.files.iter().any(|x| x.path == f.path) {
                out.files.push(f);
            }
        }
        for e in b.edits {
            match out.edits.iter_mut().find(|x| x.path == e.path) {
                Some(x) => x.ops.extend(e.ops),
                None => out.edits.push(e),
            }
        }
        for k in b.blocks {
            match out.blocks.iter_mut().find(|x| x.path == k.path) {
                Some(x) => x.lines.extend(k.lines),
                None => out.blocks.push(k),
            }
        }
    }
    out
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
    /// `file` (owned by plumb), `keys` (plumb's keys in a shared JSON file), `block` (plumb's
    /// managed block in a shared text file, spec 005), or `lock` / `snapshot` (spec 006:
    /// `plumb.lock` / `plumb.snapshot` refreshed by a first block write into a corpus file).
    pub kind: String,
    /// Writing: `written`, `unchanged` or `not-written` (a write before it failed). `--check`:
    /// `match`, `missing` or `differs`.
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

/// The MCP server entry. Inside the plugin (`.claude/plumb/.mcp.json`) the root is
/// `${CLAUDE_PROJECT_DIR}/<root>`, which Claude Code expands in plugin files. In the project
/// `.mcp.json` of `--layout project` Claude Code does not expand `${CLAUDE_PROJECT_DIR}` (found
/// by the agent eval with Claude Code 2.1.332), so the root is the relative `<root>`, resolved
/// by plumb against the project directory as for the other hosts' MCP entries.
fn mcp_server(root: &str, version: &str, in_plugin: bool) -> Value {
    let root = if in_plugin {
        root_arg(root, false)
    } else {
        root.to_string()
    };
    json!({
        "command": "plumb",
        "args": ["--expect-version", version, "--root", root, "mcp"]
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
                        &json!({"mcpServers": {"plumb": mcp_server(req.root, req.version, true)}}),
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
            PluginBundle {
                files,
                edits,
                blocks: Vec::new(),
            }
        }
        Layout::Project => PluginBundle {
            blocks: Vec::new(),
            files: vec![PluginFile {
                path: crate::guide::DEFAULT_PATH.to_string(),
                content: guide,
            }],
            edits: vec![
                JsonEdit {
                    path: PROJECT_MCP_FILE.to_string(),
                    ops: vec![JsonOp::Set {
                        keys: keys(&["mcpServers", "plumb"]),
                        value: mcp_server(req.root, req.version, false),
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

/// Whether `entry` (a flat hook entry) is plumb's: its `command` starts with `plumb ` and
/// contains `marker`.
fn is_plumb_entry(entry: &Value, marker: &str) -> bool {
    entry["command"]
        .as_str()
        .is_some_and(|c| c.starts_with("plumb ") && c.contains(marker))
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
            JsonOp::Require { keys, value } => {
                let (last, parents) = keys.split_last().expect("key paths are not empty");
                let o = object_at(doc, parents)?;
                match o.get(last) {
                    None => {
                        o.insert(last.clone(), value.clone());
                    }
                    Some(have) if have == value => {}
                    Some(have) => {
                        return Err(format!(
                            "at `{}` {have}, but plumb's entries are written for {value}",
                            keys.join(".")
                        ));
                    }
                }
            }
            JsonOp::UpsertNamed { keys, value, .. } | JsonOp::UpsertEntry { keys, value, .. } => {
                let (last, parents) = keys.split_last().expect("key paths are not empty");
                let o = object_at(doc, parents)?;
                let arr = o
                    .entry(last.clone())
                    .or_insert_with(|| Value::Array(Vec::new()))
                    .as_array_mut()
                    .ok_or_else(|| format!("`{}` is not a JSON array", keys.join(".")))?;
                let found = arr.iter_mut().find(|v| match op {
                    JsonOp::UpsertNamed { name, .. } => v["name"] == json!(name),
                    JsonOp::UpsertEntry { marker, .. } => is_plumb_entry(v, marker),
                    _ => false,
                });
                match found {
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

/// The new text of a shared JSON file: `existing` (`None`: absent) with `ops` applied. Only
/// plumb's keys are inserted or replaced in the text; every other byte is kept (FR-045c: the
/// user's formatting, key order, numbers and non-ASCII text). New entries follow the layout of
/// their neighbours (one line or several, the file's indentation unit and line break); an
/// absent file becomes 2-space pretty JSON with a final newline. Should the textual edit ever
/// disagree with the value-level edit (`apply_ops`), the file is pretty-printed instead (key
/// order kept, research R10). Errors: not valid JSON, not an object, or a key of an unexpected
/// type.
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
    let expected = Value::Object(doc);
    let textual = ops
        .iter()
        .try_fold(existing.unwrap_or("{}\n").to_string(), |t, op| {
            edit_text(&t, op)
        });
    match textual {
        Some(t) if serde_json::from_str::<Value>(&t).ok().as_ref() == Some(&expected) => Ok(t),
        _ => Ok(pretty(&expected)),
    }
}

/// One op applied to the text (`None`: the text edit is not possible).
fn edit_text(text: &str, op: &JsonOp) -> Option<String> {
    use crate::json_text::{Style, append, items, member, parse, remove, replace, source};
    let style = Style::of(text);
    let (keys, value, missing): (Vec<String>, &Value, Value) = match op {
        JsonOp::Set { keys, value }
        | JsonOp::Default { keys, value }
        | JsonOp::Require { keys, value } => (keys.clone(), value, value.clone()),
        JsonOp::UpsertNamed { keys, value, .. } | JsonOp::UpsertEntry { keys, value, .. } => {
            (keys.clone(), value, json!([value]))
        }
        JsonOp::UpsertHook { event, value, .. } => (
            vec!["hooks".to_string(), event.clone()],
            value,
            json!([value]),
        ),
    };
    let root = parse(text)?;
    let mut node = &root;
    let mut entry = (0, 0);
    for (i, k) in keys.iter().enumerate() {
        if !crate::json_text::is_object(node) {
            return None;
        }
        match member(node, k) {
            Some(m) => {
                entry = (m.lead(), m.key_start());
                node = m.value();
            }
            None => {
                let nested = keys[i + 1..]
                    .iter()
                    .rev()
                    .fold(missing, |v, k| json!({ k.clone(): v }));
                return Some(append(text, &style, node, Some(k), &nested).apply(text));
            }
        }
    }
    let parsed = |n| serde_json::from_str::<Value>(source(text, n)).ok();
    match op {
        JsonOp::Set { .. } => Some(replace(text, &style, entry, node, value).apply(text)),
        // An existing value is kept (`apply_ops` has refused a different one).
        JsonOp::Default { .. } | JsonOp::Require { .. } => Some(text.to_string()),
        JsonOp::UpsertNamed { .. } | JsonOp::UpsertEntry { .. } => {
            if !crate::json_text::is_array(node) {
                return None;
            }
            let found = items(node).iter().find(|it| {
                parsed(it.value()).is_some_and(|v| match op {
                    JsonOp::UpsertNamed { name, .. } => v["name"] == json!(name),
                    JsonOp::UpsertEntry { marker, .. } => is_plumb_entry(&v, marker),
                    _ => false,
                })
            });
            Some(
                match found {
                    Some(it) => replace(
                        text,
                        &style,
                        (it.lead(), it.value().start()),
                        it.value(),
                        value,
                    ),
                    None => append(text, &style, node, None, value),
                }
                .apply(text),
            )
        }
        JsonOp::UpsertHook { marker, .. } => {
            if !crate::json_text::is_array(node) {
                return None;
            }
            match items(node)
                .iter()
                .position(|it| parsed(it.value()).is_some_and(|g| is_plumb_group(&g, marker)))
            {
                // Drop one plumb group and look again on the new text.
                Some(i) => edit_text(&remove(node, i).apply(text), op),
                None => Some(append(text, &style, node, None, value).apply(text)),
            }
        }
    }
}

/// 006 FR-005 (research R1, R3): whether the corpus reads a Markdown block file (normalized
/// text) as `plumb plugin`'s line-based location does. `Err` explains the disagreement: marker
/// lines the corpus reads as content (in code, a blockquote or a list item), or damaged markers.
pub fn corpus_reads_block_as_located(normalized: &str) -> Result<(), String> {
    use crate::managed_block::{Style, locate_range};
    let lines = locate_range(normalized, Style::Markdown);
    let corpus = crate::parse::markdown::managed_block(normalized).map_err(|(d, _)| d);
    if lines == corpus {
        Ok(())
    } else {
        Err(match (lines, corpus) {
            (Ok(_), Err(d)) => format!("the corpus reads its plumb markers as damaged ({d})"),
            _ => "plumb's marker lines are inside a code block, blockquote, list item or HTML comment, so the corpus does not read them as plumb's block".into(),
        })
    }
}

/// 006 FR-007 (research R3): `plumb.lock` and `plumb.snapshot` after `plumb plugin`'s first
/// block writes into corpus files. `writes` are (corpus path, normalized text before, normalized
/// text after) of each file that had no block. For a file untouched against the lock (its `src`
/// equals the lock's), the lock's `src` becomes that of the written text and the snapshot
/// records of the file and its sections take the written text (fingerprints are unchanged by
/// construction: the block is not content, the added line breaks are whitespace); a touched or
/// unlocked file changes nothing (the `rename-id` rule, 001/FR-005a). `lock` and `snapshot` are
/// the committed texts, already checked to be readable; each result is `Some` only when its
/// bytes change. Without a lock nothing is refreshed.
pub fn refresh_after_first_writes(
    schema: &Schema,
    lock: Option<&str>,
    snapshot: Option<&str>,
    writes: &[(crate::model::RelPath, String, String)],
) -> (Option<String>, Option<String>) {
    use crate::model::Address;
    let Some(lock_text) = lock else {
        return (None, None);
    };
    let (mut parsed_lock, _) = crate::lockfile::read_lock(lock_text);
    let mut parsed_snapshot = snapshot.and_then(|t| crate::snapshot::read(t).ok());
    let (mut lock_changed, mut snapshot_changed) = (false, false);
    for (path, before, after) in writes {
        let old = crate::parse::parse_document(path, before, schema);
        let Some(id) = old.id.clone() else {
            continue;
        };
        let Some(node) = parsed_lock.nodes.get_mut(&Address::file(&id)) else {
            continue;
        };
        if node.path != *path || node.src.as_deref() != Some(old.src.as_str()) {
            continue; // touched: stays touched
        }
        let mut corpus = crate::Corpus::new(schema.clone());
        corpus.insert_file(path.clone(), after);
        let parsed = corpus.parse();
        let Some(new) = parsed.documents.first() else {
            continue;
        };
        if node.src.as_deref() != Some(new.src.as_str()) {
            node.src = Some(new.src.clone());
            lock_changed = true;
        }
        if let Some(s) = parsed_snapshot.as_mut() {
            let fps = crate::stale::current_fingerprints(&parsed);
            for (address, e) in s.entries.iter_mut() {
                if address.doc_id() == id.as_str()
                    && fps.get(address).copied() == Some(e.fp.as_str())
                    && let Some(t) = crate::snapshot::node_text(&corpus, &parsed, address)
                    && t != e.text
                {
                    e.text = t;
                    snapshot_changed = true;
                }
            }
        }
    }
    let lock_out = lock_changed
        .then(|| crate::lockfile::render_lock(&parsed_lock))
        .filter(|t| t != lock_text);
    let snapshot_out = match (snapshot, parsed_snapshot) {
        (Some(text), Some(s)) if snapshot_changed => {
            Some(crate::snapshot::render(&s)).filter(|t| t != text)
        }
        _ => None,
    };
    (lock_out, snapshot_out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(keys: &[&str], value: Value) -> JsonOp {
        JsonOp::Set {
            keys: super::keys(keys),
            value,
        }
    }

    /// FR-045c: only plumb's keys change; the user's formatting, key order, number spelling,
    /// non-ASCII text and missing final newline are kept byte for byte.
    #[test]
    fn edits_keep_every_other_byte() {
        let user = "{\n    \"théma\": \"Ölbaum — ✓\",  \"n\": 1.50, \"big\": 1e3,\n    \"enabledPlugins\": {\"other@m\": true}\n}";
        let out = edit_json(
            Some(user),
            &[
                set(&["enabledPlugins", "plumb@plumb-local"], json!(true)),
                set(
                    &["extraKnownMarketplaces", "plumb-local"],
                    json!({"source": {"source": "directory", "path": "."}}),
                ),
            ],
        )
        .unwrap();
        assert_eq!(
            out,
            "{\n    \"théma\": \"Ölbaum — ✓\",  \"n\": 1.50, \"big\": 1e3,\n    \"enabledPlugins\": {\"other@m\": true, \"plumb@plumb-local\": true},\n    \"extraKnownMarketplaces\": {\n        \"plumb-local\": {\n            \"source\": {\n                \"source\": \"directory\",\n                \"path\": \".\"\n            }\n        }\n    }\n}"
        );
    }

    /// An existing plumb value is replaced in place; a value that already matches leaves the
    /// text identical; `Default` never touches an existing key.
    #[test]
    fn replace_in_place_and_defaults() {
        let user = "{\r\n\t\"enabledPlugins\": { \"plumb@plumb-local\": false },\r\n\t\"name\": \"mine\"\r\n}\r\n";
        let ops = [
            set(&["enabledPlugins", "plumb@plumb-local"], json!(true)),
            JsonOp::Default {
                keys: super::keys(&["name"]),
                value: json!("plumb-local"),
            },
        ];
        let out = edit_json(Some(user), &ops).unwrap();
        assert_eq!(
            out,
            "{\r\n\t\"enabledPlugins\": { \"plumb@plumb-local\": true },\r\n\t\"name\": \"mine\"\r\n}\r\n"
        );
        assert_eq!(edit_json(Some(&out), &ops).unwrap(), out);
    }

    /// A new entry in an empty object or array follows the file's indentation (tabs here, CRLF
    /// line breaks); a named array element is replaced where it stands.
    #[test]
    fn empty_containers_and_named_elements() {
        let user = "{\r\n\t\"plugins\": [\r\n\t\t{\"name\": \"plumb\", \"source\": \"./old\"},\r\n\t\t{\"name\": \"other\"}\r\n\t],\r\n\t\"owner\": {}\r\n}\r\n";
        let out = edit_json(
            Some(user),
            &[
                JsonOp::UpsertNamed {
                    keys: super::keys(&["plugins"]),
                    name: "plumb".into(),
                    value: json!({"name": "plumb", "source": "./new"}),
                },
                set(&["owner", "name"], json!("plumb")),
            ],
        )
        .unwrap();
        assert_eq!(
            out,
            "{\r\n\t\"plugins\": [\r\n\t\t{\r\n\t\t\t\"name\": \"plumb\",\r\n\t\t\t\"source\": \"./new\"\r\n\t\t},\r\n\t\t{\"name\": \"other\"}\r\n\t],\r\n\t\"owner\": {\r\n\t\t\"name\": \"plumb\"\r\n\t}\r\n}\r\n"
        );
    }

    /// An absent file becomes 2-space pretty JSON with a final newline.
    #[test]
    fn absent_file_is_pretty() {
        let out = edit_json(
            None,
            &[set(&["mcpServers", "plumb"], json!({"command": "plumb"}))],
        )
        .unwrap();
        assert_eq!(
            out,
            "{\n  \"mcpServers\": {\n    \"plumb\": {\n      \"command\": \"plumb\"\n    }\n  }\n}\n"
        );
    }

    /// Spec 005 (Cursor's flat hook arrays): plumb's entry is replaced where it stands, the
    /// user's entries and bytes are kept; without one, it is appended.
    #[test]
    fn upsert_entry_replaces_plumb_entry_in_place() {
        let op = JsonOp::UpsertEntry {
            keys: super::keys(&["hooks", "stop"]),
            marker: "hook cursor ".into(),
            value: json!({"command": "plumb --root kb hook cursor stop", "timeout": 60}),
        };
        let user = "{\"version\": 1, \"hooks\": {\"stop\": [{\"command\": \"echo a\"}, {\"command\": \"plumb --root old hook cursor stop\"}, {\"command\": \"plumbing hook cursor stop\"}]}}\n";
        assert_eq!(
            edit_json(Some(user), std::slice::from_ref(&op)).unwrap(),
            "{\"version\": 1, \"hooks\": {\"stop\": [{\"command\": \"echo a\"}, {\"command\": \"plumb --root kb hook cursor stop\", \"timeout\": 60}, {\"command\": \"plumbing hook cursor stop\"}]}}\n"
        );
        let user = "{\"hooks\": {\"stop\": [{\"command\": \"echo a\"}]}}\n";
        assert_eq!(
            edit_json(Some(user), std::slice::from_ref(&op)).unwrap(),
            "{\"hooks\": {\"stop\": [{\"command\": \"echo a\"}, {\"command\": \"plumb --root kb hook cursor stop\", \"timeout\": 60}]}}\n"
        );
    }

    /// Spec 005 (Cursor's `version`): set when absent, kept when equal, refused otherwise.
    #[test]
    fn require_sets_keeps_or_refuses() {
        let op = JsonOp::Require {
            keys: super::keys(&["version"]),
            value: json!(1),
        };
        let ops = std::slice::from_ref(&op);
        assert_eq!(
            edit_json(Some("{\"hooks\": {}}\n"), ops).unwrap(),
            "{\"hooks\": {}, \"version\": 1}\n"
        );
        assert_eq!(edit_json(None, ops).unwrap(), "{\n  \"version\": 1\n}\n");
        let same = "{ \"version\":1 }";
        assert_eq!(edit_json(Some(same), ops).unwrap(), same);
        assert_eq!(
            edit_json(Some("{\"version\": 2}"), ops).unwrap_err(),
            "at `version` 2, but plumb's entries are written for 1"
        );
        assert_eq!(
            edit_json(Some("{\"version\": \"1\"}"), ops).unwrap_err(),
            "at `version` \"1\", but plumb's entries are written for 1"
        );
    }

    /// Spec 005: several hosts' bundles plan each path once; one bundle is unchanged.
    #[test]
    fn merge_plans_each_path_once() {
        use crate::managed_block::Style;
        let file = |p: &str, c: &str| PluginFile {
            path: p.into(),
            content: c.into(),
        };
        let block = |line: &str| BlockEdit {
            path: "AGENTS.md".into(),
            style: Style::Markdown,
            head: vec!["head".into()],
            lines: vec![line.into()],
        };
        let edit = |p: &str, k: &str| JsonEdit {
            path: p.into(),
            ops: vec![set(&[k], json!(1))],
        };
        let a = PluginBundle {
            files: vec![file("skill", "s"), file("a", "1")],
            edits: vec![edit("x.json", "a")],
            blocks: vec![block("line a")],
        };
        let b = PluginBundle {
            files: vec![file("skill", "s"), file("b", "2")],
            edits: vec![edit("x.json", "b"), edit("y.json", "c")],
            blocks: vec![block("line b")],
        };
        assert_eq!(merge(vec![a.clone()]), a);
        let m = merge(vec![a, b]);
        assert_eq!(
            m.files,
            vec![file("skill", "s"), file("a", "1"), file("b", "2")]
        );
        assert_eq!(
            m.edits,
            vec![
                JsonEdit {
                    path: "x.json".into(),
                    ops: vec![set(&["a"], json!(1)), set(&["b"], json!(1))]
                },
                edit("y.json", "c")
            ]
        );
        assert_eq!(m.blocks.len(), 1);
        assert_eq!(
            m.blocks[0].block().content,
            vec!["head".to_string(), "line a".into(), "line b".into()]
        );
    }
}
