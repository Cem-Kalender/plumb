//! `plumb view [--out <path>] [--no-text]` (004 US1; contracts/cli.md): build the view of the
//! corpus, assemble the page and write it with the shared atomic writer, after the refusal
//! checks. Reads `plumb.toml` and the corpus files only (never plumb's state files), never
//! calls git, the network or a browser.

use std::io::Write;
use std::path::Path;

use plumb_core::guide::relative_path;
use plumb_core::output::{Envelope, OutputError};
use plumb_core::view::{ViewInput, build};

use crate::cli::Cli;
use crate::exit::Exit;
use crate::fs::{LoadError, is_corpus_path, load_corpus_files};
use crate::{Env, emit, emit_errors, located_input_errors, render, resolve_root, view_page};

/// The default view file, relative to the working directory (FR-001).
pub const DEFAULT_OUT: &str = "plumb-view.html";

/// plumb's own files at the corpus root, never a view target (FR-003).
const PLUMB_FILES: [&str; 5] = [
    crate::fs::SCHEMA_FILE,
    crate::fs::LOCK_FILE,
    crate::fs::ACKS_FILE,
    crate::fs::SNAPSHOT_FILE,
    crate::fs::ESCALATIONS_FILE,
];

/// A refused or failed write: the `errors` entry's `code` (contracts/cli.md) and message.
struct Refusal {
    code: &'static str,
    message: String,
}

/// The refusal checks of contracts/cli.md "Writing", in order. `shown` is the target as
/// reported (relative to the corpus root); `rel` is the resolved target relative to the
/// canonical root when it lies inside it.
fn refusal(
    target: &Path,
    shown: &str,
    rel: Option<&str>,
    schema: &plumb_core::schema::Schema,
) -> Option<Refusal> {
    match std::fs::symlink_metadata(target) {
        Ok(m) if m.file_type().is_symlink() => {
            return Some(Refusal {
                code: "symlink",
                message: format!(
                    "`{shown}` is a symbolic link; plumb does not write through links"
                ),
            });
        }
        Ok(m) if !m.is_file() => {
            return Some(Refusal {
                code: "not-a-file",
                message: format!("`{shown}` exists and is not a regular file"),
            });
        }
        _ => {}
    }
    let parent = target.parent().unwrap_or(Path::new("."));
    let parent = if parent.as_os_str().is_empty() {
        Path::new(".")
    } else {
        parent
    };
    if !parent.is_dir() {
        return Some(Refusal {
            code: "missing-parent",
            message: format!("the directory of `{shown}` does not exist; plumb does not create it"),
        });
    }
    if let Some(rel) = rel {
        // ASCII case is ignored: on a case-insensitive filesystem `PLUMB.SNAPSHOT` written now
        // would be read later as `plumb.snapshot`.
        if PLUMB_FILES.iter().any(|f| f.eq_ignore_ascii_case(rel)) {
            return Some(Refusal {
                code: "plumb-file",
                message: format!("`{shown}` is plumb's own file; choose another --out"),
            });
        }
        if is_corpus_path(schema, rel) {
            return Some(Refusal {
                code: "plumb-file",
                message: format!("`{shown}` is a corpus file; choose another --out"),
            });
        }
    }
    None
}

/// Whether the existing `target` is the same file as one of plumb's files at the root or a
/// loaded corpus file, by file identity (device and inode) on unix: this also catches a hard
/// link and any spelling a case-insensitive filesystem accepts. Elsewhere the canonical path
/// comparison in [`refusal`] decides.
#[cfg(unix)]
fn same_file_as_protected(target: &Path, root: &Path, corpus: &plumb_core::Corpus) -> bool {
    use std::os::unix::fs::MetadataExt;
    let Ok(t) = std::fs::metadata(target) else {
        return false;
    };
    let id = (t.dev(), t.ino());
    PLUMB_FILES
        .iter()
        .map(|f| root.join(f))
        .chain(corpus.files().keys().map(|p| root.join(p.as_str())))
        .any(|p| std::fs::metadata(p).is_ok_and(|m| (m.dev(), m.ino()) == id))
}

#[cfg(not(unix))]
fn same_file_as_protected(_: &Path, _: &Path, _: &plumb_core::Corpus) -> bool {
    false
}

/// Exit 0 when written and there are no findings and no input errors; 1 when written with
/// validation findings (as `plumb graph`); 3 on schema errors (nothing written); 5 when an
/// input could not be read (the file is still written) or the write was refused or failed.
pub fn run(
    cli: &Cli,
    env: &Env<'_>,
    out_arg: Option<&Path>,
    no_text: bool,
    out: &mut dyn Write,
) -> i32 {
    let root = match resolve_root(cli, env) {
        Ok(r) => r,
        Err(e) => return emit_errors(cli, out, vec![*e]),
    };
    let corpus = match load_corpus_files(&root, env.lister) {
        Ok(c) => c,
        Err(LoadError::Schema(errors)) => return emit_errors(cli, out, errors),
    };
    let view = build(&corpus, &ViewInput { text: !no_text });
    let page = view_page::page(&view.data);

    let target = env.cwd.join(out_arg.unwrap_or(Path::new(DEFAULT_OUT)));
    let canonical_root = root.canonicalize().unwrap_or_else(|_| root.clone());
    // The target with its parent's links resolved (the target itself may be a link, which is
    // refused, so it is not followed).
    // An existing regular file is resolved with its own on-disk name (`canonicalize`), so a
    // case variant of plumb's files or of a corpus file on a case-insensitive filesystem
    // (`PLUMB.TOML`, `invoice.MD`) is recognised as that file. A missing target: its parent's
    // links resolved, the name as typed. (A link target is refused, so it is not followed.)
    let existing = std::fs::symlink_metadata(&target).is_ok_and(|m| m.is_file());
    let resolved = if existing {
        target.canonicalize().ok()
    } else {
        None
    }
    .or_else(|| match (target.parent(), target.file_name()) {
        (Some(parent), Some(name)) => crate::commands::guide::resolve(parent).map(|p| p.join(name)),
        _ => None,
    });
    let shown = match &resolved {
        Some(r) => relative_path(r, &canonical_root),
        None => target.to_string_lossy().into_owned(),
    };
    let inside = resolved
        .as_ref()
        .and_then(|r| r.strip_prefix(&canonical_root).ok())
        .map(|r| {
            r.components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join("/")
        });

    let mut report = view.report;
    report.path = shown.clone();
    let failure = refusal(&target, &shown, inside.as_deref(), &corpus.schema)
        .or_else(|| {
            (existing && same_file_as_protected(&target, &root, &corpus)).then(|| Refusal {
                code: "plumb-file",
                message: format!(
                    "`{shown}` is plumb's own file or a corpus file; choose another --out"
                ),
            })
        })
        .or_else(|| {
            crate::fs::write_atomic(&target, &page)
                .err()
                .map(|message| Refusal {
                    code: "write",
                    message,
                })
        });
    if failure.is_none() {
        report.written = true;
        report.bytes = page.len() as u64;
    }

    let mut errors = located_input_errors(cli, env, &view.errors, None);
    let write_error = failure.map(|f| OutputError {
        kind: "input".into(),
        path: Some(shown.clone()),
        line: None,
        key: None,
        code: Some(f.code.to_string()),
        message: f.message,
        cwd: None,
        resolved: None,
    });
    let code = Exit::most_severe([
        Exit::when(
            !corpus.input_errors.is_empty() || !errors.is_empty() || write_error.is_some(),
            Exit::Input,
        ),
        Exit::when(!report.findings.is_empty(), Exit::Negative),
    ]);
    let complete = view.complete && write_error.is_none();
    errors.sort();
    let text_errors = errors.clone();
    if let Some(e) = &write_error {
        errors.push(e.clone());
    }
    emit(
        cli,
        out,
        || Envelope::new("view", complete, &report, errors).to_json(),
        |out| {
            for line in render::view_lines(&report, write_error.as_ref(), &text_errors) {
                let _ = writeln!(out, "{line}");
            }
        },
    );
    code.code()
}
