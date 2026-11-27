//! Claude Code hook adapters (US5, contracts/cli.md "Claude Code hook adapters", research R11).
//!
//! Translation only: parse the hook's stdin JSON, call the core operations that `impact
//! --changed` and `lock` use, and format Claude Code's JSON. Every decision (what changed, what
//! is affected, what is unresolved, which files are touched, whether to lock) is the core's.
//! What the adapters add is presentation: the 9,000-character cap with its mandatory truncation
//! line, the three options in every block reason, and reporting every error inside the payload
//! (the adapters always exit 0; Claude Code would treat other codes as "let the agent finish").

use std::path::{Component, Path, PathBuf};

use crate::context::lexical;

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

/// The longest line the adapters print; a longer line (a huge path or message) is clipped with
/// `…`. Together with the few fixed head lines this bounds the part that is always kept.
pub const MAX_LINE: usize = 500;

fn clip(line: &str) -> String {
    if line.chars().count() <= MAX_LINE {
        line.to_string()
    } else {
        let mut s: String = line.chars().take(MAX_LINE - 1).collect();
        s.push('…');
        s
    }
}

/// A variable-length list: an optional short heading (always kept), its entries (kept whole, in
/// order, while they fit) and the command that lists all of them.
#[derive(Clone, Debug)]
pub struct Block {
    pub head: Option<String>,
    pub entries: Vec<String>,
    pub command: String,
}

/// Cap the text at [`CAP`] characters. `head` holds only fixed short lines; every
/// variable-length list is a [`Block`]. If everything fits it is returned whole. Otherwise the
/// heads are kept, entries are kept in order while they fit, and the text ends with
/// `plumb: list truncated, <n> more entries omitted. Full list: <commands>`, naming the command
/// of every block with omitted entries. Every line is clipped to [`MAX_LINE`] characters, so
/// the kept part is bounded; a final guard makes exceeding the cap impossible.
pub fn cap(head: &[String], blocks: &[Block]) -> (String, usize) {
    let len = |s: &str| s.chars().count();
    let head: Vec<String> = head.iter().map(|h| clip(h)).collect();
    let blocks: Vec<(Option<String>, Vec<String>, String)> = blocks
        .iter()
        .map(|b| {
            (
                b.head.as_deref().map(clip),
                b.entries.iter().map(|e| clip(e)).collect(),
                clip(&b.command),
            )
        })
        .collect();
    let render = |kept: &[usize]| {
        let mut lines: Vec<&str> = head.iter().map(String::as_str).collect();
        for ((h, entries, _), k) in blocks.iter().zip(kept) {
            lines.extend(h.as_deref());
            lines.extend(entries[..*k].iter().map(String::as_str));
        }
        lines.join("\n")
    };
    let all: Vec<usize> = blocks.iter().map(|b| b.1.len()).collect();
    let whole = render(&all);
    if len(&whole) <= CAP {
        return (whole, 0);
    }
    let total: usize = all.iter().sum();
    let notice = |omitted: usize, commands: &[&str]| {
        format!(
            "plumb: list truncated, {} omitted. Full list: {}",
            render::plural(omitted, "more entry", "more entries"),
            commands.join("; ")
        )
    };
    let every: Vec<&str> = once(blocks.iter().map(|b| b.2.as_str()).collect());
    let reserve = len(&notice(total, &every)) + 1;
    let none = vec![0; blocks.len()];
    let mut used = len(&render(&none));
    let mut kept = none;
    'fill: for (bi, b) in blocks.iter().enumerate() {
        for e in &b.1 {
            if used + 1 + len(e) + reserve > CAP {
                break 'fill;
            }
            used += 1 + len(e);
            kept[bi] += 1;
        }
    }
    let omitted = total - kept.iter().sum::<usize>();
    let commands: Vec<&str> = once(
        blocks
            .iter()
            .zip(&kept)
            .filter(|(b, k)| **k < b.1.len())
            .map(|(b, _)| b.2.as_str())
            .collect(),
    );
    let mut text = render(&kept);
    if !text.is_empty() {
        text.push('\n');
    }
    text.push_str(&notice(omitted, &commands));
    if len(&text) > CAP {
        // Unreachable with short fixed heads; kept so the cap holds by construction.
        text = text.chars().take(CAP).collect();
    }
    (text, omitted)
}

/// The commands in order, each named once even when several blocks share it.
fn once(v: Vec<&str>) -> Vec<&str> {
    let mut seen = std::collections::BTreeSet::new();
    v.into_iter().filter(|c| seen.insert(*c)).collect()
}

/// Lexically resolve `.` and `..` (the file may not exist any more).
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
    env: &crate::Env<'_>,
) -> Result<(PathBuf, Corpus), Vec<OutputError>> {
    let root = crate::resolve_root(cli, env).map_err(|e| vec![*e])?;
    let corpus = crate::fs::load_corpus(&root, env.lister)
        .map_err(|crate::fs::LoadError::Schema(errors)| errors)?;
    Ok((root, corpus))
}

/// Error lines, one per error (each one an entry when there are several).
fn error_lines(errors: &[OutputError]) -> Vec<String> {
    errors
        .iter()
        .map(|e| render::error_line(e).replace('\n', " "))
        .collect()
}

/// `<prefix><error><suffix>` for one short error; otherwise a count line and the errors as a
/// capped list (`plumb validate` lists them all).
fn error_text(
    prefix: &str,
    suffix: &str,
    many_suffix: &str,
    lines: Vec<String>,
) -> (String, usize) {
    if let [one] = lines.as_slice()
        && one.chars().count() <= MAX_LINE
    {
        return (format!("{prefix}{one}{suffix}"), 0);
    }
    let count = match lines.len() {
        1 => "1 error".to_string(),
        n => format!("{n} errors"),
    };
    let head = vec![format!("{prefix}{count}{many_suffix}")];
    cap(
        &head,
        &[Block {
            head: None,
            entries: lines,
            command: "plumb validate".into(),
        }],
    )
}

fn post_context(text: String) -> Value {
    json!({"hookSpecificOutput": {"hookEventName": "PostToolUse", "additionalContext": text}})
}

fn post_error(lines: Vec<String>, errors: Vec<OutputError>) -> Reply {
    let (text, omitted) = error_text(
        "plumb: ERROR — impact could not be computed: ",
        "",
        ":",
        lines,
    );
    Reply {
        claude: Some(post_context(text)),
        truncated: omitted > 0,
        omitted,
        complete: false,
        errors,
    }
}

/// `plumb hook claude post-edit`.
pub fn post_edit(
    cli: &crate::cli::Cli,
    env: &crate::Env<'_>,
    input: &Result<String, String>,
) -> Reply {
    let file_path = match input.as_ref().map_err(Clone::clone).and_then(|t| {
        serde_json::from_str::<Value>(t).map_err(|e| format!("the hook input is not JSON ({e})"))
    }) {
        Ok(v) => match v["tool_input"]["file_path"].as_str() {
            Some(f) => f.to_string(),
            None => {
                return post_error(
                    vec!["the hook input has no tool_input.file_path".into()],
                    vec![],
                );
            }
        },
        Err(e) => return post_error(vec![e], vec![]),
    };
    let (root, corpus) = match load(cli, env) {
        Ok(x) => x,
        Err(errors) => return post_error(error_lines(&errors), errors),
    };
    let Some(rel) = corpus_path(&file_path, &env.cwd, &root) else {
        return Reply {
            complete: true,
            ..Reply::default()
        };
    };
    let is_file =
        plumb_core::model::RelPath::new(&rel).is_ok_and(|p| corpus.files().contains_key(&p));
    let input_errors = crate::located_input_errors(cli, env, &corpus.input_errors, None);
    if !input_errors.is_empty() {
        return post_error(error_lines(&input_errors), input_errors);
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
    let mut blocks = Vec::new();
    if !run.file_findings.is_empty() {
        blocks.push(Block {
            head: Some(format!(
                "plumb: {} in {rel} — fix {}:",
                render::plural(
                    run.file_findings.len(),
                    "validation finding",
                    "validation findings"
                ),
                if run.file_findings.len() == 1 {
                    "it"
                } else {
                    "them"
                }
            )),
            entries: run.file_findings.iter().map(render::finding_line).collect(),
            command: "plumb validate".into(),
        });
    }
    let impact_head = if let Some(e) = &r.refused {
        format!(
            "plumb: impact could not be computed for {rel}: {} — fix: {}",
            render::esc(&e.message),
            render::esc(&e.fix)
        )
    } else if r.changed.is_empty() {
        format!(
            "plumb: {rel} has no content change since the last lock (formatting or plumb markers only); no dependents are affected."
        )
    } else {
        let changed: Vec<&str> = r.changed.iter().map(|a| a.as_str()).collect();
        format!(
            "plumb: the edit to {rel} changed {}. {} and {} to review; update each one that depends on what changed:",
            changed.join(", "),
            render::plural(r.direct.len(), "direct dependent", "direct dependents"),
            render::plural(
                r.transitive.len(),
                "transitive dependent",
                "transitive dependents"
            )
        )
    };
    blocks.push(Block {
        head: Some(impact_head),
        entries: r
            .direct
            .iter()
            .map(|e| render::entry_line("direct", e))
            .chain(
                r.transitive
                    .iter()
                    .map(|e| render::entry_line("transitive", e)),
            )
            .collect(),
        command: format!("plumb impact --changed {rel}"),
    });
    if !run.requirements.is_empty() {
        // FR-028: what the changed content must stay consistent with, after the dependents.
        blocks.push(Block {
            head: Some(format!(
                "plumb: what changed has {} (current text); if the edit contradicts one, ask the user:",
                render::plural(
                    run.requirements.len(),
                    "direct requirement",
                    "direct requirements"
                )
            )),
            entries: run
                .requirements
                .iter()
                .map(|e| render::requirement_line("requirement", e))
                .collect(),
            command: format!("plumb requirements {rel}"),
        });
    }
    let (text, omitted) = cap(&head, &blocks);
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

fn stop_error(lines: Vec<String>, errors: Vec<OutputError>) -> Reply {
    let (text, omitted) = error_text(
        "plumb could not check completion: ",
        ". Fix the error or report it to the user.",
        " (below). Fix the error or report it to the user:",
        lines,
    );
    Reply {
        claude: Some(block(text)),
        truncated: omitted > 0,
        omitted,
        complete: false,
        errors,
    }
}

/// `plumb hook claude stop`: the completion check is `plumb lock`'s rule (core); passing writes
/// the lock (atomically) and prints nothing.
pub fn stop(cli: &crate::cli::Cli, env: &crate::Env<'_>, input: &Result<String, String>) -> Reply {
    if let Err(e) = input.as_ref().map_err(Clone::clone).and_then(|t| {
        serde_json::from_str::<Value>(t)
            .ok()
            .filter(Value::is_object)
            .map(|_| ())
            .ok_or_else(|| "the hook input is not a JSON object".to_string())
    }) {
        return stop_error(vec![e], vec![]);
    }
    let (root, corpus) = match load(cli, env) {
        Ok(x) => x,
        Err(errors) => return stop_error(error_lines(&errors), errors),
    };
    let input_errors = crate::located_input_errors(cli, env, &corpus.input_errors, None);
    if !input_errors.is_empty() {
        return stop_error(error_lines(&input_errors), input_errors);
    }
    let run = plumb_core::lockfile::lock(&corpus);
    if let Some(text) = &run.text {
        return match crate::fs::write_atomic(&root.join(crate::fs::LOCK_FILE), text) {
            Ok(()) => Reply {
                complete: run.complete,
                ..Reply::default()
            },
            Err(m) => stop_error(vec![m], vec![]),
        };
    }
    let r = &run.result;
    let head = vec![
        "plumb: you cannot finish yet.".to_string(),
        "For each unresolved stale dependent below, either (1) update the dependent, (2) acknowledge it with a reason: plumb ack <dependent> --on <dependency> --reason \"…\", or (3) report the unresolved dependents to the user.".to_string(),
    ];
    let mut blocks = Vec::new();
    if !r.refused_by.unresolved.is_empty() {
        blocks.push(Block {
            head: Some({
                let n = r.refused_by.unresolved.len();
                format!(
                    "{}: {} hard dependency changed since the last lock.",
                    render::plural(
                        n,
                        "unresolved stale dependent",
                        "unresolved stale dependents"
                    ),
                    if n == 1 { "its" } else { "their" }
                )
            }),
            entries: r
                .refused_by
                .unresolved
                .iter()
                .map(|e| {
                    let mut entry = format!(
                        "- {} depends on {} ({}): {}",
                        e.dependent,
                        e.dependency,
                        match &e.passed_on {
                            Some(_) => render::stale_why(e),
                            None if e.current_fp == plumb_core::stale::DELETED => {
                                "deleted".into()
                            }
                            None => "changed".into(),
                        },
                        render::ack_command(e)
                    );
                    for line in render::passed_on_text_lines(e) {
                        entry.push('\n');
                        entry.push_str(&line);
                    }
                    entry
                })
                .collect(),
            command: "plumb stale".into(),
        });
    }
    // FR-027: the direct requirements of each changed address (the dependency, or the origin
    // of a passed-on pair), once per address, in entry order.
    let mut seen = std::collections::BTreeSet::new();
    let requirement_lines: Vec<String> = r
        .refused_by
        .unresolved
        .iter()
        .map(|e| (e.passed_on.as_ref().map_or(&e.dependency, |p| &p.origin), e))
        .filter(|(changed, _)| seen.insert(*changed))
        .flat_map(|(changed, e)| {
            e.requirements
                .iter()
                .map(move |q| format!("- {changed} requires {}", render::requirement_body(q)))
        })
        .collect();
    if !requirement_lines.is_empty() {
        blocks.push(Block {
            head: Some(
                "The changed dependencies must stay consistent with their direct requirements (current text):"
                    .to_string(),
            ),
            entries: requirement_lines,
            command: "plumb stale".into(),
        });
    }
    if !r.refused_by.findings.is_empty() {
        blocks.push(Block {
            head: Some(format!(
                "Fix the {} in files you changed:",
                render::plural(
                    r.refused_by.findings.len(),
                    "validation finding",
                    "validation findings"
                )
            )),
            entries: r
                .refused_by
                .findings
                .iter()
                .map(|f| format!("- fix: {}", render::finding_line(f)))
                .collect(),
            command: "plumb validate".into(),
        });
    }
    let (text, omitted) = cap(&head, &blocks);
    Reply {
        claude: Some(block(text)),
        truncated: omitted > 0,
        omitted,
        complete: run.complete,
        errors: vec![],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two truncated blocks with the same full-list command name it once in the notice.
    #[test]
    fn shared_command_is_named_once() {
        let block = |c: &str| Block {
            head: None,
            entries: (0..400)
                .map(|i| format!("entry {i:04} {}", "x".repeat(40)))
                .collect(),
            command: c.into(),
        };
        let (text, omitted) = cap(&[], &[block("plumb stale"), block("plumb stale")]);
        assert!(omitted > 0);
        assert!(
            text.lines()
                .last()
                .unwrap()
                .ends_with(" omitted. Full list: plumb stale"),
            "{}",
            text.lines().last().unwrap()
        );
    }

    /// One error that is too long for the one-line form: "1 error", not "1 errors".
    #[test]
    fn one_long_error_is_singular() {
        let long = "x".repeat(MAX_LINE + 10);
        let (text, omitted) = error_text("P: ", ".", ":", vec![long]);
        assert_eq!(omitted, 0);
        assert!(text.starts_with("P: 1 error:\n"), "{text}");
        let (text, _) = error_text("P: ", ".", ":", vec!["a".into(), "b".into()]);
        assert!(text.starts_with("P: 2 errors:\n"), "{text}");
    }
}
