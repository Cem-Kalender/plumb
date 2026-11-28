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

mod fold_table;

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
        // Case and compatibility forms are ignored: on a case-insensitive filesystem
        // `PLUMB.SNAPSHOT` (or `plumb.loc\u{212A}`, with a Kelvin sign) written now would be read
        // later as plumb's file.
        if is_plumb_file_name(rel) {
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

/// `name` after Unicode compatibility normalization and case folding (NFKC, then case
/// folding), when that text could be one of plumb's file names: `None` when a character
/// folds to anything outside the ASCII range ([`fold_table`]). ASCII is lowercased.
fn fold_name(name: &str) -> Option<String> {
    let mut out = String::with_capacity(name.len());
    for c in name.chars() {
        if c.is_ascii() {
            out.push(c.to_ascii_lowercase());
        } else {
            let i = fold_table::FOLD.binary_search_by_key(&c, |e| e.0).ok()?;
            out.push_str(fold_table::FOLD[i].1);
        }
    }
    Some(out)
}

/// Whether `rel` (a path relative to the root, `/`-separated) names one of plumb's files once
/// case and compatibility forms are folded ([`fold_name`]).
fn is_plumb_file_name(rel: &str) -> bool {
    fold_name(rel).is_some_and(|f| PLUMB_FILES.contains(&f.as_str()))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plumb_names_fold_with_case_and_compatibility_forms() {
        for name in [
            "plumb.toml",
            "PLUMB.TOML",
            "Plumb.Lock",
            "plumb.loc\u{212A}",    // Kelvin sign
            "plumb.\u{17F}napshot", // long s
            "plumb.e\u{17F}calations",
            "\u{FF30}\u{FF4C}\u{FF55}\u{FF4D}\u{FF42}.toml", // fullwidth "Plumb"
            "plumb\u{2024}acks",                             // one dot leader
            "plumb\u{FF0E}acks",                             // fullwidth full stop
            "\u{1D429}lumb.toml",                            // mathematical bold small p
            "plumb.\u{1D57}oml",                             // modifier letter small t
        ] {
            assert!(is_plumb_file_name(name), "{name:?}");
        }
        for name in [
            "plumb.to\u{33A1}", // "m²" folds to "m2", not "ml"
            "plumb.tom\u{142}", // l with stroke has no ASCII folding
            "plumb.toml.html",
            "sub/plumb.toml",
            "plumb.to\u{301}ml",  // a combining accent stays
            "plumb.lock\u{200B}", // a zero-width space stays
            "view.html",
        ] {
            assert!(!is_plumb_file_name(name), "{name:?}");
        }
    }

    #[test]
    fn fold_table_is_sorted_and_covers_plumb_names() {
        assert!(fold_table::FOLD.windows(2).all(|w| w[0].0 < w[1].0));
        assert!(fold_table::FOLD.iter().all(|(c, f)| !c.is_ascii()
            && !f.is_empty()
            && f.chars().all(|x| fold_table::ALPHABET.contains(x))));
        for f in PLUMB_FILES {
            assert!(
                f.chars().all(|c| fold_table::ALPHABET.contains(c)),
                "{f} has a character the fold table was not generated for"
            );
        }
        // Spot checks against the Unicode Character Database, written by hand.
        for (c, want) in [
            ('\u{212A}', "k"),
            ('\u{17F}', "s"),
            ('\u{DF}', "ss"),
            ('\u{FB06}', "st"),
            ('\u{2122}', "tm"),
            ('\u{24B8}', "c"),
        ] {
            let i = fold_table::FOLD.binary_search_by_key(&c, |e| e.0).unwrap();
            assert_eq!(fold_table::FOLD[i].1, want, "{c:?}");
        }
        assert!(
            fold_table::FOLD
                .binary_search_by_key(&'\u{142}', |e| e.0)
                .is_err()
        );
    }
}
