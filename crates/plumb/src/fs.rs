//! Filesystem side of the CLI: root discovery, corpus discovery and loading. The core never
//! touches disk; this module builds its in-memory [`Corpus`].

use std::io;
use std::path::{Path, PathBuf};

use globset::{GlobBuilder, GlobSet, GlobSetBuilder};
use plumb_core::lockfile::read_lock;
use plumb_core::model::RelPath;
use plumb_core::output::OutputError;
use plumb_core::schema::parse_schema;
use plumb_core::{Corpus, InputError, InputErrorKind};
use rayon::prelude::*;

pub const SCHEMA_FILE: &str = "plumb.toml";
pub const LOCK_FILE: &str = "plumb.lock";
pub const ACKS_FILE: &str = "plumb.acks";

/// One entry of a directory listing, relative to the corpus root.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Listed {
    File(PathBuf),
    /// A path that could not be listed (e.g. permission denied).
    Error(PathBuf, String),
}

/// Lists candidate files under a root. Injectable so tests can shuffle the listing
/// (determinism gate); discovery sorts the result itself.
pub trait Lister: Sync {
    fn list(&self, root: &Path) -> Vec<Listed>;
}

/// The real lister: walkdir, not following directory symlinks; symlinks to files are listed.
pub struct WalkdirLister;

impl Lister for WalkdirLister {
    fn list(&self, root: &Path) -> Vec<Listed> {
        let mut out = Vec::new();
        for entry in walkdir::WalkDir::new(root).follow_links(false) {
            match entry {
                Ok(e) => {
                    let ft = e.file_type();
                    let is_file = ft.is_file() || (ft.is_symlink() && e.path().is_file());
                    if is_file && let Ok(rel) = e.path().strip_prefix(root) {
                        out.push(Listed::File(rel.to_path_buf()));
                    }
                }
                Err(err) => {
                    let path = err
                        .path()
                        .and_then(|p| p.strip_prefix(root).ok())
                        .map(Path::to_path_buf)
                        .unwrap_or_default();
                    // Deterministic text from the error kind only: walkdir's own message embeds
                    // the absolute path, and output must contain corpus-relative paths only.
                    let message = match err.io_error() {
                        Some(io) => format!("cannot list: {}", io.kind()),
                        None => "cannot list: filesystem loop".to_string(),
                    };
                    out.push(Listed::Error(path, message));
                }
            }
        }
        out
    }
}

/// The nearest ancestor of `cwd` (including itself) that contains `plumb.toml`.
pub fn find_root(cwd: &Path) -> Option<PathBuf> {
    cwd.ancestors()
        .find(|d| d.join(SCHEMA_FILE).is_file())
        .map(Path::to_path_buf)
}

/// Why a corpus could not be loaded at all.
#[derive(Debug)]
pub enum LoadError {
    /// No or invalid `plumb.toml` (exit 3).
    Schema(Vec<OutputError>),
}

fn schema_error(key: Option<String>, message: String) -> OutputError {
    OutputError {
        kind: "schema".into(),
        path: Some(SCHEMA_FILE.into()),
        line: None,
        key,
        message,
    }
}

fn globset(patterns: &[String], key: &str, errors: &mut Vec<OutputError>) -> GlobSet {
    let mut b = GlobSetBuilder::new();
    for p in patterns {
        match GlobBuilder::new(p).literal_separator(true).build() {
            Ok(g) => {
                b.add(g);
            }
            Err(e) => errors.push(schema_error(
                Some(key.to_string()),
                format!("invalid glob `{p}`: {e}"),
            )),
        }
    }
    b.build().unwrap_or_else(|_| GlobSet::empty())
}

/// `/`-joined path string; `None` if any component is not UTF-8.
fn slash_path(rel: &Path) -> Option<String> {
    let parts: Option<Vec<&str>> = rel.components().map(|c| c.as_os_str().to_str()).collect();
    parts.map(|p| p.join("/"))
}

fn lossy(rel: &Path) -> String {
    rel.components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("/")
}

/// Load the corpus under `root`: schema, matching files (sorted by `RelPath`), lock, acks.
pub fn load_corpus(root: &Path, lister: &dyn Lister) -> Result<Corpus, LoadError> {
    let schema_text = match std::fs::read_to_string(root.join(SCHEMA_FILE)) {
        Ok(t) => t,
        Err(e) => {
            return Err(LoadError::Schema(vec![schema_error(
                None,
                format!("cannot read plumb.toml: {}", e.kind()),
            )]));
        }
    };
    let schema = parse_schema(&schema_text).map_err(|errs| {
        LoadError::Schema(
            errs.into_iter()
                .map(|e| schema_error(Some(e.key), e.message))
                .collect(),
        )
    })?;
    let mut glob_errors = Vec::new();
    let include = globset(&schema.corpus.include, "corpus.include", &mut glob_errors);
    let exclude = globset(&schema.corpus.exclude, "corpus.exclude", &mut glob_errors);
    if !glob_errors.is_empty() {
        return Err(LoadError::Schema(glob_errors));
    }

    let mut corpus = Corpus::new(schema);
    let mut matched: Vec<(String, PathBuf)> = Vec::new();
    for entry in lister.list(root) {
        match entry {
            Listed::Error(path, message) => corpus.input_errors.push(InputError {
                path: if path.as_os_str().is_empty() {
                    ".".into()
                } else {
                    lossy(&path)
                },
                kind: InputErrorKind::Unreadable,
                line: None,
                message,
            }),
            Listed::File(rel) => {
                let name = lossy(&rel);
                if !include.is_match(&name) || exclude.is_match(&name) {
                    continue;
                }
                match slash_path(&rel) {
                    Some(s) => matched.push((s, rel)),
                    None => corpus.input_errors.push(InputError {
                        path: name,
                        kind: InputErrorKind::Encoding,
                        line: None,
                        message: "path is not valid UTF-8".into(),
                    }),
                }
            }
        }
    }
    // Byte-order sort: the listing order never matters (research R8).
    matched.sort();
    matched.dedup();
    // Read in parallel (file opens dominate the run time); rayon's indexed collect keeps the
    // sorted order, so the result never depends on scheduling.
    let contents: Vec<std::io::Result<Vec<u8>>> = matched
        .par_iter()
        .map(|(_, rel)| std::fs::read(root.join(rel)))
        .collect();
    for ((name, _), read) in matched.into_iter().zip(contents) {
        let path = match RelPath::new(&name) {
            Ok(p) => p,
            Err(reason) => {
                // Never drop a corpus file silently (Principle III).
                corpus.input_errors.push(InputError {
                    path: name,
                    kind: InputErrorKind::InvalidPath,
                    line: None,
                    message: format!("not a valid corpus path: {reason}"),
                });
                continue;
            }
        };
        match read {
            Err(e) => corpus.input_errors.push(InputError {
                path: name,
                kind: InputErrorKind::Unreadable,
                line: None,
                message: format!("cannot read file: {}", e.kind()),
            }),
            Ok(bytes) => match String::from_utf8(bytes) {
                Ok(text) => corpus.insert_file(path, &text),
                Err(_) => corpus.input_errors.push(InputError {
                    path: name,
                    kind: InputErrorKind::Encoding,
                    line: None,
                    message: "file content is not valid UTF-8".into(),
                }),
            },
        }
    }

    match read_optional(&root.join(LOCK_FILE)) {
        Ok(None) => {}
        Ok(Some(text)) => {
            let (lock, errors) = read_lock(&plumb_core::normalize(&text));
            for e in errors {
                corpus.input_errors.push(InputError {
                    path: LOCK_FILE.into(),
                    kind: InputErrorKind::Lock,
                    line: Some(e.line),
                    message: e.message,
                });
            }
            corpus.lock = Some(lock);
        }
        Err(message) => corpus.input_errors.push(InputError {
            path: LOCK_FILE.into(),
            kind: InputErrorKind::Lock,
            line: None,
            message,
        }),
    }
    match read_optional(&root.join(ACKS_FILE)) {
        Ok(text) => corpus.acks = text.map(|t| plumb_core::normalize(&t)),
        Err(message) => corpus.input_errors.push(InputError {
            path: ACKS_FILE.into(),
            kind: InputErrorKind::Unreadable,
            line: None,
            message,
        }),
    }
    corpus.input_errors.sort();
    Ok(corpus)
}

fn read_optional(path: &Path) -> Result<Option<String>, String> {
    match std::fs::read(path) {
        Ok(bytes) => String::from_utf8(bytes)
            .map(Some)
            .map_err(|_| "not valid UTF-8".to_string()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("cannot read: {}", e.kind())),
    }
}
