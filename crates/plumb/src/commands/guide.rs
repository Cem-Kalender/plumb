//! `plumb guide [--out <path>] [--check]` (US8, T108; contracts/cli.md, FR-037/FR-038).
//!
//! Reads `plumb.toml` only, never the corpus. Writes exactly one file (and its missing parent
//! directories): `--out` relative to the working directory, or `.claude/skills/plumb/SKILL.md`
//! below the corpus root. The default path is not named by the user, so no part of it below
//! the root may be a symbolic link; an explicit `--out` is written where it points. `--check`
//! writes nothing.

use std::io::Write;
use std::path::{Component, Path, PathBuf};

use plumb_core::guide::{
    CheckStatus, CorpusRoot, DEFAULT_PATH, GuideResult, check, generate, relative_path, shell_word,
};
use plumb_core::output::{Envelope, OutputError};

use crate::cli::{Cli, Format};
use crate::exit::Exit;
use crate::fs::{LoadError, load_schema, read_optional};
use crate::{Env, emit_errors, render, resolve_root};

/// `path` with symbolic links resolved as far as it exists; the missing rest appended
/// lexically. `None` if no ancestor can be resolved. (Also used by `plumb view`.)
pub(crate) fn resolve(path: &Path) -> Option<PathBuf> {
    let components: Vec<Component> = path.components().collect();
    for k in (1..=components.len()).rev() {
        let prefix: PathBuf = components[..k].iter().collect();
        if let Ok(mut resolved) = prefix.canonicalize() {
            for c in &components[k..] {
                match c {
                    Component::ParentDir => {
                        resolved.pop();
                    }
                    Component::CurDir => {}
                    other => resolved.push(other.as_os_str()),
                }
            }
            return Some(resolved);
        }
    }
    None
}

fn input_error(path: &str, message: String) -> OutputError {
    OutputError {
        kind: "input".into(),
        path: Some(path.to_string()),
        line: None,
        key: None,
        code: None,
        message,
        cwd: None,
        resolved: None,
    }
}

/// Write `text` to `target`, creating missing parent directories. Never opens anything that
/// is not a regular file (a FIFO would block). The default path goes through the shared atomic
/// writer (temporary file, then rename; a symbolic link target is refused); a path the user
/// named with `--out` is written where it points.
fn write_guide(target: &Path, text: &str, named_by_user: bool) -> Result<(), String> {
    if let Ok(m) = std::fs::metadata(target)
        && !m.is_file()
    {
        return Err("not a regular file".to_string());
    }
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("cannot write: {}", e.kind()))?;
    }
    if named_by_user {
        std::fs::write(target, text).map_err(|e| format!("cannot write: {}", e.kind()))
    } else {
        crate::fs::write_atomic(target, text)
    }
}

/// 012 FR-042: the `generated.file` refusal when the guide's target `resolved` (symbolic links
/// resolved) is a corpus file matching `[corpus] generated`; `path` is it relative to the corpus
/// root.
fn generate_target_refusal(
    schema: &plumb_core::schema::Schema,
    resolved: Option<&Path>,
    canonical_root: &Path,
    path: &str,
    named_by_user: bool,
) -> Option<plumb_core::edit::Refusal> {
    resolved?.strip_prefix(canonical_root).ok()?;
    plumb_core::guide::generated_target(schema, path, named_by_user)
}

/// The command that regenerates the guide, as typed (for the out-of-date message).
fn regenerate_command(cli: &Cli, out_arg: Option<&Path>) -> String {
    let word = |p: &Path| shell_word(&p.to_string_lossy());
    let mut cmd = "plumb".to_string();
    if let Some(root) = &cli.root {
        cmd.push_str(&format!(" --root {}", word(root)));
    }
    cmd.push_str(" guide");
    if let Some(out) = out_arg {
        cmd.push_str(&format!(" --out {}", word(out)));
    }
    cmd
}

/// Exit 0 when written or up to date, 1 when `--check` finds the guide out of date, 3 on schema
/// errors, 5 when the guide cannot be read or written.
pub fn run(
    cli: &Cli,
    env: &Env<'_>,
    out_arg: Option<&Path>,
    check_only: bool,
    out: &mut dyn Write,
) -> i32 {
    let root = match resolve_root(cli, env) {
        Ok(r) => r,
        Err(e) => return emit_errors(cli, out, vec![*e]),
    };
    let schema = match load_schema(&root) {
        Ok(s) => s,
        Err(LoadError::Schema(errors)) => return emit_errors(cli, out, errors),
    };
    let target = match out_arg {
        Some(p) => env.cwd.join(p),
        None => root.join(DEFAULT_PATH),
    };
    let canonical_root = root.canonicalize().unwrap_or_else(|_| root.clone());
    let resolved = resolve(&target);
    let path = match &resolved {
        Some(r) => relative_path(r, &canonical_root),
        None => out_arg.map_or_else(
            || DEFAULT_PATH.to_string(),
            |p| p.to_string_lossy().into_owned(),
        ),
    };
    // The default path is not named by the user: no part of it below the root may be a
    // symbolic link (an in-root link could redirect the write onto plumb.toml; one at `.claude`
    // could lead out of the corpus).
    let link_in_default = if out_arg.is_none() {
        crate::fs::check_no_symlinks(&root, DEFAULT_PATH).err()
    } else {
        None
    };
    // The corpus root as the guide names it (FR-031), seen from where the guide is written.
    let corpus_root = match (out_arg, &resolved) {
        (Some(_), Some(r)) => CorpusRoot::locate(r, &canonical_root),
        _ => CorpusRoot::default_location(),
    };
    let mut errors = Vec::new();
    let mut status = None;
    // 012 FR-042: never write the guide into a generated corpus file (`--check` writes nothing
    // and is unchanged). The schema's globs only; no corpus read.
    let refused = (!check_only && link_in_default.is_none())
        .then(|| {
            generate_target_refusal(
                &schema,
                resolved.as_deref(),
                &canonical_root,
                &path,
                out_arg.is_some(),
            )
        })
        .flatten();
    if refused.is_some() {
        // Nothing is written.
    } else if let Some(why) = link_in_default {
        errors.push(input_error(
            DEFAULT_PATH,
            format!("the default guide path is not written: {why}; pass --out to choose the file"),
        ));
    } else if check_only {
        match read_optional(&target) {
            Ok(existing) => status = Some(check(&schema, &corpus_root, existing.as_deref())),
            Err(message) => errors.push(input_error(&path, message)),
        }
    } else if let Err(message) =
        write_guide(&target, &generate(&schema, &corpus_root), out_arg.is_some())
    {
        errors.push(input_error(&path, message));
    }

    let code = Exit::most_severe([
        Exit::when(!errors.is_empty(), Exit::Input),
        Exit::when(
            status == Some(CheckStatus::Mismatch) || refused.is_some(),
            Exit::Negative,
        ),
    ]);
    match cli.format {
        Format::Json => {
            let result = GuideResult {
                path: path.clone(),
                check: status,
                refused,
            };
            let complete = errors.is_empty();
            let _ = write!(
                out,
                "{}",
                Envelope::new("guide", complete, result, errors).to_json()
            );
        }
        Format::Text => {
            if let Some(r) = &refused {
                let _ = writeln!(out, "plumb guide: refused: {}", render::refusal_line(r));
            } else if errors.is_empty() {
                let line = match status {
                    None => format!("wrote {path}"),
                    Some(CheckStatus::Match) => format!("{path} is up to date"),
                    Some(CheckStatus::Mismatch) => format!(
                        "{path} is out of date: run `{}` to regenerate it",
                        regenerate_command(cli, out_arg)
                    ),
                };
                let _ = writeln!(out, "{line}");
            }
            errors.sort();
            for e in &errors {
                let _ = writeln!(out, "{}", render::error_line(e));
            }
        }
    }
    code.code()
}
