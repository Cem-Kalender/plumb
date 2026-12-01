//! `plumb init` (009 spec FR-002–FR-010; contracts/cli.md; research R1, R8a, R9): draft
//! `plumb.toml` for a directory that is not a corpus yet.
//!
//! The directory is `--root` joined to the working directory (lexically, no corpus resolution),
//! else the working directory. The walk does not follow symbolic links (they are reported and
//! excluded), never descends into dot folders or git-ignored folders, and reads only the
//! `.gitignore` files inside the root (global git configuration is not read; FR-051). Each
//! markdown file is checked for UTF-8 as a whole and its frontmatter is read; the core
//! ([`plumb_core::draft::build`]) does the rest.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use ignore::gitignore::{Gitignore, GitignoreBuilder};
use plumb_core::draft::{FileFacts, Ignored, InitRefusal, InitResult, Input, NEXT_STEPS};
use plumb_core::output::{Envelope, OutputError};
use rayon::prelude::*;

use crate::cli::{Cli, Format};
use crate::context::lexical;
use crate::exit::Exit;
use crate::fs::{SCHEMA_FILE, TreeEntry};
use crate::{Env, render};

/// The `.gitignore` matchers of the directories below the root, loaded on first use by path
/// (never through the listing, so the listing order cannot matter).
struct Ignorer<'a> {
    root: &'a Path,
    cache: Mutex<BTreeMap<PathBuf, Option<Gitignore>>>,
    errors: Mutex<Vec<OutputError>>,
}

impl Ignorer<'_> {
    fn matcher(&self, dir: &Path) -> Option<Gitignore> {
        let mut cache = self.cache.lock().unwrap_or_else(|p| p.into_inner());
        cache
            .entry(dir.to_path_buf())
            .or_insert_with(|| {
                let abs = self.root.join(dir);
                let file = abs.join(".gitignore");
                if !file.is_file() {
                    return None;
                }
                let mut b = GitignoreBuilder::new(&abs);
                if let Some(e) = b.add(&file)
                    && let Some(io) = io_kind(&e)
                {
                    let rel = slash(&dir.join(".gitignore"));
                    let mut err = OutputError::new("input", format!("cannot read file: {io}"));
                    err.path = Some(rel);
                    self.errors
                        .lock()
                        .unwrap_or_else(|p| p.into_inner())
                        .push(err);
                }
                b.build().ok()
            })
            .clone()
    }

    /// Whether git ignores the root-relative path `rel`: the `.gitignore` of the deepest
    /// directory with a matching rule decides (a nested file overrides its parents).
    fn ignored(&self, rel: &Path, is_dir: bool) -> bool {
        let abs = self.root.join(rel);
        for dir in rel.ancestors().skip(1) {
            if let Some(g) = self.matcher(dir) {
                let m = g.matched(&abs, is_dir);
                if m.is_ignore() {
                    return true;
                }
                if m.is_whitelist() {
                    return false;
                }
            }
        }
        false
    }
}

fn io_kind(e: &ignore::Error) -> Option<std::io::ErrorKind> {
    match e {
        ignore::Error::Io(io) => Some(io.kind()),
        ignore::Error::WithPath { err, .. }
        | ignore::Error::WithLineNumber { err, .. }
        | ignore::Error::WithDepth { err, .. } => io_kind(err),
        ignore::Error::Partial(errs) => errs.iter().find_map(io_kind),
        _ => None,
    }
}

/// `/`-joined path (lossy).
fn slash(p: &Path) -> String {
    p.components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("/")
}

fn is_dot(rel: &Path) -> bool {
    rel.components()
        .any(|c| c.as_os_str().to_string_lossy().starts_with('.'))
}

/// A path as the output names it: relative to the working directory, `/`-separated, without a
/// leading `./`.
fn shown(p: &Path) -> String {
    let s = slash(p);
    let s = s.strip_prefix("./").unwrap_or(&s).to_string();
    if s.is_empty() { ".".to_string() } else { s }
}

pub fn run(
    cli: &Cli,
    env: &Env<'_>,
    out_arg: Option<&str>,
    depth: usize,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let root = match &cli.root {
        Some(r) => lexical(&env.cwd.join(r)),
        None => env.cwd.clone(),
    };
    if !root.is_dir() {
        let given = cli.root.as_deref().unwrap_or(Path::new("."));
        let mut e = OutputError::new(
            "input",
            format!(
                "--root `{}` is not a directory; pass --root an existing directory (relative to the working directory, or absolute)",
                given.display()
            ),
        );
        e.path = Some(slash(given));
        e.cwd = Some(env.cwd.display().to_string());
        e.resolved = Some(root.display().to_string());
        return finish_error(cli, out, err, out_arg == Some("-"), vec![e]);
    }
    let stdout = out_arg == Some("-");
    // The target and its name in the output.
    let (target, target_shown) = match (out_arg, &cli.root) {
        (Some("-"), _) => (None, "-".to_string()),
        (Some(o), _) => (Some(env.cwd.join(o)), shown(Path::new(o))),
        (None, Some(r)) => (Some(root.join(SCHEMA_FILE)), shown(&r.join(SCHEMA_FILE))),
        (None, None) => (Some(root.join(SCHEMA_FILE)), SCHEMA_FILE.to_string()),
    };
    // FR-008: refuse when the target exists, or (without --root and --out) a parent has one.
    let refused = match &target {
        Some(t) if t.exists() || t.is_symlink() => Some(InitRefusal {
            kind: "init-exists".into(),
            path: target_shown.clone(),
            message: format!(
                "`{target_shown}` already exists; nothing written. Edit it, or delete it and run `plumb init` again."
            ),
        }),
        _ if out_arg.is_none() && cli.root.is_none() => env
            .cwd
            .ancestors()
            .skip(1)
            .find(|d| d.join(SCHEMA_FILE).is_file())
            .map(|d| {
                let p = plumb_core::guide::relative_path(&d.join(SCHEMA_FILE), &env.cwd);
                InitRefusal {
                    kind: "init-exists".into(),
                    path: p.clone(),
                    message: format!(
                        "`{p}` already exists in a parent of the working directory, so this directory belongs to that corpus; nothing written. To start a separate corpus here, run `plumb init --root .`."
                    ),
                }
            }),
        _ => None,
    };
    if let Some(r) = refused {
        let result = InitResult {
            path: target_shown,
            refused: Some(r),
            ..InitResult::default()
        };
        crate::emit(
            cli,
            out,
            || Envelope::new("init", true, &result, vec![]).to_json(),
            |out| {
                if let Some(r) = &result.refused {
                    let _ = writeln!(
                        out,
                        "plumb init: refused ({}): {}",
                        r.kind,
                        render::esc(&r.message)
                    );
                }
            },
        );
        return Exit::Negative.code();
    }

    // The walk (research R1): dot folders and git-ignored folders are pruned; the topmost
    // ignored folders are recorded.
    let ignorer = Ignorer {
        root: &root,
        cache: Mutex::new(BTreeMap::new()),
        errors: Mutex::new(Vec::new()),
    };
    let ignored_dirs: Mutex<Vec<Ignored>> = Mutex::new(Vec::new());
    let prune = |dir: &Path| {
        if is_dot(dir) {
            return true;
        }
        if ignorer.ignored(dir, true) {
            ignored_dirs
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .push(Ignored {
                    path: slash(dir),
                    dir: true,
                });
            return true;
        }
        false
    };
    let mut entries = env.lister.list_tree(&root, &prune);
    entries.sort_by(|a, b| key(a).cmp(key(b)));
    let mut errors: Vec<OutputError> = Vec::new();
    let input_error = |path: String, message: String| {
        let mut e = OutputError::new("input", message);
        e.path = Some(path);
        e
    };
    let mut ignored: Vec<Ignored> = ignored_dirs.into_inner().unwrap_or_else(|p| p.into_inner());
    let mut skipped: Vec<Ignored> = Vec::new();
    let mut candidates: Vec<(String, PathBuf)> = Vec::new();
    for entry in entries {
        match entry {
            TreeEntry::Error(path, message) => {
                if !path.as_os_str().is_empty() && (is_dot(&path) || ignorer.ignored(&path, true)) {
                    continue;
                }
                let p = if path.as_os_str().is_empty() {
                    ".".to_string()
                } else {
                    slash(&path)
                };
                errors.push(input_error(p, message));
            }
            TreeEntry::Link { path, dir } => {
                let name = path.to_string_lossy();
                if is_dot(&path) || !(dir || name.ends_with(".md")) {
                    continue;
                }
                let item = Ignored {
                    path: slash(&path),
                    dir,
                };
                if ignorer.ignored(&path, dir) {
                    ignored.push(item);
                } else {
                    skipped.push(item);
                }
            }
            TreeEntry::File(path) => {
                if is_dot(&path) || !path.to_string_lossy().ends_with(".md") {
                    continue;
                }
                let parts: Option<Vec<&str>> =
                    path.components().map(|c| c.as_os_str().to_str()).collect();
                let Some(parts) = parts else {
                    errors.push(input_error(slash(&path), "path is not valid UTF-8".into()));
                    continue;
                };
                if ignorer.ignored(&path, false) {
                    ignored.push(Ignored {
                        path: parts.join("/"),
                        dir: false,
                    });
                    continue;
                }
                candidates.push((parts.join("/"), path));
            }
        }
    }
    candidates.dedup();
    // Read in parallel; the indexed collect keeps the sorted order. A file that holds only
    // plumb's managed block is not a document (006 FR-006, the predicate `validate` uses): it
    // belongs to no group (`None`).
    let read: Vec<Result<Option<Result<FileFacts, ()>>, String>> = candidates
        .par_iter()
        .map(|(name, rel)| match std::fs::read(root.join(rel)) {
            Err(e) => Err(format!("cannot read file: {}", e.kind())),
            Ok(bytes) => match String::from_utf8(bytes) {
                Err(_) => Err("file content is not valid UTF-8".to_string()),
                Ok(text)
                    if plumb_core::parse::markdown::plumb_owned(&plumb_core::normalize(&text)) =>
                {
                    Ok(None)
                }
                Ok(text) => Ok(Some(plumb_core::draft::read_facts(name, &text))),
            },
        })
        .collect();
    let mut input = Input {
        depth,
        ignored,
        skipped,
        ..Input::default()
    };
    for ((name, _), r) in candidates.iter().zip(read) {
        match r {
            Err(message) => errors.push(input_error(name.clone(), message)),
            Ok(None) => {}
            Ok(Some(Ok(facts))) => input.files.push(facts),
            Ok(Some(Err(()))) => {
                input.files.push(FileFacts::unparsed(name));
                input.unparsed.push(name.clone());
            }
        }
    }
    errors.extend(
        ignorer
            .errors
            .into_inner()
            .unwrap_or_else(|p| p.into_inner()),
    );
    let (text, mut result) = plumb_core::draft::build(&input);
    result.path = target_shown;
    result.next = NEXT_STEPS.iter().map(|s| s.to_string()).collect();
    if stdout {
        result.text = Some(text.clone());
    } else if let Some(t) = &target
        && let Err(message) = crate::fs::write_atomic(t, &text)
    {
        let mut e = OutputError::new("input", message);
        e.path = Some(result.path.clone());
        errors.push(e);
        return finish_error(cli, out, err, false, errors);
    }
    errors.sort();
    let complete = errors.is_empty() && result.unparsed.is_empty();
    let code = Exit::most_severe([
        Exit::when(!errors.is_empty(), Exit::Input),
        Exit::when(!result.unparsed.is_empty(), Exit::Negative),
    ]);
    match cli.format {
        Format::Json => {
            let _ = write!(
                out,
                "{}",
                Envelope::new("init", complete, &result, errors).to_json()
            );
        }
        Format::Text if stdout => {
            let _ = write!(out, "{text}");
            for line in notes(&result) {
                let _ = writeln!(err, "{line}");
            }
            for e in &errors {
                let _ = writeln!(err, "{}", render::error_line(e));
            }
        }
        Format::Text => {
            let types = result.groups.len();
            let _ = writeln!(
                out,
                "wrote {}: {}, {} to decide",
                render::esc(&result.path),
                render::plural(types, "document type", "document types"),
                render::plural(result.drafts, "draft entry", "draft entries")
            );
            for g in &result.groups {
                let mut line = format!(
                    "  {}  {}  {}",
                    g.type_name,
                    render::esc(&g.dir),
                    render::plural(g.files, "file", "files")
                );
                if let Some(a) = &g.adopt {
                    line.push_str(&format!("  {a}"));
                }
                let _ = writeln!(out, "{line}");
            }
            for x in &result.excluded {
                let _ = writeln!(out, "  exclude {}", render::esc(x));
            }
            for line in notes(&result) {
                let _ = writeln!(out, "{line}");
            }
            for e in &errors {
                let _ = writeln!(out, "{}", render::error_line(e));
            }
            for n in &result.next {
                let _ = writeln!(out, "next: {n}");
            }
        }
    }
    code.code()
}

/// The `skipped` and `unparsed` lines (contracts/cli.md "Text output").
fn notes(r: &InitResult) -> Vec<String> {
    r.skipped
        .iter()
        .map(|p| format!("  skipped {} (symbolic link)", render::esc(p)))
        .chain(r.unparsed.iter().map(|p| {
            format!(
                "  unparsed {} (frontmatter cannot be parsed)",
                render::esc(p)
            )
        }))
        .collect()
}

fn key(e: &TreeEntry) -> &Path {
    match e {
        TreeEntry::File(p) | TreeEntry::Link { path: p, .. } | TreeEntry::Error(p, _) => p,
    }
}

/// Exit 5 before a draft exists (a missing `--root`, a failed write): nothing written.
fn finish_error(
    cli: &Cli,
    out: &mut dyn Write,
    err: &mut dyn Write,
    stdout: bool,
    mut errors: Vec<OutputError>,
) -> i32 {
    errors.sort();
    match cli.format {
        Format::Json => {
            let _ = write!(
                out,
                "{}",
                Envelope::new("init", false, serde_json::Value::Null, errors).to_json()
            );
        }
        Format::Text => {
            let w: &mut dyn Write = if stdout { err } else { out };
            for e in &errors {
                let _ = writeln!(w, "{}", render::error_line(e));
            }
        }
    }
    Exit::Input.code()
}
