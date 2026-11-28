//! The host registry (spec 005 FR-033, data-model.md "Host registry" and "Host module"): the one
//! ordered list of agent hosts. Everything host-dependent iterates [`HOSTS`]: the `--host`
//! values of `plumb plugin` (plus `all`), the `plumb hook <host> <event>` subcommands, the file
//! planning of `plumb plugin`, and the parity table. A host is added by writing its module and
//! listing it here; no other file names a host.

use std::fmt;
use std::path::Path;

use serde_json::Value;

use super::{HookInput, HookOutput};

pub mod claude;
pub mod codex;
pub mod copilot;
pub mod cursor;
pub mod gemini;

#[cfg(test)]
mod test_host;

/// A plumb hook event (research R8: not every host has both).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    PostEdit,
    Stop,
}

/// One event a host handles: the subcommand name and the command name in output envelopes.
#[derive(Debug)]
pub struct EventDef {
    pub event: Event,
    /// `plumb hook <host> <name>`.
    pub name: &'static str,
    /// The envelope's `command`, such as `hook claude stop`.
    pub command: &'static str,
}

/// Which envelope field holds the rendered payload with `--format json`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JsonField {
    /// `result.claude` (002, unchanged for Claude Code).
    Claude,
    /// `result.output` (the hosts added in 005; data-model.md "Unchanged").
    Output,
}

/// How well a capability reaches the agent or user on a host (contracts/parity.md "Levels").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Confirmed,
    Unverified,
    VerifiedE2e,
    Gap,
}

impl Level {
    pub fn as_str(self) -> &'static str {
        match self {
            Level::Confirmed => "confirmed",
            Level::Unverified => "unverified",
            Level::VerifiedE2e => "verified e2e",
            Level::Gap => "gap",
        }
    }
}

/// One capability on one host (data-model.md `ParityEntry`).
#[derive(Debug)]
pub struct ParityEntry {
    /// `C1` … `C7` (spec FR-001).
    pub capability: &'static str,
    pub route: &'static str,
    pub level: Level,
    /// Contract test names (`file::test` or test files).
    pub tests: &'static [&'static str],
    /// (source, date checked) from research.md.
    pub sources: &'static [(&'static str, &'static str)],
    /// What does not work, when not confirmed (a confirmed entry may name a caveat).
    pub gap: Option<&'static str>,
    /// The existing check that stands in (docs/ci.md).
    pub fallback: Option<&'static str>,
}

/// The capabilities in order (spec FR-001).
pub const CAPABILITIES: [&str; 7] = ["C1", "C2", "C3", "C4", "C5", "C6", "C7"];

/// A minimum host version per surface, with its source (research R17).
#[derive(Debug)]
pub struct MinVersion {
    pub surface: &'static str,
    /// A version, or "not stated".
    pub version: &'static str,
    pub source: &'static str,
}

/// What a host's file planning gets (the `plumb plugin` inputs).
pub struct FileRequest<'a> {
    pub schema: &'a plumb_core::schema::Schema,
    /// The corpus root relative to the project directory (`.` for the directory itself).
    pub root: &'a str,
    pub version: &'a str,
    /// Claude Code options (`--layout`, `--out`, `--project`).
    pub layout: plumb_core::plugin::Layout,
    pub out: &'a str,
    pub project: bool,
}

/// One host module (data-model.md "Host module").
pub struct Host {
    /// The `--host` name (`claude-code`, …).
    pub id: &'static str,
    /// The `plumb hook <name>` subcommand (`claude`, …).
    pub hook_name: &'static str,
    /// The subcommand's help line.
    pub about: &'static str,
    /// Display name in the parity table.
    pub display: &'static str,
    pub events: &'static [EventDef],
    /// stdin → [`HookInput`] or the input error to report.
    pub parse: fn(Event, &Result<String, String>) -> Result<HookInput, String>,
    /// [`HookOutput`] → the payload to print (`None`: print nothing).
    pub render: fn(Event, &HookOutput) -> Option<Value>,
    pub json_field: JsonField,
    /// Whether `--layout`, `--project` and `--out` apply to this host.
    pub claude_options: bool,
    /// The files `plumb plugin` plans for this host.
    pub files: fn(&FileRequest<'_>) -> plumb_core::plugin::PluginBundle,
    pub parity: &'static [ParityEntry],
    pub min_versions: &'static [MinVersion],
    /// Claude-format payload field identifying this host when it runs Claude Code's hooks
    /// (research R10).
    pub marker: Option<&'static str>,
    /// Whether this host's own plumb stop hook is configured below the project directory
    /// (research R10).
    pub own_stop_probe: Option<fn(&Path) -> bool>,
}

impl fmt::Debug for Host {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Host({})", self.id)
    }
}

impl Host {
    pub fn event(&self, name: &str) -> Option<&'static EventDef> {
        self.events.iter().find(|e| e.name == name)
    }
}

/// Every host, in HostId order (data-model.md `HostId`).
#[cfg(not(test))]
pub static HOSTS: &[&Host] = &[
    &claude::HOST,
    &codex::HOST,
    &gemini::HOST,
    &copilot::HOST,
    &cursor::HOST,
];

/// Every host, in HostId order, plus the dummy host of the FR-033 structural test.
#[cfg(test)]
pub static HOSTS: &[&Host] = &[
    &claude::HOST,
    &codex::HOST,
    &gemini::HOST,
    &copilot::HOST,
    &cursor::HOST,
    &test_host::HOST,
];

/// The double-run guard of the Claude adapter's stop (FR-013, research R10,
/// contracts/hosts/claude-code.md §2): the host whose marker the payload carries at the top
/// level and whose own plumb stop hook is configured below `project`. `None`: the Claude
/// adapter acts as in 002.
pub fn double_run_owner(input: &Result<String, String>, project: &Path) -> Option<&'static Host> {
    let payload = serde_json::from_str::<Value>(input.as_ref().ok()?).ok()?;
    let payload = payload.as_object()?;
    HOSTS
        .iter()
        .copied()
        .find(|h| match (h.marker, h.own_stop_probe) {
            (Some(marker), Some(probe)) => payload.contains_key(marker) && probe(project),
            _ => false,
        })
}

/// The `--host` value `all`.
pub const ALL: &str = "all";

/// The Claude Code host: `plumb plugin` without `--host`.
pub fn default_host() -> &'static Host {
    &claude::HOST
}

/// One `--host` value: a host or `all`.
#[derive(Clone, Copy, Debug)]
pub enum HostSel {
    All,
    One(&'static Host),
}

/// The `--host` value parser (clap): a host name or `all`; anything else names the valid ones.
pub fn parse_host(s: &str) -> Result<HostSel, String> {
    if s == ALL {
        return Ok(HostSel::All);
    }
    HOSTS
        .iter()
        .find(|h| h.id == s)
        .map(|h| HostSel::One(h))
        .ok_or_else(|| {
            let mut names: Vec<&str> = HOSTS.iter().map(|h| h.id).collect();
            names.push(ALL);
            format!("unknown host `{s}`; valid hosts: {}", names.join(", "))
        })
}

/// The selected hosts in HostId order, each once (`all`: every host).
pub fn resolve(sel: &[HostSel]) -> Vec<&'static Host> {
    HOSTS
        .iter()
        .copied()
        .filter(|h| {
            sel.iter().any(|s| match s {
                HostSel::All => true,
                HostSel::One(x) => std::ptr::eq(*x, *h),
            })
        })
        .collect()
}

/// The existing CI checks that stand in for a hook guarantee (contracts/parity.md, docs/ci.md):
/// the fallback text of every parity entry whose gap they cover, the same on every host.
pub const CI_CHECKS: &str =
    "plumb validate, plumb stale --baseline <target branch lock>, plumb lock --check";
/// The CI check that stands in for the message to the user (C3).
pub const CI_WAITING: &str = "plumb stale (exit 6 while items wait on the user)";

/// FR-025: the pointer-block lines generated from `host`'s parity entries and minimum versions:
/// one line with the minimum version of each surface, then one line per entry with a gap or
/// caveat, naming the host, the capability, the gap and the existing CI check that stands in
/// for it (or, where there is none, saying so).
pub fn gap_lines(host: &Host) -> Vec<String> {
    let versions: Vec<String> = host
        .min_versions
        .iter()
        .map(|m| match m.version {
            "not stated" => format!("{} not stated by the sources", m.surface),
            v => format!("{} {v}", m.surface),
        })
        .collect();
    let mut lines = Vec::new();
    if !versions.is_empty() {
        lines.push(format!(
            "{}: minimum version: {}.",
            host.display,
            versions.join("; ")
        ));
    }
    lines.extend(host.parity.iter().filter_map(|e| {
        e.gap.map(|g| match e.fallback {
            Some(f) => format!(
                "{} ({}): {g}; CI stand-in: {}.",
                host.display,
                e.capability,
                f.strip_prefix("CI: ").unwrap_or(f)
            ),
            None => format!("{} ({}): {g}; no CI stand-in.", host.display, e.capability),
        })
    }));
    lines
}

/// The parity summary table (contracts/parity.md "Summary"): one row per capability, one column
/// per host, the level of each entry.
pub fn parity_table(hosts: &[&Host]) -> String {
    let mut s = String::from("| Capability |");
    for h in hosts {
        s.push_str(&format!(" {} |", h.display));
    }
    s.push_str("\n|------------|");
    for _ in hosts {
        s.push_str("---|");
    }
    s.push('\n');
    for (i, c) in CAPABILITIES.iter().enumerate() {
        s.push_str(&format!("| {c} |"));
        for h in hosts {
            let level = h.parity.get(i).map_or("—", |e| e.level.as_str());
            s.push_str(&format!(" {level} |"));
        }
        s.push('\n');
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fs::WalkdirLister;

    fn run(args: &[&str], cwd: &Path, stdin: &str) -> (i32, String, String) {
        let env = crate::Env {
            cwd: cwd.to_path_buf(),
            lister: &WalkdirLister,
            threads: None,
            claude_project_dir: None,
        };
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let mut full = vec!["plumb"];
        full.extend_from_slice(args);
        let code = crate::run_io(full, &env, &mut stdin.as_bytes(), &mut out, &mut err);
        (
            code,
            String::from_utf8(out).unwrap(),
            String::from_utf8(err).unwrap(),
        )
    }

    fn fixture(name: &str) -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/fixtures")
            .join(name)
    }

    fn copy_dir(from: &Path, to: &Path) {
        std::fs::create_dir_all(to).unwrap();
        for entry in std::fs::read_dir(from).unwrap() {
            let p = entry.unwrap().path();
            let target = to.join(p.file_name().unwrap());
            if p.is_dir() {
                copy_dir(&p, &target);
            } else {
                std::fs::copy(&p, &target).unwrap();
            }
        }
    }

    /// A project with the invoicing corpus at `kb/`.
    fn project() -> tempfile::TempDir {
        let d = tempfile::tempdir().unwrap();
        copy_dir(&fixture("invoicing"), &d.path().join("kb"));
        d
    }

    /// FR-033: a host listed only in `HOSTS` gets the hook subcommand and its events.
    #[test]
    fn dispatch_runs_a_host_listed_only_in_the_registry() {
        let d = project();
        let (code, out, err) = run(
            &["--root", "kb", "hook", "test-host", "stop"],
            d.path(),
            "{}",
        );
        assert_eq!((code, err.as_str()), (0, ""));
        // Complete, nothing to say: the dummy host prints its silent payload.
        assert_eq!(out, "{\"test_host\":\"silent\"}\n");
        // An event the host does not list is a usage error.
        let (code, _, err) = run(
            &["--root", "kb", "hook", "test-host", "post-edit"],
            d.path(),
            "{}",
        );
        assert_eq!(code, 2, "{err}");
        // --format json puts the payload in `result.output`.
        let (_, out, _) = run(
            &[
                "--root",
                "kb",
                "--format",
                "json",
                "hook",
                "test-host",
                "stop",
            ],
            d.path(),
            "{}",
        );
        let v: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["command"], "hook test-host stop");
        assert_eq!(
            v["result"]["output"],
            serde_json::json!({"test_host": "silent"})
        );
        assert!(v["result"].get("claude").is_none(), "{v}");
    }

    /// FR-033: `plumb plugin` plans the files of a host listed only in `HOSTS`; `all` includes it.
    #[test]
    fn planning_generates_the_file_of_a_host_listed_only_in_the_registry() {
        let d = project();
        let (code, out, err) = run(
            &["--root", "kb", "plugin", "--host", "test-host"],
            d.path(),
            "",
        );
        assert_eq!(code, 0, "{out}{err}");
        assert_eq!(
            out,
            "written .test-host/plumb.txt\nplumb plugin: 1 path written, 0 unchanged (layout plugin)\n"
        );
        assert_eq!(
            std::fs::read_to_string(d.path().join(".test-host/plumb.txt")).unwrap(),
            "plumb kb 0.1.0\n"
        );
        let (code, out, _) = run(
            &["--root", "kb", "plugin", "--host", "all", "--check"],
            d.path(),
            "",
        );
        assert_eq!(code, 1, "the Claude Code files are missing: {out}");
        assert!(out.contains("match .test-host/plumb.txt\n"), "{out}");
        // Claude Code options without claude-code selected: usage error, nothing written.
        for extra in [
            &["--layout", "project"][..],
            &["--project"],
            &["--out", "x"],
        ] {
            let mut args = vec!["--root", "kb", "plugin", "--host", "test-host"];
            args.extend_from_slice(extra);
            let (code, out, err) = run(&args, d.path(), "");
            assert_eq!(code, 2, "{extra:?}: {out}{err}");
            assert_eq!(
                err,
                "plumb plugin: --layout, --project and --out apply to --host claude-code only\n"
            );
        }
    }

    /// FR-033: the parity table lists every registered host, the dummy one included.
    #[test]
    fn parity_renderer_lists_a_host_listed_only_in_the_registry() {
        let t = parity_table(HOSTS);
        let mut lines = t.lines();
        assert_eq!(
            lines.next(),
            Some(
                "| Capability | Claude Code | Codex CLI | Gemini CLI | GitHub Copilot | Cursor | Test host |"
            )
        );
        assert_eq!(lines.next(), Some("|------------|---|---|---|---|---|---|"));
        assert_eq!(
            lines.next(),
            Some("| C1 | confirmed | unverified | confirmed | gap | gap | gap |")
        );
        assert_eq!(
            lines.next(),
            Some("| C2 | confirmed | confirmed | confirmed | confirmed | confirmed | confirmed |")
        );
        assert_eq!(t.lines().count(), 9);
    }

    /// The host-name literals (quoted) found in source files outside `allowed`.
    fn host_literals(files: &[(std::path::PathBuf, String)], allowed: &Path) -> Vec<String> {
        let mut found = Vec::new();
        for (f, text) in files {
            if f.starts_with(allowed) {
                continue;
            }
            for name in ["\"codex\"", "\"gemini\"", "\"copilot\"", "\"cursor\""] {
                if text.contains(name) {
                    found.push(format!("{} contains {name}", f.display()));
                }
            }
        }
        found
    }

    /// FR-033: no source file outside `hook/hosts/` names a host (the registry and the host
    /// modules); scans both crates' sources.
    #[test]
    fn host_names_occur_only_in_the_host_modules() {
        fn walk(dir: &Path, out: &mut Vec<(std::path::PathBuf, String)>) {
            for e in std::fs::read_dir(dir).unwrap() {
                let p = e.unwrap().path();
                if p.is_dir() {
                    walk(&p, out);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    let text = std::fs::read_to_string(&p).unwrap();
                    out.push((p, text));
                }
            }
        }
        let base = Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut files = Vec::new();
        walk(&base.join("src"), &mut files);
        walk(&base.join("../plumb-core/src"), &mut files);
        files.sort();
        assert!(
            files.len() > 20,
            "the scan sees the sources: {}",
            files.len()
        );
        assert!(
            files.iter().any(|(f, _)| f.ends_with("cli.rs")),
            "the scan covers cli.rs"
        );
        let found = host_literals(&files, &base.join("src/hook/hosts"));
        assert!(found.is_empty(), "{found:#?}");
    }

    /// The scan can fail: a host literal outside `hook/hosts/` is reported, one inside is not.
    #[test]
    fn the_literal_scan_detects_a_host_name() {
        let files = vec![
            ("/x/src/cli.rs".into(), "let h = \"cursor\";".to_string()),
            ("/x/src/hook/hosts/codex.rs".into(), "\"codex\"".to_string()),
        ];
        assert_eq!(
            host_literals(&files, Path::new("/x/src/hook/hosts")),
            ["/x/src/cli.rs contains \"cursor\""]
        );
    }

    /// FR-025: the generated lines name the host, capability, gap and CI stand-in (or its
    /// absence) of every entry with a gap, and the minimum versions.
    #[test]
    fn gap_lines_name_gap_and_stand_in() {
        assert_eq!(
            gap_lines(&test_host::HOST),
            [
                "Test host: minimum version: Test host not stated by the sources.",
                "Test host (C1): no post-edit hook; CI stand-in: CI.",
            ]
        );
        static PARITY: [ParityEntry; 2] = [
            ParityEntry {
                capability: "C2",
                route: "r",
                level: Level::Confirmed,
                tests: &[],
                sources: &[],
                gap: Some("a cap"),
                fallback: None,
            },
            ParityEntry {
                capability: "C3",
                route: "r",
                level: Level::Gap,
                tests: &[],
                sources: &[],
                gap: Some("no route"),
                fallback: Some("CI: plumb stale"),
            },
        ];
        static VERSIONS: [MinVersion; 2] = [
            MinVersion {
                surface: "A CLI",
                version: "1.2",
                source: "s",
            },
            MinVersion {
                surface: "An IDE",
                version: "not stated",
                source: "s",
            },
        ];
        let h = Host {
            parity: &PARITY,
            min_versions: &VERSIONS,
            ..test_host::HOST
        };
        assert_eq!(
            gap_lines(&h),
            [
                "Test host: minimum version: A CLI 1.2; An IDE not stated by the sources.",
                "Test host (C2): a cap; no CI stand-in.",
                "Test host (C3): no route; CI stand-in: plumb stale.",
            ]
        );
    }

    #[test]
    fn host_values_and_unknown_names() {
        assert!(matches!(parse_host("all"), Ok(HostSel::All)));
        assert_eq!(
            parse_host("vim").unwrap_err(),
            "unknown host `vim`; valid hosts: claude-code, codex, gemini, copilot, cursor, test-host, all"
        );
        let both = resolve(&[
            HostSel::One(&test_host::HOST),
            HostSel::One(&claude::HOST),
            HostSel::One(&test_host::HOST),
        ]);
        assert_eq!(
            both.iter().map(|h| h.id).collect::<Vec<_>>(),
            ["claude-code", "test-host"]
        );
    }
}
