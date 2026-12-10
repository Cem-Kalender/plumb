//! plumb CLI library: discovery, file writes, output rendering and hook adapters. `run` is the
//! whole program, callable in-process so tests can inject the directory listing and the
//! thread count (determinism gate).

pub mod cli;
pub mod commands;
pub mod context;
pub mod exit;
pub mod fs;
pub mod hook;
pub mod mcp;
pub mod render;
pub mod settings;
pub mod view_page;

use std::ffi::OsString;
use std::io::Write;
use std::path::PathBuf;

use clap::Parser;
use plumb_core::output::{Envelope, OutputError};
use plumb_core::{Corpus, InputError, InputErrorKind};
use serde::Serialize;

use crate::cli::{Cli, Command, Format};
use crate::exit::Exit;
use crate::fs::{Lister, LoadError, load_corpus};

/// The process environment, injectable for tests.
pub struct Env<'a> {
    pub cwd: PathBuf,
    pub lister: &'a dyn Lister,
    /// Size of the rayon pool; `None` uses rayon's default.
    pub threads: Option<usize>,
    /// `CLAUDE_PROJECT_DIR` as set by the agent environment (read by `hook` only; 002 FR-029).
    /// `--project-dir` overrides it.
    pub claude_project_dir: Option<PathBuf>,
    /// The home directory (`HOME`, or `USERPROFILE` on Windows), read by `plumb skill --install`
    /// only, and only when `--home` is absent (009 FR-024, FR-051).
    pub home: Option<PathBuf>,
}

/// Run plumb with `args` (including the program name) and an empty stdin. Returns the exit
/// code.
pub fn run<I, T>(args: I, env: &Env<'_>, out: &mut dyn Write, err: &mut dyn Write) -> i32
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    run_io(args, env, &mut std::io::empty(), out, err)
}

/// Run plumb with `args` and `stdin`. Only the hook adapters read stdin (all of it, before
/// anything else runs); other commands never touch it, so they cannot block on a terminal.
pub fn run_io<I, T>(
    args: I,
    env: &Env<'_>,
    stdin: &mut dyn std::io::Read,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32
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
    // 006: `mentions --apply -` reads the review file from stdin, likewise all of it first.
    let reads_stdin = matches!(cli.command, Command::Hook { .. })
        || matches!(&cli.command, Command::Mentions { apply: Some(f), .. } if f == "-");
    let input = if reads_stdin {
        let mut bytes = Vec::new();
        match stdin.read_to_end(&mut bytes) {
            Ok(_) => Ok(String::from_utf8_lossy(&bytes).into_owned()),
            Err(e) if matches!(cli.command, Command::Hook { .. }) => {
                Err(format!("cannot read the hook input: {}", e.kind()))
            }
            Err(e) => Err(format!("cannot read standard input: {}", e.kind())),
        }
    } else {
        Ok(String::new())
    };
    let input = &input;
    // `--cwd` applies here, once, for every command (002 R9).
    let env = &context::effective_env(&cli, env);
    if matches!(cli.command, Command::Mcp) {
        // The server reads stdin line by line and runs each tool call in the pool itself.
        return mcp::server::run(&cli, env, stdin, out, err);
    }
    match env.threads {
        Some(n) => match rayon::ThreadPoolBuilder::new().num_threads(n).build() {
            Ok(pool) => {
                // Output is buffered so the closure is Send; written once the command ends.
                let (code, o, e) = pool.install(|| {
                    let (mut o, mut e) = (Vec::new(), Vec::new());
                    let code = dispatch(&cli, env, input, &mut o, &mut e);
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
        None => dispatch(&cli, env, input, out, err),
    }
}

pub(crate) fn dispatch(
    cli: &Cli,
    env: &Env<'_>,
    input: &Result<String, String>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    match &cli.command {
        Command::Init {
            out: out_arg,
            depth,
        } => commands::init::run(cli, env, out_arg.as_deref(), *depth as usize, out, err),
        Command::Adopt { doc_type, patterns } => {
            commands::adopt::run(cli, env, doc_type, patterns, out)
        }
        Command::Skill {
            install: true,
            check,
            home,
            ..
        } => commands::skill::run_install(cli, env, *check, home.as_deref(), out),
        Command::Skill { name, .. } => commands::skill::run(cli, name.as_deref(), out),
        Command::Validate => commands::validate::run(cli, env, out),
        Command::Impact {
            target,
            soft,
            changed: false,
            baseline: None,
        } => commands::impact::run(cli, env, target, *soft, out),
        Command::Impact {
            target,
            soft,
            changed: true,
            baseline,
        } => commands::impact::run_changed(cli, env, target, *soft, baseline.as_deref(), out),
        Command::Impact { .. } => {
            let _ = writeln!(err, "plumb impact: --baseline applies only with --changed");
            Exit::Usage.code()
        }
        Command::Hook { agent } => commands::hook::run(cli, env, agent, input, out),
        Command::Requirements { target, soft } => {
            commands::requirements::run(cli, env, target, *soft, out)
        }
        Command::Coverage(args) => commands::coverage::run(cli, env, args, out),
        Command::Mentions {
            apply: Some(file), ..
        } => commands::mentions::run_apply(cli, env, file, input, out),
        Command::Mentions {
            targets,
            touched,
            review: true,
            ..
        } => commands::mentions::run_review(cli, env, targets, *touched, out),
        Command::Mentions {
            targets,
            touched,
            all,
            ..
        } => commands::mentions::run(cli, env, targets, *touched, *all, out),
        Command::Stale {
            baseline,
            baseline_snapshot,
        } => commands::stale::run(
            cli,
            env,
            baseline.as_deref(),
            baseline_snapshot.as_deref(),
            out,
        ),
        Command::Lock { check } => commands::lock::run(cli, env, *check, out),
        Command::Check => commands::check::run(cli, env, out),
        Command::Status => commands::status::run(cli, env, out),
        Command::Notlink {
            from,
            to,
            text,
            reason,
            prune,
            normalize,
            related,
        } => commands::notlink::run(
            cli,
            env,
            commands::notlink::Args {
                from: from.as_deref(),
                to: to.as_deref(),
                text: text.as_deref(),
                reason: reason.as_deref(),
                prune: *prune,
                normalize: *normalize,
                related: *related,
            },
            out,
            err,
        ),
        Command::Ack {
            dependent,
            on,
            origin,
            reason,
            caveat,
            prune,
            normalize,
        } => commands::ack::run(
            cli,
            env,
            commands::ack::Args {
                dependent: dependent.as_deref(),
                on: on.as_deref(),
                origin: origin.as_deref(),
                reason: reason.as_deref(),
                caveat: caveat.as_deref(),
                prune: *prune,
                normalize: *normalize,
            },
            out,
            err,
        ),
        Command::Escalate {
            dependent,
            on,
            origin,
            question,
            finding,
            rule,
            value,
            prune,
            normalize,
        } => commands::escalate::run(
            cli,
            env,
            commands::escalate::Args {
                dependent: dependent.as_deref(),
                on: on.as_deref(),
                origin: origin.as_deref(),
                question: question.as_deref(),
                finding: finding.as_deref(),
                rule: rule.as_deref(),
                value: value.as_deref(),
                prune: *prune,
                normalize: *normalize,
            },
            out,
            err,
        ),
        Command::Graph => commands::graph::run(cli, env, out),
        Command::View {
            out: out_arg,
            no_text,
        } => commands::view::run(cli, env, out_arg.as_deref(), *no_text, out),
        Command::RefProfile { ref_type } => {
            commands::ref_profile::run(cli, env, ref_type.as_deref(), out)
        }
        Command::Plugin {
            host,
            layout,
            project,
            out: out_arg,
            check,
        } => commands::plugin::run(
            cli,
            env,
            commands::plugin::Args {
                hosts: host,
                layout_given: layout.is_some(),
                layout: match layout {
                    None | Some(crate::cli::PluginLayout::Plugin) => {
                        plumb_core::plugin::Layout::Plugin
                    }
                    Some(crate::cli::PluginLayout::Project) => plumb_core::plugin::Layout::Project,
                },
                project: *project,
                out: out_arg.as_deref(),
                check: *check,
            },
            out,
            err,
        ),
        Command::New {
            doc_type,
            title,
            id,
        } => commands::edit::run_new(cli, env, doc_type, title, id.as_deref(), out),
        Command::Link {
            source,
            ref_type,
            target,
        } => commands::edit::run_link(cli, env, source, ref_type, target, out),
        Command::RenameId { old, new } => commands::edit::run_rename(cli, env, old, new, out),
        Command::Anchor {
            scope,
            heading,
            line,
            anchor,
            dry_run,
        } => commands::anchor::run(
            cli,
            env,
            &plumb_core::edit::anchor::AnchorRequest {
                scope,
                heading,
                line: *line,
                anchor: anchor.as_deref(),
                dry_run: *dry_run,
            },
            out,
        ),
        Command::Related {
            subject,
            all,
            limit,
        } => commands::related::run(
            cli,
            env,
            subject.as_deref(),
            *all,
            limit.map(|n| n as usize),
            out,
            err,
        ),
        Command::Sections { targets } => commands::sections::run(cli, env, targets, out),
        Command::Guide {
            out: out_arg,
            check,
        } => commands::guide::run(cli, env, out_arg.as_deref(), *check, out),
        Command::DebugParse => debug_parse(cli, env, out),
        // Handled in `run_io` (it needs stdin as a stream); here only with an empty stdin.
        Command::Mcp => mcp::server::run(cli, env, &mut std::io::empty(), out, err),
    }
}

/// Resolve the corpus root through the invocation context (`--root`, `--cwd`, and in hooks the
/// project directory): see [`context::InvocationContext::resolve_root`].
pub(crate) fn resolve_root(cli: &Cli, env: &Env<'_>) -> Result<PathBuf, Box<OutputError>> {
    context::InvocationContext::new(cli, env).resolve_root()
}

/// Write a command's output in `cli.format`: `json()` or `text(out)`. With `cli.text_copy` (set
/// by the MCP server only), a JSON run also renders the text output into that buffer, so one run
/// yields both renderings of the same result.
pub(crate) fn emit(
    cli: &Cli,
    out: &mut dyn Write,
    json: impl FnOnce() -> String,
    text: impl FnOnce(&mut dyn Write),
) {
    match cli.format {
        Format::Json => {
            let _ = write!(out, "{}", json());
            if let Some(copy) = &cli.text_copy {
                let mut buf = Vec::new();
                text(&mut buf);
                if let Ok(mut c) = copy.lock() {
                    c.extend_from_slice(&buf);
                }
            }
        }
        Format::Text => text(out),
    }
}

/// Output for failures before any result exists (no corpus, schema errors): exit 3.
pub(crate) fn emit_errors(cli: &Cli, out: &mut dyn Write, errors: Vec<OutputError>) -> i32 {
    let mut sorted = errors.clone();
    sorted.sort();
    emit(
        cli,
        out,
        || Envelope::new(cli.command.name(), false, serde_json::Value::Null, errors).to_json(),
        |out| {
            for e in &sorted {
                let _ = writeln!(out, "{}", render::error_line(e));
            }
        },
    );
    Exit::Schema.code()
}

/// Load the corpus or produce the exit-3 output.
pub(crate) fn load(cli: &Cli, env: &Env<'_>, out: &mut dyn Write) -> Result<Corpus, i32> {
    let root = resolve_root(cli, env).map_err(|e| emit_errors(cli, out, vec![*e]))?;
    load_corpus(&root, env.lister)
        .map_err(|LoadError::Schema(errors)| emit_errors(cli, out, errors))
}

/// [`load`] for the readers of `plumb.notlinks` (006 spec FR-025): the corpus with the file
/// read by [`fs::load_notlinks`] (`strict` for the mention-state readers).
pub(crate) fn load_reading_notlinks(
    cli: &Cli,
    env: &Env<'_>,
    out: &mut dyn Write,
    strict: bool,
) -> Result<Corpus, i32> {
    let mut corpus = load(cli, env, out)?;
    if let Ok(root) = resolve_root(cli, env) {
        fs::load_notlinks(&root, &mut corpus, strict);
    }
    Ok(corpus)
}

/// Input errors as output errors (paths are corpus-relative).
pub fn input_output_errors(errors: &[InputError]) -> Vec<OutputError> {
    errors
        .iter()
        .map(|e| OutputError {
            kind: match e.kind {
                InputErrorKind::Encoding
                | InputErrorKind::Unreadable
                | InputErrorKind::InvalidPath
                | InputErrorKind::Snapshot => "input".into(),
                InputErrorKind::Lock => "lock".into(),
                InputErrorKind::Acks => "acks".into(),
                InputErrorKind::Escalations => "escalations".into(),
                InputErrorKind::Notlinks => "notlinks".into(),
            },
            path: Some(e.path.clone()),
            line: e.line,
            key: None,
            code: None,
            message: e.message.clone(),
            cwd: None,
            resolved: None,
        })
        .collect()
}

/// Input errors as output errors, with the working directory and the resolved path on every
/// path error (002 FR-030, research R9): a corpus file or directory, `plumb.acks`,
/// `plumb.escalations`, `plumb.lock` or `plumb.snapshot` that cannot be read (resolved below the corpus root), and
/// an explicit `--baseline` that cannot be found or read (resolved against the working
/// directory). JSON carries both in `cwd` and `resolved`, text appends them
/// ([`render::error_line`]); the message itself stays relative and gains the fix. Every other
/// error is as [`input_output_errors`] makes it (no absolute paths).
pub(crate) fn located_input_errors(
    cli: &Cli,
    env: &Env<'_>,
    errors: &[InputError],
    baseline: Option<&std::path::Path>,
) -> Vec<OutputError> {
    let root = resolve_root(cli, env).ok();
    errors
        .iter()
        .zip(input_output_errors(errors))
        .map(|(e, mut out)| {
            let located = match (e.kind, e.line) {
                (InputErrorKind::Lock, None) => match baseline {
                    Some(given) if e.message.starts_with(fs::BASELINE_ERROR) => Some((
                        context::lexical(&env.cwd.join(given)),
                        "pass --baseline an existing lock file (relative to the working directory, or absolute)",
                    )),
                    _ => root.as_ref().map(|r| {
                        (r.join(&e.path), "make it a readable regular file")
                    }),
                },
                (InputErrorKind::Unreadable, _) => root.as_ref().map(|r| {
                    let path = if e.path == "." { r.clone() } else { r.join(&e.path) };
                    let fix = if [fs::ACKS_FILE, fs::ESCALATIONS_FILE].contains(&e.path.as_str()) {
                        "make it a readable regular file"
                    } else {
                        "make it a readable file or directory, or exclude it in plumb.toml"
                    };
                    (path, fix)
                }),
                // 002 US2: the committed snapshot cannot be read (a malformed one has lines and
                // is a content error; the baseline's snapshot is located by `stale`).
                (InputErrorKind::Snapshot, None) if e.path == fs::SNAPSHOT_FILE => root
                    .as_ref()
                    .map(|r| (r.join(&e.path), "make it a readable regular file")),
                // 006: `plumb.notlinks` cannot be read (a malformed one has lines).
                (InputErrorKind::Notlinks, None) => root
                    .as_ref()
                    .map(|r| (r.join(&e.path), "make it a readable regular file")),
                (InputErrorKind::InvalidPath, _) => root.as_ref().map(|r| {
                    (r.join(&e.path), "rename it, or exclude it in plumb.toml")
                }),
                _ => None,
            };
            if let Some((resolved, fix)) = located {
                let cwd = env.cwd.display().to_string();
                let resolved = resolved.display().to_string();
                out.message = format!("{}; {fix}", out.message);
                out.cwd = Some(cwd);
                out.resolved = Some(resolved);
            }
            out
        })
        .collect()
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
    let edges: Vec<String> = parsed
        .graph
        .edges()
        .into_iter()
        .map(|(a, b, kind)| {
            let kind = match kind {
                plumb_core::graph::EdgeKind::Contains => "contains",
                plumb_core::graph::EdgeKind::Ref { ref_type, .. } => ref_type.as_str(),
            };
            format!("{a} -{kind}-> {b}")
        })
        .collect();
    let complete = corpus.input_errors.is_empty() && parsed.documents.iter().all(|d| d.complete);
    let errors = located_input_errors(cli, env, &corpus.input_errors, None);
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
                "{}, {}, {}",
                render::plural(dump.documents.len(), "document", "documents"),
                render::plural(dump.edges.len(), "edge", "edges"),
                render::plural(dump.findings.len(), "finding", "findings")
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
