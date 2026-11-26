//! plumb CLI library: discovery, file writes, output rendering and hook adapters. `run` is the
//! whole program, callable in-process so tests can inject the directory listing and the
//! thread count (determinism gate).

pub mod cli;
pub mod exit;
pub mod fs;
pub mod render;

use std::ffi::OsString;
use std::io::Write;
use std::path::{Path, PathBuf};

use clap::Parser;
use plumb_core::output::{Envelope, OutputError};
use plumb_core::{Corpus, InputError, InputErrorKind};
use serde::Serialize;

use crate::cli::{Cli, Command, Format};
use crate::exit::Exit;
use crate::fs::{Lister, LoadError, find_root, load_corpus};

/// The process environment, injectable for tests.
pub struct Env<'a> {
    pub cwd: PathBuf,
    pub lister: &'a dyn Lister,
    /// Size of the rayon pool; `None` uses rayon's default.
    pub threads: Option<usize>,
}

/// Run plumb with `args` (including the program name). Returns the exit code.
pub fn run<I, T>(args: I, env: &Env<'_>, out: &mut dyn Write, err: &mut dyn Write) -> i32
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    let cli = match Cli::try_parse_from(args) {
        Ok(c) => c,
        Err(e) => {
            let code = if e.use_stderr() {
                Exit::Usage.code()
            } else {
                Exit::Ok.code()
            };
            let text = e.render().to_string();
            let _ = if e.use_stderr() {
                write!(err, "{text}")
            } else {
                write!(out, "{text}")
            };
            return code;
        }
    };
    match env.threads {
        Some(n) => match rayon::ThreadPoolBuilder::new().num_threads(n).build() {
            Ok(pool) => {
                // Output is buffered so the closure is Send; written once the command ends.
                let (code, o, e) = pool.install(|| {
                    let (mut o, mut e) = (Vec::new(), Vec::new());
                    let code = dispatch(&cli, env, &mut o, &mut e);
                    (code, o, e)
                });
                let _ = out.write_all(&o);
                let _ = err.write_all(&e);
                code
            }
            Err(e) => {
                let _ = writeln!(err, "plumb: cannot start thread pool: {e}");
                Exit::Input.code()
            }
        },
        None => dispatch(&cli, env, out, err),
    }
}

fn dispatch(cli: &Cli, env: &Env<'_>, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    match &cli.command {
        Command::Validate => validate(cli, env, out),
        Command::DebugParse => debug_parse(cli, env, out),
        other => {
            let _ = writeln!(err, "plumb {}: not implemented yet", other.name());
            Exit::Usage.code()
        }
    }
}

/// Resolve the corpus root: `--root` (relative to the working directory) or the nearest
/// ancestor containing `plumb.toml`.
fn resolve_root(cli: &Cli, cwd: &Path) -> Result<PathBuf, OutputError> {
    let no_corpus = |message: String| OutputError {
        kind: "no-corpus".into(),
        path: None,
        line: None,
        key: None,
        message,
    };
    match &cli.root {
        Some(r) => {
            let root = cwd.join(r);
            if root.join(fs::SCHEMA_FILE).is_file() {
                Ok(root)
            } else {
                Err(no_corpus(format!(
                    "no plumb.toml in --root `{}`",
                    r.display()
                )))
            }
        }
        None => find_root(cwd).ok_or_else(|| {
            no_corpus(
                "no plumb.toml found in the working directory or any parent; pass --root".into(),
            )
        }),
    }
}

/// Output for failures before any result exists (no corpus, schema errors): exit 3.
fn emit_errors(cli: &Cli, out: &mut dyn Write, errors: Vec<OutputError>) -> i32 {
    match cli.format {
        Format::Json => {
            let env = Envelope::new(cli.command.name(), false, serde_json::Value::Null, errors);
            let _ = write!(out, "{}", env.to_json());
        }
        Format::Text => {
            let mut errors = errors;
            errors.sort();
            for e in &errors {
                let _ = writeln!(out, "{}", render::error_line(e));
            }
        }
    }
    Exit::Schema.code()
}

/// Load the corpus or produce the exit-3 output.
fn load(cli: &Cli, env: &Env<'_>, out: &mut dyn Write) -> Result<Corpus, i32> {
    let root = resolve_root(cli, &env.cwd).map_err(|e| emit_errors(cli, out, vec![e]))?;
    load_corpus(&root, env.lister)
        .map_err(|LoadError::Schema(errors)| emit_errors(cli, out, errors))
}

/// Input errors as output errors (paths are corpus-relative).
pub fn input_output_errors(errors: &[InputError]) -> Vec<OutputError> {
    errors
        .iter()
        .map(|e| OutputError {
            kind: match e.kind {
                InputErrorKind::Encoding
                | InputErrorKind::Unreadable
                | InputErrorKind::InvalidPath => "input".into(),
                InputErrorKind::Lock => "lock".into(),
            },
            path: Some(e.path.clone()),
            line: e.line,
            key: None,
            message: e.message.clone(),
        })
        .collect()
}

/// `plumb validate` (US1): every finding. Exit 0 without findings, 1 with findings, 5 when
/// any input could not be read (contracts/cli.md).
fn validate(cli: &Cli, env: &Env<'_>, out: &mut dyn Write) -> i32 {
    let corpus = match load(cli, env, out) {
        Ok(c) => c,
        Err(code) => return code,
    };
    let v = plumb_core::validate::validate(&corpus);
    let errors = input_output_errors(&v.errors);
    let code = if !corpus.input_errors.is_empty() {
        Exit::Input
    } else if v.result.findings.is_empty() {
        Exit::Ok
    } else {
        Exit::Negative
    };
    match cli.format {
        Format::Json => {
            let _ = write!(
                out,
                "{}",
                Envelope::new("validate", v.complete, &v.result, errors).to_json()
            );
        }
        Format::Text => {
            for f in &v.result.findings {
                let _ = writeln!(out, "{}", render::finding_line(f));
            }
            let mut errors = errors;
            errors.sort();
            for e in &errors {
                let _ = writeln!(out, "{}", render::error_line(e));
            }
            let _ = writeln!(out, "{}", render::validate_summary(&v));
        }
    }
    code.code()
}

#[derive(Serialize)]
struct DumpDoc {
    path: String,
    id: Option<String>,
    doc_type: Option<String>,
    sections: Vec<String>,
    references: Vec<String>,
}

#[derive(Serialize)]
struct Dump {
    documents: Vec<DumpDoc>,
    edges: Vec<String>,
    findings: Vec<plumb_core::validate::finding::Finding>,
}

/// Hidden `debug-parse`: everything discovery and parsing produced. A testing aid for the
/// determinism harness until real commands exist; not part of the output contract.
fn debug_parse(cli: &Cli, env: &Env<'_>, out: &mut dyn Write) -> i32 {
    let corpus = match load(cli, env, out) {
        Ok(c) => c,
        Err(code) => return code,
    };
    let parsed = corpus.parse();
    let mut findings = Vec::new();
    let documents = parsed
        .documents
        .iter()
        .map(|d| {
            findings.extend(d.findings.iter().cloned());
            DumpDoc {
                path: d.path.to_string(),
                id: d.id.as_ref().map(ToString::to_string),
                doc_type: d.doc_type.clone(),
                sections: d
                    .sections
                    .iter()
                    .map(|s| format!("{}@{}", s.anchor, s.heading_line))
                    .collect(),
                references: d
                    .references()
                    .map(|r| {
                        format!(
                            "{} -{}-> {} @{}",
                            r.source, r.ref_type, r.target, r.loc.line
                        )
                    })
                    .collect(),
            }
        })
        .collect();
    plumb_core::validate::finding::sort_findings(&mut findings);
    let g = &parsed.graph.graph;
    let mut edges: Vec<String> = g
        .edge_indices()
        .filter_map(|e| g.edge_endpoints(e).map(|(a, b)| (e, a, b)))
        .map(|(e, a, b)| {
            let kind = match &g[e] {
                plumb_core::graph::EdgeKind::Contains => "contains".to_string(),
                plumb_core::graph::EdgeKind::Ref { ref_type, .. } => ref_type.clone(),
            };
            format!("{} -{kind}-> {}", g[a], g[b])
        })
        .collect();
    edges.sort();
    let complete = corpus.input_errors.is_empty() && parsed.documents.iter().all(|d| d.complete);
    let errors = input_output_errors(&corpus.input_errors);
    let code = if errors.is_empty() {
        Exit::Ok
    } else {
        Exit::Input
    };
    let dump = Dump {
        documents,
        edges,
        findings,
    };
    match cli.format {
        Format::Json => {
            let _ = write!(
                out,
                "{}",
                Envelope::new("debug-parse", complete, dump, errors).to_json()
            );
        }
        Format::Text => {
            let _ = writeln!(
                out,
                "{} documents, {} edges, {} findings",
                dump.documents.len(),
                dump.edges.len(),
                dump.findings.len()
            );
            for f in &dump.findings {
                let _ = writeln!(out, "{}", render::finding_line(f));
            }
            for e in &errors {
                let _ = writeln!(out, "{}", render::error_line(e));
            }
        }
    }
    code.code()
}
