//! `plumb impact <target> [--soft]` (US2, T056). `--changed` and `--baseline` belong to US3.

use std::io::Write;
use std::path::{Component, Path};

use plumb_core::impact::{ImpactRequest, impact};
use plumb_core::output::Envelope;

use crate::cli::{Cli, Format};
use crate::exit::Exit;
use crate::{Env, located_input_errors, render, resolve_root};

/// A target that names an existing file relative to the working directory (or absolute) is
/// turned into its corpus-relative path, so `plumb impact payment-terms.md` works from inside
/// `rules/`. Anything else is passed on unchanged (an ID, an address, or a corpus-relative
/// path given from the root).
pub(crate) fn corpus_relative(target: &str, cwd: &Path, root: &Path) -> String {
    let candidate = cwd.join(target);
    if !candidate.is_file() {
        return target.to_string();
    }
    let (Ok(file), Ok(root)) = (candidate.canonicalize(), root.canonicalize()) else {
        return target.to_string();
    };
    let Ok(rel) = file.strip_prefix(&root) else {
        return target.to_string();
    };
    let parts: Option<Vec<&str>> = rel
        .components()
        .map(|c| match c {
            Component::Normal(s) => s.to_str(),
            _ => None,
        })
        .collect();
    parts.map_or_else(|| target.to_string(), |p| p.join("/"))
}

/// FR-030: when `target` names an existing file outside the corpus root (relative to the
/// working directory, or absolute), the corpus root relative to the working directory.
fn outside_root(target: &str, cwd: &Path, root: &Path) -> Option<String> {
    let candidate = cwd.join(target);
    if !candidate.is_file() {
        return None;
    }
    let (file, root, cwd) = (
        candidate.canonicalize().ok()?,
        root.canonicalize().ok()?,
        cwd.canonicalize().ok()?,
    );
    (!file.starts_with(&root)).then(|| plumb_core::guide::relative_path(&root, &cwd))
}

/// The refusal of a target that is a file outside the corpus root states that, with the corpus
/// root relative to the working directory and a concrete fix (FR-030), instead of "no knowledge
/// file in the corpus". A result, not a path-resolution error: no absolute paths (Principle I).
pub(crate) fn explain_outside(
    refused: &mut Option<plumb_core::impact::TargetError>,
    target: &str,
    cwd: &Path,
    root: Option<&Path>,
) {
    let Some(r) = refused.as_mut().filter(|r| r.value == target) else {
        return;
    };
    let Some(root_rel) = root.and_then(|root| outside_root(target, cwd, root)) else {
        return;
    };
    r.message = format!(
        "`{target}` is a file outside the corpus root `{root_rel}` (both relative to the working directory)"
    );
    r.fix = format!(
        "pass a knowledge file below `{root_rel}`, a document ID or `<id>#<anchor>`; for a file of another corpus, pass --root <dir>"
    );
    r.suggestion = None;
}

/// Exit 0 when the impact was computed, 1 when the target was refused, 5 when any input could
/// not be read (contracts/cli.md).
pub fn run(cli: &Cli, env: &Env<'_>, target: &str, soft: bool, out: &mut dyn Write) -> i32 {
    let corpus = match crate::load_reading_notlinks(cli, env, out, false) {
        Ok(c) => c,
        Err(code) => return code,
    };
    let root = resolve_root(cli, env).ok();
    let given = target;
    let target = match &root {
        Some(root) => corpus_relative(target, &env.cwd, root),
        None => target.to_string(),
    };
    let mut i = impact(
        &corpus,
        &ImpactRequest {
            target: &target,
            soft,
        },
    );
    explain_outside(&mut i.result.refused, given, &env.cwd, root.as_deref());
    let errors = located_input_errors(cli, env, &i.errors, None);
    let code = Exit::most_severe([
        Exit::when(!corpus.input_errors.is_empty(), Exit::Input),
        Exit::when(i.result.refused.is_some(), Exit::Negative),
    ]);
    match cli.format {
        Format::Json => {
            let _ = write!(
                out,
                "{}",
                Envelope::new("impact", i.complete, &i.result, errors).to_json()
            );
        }
        Format::Text => {
            for line in render::impact_lines(&i.result) {
                let _ = writeln!(out, "{line}");
            }
            let mut errors = errors;
            errors.sort();
            for e in &errors {
                let _ = writeln!(out, "{}", render::error_line(e));
            }
            let _ = writeln!(out, "{}", render::impact_summary(&i));
            // 003 FR-026: what the result covers (a refused target has no result).
            if i.result.refused.is_none() {
                let _ = writeln!(out, "{}", render::DECLARED_ONLY);
            }
        }
    }
    code.code()
}

/// `plumb impact --changed <file> [--baseline <lock>]` (T088): exit 4 without a baseline (no
/// lock and no `--baseline`), 5 on any input error (including an unreadable baseline), 1 when the
/// target is refused, otherwise 0.
pub fn run_changed(
    cli: &Cli,
    env: &Env<'_>,
    target: &str,
    soft: bool,
    baseline: Option<&Path>,
    out: &mut dyn Write,
) -> i32 {
    let mut corpus = match crate::load_reading_notlinks(cli, env, out, false) {
        Ok(c) => c,
        Err(code) => return code,
    };
    if let Some(given) = baseline {
        match crate::fs::read_baseline(&env.cwd, given) {
            Ok(lock) => corpus.baseline = Some(lock),
            Err(errors) => corpus.input_errors.extend(errors),
        }
    }
    let root = resolve_root(cli, env).ok();
    let given = target;
    let target = match &root {
        Some(root) => corpus_relative(target, &env.cwd, root),
        None => target.to_string(),
    };
    let explicit_failed = baseline.is_some() && corpus.baseline.is_none();
    let mut i = plumb_core::impact::impact_changed(
        &corpus,
        &plumb_core::impact::ChangedRequest {
            target: &target,
            soft,
            fallback: false,
        },
    );
    explain_outside(&mut i.result.refused, given, &env.cwd, root.as_deref());
    if explicit_failed {
        // An unreadable explicit baseline is never replaced by the committed lock.
        i.result.changed.clear();
        i.result.direct.clear();
        i.result.transitive.clear();
        i.result.soft.clear();
        i.result.cycles.clear();
        i.result.mentions.clear();
        i.result.changed_against = Some("explicit");
        i.no_baseline = false;
        i.complete = false;
    }
    let mut errors = located_input_errors(cli, env, &i.errors, baseline);
    if i.no_baseline {
        errors.push(plumb_core::output::OutputError::new(
            "no-baseline",
            "no baseline: there is no plumb.lock and no --baseline; run `plumb lock` to create one"
                .into(),
        ));
    }
    let code = Exit::most_severe([
        Exit::when(!corpus.input_errors.is_empty(), Exit::Input),
        Exit::when(i.no_baseline, Exit::NoBaseline),
        Exit::when(i.result.refused.is_some(), Exit::Negative),
    ]);
    match cli.format {
        Format::Json => {
            let _ = write!(
                out,
                "{}",
                Envelope::new("impact", i.complete, &i.result, errors).to_json()
            );
        }
        Format::Text => {
            for line in render::impact_lines(&i.result) {
                let _ = writeln!(out, "{line}");
            }
            errors.sort();
            for e in &errors {
                let _ = writeln!(out, "{}", render::error_line(e));
            }
            let full = plumb_core::impact::Impact {
                result: i.result.clone(),
                complete: i.complete,
                errors: i.errors.clone(),
            };
            let _ = writeln!(out, "{}", render::impact_summary(&full));
            // 003 FR-026: what the result covers (a refused target has no result).
            if i.result.refused.is_none() {
                let _ = writeln!(out, "{}", render::DECLARED_ONLY);
            }
        }
    }
    code.code()
}
