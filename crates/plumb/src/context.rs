//! The invocation context (002 data-model.md `InvocationContext`; FR-029, FR-030; research R7,
//! R9): the working directory, the project directory and the corpus root, all from explicit,
//! overridable inputs (Principle I), and the path errors that name them.
//!
//! - `cwd`: `--cwd` (relative to the process working directory), else the process working
//!   directory. Every relative path on the command line resolves against it.
//! - `project_dir`: `--project-dir` (relative to `cwd`), else `CLAUDE_PROJECT_DIR`; read by the
//!   hook adapters (and the MCP server) only.
//! - the root: `--root` resolved against the project directory in hooks (against `cwd` when
//!   there is none, and errors say so), against `cwd` otherwise; without `--root`, the nearest
//!   ancestor of `cwd` containing `plumb.toml`.
//!
//! Path-resolution errors (`no-corpus`) carry the absolute `cwd` and resolved root
//! (`OutputError.cwd`, `OutputError.resolved`); no other output contains absolute paths.

use std::path::{Component, Path, PathBuf};

use plumb_core::output::OutputError;

use crate::Env;
use crate::cli::{Cli, Command};
use crate::fs::{SCHEMA_FILE, find_root};

/// `p` with `.` and `..` components removed lexically (no filesystem access).
pub fn lexical(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other),
        }
    }
    out
}

/// 009 FR-001 (contracts/cli.md): the sentence every `no-corpus` message ends with, in every
/// variant and channel, appended to the error's own message before any wrapper text.
pub const NO_CORPUS_SETUP: &str = "; to set plumb up here, run `plumb skill onboard` for the steps and `plumb init` for a draft schema (MCP: the `skill` tool)";

/// Where the project directory came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProjectDirSource {
    /// `--project-dir`.
    Option,
    /// The `CLAUDE_PROJECT_DIR` environment variable.
    Environment,
}

impl ProjectDirSource {
    fn label(self) -> &'static str {
        match self {
            ProjectDirSource::Option => "--project-dir",
            ProjectDirSource::Environment => "CLAUDE_PROJECT_DIR",
        }
    }
}

/// The process environment with `--cwd` applied: the environment every command runs with.
/// Built once per run (`run_io`); applying it twice would resolve a relative `--cwd` twice.
pub fn effective_env<'a>(cli: &Cli, env: &Env<'a>) -> Env<'a> {
    Env {
        cwd: match &cli.cwd {
            Some(dir) => lexical(&env.cwd.join(dir)),
            None => env.cwd.clone(),
        },
        lister: env.lister,
        threads: env.threads,
        claude_project_dir: env.claude_project_dir.clone(),
        home: env.home.clone(),
    }
}

/// data-model.md `InvocationContext` (`expect_version` comes with the plugin, US6).
#[derive(Clone, Debug)]
pub struct InvocationContext {
    /// The working directory (absolute when the process working directory is).
    pub cwd: PathBuf,
    /// The project directory and its source; `None` outside `hook` (and `mcp`) or when neither
    /// `--project-dir` nor `CLAUDE_PROJECT_DIR` is given.
    pub project_dir: Option<(PathBuf, ProjectDirSource)>,
    /// `--root` as given.
    pub root_arg: Option<PathBuf>,
    /// The command reads the project directory (`hook`, `mcp`).
    pub uses_project_dir: bool,
}

impl InvocationContext {
    /// The context of `cli` in `env`, which must be the [`effective_env`].
    pub fn new(cli: &Cli, env: &Env<'_>) -> InvocationContext {
        let uses_project_dir = matches!(cli.command, Command::Hook { .. } | Command::Mcp);
        let project_dir = if uses_project_dir {
            match (&cli.project_dir, &env.claude_project_dir) {
                (Some(p), _) => Some((lexical(&env.cwd.join(p)), ProjectDirSource::Option)),
                (None, Some(p)) => Some((lexical(p), ProjectDirSource::Environment)),
                (None, None) => None,
            }
        } else {
            None
        };
        InvocationContext {
            cwd: env.cwd.clone(),
            project_dir,
            root_arg: cli.root.clone(),
            uses_project_dir,
        }
    }

    fn no_corpus(&self, message: String, resolved: Option<&Path>) -> Box<OutputError> {
        let mut e = OutputError::new("no-corpus", format!("{message}{NO_CORPUS_SETUP}"));
        e.cwd = Some(self.cwd.display().to_string());
        e.resolved = resolved.map(|p| p.display().to_string());
        Box::new(e)
    }

    /// The corpus root, or the `no-corpus` error (exit 3; FR-030).
    pub fn resolve_root(&self) -> Result<PathBuf, Box<OutputError>> {
        let cwd = self.cwd.display();
        let Some(given) = &self.root_arg else {
            return find_root(&self.cwd).ok_or_else(|| {
                let top = self.cwd.ancestors().last().unwrap_or(&self.cwd).display();
                let fix = match (self.uses_project_dir, &self.project_dir) {
                    (true, Some(_)) => {
                        "pass --root <dir> in the hook command (relative to the project directory, or absolute)"
                    }
                    (true, None) => {
                        "pass --root <dir> in the hook command as an absolute path, such as \"${CLAUDE_PROJECT_DIR}/<dir>\""
                    }
                    (false, _) => {
                        "run plumb from the corpus root or a directory below it, or pass --root <dir> (relative to the working directory)"
                    }
                };
                self.no_corpus(
                    format!(
                        "no plumb.toml in the working directory `{cwd}` or any of its parents (searched every directory up to `{top}`); {fix}"
                    ),
                    None,
                )
            });
        };
        let (base, against) = match (self.uses_project_dir, &self.project_dir) {
            (true, Some((p, source))) => (
                p.as_path(),
                format!(
                    "the project directory `{}` ({})",
                    p.display(),
                    source.label()
                ),
            ),
            (true, None) => (
                self.cwd.as_path(),
                format!(
                    "the working directory `{cwd}` (no project directory: neither --project-dir nor CLAUDE_PROJECT_DIR is set)"
                ),
            ),
            (false, _) => (self.cwd.as_path(), format!("the working directory `{cwd}`")),
        };
        let root = lexical(&base.join(given));
        if root.join(SCHEMA_FILE).is_file() {
            return Ok(root);
        }
        let fix = match (self.uses_project_dir, &self.project_dir) {
            (true, Some(_)) => {
                "pass --root the directory that contains plumb.toml (relative to the project directory, or absolute)"
            }
            // The working directory follows the agent's `cd`: only an absolute root is reliable.
            (true, None) => {
                "pass --root the directory that contains plumb.toml as an absolute path, such as \"${CLAUDE_PROJECT_DIR}/<dir>\" in the hook command"
            }
            (false, _) => {
                "pass --root the directory that contains plumb.toml (relative to the working directory, or absolute)"
            }
        };
        // The working directory is always named (FR-030): explicitly when the root was not
        // resolved against it.
        let message = if given.is_absolute() {
            format!(
                "no plumb.toml in --root `{}` (working directory `{cwd}`); {fix}",
                given.display()
            )
        } else if self.uses_project_dir && self.project_dir.is_some() {
            format!(
                "no plumb.toml in --root `{}`, resolved against {against} to `{}` (working directory `{cwd}`); {fix}",
                given.display(),
                root.display()
            )
        } else {
            format!(
                "no plumb.toml in --root `{}`, resolved against {against} to `{}`; {fix}",
                given.display(),
                root.display()
            )
        };
        Err(self.no_corpus(message, Some(&root)))
    }

    /// `p` (a path from the command line) resolved against the working directory.
    pub fn resolve(&self, p: &Path) -> PathBuf {
        self.cwd.join(p)
    }
}

/// A difference between `--expect-version` and the running binary (002 FR-046; data-model.md
/// `InvocationContext.expect_version`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VersionMismatch {
    pub expected: String,
    pub running: String,
    /// `plumb: version mismatch — plugin generated for <v1>, running <v2>; install <v1> or run
    /// plumb plugin again.` (contracts/cli.md).
    pub message: String,
}

/// The running version (the crate version).
pub const RUNNING_VERSION: &str = env!("CARGO_PKG_VERSION");

/// The mismatch of `cli`'s `--expect-version`, if any.
pub fn version_mismatch(cli: &Cli) -> Option<VersionMismatch> {
    let expected = cli.expect_version.as_deref()?;
    (expected != RUNNING_VERSION).then(|| VersionMismatch {
        expected: expected.to_string(),
        running: RUNNING_VERSION.to_string(),
        message: format!(
            "plumb: version mismatch — plugin generated for {expected}, running {RUNNING_VERSION}; install {expected} or run plumb plugin again."
        ),
    })
}
