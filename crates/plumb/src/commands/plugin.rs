//! `plumb plugin [--host <list>] [--layout plugin|project] [--project] [--out <dir>] [--check]`
//! (002 US6b, T091; FR-045–FR-047; contracts/plugin.md; spec 005 contracts/cli.md). Each
//! selected host module plans its files (the core generates them); this module locates the
//! project directory, refuses what must not be written, and reads, compares and writes
//! (`crate::settings`).
//!
//! Exit codes: 0 written, unchanged or (`--check`) matching; 1 refused or (`--check`) out of
//! date; 2 wrong combination of options; 3 schema errors; 5 a file that cannot be read,
//! parsed or written (nothing is written then).

use std::io::Write;
use std::path::{Path, PathBuf};

use plumb_core::guide::relative_path;
use plumb_core::output::{Envelope, OutputError};
use plumb_core::plugin::{
    DEFAULT_OUT, Layout, MARKETPLACE, PluginPath, PluginRefusal, PluginResult, merge,
};

use crate::cli::Cli;
use crate::context::lexical;
use crate::exit::Exit;
use crate::fs::{LoadError, load_schema};
use crate::{Env, emit, emit_errors, render, resolve_root};

pub struct Args<'a> {
    /// `--host` (empty: Claude Code only, exactly as before spec 005).
    pub hosts: &'a [crate::hook::hosts::HostSel],
    /// Whether `--layout` was given (it is a Claude Code option).
    pub layout_given: bool,
    pub layout: Layout,
    pub project: bool,
    pub out: Option<&'a str>,
    pub check: bool,
}

/// The project directory: `--project-dir` (relative to the working directory), else
/// `CLAUDE_PROJECT_DIR`, else the working directory.
fn project_dir(cli: &Cli, env: &Env<'_>) -> PathBuf {
    match (&cli.project_dir, &env.claude_project_dir) {
        (Some(p), _) => lexical(&env.cwd.join(p)),
        (None, Some(p)) => lexical(p),
        (None, None) => env.cwd.clone(),
    }
}

fn canonical(p: &Path) -> PathBuf {
    p.canonicalize().unwrap_or_else(|_| p.to_path_buf())
}

fn input_error(path: Option<&str>, message: String) -> OutputError {
    let mut e = OutputError::new("input", message);
    e.path = path.map(str::to_string);
    e
}

fn refusal(code: &str, message: String, fix: String) -> PluginRefusal {
    PluginRefusal {
        code: code.into(),
        message,
        fix,
    }
}

/// The first generated path that would be a corpus file (`plugin-in-corpus`): below the corpus
/// root, included and not excluded by the schema. Each path (relative to the canonical project
/// directory `cproject`) is resolved on disk as far as it exists (symbolic links, and the
/// on-disk spelling on a case-insensitive filesystem) before it is compared with the canonical
/// corpus root `croot`, so `KB/gen` or a link to the root cannot hide a path inside it.
/// Also returns the exclude patterns that keep every such path out of the corpus: sorted, each
/// once, as TOML strings separated by commas, ready to copy into `[corpus] exclude`.
fn in_corpus<'p>(
    schema: &plumb_core::schema::Schema,
    croot: &Path,
    cproject: &Path,
    paths: impl Iterator<Item = &'p str>,
) -> Option<(&'p str, String)> {
    let set = |patterns: &[String]| {
        let mut b = globset::GlobSetBuilder::new();
        for p in patterns {
            if let Ok(g) = globset::GlobBuilder::new(p).literal_separator(true).build() {
                b.add(g);
            }
        }
        b.build().ok()
    };
    let (include, exclude) = (set(&schema.corpus.include)?, set(&schema.corpus.exclude)?);
    let mut first = None;
    let mut patterns = std::collections::BTreeSet::new();
    for p in paths {
        let joined = cproject.join(p);
        let resolved = crate::commands::guide::resolve(&joined).unwrap_or(joined);
        let Some(rel) = resolved.strip_prefix(croot).ok().map(|r| {
            r.components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join("/")
        }) else {
            continue;
        };
        if include.is_match(&rel) && !exclude.is_match(&rel) {
            first.get_or_insert(p);
            patterns.insert(exclude_pattern(&rel));
        }
    }
    let patterns = patterns
        .iter()
        .map(|p| toml_string(p))
        .collect::<Vec<_>>()
        .join(", ");
    first.map(|p| (p, patterns))
}

/// The `[corpus] exclude` pattern the `plugin-in-corpus` refusal names for a generated path
/// (corpus-relative, `/`-separated): `**/.*/**` when the path lies in a hidden directory (it
/// excludes all of them, like the example schema), otherwise the path itself with glob
/// metacharacters escaped (e.g. `AGENTS.md` at the corpus root, which `**/.*/**` does not
/// exclude), so the pattern matches exactly that path.
fn exclude_pattern(rel: &str) -> String {
    let mut dirs = rel.split('/').rev().skip(1);
    if dirs.any(|d| d.starts_with('.')) {
        "**/.*/**".into()
    } else {
        // `globset::escape` brackets `? * [ ] { }`; a backslash escapes on Unix, so it is
        // bracketed too (a path component cannot contain one on Windows).
        globset::escape(rel).replace('\\', "[\\]")
    }
}

/// `s` as a TOML basic string: quote, backslash and control characters escaped.
fn toml_string(s: &str) -> String {
    let mut out = String::from('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if c.is_control() => out.push_str(&format!("\\u{:04X}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

pub fn run(
    cli: &Cli,
    env: &Env<'_>,
    args: Args<'_>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    use crate::hook::hosts::{FileRequest, default_host, resolve};
    let hosts = if args.hosts.is_empty() {
        vec![default_host()]
    } else {
        resolve(args.hosts)
    };
    if !hosts.iter().any(|h| h.claude_options)
        && (args.layout_given || args.project || args.out.is_some())
    {
        let _ = writeln!(
            err,
            "plumb plugin: --layout, --project and --out apply to --host {} only",
            default_host().id
        );
        return Exit::Usage.code();
    }
    if args.layout == Layout::Project && (args.project || args.out.is_some()) {
        let _ = writeln!(
            err,
            "plumb plugin: --project and --out apply to --layout plugin only (--layout project always writes the project files)"
        );
        return Exit::Usage.code();
    }
    let root = match resolve_root(cli, env) {
        Ok(r) => r,
        Err(e) => return emit_errors(cli, out, vec![*e]),
    };
    let schema = match load_schema(&root) {
        Ok(s) => s,
        Err(LoadError::Schema(errors)) => return emit_errors(cli, out, errors),
    };
    let project = project_dir(cli, env);
    let (croot, cproject) = (canonical(&root), canonical(&project));
    let mut result = PluginResult {
        layout: args.layout.as_str().into(),
        check: None,
        paths: Vec::new(),
        refused: None,
    };
    let mut errors = Vec::new();
    let out_dir = args
        .out
        .unwrap_or(DEFAULT_OUT)
        .trim_end_matches('/')
        .to_string();
    if !croot.starts_with(&cproject) {
        result.refused = Some(refusal(
            "root-outside-project",
            format!(
                "the corpus root `{}` is not inside the project directory `{}`",
                croot.display(),
                cproject.display()
            ),
            "run plumb plugin from the project directory (or pass --project-dir) with a corpus root at or below it".into(),
        ));
    } else if out_dir.is_empty()
        || Path::new(&out_dir).is_absolute()
        || out_dir
            .split('/')
            .any(|s| s == ".." || s == "." || s.is_empty())
    {
        result.refused = Some(refusal(
            "root-outside-project",
            format!("--out `{out_dir}` is not a directory below the project directory"),
            "pass --out a relative path inside the project directory, such as .claude/plumb".into(),
        ));
    }
    let root_rel = relative_path(&croot, &cproject);
    let version = crate::context::RUNNING_VERSION;
    let req = FileRequest {
        schema: &schema,
        root: &root_rel,
        version,
        layout: args.layout,
        out: &out_dir,
        project: args.project,
    };
    // Each path once, in host order (one host: its bundle unchanged).
    let b = merge(hosts.iter().map(|h| (h.files)(&req)).collect());
    if result.refused.is_none() {
        let paths = b
            .files
            .iter()
            .map(|f| f.path.as_str())
            .chain(b.edits.iter().map(|e| e.path.as_str()))
            .chain(b.blocks.iter().map(|k| k.path.as_str()));
        if let Some((p, pattern)) = in_corpus(&schema, &croot, &cproject, paths) {
            result.refused = Some(refusal(
                "plugin-in-corpus",
                format!("`{p}` would be a corpus file: the schema includes it"),
                format!(
                    "exclude the generated files in plumb.toml, for example with {pattern} in [corpus] exclude, or generate them outside the corpus root"
                ),
            ));
        }
    }
    // Everything is read and computed before anything is written.
    let mut planned: Vec<(PluginPath, Option<String>, String)> = Vec::new();
    if result.refused.is_none() {
        for f in &b.files {
            match crate::settings::read(&cproject, &f.path) {
                Ok(current) => planned.push((
                    PluginPath {
                        path: f.path.clone(),
                        kind: "file".into(),
                        state: String::new(),
                    },
                    current,
                    f.content.clone(),
                )),
                Err(m) => errors.push(input_error(Some(&f.path), m)),
            }
        }
        for e in &b.edits {
            match crate::settings::edit(&cproject, e) {
                Ok((current, new)) => {
                    if e.path == plumb_core::plugin::MARKETPLACE_FILE
                        && let Ok(v) = serde_json::from_str::<serde_json::Value>(&new)
                        && v["name"] != serde_json::json!(MARKETPLACE)
                    {
                        result.refused = Some(refusal(
                            "marketplace-name",
                            format!(
                                "`{}` names the marketplace `{}`; the generated settings enable plumb from `{MARKETPLACE}`",
                                e.path,
                                v["name"].as_str().unwrap_or_default()
                            ),
                            "use --layout project, or rename the marketplace to plumb-local".into(),
                        ));
                    }
                    planned.push((
                        PluginPath {
                            path: e.path.clone(),
                            kind: "keys".into(),
                            state: String::new(),
                        },
                        current,
                        new,
                    ))
                }
                Err(m) => errors.push(input_error(Some(&e.path), m)),
            }
        }
        for k in &b.blocks {
            match crate::settings::block_edit(&cproject, k) {
                Ok((current, new)) => planned.push((
                    PluginPath {
                        path: k.path.clone(),
                        kind: "block".into(),
                        state: String::new(),
                    },
                    current,
                    new,
                )),
                Err(e) => {
                    let mut error = input_error(Some(&k.path), e.message);
                    error.code = e.code.map(str::to_string);
                    errors.push(error);
                }
            }
        }
    }
    if result.refused.is_none() && errors.is_empty() {
        let mut mismatch = false;
        for (p, current, new) in &mut planned {
            let same = match p.kind.as_str() {
                "file" => current.as_deref() == Some(new.as_str()),
                "block" => b.blocks.iter().find(|k| k.path == p.path).is_some_and(|k| {
                    crate::settings::block_match(current.as_deref(), new, k.style)
                }),
                _ => crate::settings::keys_match(current.as_deref(), new),
            };
            p.state = match (args.check, same, current.is_some()) {
                (true, true, _) => "match",
                (true, false, false) => "missing",
                (true, false, true) => "differs",
                (false, true, _) => "unchanged",
                (false, false, _) => "written",
            }
            .into();
            mismatch |= args.check && !same;
        }
        if args.check {
            result.check = Some(if mismatch { "mismatch" } else { "match" }.into());
        } else {
            let mut failed = false;
            for (p, _, new) in &mut planned {
                if p.state != "written" {
                    continue;
                }
                if failed {
                    p.state = "not-written".into();
                } else if let Err(m) = crate::settings::write(&cproject, &p.path, new) {
                    errors.push(input_error(Some(&p.path), m));
                    p.state = "not-written".into();
                    failed = true;
                }
            }
        }
        result.paths = planned.into_iter().map(|(p, _, _)| p).collect();
    }
    let code = Exit::most_severe([
        Exit::when(!errors.is_empty(), Exit::Input),
        Exit::when(
            result.refused.is_some() || result.check.as_deref() == Some("mismatch"),
            Exit::Negative,
        ),
    ]);
    let complete = errors.is_empty();
    let mut sorted = errors.clone();
    sorted.sort();
    emit(
        cli,
        out,
        || Envelope::new("plugin", complete, &result, errors).to_json(),
        |out| {
            for line in render::plugin_lines(&result) {
                let _ = writeln!(out, "{line}");
            }
            for e in &sorted {
                let _ = writeln!(out, "{}", render::error_line(e));
            }
            let _ = writeln!(
                out,
                "{}",
                render::plugin_summary(&result, !sorted.is_empty())
            );
        },
    );
    code.code()
}

#[cfg(test)]
mod tests {
    use super::exclude_pattern;

    /// Paths with a backslash in a directory name: possible on Unix only (on Windows a
    /// backslash is a path separator, so no generated path contains one).
    #[cfg(unix)]
    const BACKSLASH_CASES: [(&str, &str); 2] = [
        ("g\\n/skills/plumb/SKILL.md", "g[\\]n/skills/plumb/SKILL.md"),
        (
            "g\\[n/skills/plumb/SKILL.md",
            "g[\\][[]n/skills/plumb/SKILL.md",
        ),
    ];
    #[cfg(not(unix))]
    const BACKSLASH_CASES: [(&str, &str); 0] = [];

    /// The refusal names a pattern that really excludes the generated path.
    #[test]
    fn exclude_pattern_excludes_the_generated_path() {
        for (rel, want) in [
            ("AGENTS.md", "AGENTS.md"),
            ("GEMINI.md", "GEMINI.md"),
            (".claude/plumb/skills/plumb/SKILL.md", "**/.*/**"),
            (".agents/skills/plumb/SKILL.md", "**/.*/**"),
            ("gen/skills/plumb/SKILL.md", "gen/skills/plumb/SKILL.md"),
            (".hidden.md", ".hidden.md"),
            (
                "g[e]n/skills/plumb/SKILL.md",
                "g[[]e[]]n/skills/plumb/SKILL.md",
            ),
            ("g{a,b}n/x*?.md", "g[{]a,b[}]n/x[*][?].md"),
        ]
        .into_iter()
        .chain(BACKSLASH_CASES)
        {
            assert_eq!(exclude_pattern(rel), want, "{rel}");
            // The pattern matches the path it was made for, as `[corpus] exclude` reads it.
            let glob = globset::GlobBuilder::new(&exclude_pattern(rel))
                .literal_separator(true)
                .build()
                .unwrap()
                .compile_matcher();
            assert!(glob.is_match(rel), "{rel}");
        }
    }

    /// The hint's patterns are valid TOML strings that read back as the pattern.
    #[test]
    fn toml_string_round_trips() {
        for s in ["AGENTS.md", "g\"n", "g\\n", "g[\\]n", "a\tb\nc\u{7f}"] {
            let doc = format!("x = {}", super::toml_string(s));
            let v: toml::Value = toml::from_str(&doc).unwrap();
            assert_eq!(v["x"].as_str(), Some(s), "{doc}");
        }
    }
}
