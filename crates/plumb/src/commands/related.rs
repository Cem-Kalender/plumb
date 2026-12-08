//! `plumb related <subject> [--limit <n>]` and `plumb related --all [--limit <n>]` (010 US3,
//! FR-030–FR-037; contracts/cli.md): the advisory reading list of `plumb-related`, outside the
//! deterministic core (research R1: this file and `sections.rs` are the only commands that
//! use it). Reads `plumb.notlinks` as an advisory reader (its `related` records exclude pairs;
//! a malformed line makes the run incomplete, never an error). Never writes.
//!
//! Exit codes: 0 a list (possibly empty), 1 `related.no-subject`, 2 `related.usage` (a subject
//! with `--all`, or neither), 3 schema errors, 5 input errors.

use std::io::Write;

use plumb_core::output::Envelope;
use plumb_related::rank::{Candidate, Families, LinkHint, RelatedAllResult, RelatedResult};

use crate::cli::Cli;
use crate::exit::Exit;
use crate::render::esc;
use crate::{Env, located_input_errors};

/// Run `related`. `err` receives the `related.usage` message.
pub fn run(
    cli: &Cli,
    env: &Env<'_>,
    subject: Option<&str>,
    all: bool,
    limit: Option<usize>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let usage = match (subject, all) {
        (Some(_), true) => Some("plumb: --all takes no subject"),
        (None, false) => Some("plumb: related needs a subject or --all"),
        _ => None,
    };
    if let Some(message) = usage {
        let _ = writeln!(err, "{message}");
        return Exit::Usage.code();
    }
    let corpus = match crate::load_reading_notlinks(cli, env, out, false) {
        Ok(c) => c,
        Err(code) => return code,
    };
    match subject {
        Some(s) => {
            let run = plumb_related::related(&corpus, s, limit);
            let errors = located_input_errors(cli, env, &run.errors, None);
            let code = Exit::most_severe([
                Exit::when(!errors.is_empty(), Exit::Input),
                Exit::when(run.result.refused.is_some(), Exit::Negative),
            ]);
            let mut sorted = errors.clone();
            sorted.sort();
            crate::emit(
                cli,
                out,
                || Envelope::new("related", run.complete, &run.result, errors).to_json(),
                |out| {
                    if sorted.is_empty() {
                        for line in lines(&run.result) {
                            let _ = writeln!(out, "{line}");
                        }
                    }
                    for e in &sorted {
                        let _ = writeln!(out, "{}", crate::render::error_line(e));
                    }
                },
            );
            code.code()
        }
        None => {
            let run = plumb_related::related_all(&corpus, limit);
            let errors = located_input_errors(cli, env, &run.errors, None);
            let code = Exit::when(!errors.is_empty(), Exit::Input);
            let mut sorted = errors.clone();
            sorted.sort();
            crate::emit(
                cli,
                out,
                || Envelope::new("related", run.complete, &run.result, errors).to_json(),
                |out| {
                    if sorted.is_empty() {
                        for line in all_lines(&run.result) {
                            let _ = writeln!(out, "{line}");
                        }
                    }
                    for e in &sorted {
                        let _ = writeln!(out, "{}", crate::render::error_line(e));
                    }
                },
            );
            code.code()
        }
    }
}

/// The text of one subject's list (contracts/cli.md): one block per entry (`<n>  <score>
/// <path>  <address or unanchored heading>`, then the anchor command of an unanchored entry
/// and the families with their rank and reasons, indented), then the counts and the command
/// forms.
pub fn lines(r: &RelatedResult) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(x) = &r.refused {
        out.push(format!("refused: {} \"{}\"", x.rule, esc(&x.value)));
        out.push(format!("  {}", esc(&x.hint)));
        return out;
    }
    if r.entries.is_empty() {
        let subject = r.subject.as_ref().map_or("", |s| s.address.as_str());
        out.push(format!("plumb related: no candidates for {subject}"));
    }
    for (i, e) in r.entries.iter().enumerate() {
        out.extend(entry_block(
            &format!("{}  {}  ", i + 1, e.score),
            &e.candidate,
            &e.families,
        ));
    }
    out.extend(footer(
        r.excluded.linked,
        r.excluded.notlinked,
        r.omitted,
        &r.link_hint,
    ));
    out
}

/// The text of `--all` (contracts/cli.md): one block per pair, the subject end first, the
/// reasons of the winning side.
pub fn all_lines(r: &RelatedAllResult) -> Vec<String> {
    let mut out = Vec::new();
    if r.pairs.is_empty() {
        out.push("plumb related: no candidate pairs".to_string());
    }
    for (i, p) in r.pairs.iter().enumerate() {
        out.extend(entry_block(
            &format!(
                "{}  {}  {} ({}) → ",
                i + 1,
                p.score,
                esc(p.subject.path.as_str()),
                esc(&p.subject.id)
            ),
            &p.candidate,
            &p.families,
        ));
    }
    out.extend(footer(
        r.excluded.linked,
        r.excluded.notlinked,
        r.omitted,
        &r.link_hint,
    ));
    out
}

fn entry_block(lead: &str, c: &Candidate, families: &Families) -> Vec<String> {
    let mut out = Vec::new();
    let place = match (&c.address, &c.within) {
        (Some(a), _) => esc(a),
        (None, within) => format!(
            "(unanchored \"{}\" in {}, line {})",
            esc(c.heading.as_deref().unwrap_or_default()),
            esc(within.as_deref().unwrap_or_default()),
            c.lines[0]
        ),
    };
    out.push(format!("{lead}{}  {place}", esc(c.path.as_str())));
    if let Some(cmd) = &c.anchor_command {
        out.push(format!("   anchor: {}", esc(cmd)));
    }
    if let Some(hint) = &c.anchor_hint {
        out.push(format!(
            "   anchor: {}  (choose a name: the heading has no ASCII name)",
            esc(hint)
        ));
    }
    let fams: Vec<String> = families
        .iter()
        .map(|(name, f)| {
            format!(
                "{name} #{}: {}",
                f.rank,
                f.reasons
                    .iter()
                    .map(|r| esc(r))
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        })
        .collect();
    out.push(format!("   {}", fams.join("   ")));
    out
}

fn footer(linked: usize, notlinked: usize, omitted: usize, hint: &LinkHint) -> Vec<String> {
    vec![
        format!("excluded: {linked} linked, {notlinked} not related   omitted: {omitted}"),
        format!("link:    {}", hint.link),
        format!("reject:  {}", esc(&hint.notlink)),
    ]
}
