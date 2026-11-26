//! Claude Code hook adapters (US5, contracts/cli.md "Claude Code hook adapters", research R11).
//!
//! Translation only: parse the hook's stdin JSON, call the core operations that `impact
//! --changed` and `lock` use, and format Claude Code's JSON. Every decision (what changed, what
//! is affected, what is unresolved, which files are touched, whether to lock) is the core's.
//! What the adapters add is presentation: the 9,000-character cap with its mandatory truncation
//! line, the three options in every block reason, and reporting every error inside the payload
//! (the adapters always exit 0; Claude Code would treat other codes as "let the agent finish").

use std::path::{Component, Path, PathBuf};

use plumb_core::Corpus;
use plumb_core::output::OutputError;
use serde_json::{Value, json};

use crate::render;

/// Claude Code caps `additionalContext` at 10,000 characters; plumb stays below with room for
/// the truncation notice.
pub const CAP: usize = 9_000;

/// What an adapter prints: the Claude payload (`None`: print nothing), and whether and how much
/// was truncated.
#[derive(Debug, Default)]
pub struct Reply {
    pub claude: Option<Value>,
    pub truncated: bool,
    pub omitted: usize,
    pub complete: bool,
    pub errors: Vec<OutputError>,
}

/// Head lines are always kept; entries are kept whole while they fit. When something is
/// omitted, the text ends with the truncation line naming the count and `full_list`. The result
/// never exceeds [`CAP`] characters (head lines are short and few by construction).
pub fn cap(
    head: &[String],
    entries: &[String],
    full_list: impl Fn(usize) -> String,
) -> (String, usize) {
    let len = |s: &str| s.chars().count();
    let all: Vec<&str> = head.iter().chain(entries).map(String::as_str).collect();
    let whole = all.join("\n");
    if len(&whole) <= CAP {
        return (whole, 0);
    }
    // The notice for the worst case (everything omitted) bounds the notice's length.
    let notice = |omitted: usize| {
        format!(
            "plumb: list truncated, {omitted} more entries omitted. Full list: {}",
            full_list(omitted)
        )
    };
    let reserve = len(&notice(entries.len())) + 1;
    let mut text = head.join("\n");
    let mut kept = 0;
    for e in entries {
        if len(&text) + 1 + len(e) + reserve > CAP {
            break;
        }
        if !text.is_empty() {
            text.push('\n');
        }
        text.push_str(e);
        kept += 1;
    }
    let omitted = entries.len() - kept;
    text.push('\n');
    text.push_str(&notice(omitted));
    (text, omitted)
}

/// Lexically resolve `.` and `..` (the file may not exist any more).
fn lexical(p: &Path) -> PathBuf {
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

/// The corpus-relative path of the edited file, if it lies under `root`. Backslashes are
/// accepted as separators (Windows); a relative path is relative to the working directory.
pub fn corpus_path(file_path: &str, cwd: &Path, root: &Path) -> Option<String> {
    let slashed = file_path.replace('\\', "/");
    let p = Path::new(&slashed);
    let full = lexical(&if p.is_absolute() {
        p.to_path_buf()
    } else {
        cwd.join(p)
    });
    let root_lex = lexical(root);
    let rel = full
        .strip_prefix(&root_lex)
        .ok()
        .map(Path::to_path_buf)
        .or_else(|| {
            // Symbolic links in the root's path (e.g. a temporary directory): compare the
            // canonical forms of the root and of the file's directory.
            let root_c = root.canonicalize().ok()?;
            let parent = full.parent()?.canonicalize().ok()?;
            parent
                .join(full.file_name()?)
                .strip_prefix(&root_c)
                .ok()
                .map(Path::to_path_buf)
        })?;
    let parts: Option<Vec<&str>> = rel
        .components()
        .map(|c| match c {
            Component::Normal(s) => s.to_str(),
            _ => None,
        })
        .collect();
    parts.filter(|p| !p.is_empty()).map(|p| p.join("/"))
}

/// Load the corpus without printing anything; any failure is one line of text.
pub fn load(
    cli: &crate::cli::Cli,
    cwd: &Path,
    lister: &dyn crate::fs::Lister,
) -> Result<(PathBuf, Corpus), Vec<OutputError>> {
    let root = crate::resolve_root(cli, cwd).map_err(|e| vec![*e])?;
    let corpus = crate::fs::load_corpus(&root, lister)
        .map_err(|crate::fs::LoadError::Schema(errors)| errors)?;
    Ok((root, corpus))
}

fn describe(errors: &[OutputError]) -> String {
    errors
        .iter()
        .map(|e| render::error_line(e).replace('\n', " "))
        .collect::<Vec<_>>()
        .join("; ")
}

fn post_context(text: String) -> Value {
    json!({"hookSpecificOutput": {"hookEventName": "PostToolUse", "additionalContext": text}})
}

fn post_error(message: &str, errors: Vec<OutputError>) -> Reply {
    Reply {
        claude: Some(post_context(format!(
            "plumb: ERROR — impact could not be computed: {message}"
        ))),
        complete: false,
        errors,
        ..Reply::default()
    }
}

/// `plumb hook claude post-edit`.
pub fn post_edit(
    cli: &crate::cli::Cli,
    cwd: &Path,
    lister: &dyn crate::fs::Lister,
    input: &Result<String, String>,
) -> Reply {
    let file_path = match input.as_ref().map_err(Clone::clone).and_then(|t| {
        serde_json::from_str::<Value>(t).map_err(|e| format!("the hook input is not JSON ({e})"))
    }) {
        Ok(v) => match v["tool_input"]["file_path"].as_str() {
            Some(f) => f.to_string(),
            None => return post_error("the hook input has no tool_input.file_path", vec![]),
        },
        Err(e) => return post_error(&e, vec![]),
    };
    let (root, corpus) = match load(cli, cwd, lister) {
        Ok(x) => x,
        Err(errors) => {
            let m = describe(&errors);
            return post_error(&m, errors);
        }
    };
    let Some(rel) = corpus_path(&file_path, cwd, &root) else {
        return Reply {
            complete: true,
            ..Reply::default()
        };
    };
    let is_file =
        plumb_core::model::RelPath::new(&rel).is_ok_and(|p| corpus.files().contains_key(&p));
    let input_errors = crate::input_output_errors(&corpus.input_errors);
    if !input_errors.is_empty() {
        let m = describe(&input_errors);
        return post_error(&m, input_errors);
    }
    if !is_file {
        // Not a corpus file (outside the include patterns, excluded, or not markdown).
        return Reply {
            complete: true,
            ..Reply::default()
        };
    }
    let run = plumb_core::impact::impact_changed(
        &corpus,
        &plumb_core::impact::ChangedRequest {
            target: &rel,
            soft: false,
            fallback: true,
        },
    );
    let r = &run.result;
    let mut head = Vec::new();
    if r.changed_against == Some("none") {
        head.push("plumb: no lock yet — showing all dependents of this file.".to_string());
    }
    if !run.file_findings.is_empty() {
        head.push(format!(
            "plumb: {} validation finding(s) in {rel} — fix them:",
            run.file_findings.len()
        ));
        head.extend(run.file_findings.iter().map(render::finding_line));
    }
    let mut entries = Vec::new();
    if let Some(e) = &r.refused {
        head.push(format!(
            "plumb: impact could not be computed for {rel}: {} — fix: {}",
            render::esc(&e.message),
            render::esc(&e.fix)
        ));
    } else if r.changed.is_empty() {
        head.push(format!(
            "plumb: {rel} has no content change since the last lock (formatting or plumb markers only); no dependents are affected."
        ));
    } else {
        let changed: Vec<&str> = r.changed.iter().map(|a| a.as_str()).collect();
        head.push(format!(
            "plumb: the edit to {rel} changed {}. {} direct and {} transitive dependents to review; update each one that depends on what changed:",
            changed.join(", "),
            r.direct.len(),
            r.transitive.len()
        ));
        entries.extend(r.direct.iter().map(|e| render::entry_line("direct", e)));
        entries.extend(
            r.transitive
                .iter()
                .map(|e| render::entry_line("transitive", e)),
        );
    }
    let (text, omitted) = cap(&head, &entries, |_| format!("plumb impact --changed {rel}"));
    Reply {
        claude: Some(post_context(text)),
        truncated: omitted > 0,
        omitted,
        complete: run.complete,
        errors: vec![],
    }
}

fn block(reason: String) -> Value {
    json!({"decision": "block", "reason": reason})
}

fn stop_error(message: &str, errors: Vec<OutputError>) -> Reply {
    Reply {
        claude: Some(block(format!(
            "plumb could not check completion: {message}. Fix the error or report it to the user."
        ))),
        complete: false,
        errors,
        ..Reply::default()
    }
}

/// `plumb hook claude stop`: the completion check is `plumb lock`'s rule (core); passing writes
/// the lock (atomically) and prints nothing.
pub fn stop(
    cli: &crate::cli::Cli,
    cwd: &Path,
    lister: &dyn crate::fs::Lister,
    input: &Result<String, String>,
) -> Reply {
    if let Err(e) = input.as_ref().map_err(Clone::clone).and_then(|t| {
        serde_json::from_str::<Value>(t)
            .ok()
            .filter(Value::is_object)
            .map(|_| ())
            .ok_or_else(|| "the hook input is not a JSON object".to_string())
    }) {
        return stop_error(&e, vec![]);
    }
    let (root, corpus) = match load(cli, cwd, lister) {
        Ok(x) => x,
        Err(errors) => {
            let m = describe(&errors);
            return stop_error(&m, errors);
        }
    };
    let input_errors = crate::input_output_errors(&corpus.input_errors);
    if !input_errors.is_empty() {
        let m = describe(&input_errors);
        return stop_error(&m, input_errors);
    }
    let run = plumb_core::lockfile::lock(&corpus);
    if let Some(text) = &run.text {
        return match crate::fs::write_atomic(&root.join(crate::fs::LOCK_FILE), text) {
            Ok(()) => Reply {
                complete: run.complete,
                ..Reply::default()
            },
            Err(m) => stop_error(&m, vec![]),
        };
    }
    let r = &run.result;
    let mut head = vec![
        "plumb: you cannot finish yet.".to_string(),
        "For each unresolved stale dependent below, either (1) update the dependent, (2) acknowledge it with a reason: plumb ack <dependent> --on <dependency> --reason \"…\", or (3) report the unresolved dependents to the user.".to_string(),
    ];
    if !r.refused_by.findings.is_empty() {
        head.push(format!(
            "Fix the {} validation finding(s) in files you changed (listed after the dependents).",
            r.refused_by.findings.len()
        ));
    }
    if !r.refused_by.unresolved.is_empty() {
        head.push(format!(
            "Unresolved stale dependents ({}): their hard dependency changed since the last lock.",
            r.refused_by.unresolved.len()
        ));
    }
    let unresolved: Vec<String> = r
        .refused_by
        .unresolved
        .iter()
        .map(|e| {
            format!(
                "- {} depends on {} ({}): plumb ack {} --on {} --reason \"…\"",
                e.dependent,
                e.dependency,
                if e.current_fp == plumb_core::stale::DELETED {
                    "deleted"
                } else {
                    "changed"
                },
                e.dependent,
                e.dependency
            )
        })
        .collect();
    let findings: Vec<String> = r
        .refused_by
        .findings
        .iter()
        .map(|f| format!("- fix: {}", render::finding_line(f)))
        .collect();
    let n_unresolved = unresolved.len();
    let entries: Vec<String> = unresolved.into_iter().chain(findings).collect();
    let total = entries.len();
    let (text, omitted) = cap(&head, &entries, |omitted| {
        // Entries are dependents first, then findings: name what was cut.
        let kept = total - omitted;
        match (kept < n_unresolved, omitted > 0 && total > n_unresolved) {
            (true, true) => "plumb stale; plumb validate".to_string(),
            (true, false) => "plumb stale".to_string(),
            _ => "plumb validate".to_string(),
        }
    });
    Reply {
        claude: Some(block(text)),
        truncated: omitted > 0,
        omitted,
        complete: run.complete,
        errors: vec![],
    }
}
