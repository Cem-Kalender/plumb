//! Filesystem side of the CLI: root discovery, corpus discovery and loading. The core never
//! touches disk; this module builds its in-memory [`Corpus`].

use std::io;
use std::path::{Path, PathBuf};

use globset::{GlobBuilder, GlobSet, GlobSetBuilder};
use plumb_core::lockfile::read_lock;
use plumb_core::model::RelPath;
use plumb_core::output::OutputError;
use plumb_core::schema::{Schema, parse_schema};
use plumb_core::{Corpus, InputError, InputErrorKind};
use rayon::prelude::*;

pub const SCHEMA_FILE: &str = "plumb.toml";
pub use plumb_core::notlinks::NOTLINKS_FILE;
pub use plumb_core::{ACKS_FILE, ESCALATIONS_FILE, LOCK_FILE, SNAPSHOT_FILE};

/// One entry of a directory listing, relative to the corpus root.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Listed {
    File(PathBuf),
    /// A path that could not be listed or read whose type is unknown or a directory (permission
    /// denied, a link that cannot be stat-ed, a link loop): files may lie below it.
    Error(PathBuf, String),
    /// A path positively known not to be a directory that cannot be a corpus file as found: a
    /// FIFO, socket or device ("not a regular file"), or a dangling link. Nothing lies below it,
    /// so it matters only if the path itself is included and not excluded.
    NotDirError(PathBuf, String),
}

/// One entry of a tree listing that does not follow symbolic links (009 `plumb init`, research
/// R1), relative to the root.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TreeEntry {
    /// A regular file.
    File(PathBuf),
    /// A symbolic link, not followed; `dir` when it points to a directory.
    Link { path: PathBuf, dir: bool },
    /// A directory that could not be listed.
    Error(PathBuf, String),
}

/// Lists candidate files under a root. Injectable so tests can shuffle the listing
/// (determinism gate); discovery sorts the result itself. `prune(dir)` is true for a
/// corpus-relative directory whose every descendant is excluded: the lister must not descend
/// into it (and reports no errors from inside it).
pub trait Lister: Sync {
    fn list(&self, root: &Path, prune: &dyn Fn(&Path) -> bool) -> Vec<Listed>;

    /// The tree below `root` without following symbolic links, which are reported as
    /// [`TreeEntry::Link`]; `prune(dir)` as in [`Lister::list`] (009 `plumb init`). The caller
    /// sorts the result.
    fn list_tree(&self, root: &Path, prune: &dyn Fn(&Path) -> bool) -> Vec<TreeEntry> {
        walk_tree(root, prune)
    }
}

/// The real no-follow walk behind [`Lister::list_tree`].
pub fn walk_tree(root: &Path, prune: &dyn Fn(&Path) -> bool) -> Vec<TreeEntry> {
    let mut out = Vec::new();
    let walker = walkdir::WalkDir::new(root)
        .follow_links(false)
        .into_iter()
        .filter_entry(|e| {
            e.depth() == 0
                || !e.file_type().is_dir()
                || !e.path().strip_prefix(root).is_ok_and(prune)
        });
    for entry in walker {
        match entry {
            Ok(e) => {
                let Ok(rel) = e.path().strip_prefix(root) else {
                    continue;
                };
                let ft = e.file_type();
                if ft.is_symlink() {
                    out.push(TreeEntry::Link {
                        path: rel.to_path_buf(),
                        dir: e.path().is_dir(),
                    });
                } else if ft.is_file() {
                    out.push(TreeEntry::File(rel.to_path_buf()));
                }
            }
            Err(err) => {
                let path = err
                    .path()
                    .and_then(|p| p.strip_prefix(root).ok())
                    .map(Path::to_path_buf)
                    .unwrap_or_default();
                let message = match err.io_error() {
                    Some(io) => format!("cannot list: {}", io.kind()),
                    None => "cannot list".to_string(),
                };
                out.push(TreeEntry::Error(path, message));
            }
        }
    }
    out
}

/// The real lister: walkdir following symbolic links to files and directories (contracts/cli.md
/// "Discovery"). Dangling links, loops and unreadable directories are listed as errors.
pub struct WalkdirLister;

impl Lister for WalkdirLister {
    fn list(&self, root: &Path, prune: &dyn Fn(&Path) -> bool) -> Vec<Listed> {
        let mut out = Vec::new();
        let walker = walkdir::WalkDir::new(root)
            .follow_links(true)
            .into_iter()
            .filter_entry(|e| {
                e.depth() == 0
                    || !e.file_type().is_dir()
                    || !e.path().strip_prefix(root).is_ok_and(prune)
            });
        for entry in walker {
            match entry {
                Ok(e) => {
                    let Ok(rel) = e.path().strip_prefix(root) else {
                        continue;
                    };
                    let ft = e.file_type();
                    if ft.is_file() {
                        out.push(Listed::File(rel.to_path_buf()));
                    } else if !ft.is_dir() {
                        // A FIFO, socket or device (directly or through a link): never opened
                        // (reading a FIFO would block); reported if it could be a corpus file.
                        out.push(Listed::NotDirError(
                            rel.to_path_buf(),
                            "not a regular file".to_string(),
                        ));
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
                    let is_link = err.path().is_some_and(|p| p.is_symlink());
                    let message = match (err.loop_ancestor(), err.io_error()) {
                        (Some(_), _) => "symbolic link loop".to_string(),
                        (None, Some(io)) if is_link => {
                            format!("cannot follow symbolic link: {}", io.kind())
                        }
                        (None, Some(io)) => format!("cannot list: {}", io.kind()),
                        (None, None) => "cannot list".to_string(),
                    };
                    // Dangling (target not found): positively not a directory. Anything else
                    // (stat failure, loop) may be a directory with corpus files below it.
                    let dangling = err.loop_ancestor().is_none()
                        && err
                            .io_error()
                            .is_some_and(|io| io.kind() == std::io::ErrorKind::NotFound);
                    if dangling && !path.as_os_str().is_empty() {
                        out.push(Listed::NotDirError(path, message));
                    } else {
                        out.push(Listed::Error(path, message));
                    }
                }
            }
        }
        out
    }
}

/// Directory pruning derived from the exclude patterns. A directory `d` is pruned only when
/// some exclude pattern has the form `P/**` and `P` matches `d`: then every descendant `d/x`
/// matches `P/**` (globset's trailing `/**` matches everything below a matching prefix), so
/// nothing inside `d` can be a corpus file. Any other pattern (e.g. `drafts/*.md`,
/// `drafts/*`) never prunes — this is a proof, not a heuristic.
pub struct Pruner {
    prefixes: GlobSet,
}

impl Pruner {
    pub fn new(exclude: &[String]) -> Pruner {
        let mut b = GlobSetBuilder::new();
        for p in exclude {
            if let Some(prefix) = p.strip_suffix("/**")
                && !prefix.is_empty()
                && let Ok(g) = GlobBuilder::new(prefix).literal_separator(true).build()
            {
                b.add(g);
            }
        }
        Pruner {
            prefixes: b.build().unwrap_or_else(|_| GlobSet::empty()),
        }
    }

    /// True if every path below the corpus-relative directory `dir` is excluded: `dir` or one of
    /// its ancestors matches a prefix `P` of an exclude pattern `P/**`.
    pub fn prunes(&self, dir: &Path) -> bool {
        dir.ancestors()
            .filter(|a| !a.as_os_str().is_empty())
            .any(|a| slash_path(a).is_some_and(|d| self.prefixes.is_match(&d)))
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

fn schema_error(key: Option<String>, code: &str, message: String) -> OutputError {
    OutputError {
        kind: "schema".into(),
        path: Some(SCHEMA_FILE.into()),
        line: None,
        key,
        code: Some(code.to_string()),
        message,
        cwd: None,
        resolved: None,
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
                "invalid-glob",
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

/// Read and check `plumb.toml` under `root`, including its glob patterns (exit 3 on any error),
/// without reading the corpus. Used by commands that need the schema only (`guide`).
pub fn load_schema(root: &Path) -> Result<Schema, LoadError> {
    let schema_text = match std::fs::read_to_string(root.join(SCHEMA_FILE)) {
        Ok(t) => t,
        Err(e) => {
            return Err(LoadError::Schema(vec![schema_error(
                None,
                "unreadable",
                format!("cannot read plumb.toml: {}", e.kind()),
            )]));
        }
    };
    let schema = parse_schema(&schema_text).map_err(|errs| {
        LoadError::Schema(
            errs.into_iter()
                .map(|e| schema_error(Some(e.key), e.code, e.message))
                .collect(),
        )
    })?;
    let mut glob_errors = Vec::new();
    globset(&schema.corpus.include, "corpus.include", &mut glob_errors);
    globset(&schema.corpus.exclude, "corpus.exclude", &mut glob_errors);
    if !glob_errors.is_empty() {
        return Err(LoadError::Schema(glob_errors));
    }
    Ok(schema)
}

/// Whether discovery would load the corpus-relative path `rel` (`/`-separated) as a corpus
/// file: included by `corpus.include`, not excluded by `corpus.exclude` nor inside a pruned
/// directory (004: `plumb view` never writes onto a corpus file, contracts/cli.md).
pub fn is_corpus_path(schema: &plumb_core::schema::Schema, rel: &str) -> bool {
    let mut errors = Vec::new();
    let include = globset(&schema.corpus.include, "corpus.include", &mut errors);
    let exclude = globset(&schema.corpus.exclude, "corpus.exclude", &mut errors);
    let pruner = Pruner::new(&schema.corpus.exclude);
    let parent = Path::new(rel).parent().unwrap_or(Path::new(""));
    include.is_match(rel) && !exclude.is_match(rel) && !pruner.prunes(parent)
}

/// Load the corpus under `root`: schema, matching files (sorted by `RelPath`), lock, acks and
/// escalations.
pub fn load_corpus(root: &Path, lister: &dyn Lister) -> Result<Corpus, LoadError> {
    let mut corpus = load_corpus_files(root, lister)?;
    load_state_files(root, &mut corpus);
    Ok(corpus)
}

/// Load the schema and the corpus files under `root` only, without plumb's state files
/// (`plumb.lock`, `plumb.acks`, `plumb.escalations`, `plumb.snapshot`): for `plumb view`,
/// which never reads them (004 contracts/cli.md).
pub fn load_corpus_files(root: &Path, lister: &dyn Lister) -> Result<Corpus, LoadError> {
    let schema = load_schema(root)?;
    let mut glob_errors = Vec::new();
    let include = globset(&schema.corpus.include, "corpus.include", &mut glob_errors);
    let exclude = globset(&schema.corpus.exclude, "corpus.exclude", &mut glob_errors);
    if !glob_errors.is_empty() {
        return Err(LoadError::Schema(glob_errors));
    }

    let pruner = Pruner::new(&schema.corpus.exclude);
    let mut corpus = Corpus::new(schema);
    let mut matched: Vec<(String, PathBuf)> = Vec::new();
    for entry in lister.list(root, &|dir| pruner.prunes(dir)) {
        match entry {
            // An error matters only if something at or below the path could be a corpus file.
            // Possible directory (type unknown or a directory): reported unless the pruner
            // proves the whole subtree excluded. Known non-directory: reported only if the path
            // itself is included and not excluded.
            Listed::Error(path, _) if !path.as_os_str().is_empty() && pruner.prunes(&path) => {}
            Listed::NotDirError(path, _)
                if pruner.prunes(&path)
                    || !include.is_match(lossy(&path))
                    || exclude.is_match(lossy(&path)) => {}
            Listed::Error(path, message) | Listed::NotDirError(path, message) => {
                corpus.input_errors.push(InputError {
                    path: if path.as_os_str().is_empty() {
                        ".".into()
                    } else {
                        lossy(&path)
                    },
                    kind: InputErrorKind::Unreadable,
                    line: None,
                    message,
                })
            }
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
    corpus.input_errors.sort();
    Ok(corpus)
}

/// Read plumb's state files into `corpus` (part of [`load_corpus`]).
fn load_state_files(root: &Path, corpus: &mut Corpus) {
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
            corpus.lock_text = Some(plumb_core::normalize(&text));
        }
        Err(message) => corpus.input_errors.push(InputError {
            path: LOCK_FILE.into(),
            kind: InputErrorKind::Lock,
            line: None,
            message,
        }),
    }
    match read_optional(&root.join(ACKS_FILE)) {
        Ok(Some(text)) => corpus.set_acks(&text),
        Ok(None) => {}
        Err(message) => corpus.input_errors.push(InputError {
            path: ACKS_FILE.into(),
            kind: InputErrorKind::Unreadable,
            line: None,
            message,
        }),
    }
    // 002: `plumb.escalations` is read exactly like `plumb.acks` (absent = no escalations;
    // malformed lines are input errors, exit 5). The snapshot slot (`corpus.snapshot`) stays
    // empty until the snapshot is written and read (002 US2).
    match read_optional(&root.join(ESCALATIONS_FILE)) {
        Ok(Some(text)) => corpus.set_escalations(&text),
        Ok(None) => {}
        Err(message) => corpus.input_errors.push(InputError {
            path: ESCALATIONS_FILE.into(),
            kind: InputErrorKind::Unreadable,
            line: None,
            message,
        }),
    }
    // 002 US2: the committed snapshot belongs to the committed lock. Its structure is checked
    // by the commands that need old text (a malformed snapshot never stops `lock`, which
    // rewrites it); a file that cannot be read at all is an input error like `plumb.acks`.
    match read_optional(&root.join(SNAPSHOT_FILE)) {
        Ok(Some(text)) => corpus.snapshot = Some(plumb_core::normalize(&text)),
        Ok(None) => {}
        Err(message) => corpus.input_errors.push(InputError {
            path: SNAPSHOT_FILE.into(),
            kind: InputErrorKind::Snapshot,
            line: None,
            message,
        }),
    }
    corpus.input_errors.sort();
}

/// 006 (spec FR-025, research R10): read `plumb.notlinks` into `corpus`. Called only by the
/// readers of FR-025, never by [`load_corpus`]: with `strict` (the mention-state readers
/// `mentions`, `status`, `notlink`) a malformed line or an unreadable file is the input error
/// `notlinks` (exit 5); otherwise (`impact`, `requirements`, the post-edit hook, `rename-id`)
/// problems are only reported in `notlinks_problems`. Absent = no records.
pub fn load_notlinks(root: &Path, corpus: &mut Corpus, strict: bool) {
    match read_optional(&root.join(NOTLINKS_FILE)) {
        Ok(Some(text)) => corpus.set_notlinks(&text, strict),
        Ok(None) => {}
        Err(message) => {
            if strict {
                corpus.input_errors.push(InputError {
                    path: NOTLINKS_FILE.into(),
                    kind: InputErrorKind::Notlinks,
                    line: None,
                    message: message.clone(),
                });
                corpus.input_errors.sort();
            }
            corpus.notlinks_unreadable = Some(message);
        }
    }
}

/// The snapshot supplied with an explicit baseline (002 FR-017, contracts/cli.md `stale`):
/// `--baseline-snapshot` (relative to the working directory; must exist), else the
/// `plumb.snapshot` next to the baseline lock (optional). `Ok(None)` when neither exists; the
/// committed snapshot is then used. Errors name the path as given when it is relative.
pub fn read_baseline_snapshot(
    cwd: &Path,
    baseline: &Path,
    given: Option<&Path>,
) -> Result<Option<plumb_core::text_change::SuppliedSnapshot>, Vec<InputError>> {
    let (path, shown, required) = baseline_snapshot_path(cwd, baseline, given);
    let err = |message: String| {
        vec![InputError {
            path: shown.clone(),
            kind: InputErrorKind::Snapshot,
            line: None,
            message,
        }]
    };
    match read_optional(&path) {
        Ok(Some(text)) => Ok(Some(plumb_core::text_change::SuppliedSnapshot {
            shown: shown.clone(),
            text: plumb_core::normalize(&text),
        })),
        Ok(None) if required => Err(err("baseline snapshot not found".into())),
        Ok(None) => Ok(None),
        Err(message) => Err(err(message)),
    }
}

/// Where the baseline's snapshot is looked for: (resolved path, path as shown in errors,
/// required). `--baseline-snapshot` is required; the file next to `--baseline` is optional.
/// A relative path is shown as given; an absolute one by the option that gave it.
pub fn baseline_snapshot_path(
    cwd: &Path,
    baseline: &Path,
    given: Option<&Path>,
) -> (PathBuf, String, bool) {
    let shown_of = |p: &Path, flag: &str| {
        if p.is_absolute() {
            flag.to_string()
        } else {
            p.to_string_lossy().replace('\\', "/")
        }
    };
    match given {
        Some(g) => (
            crate::context::lexical(&cwd.join(g)),
            shown_of(g, "--baseline-snapshot"),
            true,
        ),
        None => {
            let next = baseline
                .parent()
                .map_or_else(|| PathBuf::from(SNAPSHOT_FILE), |d| d.join(SNAPSHOT_FILE));
            let shown = if baseline.is_absolute() {
                format!("{SNAPSHOT_FILE} next to --baseline")
            } else {
                shown_of(&next, "")
            };
            (crate::context::lexical(&cwd.join(next)), shown, false)
        }
    }
}

/// Write `plumb.lock` and `plumb.snapshot` under `root` (002 FR-014): both are written to
/// temporary files first ([`write_temp`]: never through a symbolic link), then renamed into
/// place, snapshot first. Nothing is replaced if a temporary write fails. An error names the
/// file it concerns.
pub fn write_lock_files(
    root: &Path,
    lock: &str,
    snapshot: &str,
) -> Result<(), (&'static str, String)> {
    let targets = [(SNAPSHOT_FILE, snapshot), (LOCK_FILE, lock)];
    let mut temps = Vec::new();
    for (i, (name, text)) in targets.iter().enumerate() {
        let target = root.join(name);
        match check_no_symlinks(root, name).and_then(|()| write_temp(&target, text, i)) {
            Ok(tmp) => temps.push((tmp, target, *name)),
            Err(m) => {
                for (tmp, _, _) in &temps {
                    let _ = std::fs::remove_file(tmp);
                }
                return Err((name, m));
            }
        }
    }
    for (k, (tmp, target, name)) in temps.iter().enumerate() {
        if let Err(e) = std::fs::rename(tmp, target) {
            for (t, _, _) in &temps[k..] {
                let _ = std::fs::remove_file(t);
            }
            return Err((name, format!("cannot write {name}: {}", e.kind())));
        }
    }
    Ok(())
}

/// How every message of a baseline that cannot be found or read starts, so the error can be
/// told apart from one of the committed lock (`located_input_errors` adds the paths).
pub const BASELINE_ERROR: &str = "baseline lock";

/// Read an explicit baseline lock (`--baseline`, relative to the working directory). Errors
/// name the path as given when it is relative (contracts/cli.md); the working directory and the
/// resolved path are added by `located_input_errors` (002 FR-030).
pub fn read_baseline(
    cwd: &Path,
    given: &Path,
) -> Result<plumb_core::lockfile::Lock, Vec<InputError>> {
    let shown = if given.is_absolute() {
        "--baseline".to_string()
    } else {
        given.to_string_lossy().replace('\\', "/")
    };
    let err = |line: Option<u32>, message: String| InputError {
        path: shown.clone(),
        kind: InputErrorKind::Lock,
        line,
        message,
    };
    match read_optional(&cwd.join(given)) {
        Ok(None) => Err(vec![err(None, format!("{BASELINE_ERROR} not found"))]),
        Err(message) => Err(vec![err(
            None,
            format!("{BASELINE_ERROR} cannot be read: {message}"),
        )]),
        Ok(Some(text)) => {
            let (lock, errors) = read_lock(&plumb_core::normalize(&text));
            if errors.is_empty() {
                Ok(lock)
            } else {
                Err(errors
                    .into_iter()
                    .map(|e| err(Some(e.line), e.message))
                    .collect())
            }
        }
    }
}

/// Write `content` to a new temporary file next to `path` (created exclusively, so an existing
/// file or link of that name is never followed) and sync it; the caller renames it over `path`.
/// A target that is a symbolic link or not a regular file is refused, never written through or
/// replaced. On failure nothing is left behind. `tag` keeps temporary names distinct when one
/// command writes several files.
pub fn write_temp(path: &Path, content: &str, tag: usize) -> Result<PathBuf, String> {
    use std::io::Write as _;
    let dir = path.parent().unwrap_or(Path::new("."));
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    match std::fs::symlink_metadata(path) {
        Ok(m) if m.file_type().is_symlink() => {
            return Err(format!(
                "{name} is a symbolic link; refusing to write through it (replace it with a regular file)"
            ));
        }
        Ok(m) if !m.is_file() => return Err(format!("{name} is not a regular file")),
        _ => {}
    }
    let tmp = dir.join(format!(".{name}.tmp-{}-{tag}", std::process::id()));
    let result = (|| {
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)?;
        f.write_all(content.as_bytes())?;
        f.sync_all()
    })();
    match result {
        Ok(()) => Ok(tmp),
        Err(e) => {
            let _ = std::fs::remove_file(&tmp);
            Err(format!("cannot write {name}: {}", e.kind()))
        }
    }
}

/// Write `content` to `path` atomically (R15): [`write_temp`], then a rename over the target.
/// On any failure the target is untouched and the temporary file is removed.
pub fn write_atomic(path: &Path, content: &str) -> Result<(), String> {
    let tmp = write_temp(path, content, 0)?;
    std::fs::rename(&tmp, path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        format!("cannot write {name}: {}", e.kind())
    })
}

/// Refuse a corpus-relative write target if any existing part of it below `root` is a symbolic
/// link: plumb never writes through a link it was not given (an in-root link could redirect a
/// write onto `plumb.toml` or out of the corpus). Missing parts are fine (they are created).
pub fn check_no_symlinks(root: &Path, rel: &str) -> Result<(), String> {
    let mut path = root.to_path_buf();
    let mut shown = String::new();
    for part in rel.split('/') {
        path.push(part);
        if !shown.is_empty() {
            shown.push('/');
        }
        shown.push_str(part);
        match std::fs::symlink_metadata(&path) {
            Ok(m) if m.file_type().is_symlink() => {
                return Err(format!(
                    "`{shown}` is a symbolic link; plumb does not write through links"
                ));
            }
            Ok(_) => {}
            Err(_) => return Ok(()),
        }
    }
    Ok(())
}

/// Why an edit plan was not (fully) applied: one message per affected path, and the paths that
/// were already replaced (empty unless a rename failed partway).
#[derive(Debug)]
pub struct ApplyError {
    pub errors: Vec<(String, String)>,
    pub written: Vec<String>,
}

/// The bytes to write for one file of the plan: the planned content, with the original file's
/// byte-order mark and CRLF line endings restored (the plan works on normalized content).
fn planned_bytes(root: &Path, f: &plumb_core::edit::FileEdit) -> Result<String, String> {
    let path = root.join(f.path.as_str());
    if f.raw {
        // 006 research R3: absent stays absent, otherwise the raw bytes on disk must equal
        // `before`; the content is written unchanged (no line-ending or BOM restoration).
        let current = read_optional(&path)?;
        return match (f.kind, current) {
            ("create", None) => Ok(f.after()),
            ("create", Some(_)) => Err("already exists; nothing was written".to_string()),
            (_, None) => Err("no longer exists; nothing was written".to_string()),
            (_, Some(raw)) if raw != f.before => {
                Err("changed since it was read; nothing was written".to_string())
            }
            (_, Some(_)) => Ok(f.after()),
        };
    }
    if f.kind == "create" {
        return match std::fs::symlink_metadata(&path) {
            Ok(_) => Err("already exists; nothing was written".to_string()),
            Err(_) => Ok(f.after()),
        };
    }
    let raw = match read_optional(&path)? {
        Some(raw) => raw,
        None => return Err("no longer exists; nothing was written".to_string()),
    };
    if plumb_core::normalize(&raw) != f.before {
        return Err("changed since it was read; nothing was written".to_string());
    }
    let mut out = f.after();
    if raw.contains("\r\n") {
        out = out.replace('\n', "\r\n");
    }
    if raw.starts_with('\u{feff}') {
        out.insert(0, '\u{feff}');
    }
    Ok(out)
}

/// Apply an edit plan under `root` (research R15): every target is checked first (no symbolic
/// links, files unchanged since they were read, new files absent); every new content is written
/// to a temporary file next to its target ([`write_temp`], the shared atomic writer); only when
/// all are written are they renamed into
/// place. Nothing is written if a check or a temporary write fails. A rename failing partway
/// (rare) is reported loudly: which paths were replaced and which were not.
pub fn apply_plan(root: &Path, plan: &plumb_core::edit::EditPlan) -> Result<(), ApplyError> {
    let fail = |errors: Vec<(String, String)>| {
        Err(ApplyError {
            errors,
            written: Vec::new(),
        })
    };
    let mut targets: Vec<(String, String)> = Vec::new();
    let mut errors = Vec::new();
    for f in &plan.files {
        let rel = f.path.to_string();
        match check_no_symlinks(root, &rel).and_then(|()| planned_bytes(root, f)) {
            Ok(bytes) => targets.push((rel, bytes)),
            Err(m) => errors.push((rel, m)),
        }
    }
    for (name, text) in [
        (LOCK_FILE, &plan.lock),
        (ACKS_FILE, &plan.acks),
        (ESCALATIONS_FILE, &plan.escalations),
        (SNAPSHOT_FILE, &plan.snapshot),
        (NOTLINKS_FILE, &plan.notlinks),
    ] {
        if let Some(t) = text {
            match check_no_symlinks(root, name) {
                Ok(()) => targets.push((name.to_string(), t.clone())),
                Err(m) => errors.push((name.to_string(), m)),
            }
        }
    }
    if !errors.is_empty() {
        return fail(errors);
    }
    targets.sort();
    let mut temps: Vec<(PathBuf, PathBuf, String)> = Vec::new();
    let cleanup = |temps: &[(PathBuf, PathBuf, String)]| {
        for (tmp, _, _) in temps {
            let _ = std::fs::remove_file(tmp);
        }
    };
    // The temporary files are written and synced in parallel (006 T067: one sync per file
    // dominates a bulk apply); the result is in target order, so the first failure reported is
    // the one a sequential loop would hit, and every temporary file is removed on failure.
    use rayon::prelude::*;
    let written: Vec<(Result<PathBuf, String>, PathBuf)> = targets
        .par_iter()
        .enumerate()
        .map(|(i, (rel, bytes))| {
            let target = root.join(rel);
            let tmp = target
                .parent()
                .map_or(Ok(()), std::fs::create_dir_all)
                .map_err(|e| format!("cannot write: {}", e.kind()))
                .and_then(|()| injected_fault(rel))
                .and_then(|()| write_temp(&target, bytes, i));
            (tmp, target)
        })
        .collect();
    let mut failed = None;
    for ((tmp, target), (rel, _)) in written.into_iter().zip(&targets) {
        match tmp {
            Ok(tmp) => temps.push((tmp, target, rel.clone())),
            Err(m) => {
                failed.get_or_insert((rel.clone(), m));
            }
        }
    }
    if let Some((rel, m)) = failed {
        cleanup(&temps);
        return fail(vec![(rel, format!("{m}; nothing was written"))]);
    }
    for (k, (tmp, target, rel)) in temps.iter().enumerate() {
        if let Err(e) = std::fs::rename(tmp, target) {
            cleanup(&temps[k..]);
            let done: Vec<&str> = temps[..k].iter().map(|t| t.2.as_str()).collect();
            let not_done: Vec<&str> = temps[k..].iter().map(|t| t.2.as_str()).collect();
            return Err(ApplyError {
                written: done.iter().map(|p| p.to_string()).collect(),
                errors: vec![(
                    rel.clone(),
                    format!(
                        "cannot replace: {}; partial write: replaced [{}], not replaced [{}]",
                        e.kind(),
                        done.join(", "),
                        not_done.join(", ")
                    ),
                )],
            });
        }
    }
    Ok(())
}

/// 006 T016, test only: with the `fault-injection` feature, the temporary write of the target
/// named by `PLUMB_FAULT_TEMP_WRITE` fails. Never compiled into release builds (the feature is
/// off by default).
#[cfg(feature = "fault-injection")]
fn injected_fault(rel: &str) -> Result<(), String> {
    match std::env::var("PLUMB_FAULT_TEMP_WRITE") {
        Ok(t) if t == rel => Err("cannot write: injected fault".to_string()),
        _ => Ok(()),
    }
}

#[cfg(not(feature = "fault-injection"))]
fn injected_fault(_rel: &str) -> Result<(), String> {
    Ok(())
}

/// Read an optional root file (`plumb.lock`, `plumb.acks`, `plumb.escalations`,
/// `plumb.snapshot`). Absent is
/// `None`; anything that is not a regular file (a FIFO would block forever, a dangling link is
/// not "absent") is an error and is never opened.
pub(crate) fn read_optional(path: &Path) -> Result<Option<String>, String> {
    match std::fs::metadata(path) {
        Ok(m) if !m.is_file() => return Err("not a regular file".to_string()),
        Ok(_) => {}
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            return if path.is_symlink() {
                Err("dangling symbolic link".to_string())
            } else {
                Ok(None)
            };
        }
        Err(e) => return Err(format!("cannot read: {}", e.kind())),
    }
    match std::fs::read(path) {
        Ok(bytes) => String::from_utf8(bytes)
            .map(Some)
            .map_err(|_| "not valid UTF-8".to_string()),
        Err(e) => Err(format!("cannot read: {}", e.kind())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exclude_set(patterns: &[&str]) -> GlobSet {
        let pats: Vec<String> = patterns.iter().map(|s| s.to_string()).collect();
        globset(&pats, "corpus.exclude", &mut Vec::new())
    }

    const DESCENDANTS: [&str; 7] = [
        "x",
        "x.md",
        ".hidden",
        "a/b.md",
        "a/b/c/d.txt",
        "\u{0}",
        "[!x]",
    ];

    #[test]
    fn prunes_only_provably_excluded_directories() {
        let cases: [(&[&str], &[&str], &[&str]); 6] = [
            (
                &["drafts/**"],
                &["drafts", "drafts/sub"],
                &["drafts2", "a/drafts", "draft"],
            ),
            (&["drafts/*.md"], &[], &["drafts", "drafts/sub"]),
            (&["drafts/*"], &[], &["drafts", "drafts/sub"]),
            (
                &["**/.*/**"],
                &[".git", "a/.claude", ".git/objects"],
                &["a.b", "src", "a/b"],
            ),
            (
                &["**/node_modules/**", "README.md"],
                &["node_modules", "x/node_modules"],
                &["README.md", "x"],
            ),
            (&["drafts/**/[!x]"], &[], &["drafts", "drafts/a"]),
        ];
        for (patterns, pruned, kept) in cases {
            let pruner = Pruner::new(&patterns.iter().map(|s| s.to_string()).collect::<Vec<_>>());
            let exclude = exclude_set(patterns);
            for dir in pruned {
                assert!(
                    pruner.prunes(Path::new(dir)),
                    "{patterns:?} should prune {dir}"
                );
                // Soundness: every descendant of a pruned directory is excluded.
                for d in DESCENDANTS {
                    let p = format!("{dir}/{d}");
                    assert!(
                        exclude.is_match(&p),
                        "{patterns:?}: pruned {dir} but {p:?} is not excluded"
                    );
                }
            }
            for dir in kept {
                assert!(
                    !pruner.prunes(Path::new(dir)),
                    "{patterns:?} must not prune {dir}"
                );
            }
        }
    }
}
