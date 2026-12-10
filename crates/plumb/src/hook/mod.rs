//! The hook logic shared by every agent host (002 US5, contracts/cli.md "Claude Code hook
//! adapters", research R11; spec 005 research R5).
//!
//! Translation only: a host module (`hosts/`) parses the hook's stdin into a [`HookInput`];
//! this module calls the core operations that `impact --changed` and `lock` use and returns the
//! texts and the outcome as a [`HookOutput`]; the host module renders that in its own JSON.
//! Every decision (what changed, what is affected, what is unresolved, which files are touched,
//! whether to lock) is the core's. What the hooks add is presentation: the 9,000-character cap
//! with its mandatory truncation line, the three options in every block reason, and reporting
//! every error inside the output (the hooks always exit 0; a host would treat other codes as
//! "let the agent finish").

pub mod hosts;

use std::path::{Component, Path, PathBuf};

use crate::context::lexical;

use plumb_core::Corpus;
use plumb_core::output::OutputError;

use crate::render;

/// Claude Code caps `additionalContext` at 10,000 characters; plumb stays below with room for
/// the truncation notice.
pub const CAP: usize = 9_000;

/// What a hook's stdin says, host-independently (data-model.md `HookInput`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HookInput {
    /// Post-edit only: the edited paths from the host's documented fields, in order (empty:
    /// nothing to say).
    pub edited: Vec<String>,
    /// The payload's working directory where the host documents one for relative edited paths;
    /// `None`: the process working directory (as for Claude Code).
    pub cwd: Option<PathBuf>,
}

/// What the hook logic returns for a host to render (data-model.md `HookOutput`, research R5).
#[derive(Debug, Default)]
pub struct HookOutput {
    /// Post-edit context, or the block reason (capped).
    pub agent_text: Option<String>,
    /// The message for the user: waiting on the user, caveats.
    pub user_text: Option<String>,
    /// Finishing refused (stop): `agent_text` is the reason.
    pub block: bool,
    /// The version notice when there was no text to put it in front of (`apply_notice`); the
    /// host renders it where it can, or not at all.
    pub notice: Option<String>,
    pub truncated: bool,
    pub omitted: usize,
    pub complete: bool,
    pub errors: Vec<OutputError>,
    /// Stop only: the completion outcome (`None` on errors).
    pub outcome: Option<plumb_core::completion::Outcome>,
}

/// The longest line the adapters print; a longer line (a huge path or message) is clipped with
/// `…`. Together with the few fixed head lines this bounds the part that is always kept.
pub const MAX_LINE: usize = 500;

/// The characters of `line` that count against [`MAX_LINE`]: 009 FR-001's setup sentence of a
/// `no-corpus` error never counts and is never clipped, so every channel keeps it.
fn visible_len(line: &str) -> usize {
    let n = line.chars().count();
    if line.contains(crate::context::NO_CORPUS_SETUP) {
        n - crate::context::NO_CORPUS_SETUP.chars().count()
    } else {
        n
    }
}

fn clip(line: &str) -> String {
    if visible_len(line) <= MAX_LINE {
        return line.to_string();
    }
    if let Some(at) = line.find(crate::context::NO_CORPUS_SETUP) {
        // Clip the text before the sentence; the sentence and what follows it stay.
        let (head, tail) = line.split_at(at);
        let rest = tail.chars().count() - crate::context::NO_CORPUS_SETUP.chars().count();
        let keep = MAX_LINE.saturating_sub(1 + rest);
        let mut s: String = head.chars().take(keep).collect();
        s.push('…');
        s.push_str(tail);
        return s;
    }
    let mut s: String = line.chars().take(MAX_LINE - 1).collect();
    s.push('…');
    s
}

/// Every line of a multi-line entry (a pair with its diff) clipped to [`MAX_LINE`].
fn clip_lines(entry: &str) -> String {
    entry.split('\n').map(clip).collect::<Vec<_>>().join("\n")
}

/// The most characters of one change's diff lines in hook output (002 research R6); a longer
/// diff is cut at whole lines and ends with a notice naming `plumb stale --format json`. Keeps
/// one large section from filling the whole [`CAP`].
pub const DIFF_CHARS: usize = 1_500;

/// `first` followed by the old → new lines of `c`, each indented by two spaces, cut at
/// [`DIFF_CHARS`].
fn with_change(first: String, c: &plumb_core::output::TextChange) -> String {
    with_lines(first, &render::change_lines(c))
}

/// `first` followed by `lines`, each indented by two spaces, cut at [`DIFF_CHARS`].
fn with_lines(first: String, lines: &[String]) -> String {
    let mut out = first;
    let mut used = 0;
    for (i, l) in lines.iter().enumerate() {
        let l = clip(&format!("  {l}"));
        let n = l.chars().count() + 1;
        if used + n > DIFF_CHARS {
            out.push_str(&format!(
                "\n  plumb: diff cut, {} omitted. Full text: plumb stale --format json",
                render::plural(lines.len() - i, "more line", "more lines")
            ));
            break;
        }
        used += n;
        out.push('\n');
        out.push_str(&l);
    }
    out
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
    cap_within(head, blocks, CAP)
}

/// [`cap`] with `budget` characters instead of [`CAP`] (010 research R11: the post-edit hook
/// keeps room for its fixed tail of pointer lines).
fn cap_within(head: &[String], blocks: &[Block], budget: usize) -> (String, usize) {
    let len = |s: &str| s.chars().count();
    let head: Vec<String> = head.iter().map(|h| clip(h)).collect();
    let blocks: Vec<(Option<String>, Vec<String>, String)> = blocks
        .iter()
        .map(|b| {
            (
                b.head.as_deref().map(clip),
                b.entries.iter().map(|e| clip_lines(e)).collect(),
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
    if len(&whole) <= budget {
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
            if used + 1 + len(e) + reserve > budget {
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
    if len(&text) > budget {
        // Unreachable with short fixed heads; kept so the cap holds by construction.
        text = text.chars().take(budget).collect();
    }
    (text, omitted)
}

/// The commands in order, each named once even when several blocks share it.
fn once(v: Vec<&str>) -> Vec<&str> {
    let mut seen = std::collections::BTreeSet::new();
    v.into_iter().filter(|c| seen.insert(*c)).collect()
}

/// 003 (contracts/cli.md, research R9): the line that ends the post-edit dependents block.
pub const DECLARED_ONLY: &str = render::DECLARED_ONLY;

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
        && visible_len(one) <= MAX_LINE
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

impl HookOutput {
    /// 002 FR-046: the version notice as the first line of the agent text, else of the user
    /// text; with neither, kept in `notice` for the host to render.
    pub fn apply_notice(&mut self, notice: &str) {
        let prepend = |t: &mut String| *t = format!("{notice}\n{t}");
        if let Some(t) = &mut self.agent_text {
            prepend(t);
        } else if let Some(t) = &mut self.user_text {
            prepend(t);
        } else {
            self.notice = Some(notice.to_string());
        }
    }
}

fn post_error(lines: Vec<String>, errors: Vec<OutputError>) -> HookOutput {
    let (text, omitted) = error_text(
        "plumb: ERROR — impact could not be computed: ",
        "",
        ":",
        lines,
    );
    HookOutput {
        agent_text: Some(text),
        truncated: omitted > 0,
        omitted,
        complete: false,
        errors,
        ..HookOutput::default()
    }
}

/// The post-edit hook: the edited file's impact, findings, old → new text, requirements and
/// mentions (002 US5). `input` is the host's parsed stdin, or the input error to report. When one
/// tool call edited several files (a Codex patch, spec 005 FR-011), the text of each corpus file
/// follows the previous one in input order, and the cap applies once to all of them.
pub fn post_edit(
    cli: &crate::cli::Cli,
    env: &crate::Env<'_>,
    input: Result<HookInput, String>,
) -> HookOutput {
    let input = match input {
        Ok(i) => i,
        Err(e) => return post_error(vec![e], vec![]),
    };
    let silent = || HookOutput {
        complete: true,
        ..HookOutput::default()
    };
    if input.edited.is_empty() {
        return silent();
    }
    let (root, mut corpus) = match load(cli, env) {
        Ok(x) => x,
        Err(errors) => return post_error(error_lines(&errors), errors),
    };
    // 006 FR-025 (b): read for the mention block only; problems never block the hook.
    crate::fs::load_notlinks(&root, &mut corpus, false);
    let cwd = input.cwd.as_deref().unwrap_or(&env.cwd);
    // The edited paths below the corpus root, each once, in input order.
    let mut seen = std::collections::BTreeSet::new();
    let rels: Vec<String> = input
        .edited
        .iter()
        .filter_map(|f| corpus_path(f, cwd, &root))
        .filter(|r| seen.insert(r.clone()))
        .collect();
    if rels.is_empty() {
        return silent();
    }
    let input_errors = crate::located_input_errors(cli, env, &corpus.input_errors, None);
    if !input_errors.is_empty() {
        return post_error(error_lines(&input_errors), input_errors);
    }
    // Only corpus files (not outside the include patterns, excluded, deleted or not markdown).
    let rels: Vec<String> = rels
        .into_iter()
        .filter(|rel| {
            plumb_core::model::RelPath::new(rel).is_ok_and(|p| corpus.files().contains_key(&p))
        })
        .collect();
    if rels.is_empty() {
        return silent();
    }
    let parsed = corpus.parse();
    let mut head = Vec::new();
    let mut blocks = Vec::new();
    let mut complete = true;
    for (i, rel) in rels.iter().enumerate() {
        let (h, b, c) = file_text(&corpus, &parsed, rel);
        if i == 0 {
            head = h;
        } else {
            // A later file's fixed lines stay where they are, and are always kept.
            blocks.extend(h.into_iter().map(|line| Block {
                head: Some(line),
                entries: Vec::new(),
                command: String::new(),
            }));
        }
        blocks.extend(b);
        complete &= c;
    }
    // 010 FR-027 (research R11): one static pointer line per edited document with a usable ID,
    // in input order, as a fixed tail after the capped text; the cap leaves room for it.
    let ids: Vec<String> = rels
        .iter()
        .filter_map(|rel| usable_id(&parsed, rel))
        .collect();
    let pointers = pointer_lines(&ids);
    let tail: usize = pointers.iter().map(|l| l.chars().count() + 1).sum();
    let (mut text, omitted) = cap_within(&head, &blocks, CAP.saturating_sub(tail));
    for line in &pointers {
        if !text.is_empty() {
            text.push('\n');
        }
        text.push_str(line);
    }
    HookOutput {
        agent_text: Some(text),
        truncated: omitted > 0,
        omitted,
        complete,
        ..HookOutput::default()
    }
}

/// 010 FR-027: the advisory line naming the command that ranks semantic candidates for `id`.
/// Static text: nothing is computed for it.
pub fn pointer_line(id: &str) -> String {
    format!("Semantic candidates: `plumb related {id}` (skill `discover`).")
}

/// 010 FR-027 (research R11): the most characters the pointer lines (each with its line break)
/// may take, a quarter of [`CAP`]; beyond it one summary line replaces them.
pub const POINTER_SHARE: usize = CAP / 4;

/// The pointer lines for the edited documents `ids`, in input order: one line each, or, when
/// those would take more than [`POINTER_SHARE`], one line naming the command for all of them.
fn pointer_lines(ids: &[String]) -> Vec<String> {
    let lines: Vec<String> = ids.iter().map(|id| pointer_line(id)).collect();
    let len: usize = lines.iter().map(|l| l.chars().count() + 1).sum();
    if len <= POINTER_SHARE {
        return lines;
    }
    let which = match ids.len() {
        1 => "the one edited document".to_string(),
        n => format!("each of the {n} edited documents"),
    };
    vec![format!(
        "Semantic candidates: `plumb related <id>` for {which} (skill `discover`)."
    )]
}

/// The ID of the document at `rel` when it is usable: declared once, so it names a graph node.
fn usable_id(parsed: &plumb_core::Parsed, rel: &str) -> Option<String> {
    let path = plumb_core::model::RelPath::new(rel).ok()?;
    let doc = parsed.documents.iter().find(|d| d.path == path)?;
    let address = doc.file_address()?;
    let g = &parsed.graph;
    (g.node(&address).is_some() && !g.is_ambiguous(&address)).then(|| address.to_string())
}

/// One edited corpus file's post-edit text, uncapped: its fixed head lines, its blocks, and
/// whether its impact run was complete.
fn file_text(
    corpus: &Corpus,
    parsed: &plumb_core::Parsed,
    rel: &str,
) -> (Vec<String>, Vec<Block>, bool) {
    let run = plumb_core::impact::impact_changed_parsed(
        corpus,
        parsed,
        &plumb_core::impact::ChangedRequest {
            target: rel,
            soft: false,
            fallback: true,
        },
    );
    let r = &run.result;
    let mut head = Vec::new();
    // 012 FR-045 (contracts/cli.md "Post-edit hook"): an edited generated file's block starts by
    // saying so.
    if plumb_core::model::RelPath::new(rel).is_ok_and(|p| corpus.is_generated(&p)) {
        head.push(format!(
            "{} is generated ([corpus] generated in plumb.toml): a regeneration overwrites this edit; change the source it is generated from.",
            render::esc(rel)
        ));
    }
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
    // 002 FR-016: old → new text of what the edit changed, for every changed address of this
    // file that a stale pair reports (against the committed lock). Before the dependents: a
    // long dependent list must not push the diffs out of the cap.
    let changes = plumb_core::text_change::changes_in_file(
        corpus,
        parsed,
        &plumb_core::model::RelPath::new(rel).expect("a corpus file path"),
    );
    if !changes.is_empty() {
        blocks.push(Block {
            head: Some(format!(
                "plumb: what changed in {rel} since the last lock (old → new):"
            )),
            entries: changes
                .iter()
                .map(|c| {
                    let lines = render::change_lines(c);
                    with_lines(format!("- {}", lines[0]), &lines[1..])
                })
                .collect(),
            command: "plumb stale --format json".into(),
        });
    }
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
    // 003 (contracts/cli.md): the dependents block ends with the declared-only line.
    blocks.push(Block {
        head: Some(DECLARED_ONLY.to_string()),
        entries: Vec::new(),
        command: String::new(),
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
                .map(|e| render::requirement_line("direct", e))
                .collect(),
            command: format!("plumb requirements {rel}"),
        });
    }
    // 003 FR-010: advisory, after the results are final. The last block, so the cap cuts its
    // entries before the dependents and requirements.
    let rel_path = plumb_core::model::RelPath::new(rel).expect("a corpus file path");
    let items = if r.changed_against == Some("none") {
        r.changed.iter().cloned().collect()
    } else {
        plumb_core::mentions::innermost_items(parsed, &r.changed)
    };
    let plumb_core::mentions::PostEditMentions {
        outbound,
        inbound,
        undefined,
        ambiguous_paths,
        unresolved_paths,
        not_a_candidate,
    } = plumb_core::mentions::post_edit_block(corpus, parsed, &rel_path, &items);
    // 006 FR-025 (b): a malformed `plumb.notlinks` line: one notice line in the mention block,
    // and the output is incomplete (dismissed mentions may be listed).
    let (problems, notlinks_ok) = plumb_core::notlinks::advisory_state(corpus);
    if !notlinks_ok {
        let first = problems.iter().find(|p| p.is_malformed());
        blocks.push(Block {
            head: Some(format!(
                "plumb: plumb.notlinks is malformed{}, so mentions recorded as not a link may be listed below; fix it by hand (plumb mentions shows the problems).",
                first
                    .and_then(|p| p.line)
                    .map(|l| format!(" (line {l})"))
                    .unwrap_or_default()
            )),
            entries: Vec::new(),
            command: String::new(),
        });
    }
    if !outbound.is_empty() || !inbound.is_empty() {
        blocks.push(Block {
            head: Some(
                "Named without a declared reference (advisory; link it, mark it as a plain mention, or record that it is not a link):"
                    .to_string(),
            ),
            entries: outbound
                .iter()
                .chain(&inbound)
                .map(|m| {
                    // 012 FR-030: the other-candidate lines after the entry's first line.
                    let others: String = render::other_candidate_lines(m)
                        .iter()
                        .map(|l| format!("\n{l}"))
                        .collect();
                    // 012 FR-045: no `link:` or `or mark:` line for a mention in a generated file.
                    let link: String = m
                        .link_command
                        .as_ref()
                        .map(|l| format!("\n  link: {}", render::esc(l)))
                        .unwrap_or_default();
                    let mark: String = m
                        .marker
                        .as_ref()
                        .map(|k| format!("\n  or mark: {k}"))
                        .unwrap_or_default();
                    format!(
                        "- {}:{} {} names {}{others}{link}{mark}\n  or not a link: {}",
                        render::esc(m.path.as_str()),
                        m.line,
                        m.source,
                        m.target,
                        render::esc(&m.notlink_command)
                    )
                })
                .collect(),
            command: "plumb mentions".into(),
        });
    }
    // 006 FR-036: the undefined citations in the edited file only (never inbound ones), under
    // the same cap.
    if !undefined.is_empty() {
        blocks.push(Block {
            head: Some(
                "Cites keys that no register defines (advisory unless the numbering makes them findings; define the key, correct the citation, or record that it is intentional):"
                    .to_string(),
            ),
            entries: undefined
                .iter()
                .map(|u| {
                    let mut e = format!(
                        "- {}:{} {} cites {} (numbering {}), not defined",
                        render::esc(u.path.as_str()),
                        u.line,
                        u.source,
                        render::esc(&u.text),
                        u.numbering
                    );
                    if !u.hint.is_empty() {
                        let hint: Vec<String> = u.hint.iter().map(|h| render::esc(h)).collect();
                        e.push_str(&format!("; nearest defined: {}", hint.join(", ")));
                    }
                    if let Some(c) = &u.notlink_command {
                        e.push_str(&format!("\n  or intentional: {}", render::esc(c)));
                    }
                    e
                })
                .collect(),
            command: "plumb mentions".into(),
        });
    }
    // 008 FR-012: the open unresolved paths in the edited file only, after its undefined
    // citations and before its ambiguous paths, under the same cap.
    if !unresolved_paths.is_empty() {
        let strict =
            corpus.schema.mentions.unresolved_paths == plumb_core::schema::PathRule::Finding;
        blocks.push(Block {
            head: Some(
                if strict {
                    "Paths that name no file of the knowledge base (validation errors; correct the path or create the file):"
                } else {
                    "Paths that name no file of the knowledge base (advisory; correct the path, create the file, or record that it is not a link):"
                }
                .to_string(),
            ),
            entries: unresolved_paths
                .iter()
                .map(|u| {
                    let mut e = format!(
                        "- {}:{} unresolved path {} ({})",
                        render::esc(u.path.as_str()),
                        u.line,
                        render::esc(&u.text),
                        u.source
                    );
                    if let Some(h) = &u.hint {
                        e.push_str(&format!("; closest: {}", render::esc(h)));
                    }
                    // 011 FR-012: the `matches` line before the not-a-link line.
                    if let Some(m) = render::matches_line(&u.matches) {
                        e.push('\n');
                        e.push_str(&m);
                    }
                    if let Some(c) = &u.notlink_command {
                        e.push_str(&format!("\n  or not a link: {}", render::esc(c)));
                    }
                    e
                })
                .collect(),
            command: "plumb mentions".into(),
        });
    }
    // 012 FR-033: the edited file's `not-a-candidate` markers, after its unresolved paths.
    if !not_a_candidate.is_empty() {
        blocks.push(Block {
            head: Some(
                "Mention markers that name no file their block's paths can name (advisory):"
                    .to_string(),
            ),
            entries: not_a_candidate
                .iter()
                .map(|u| format!("- {}", render::not_a_candidate_line(u)))
                .collect(),
            command: "plumb mentions".into(),
        });
    }
    // 008 FR-005: the ambiguous paths in the edited file only (never those of other files that
    // name it as a candidate), after its undefined citations, under the same cap.
    if !ambiguous_paths.is_empty() {
        blocks.push(Block {
            head: Some(format!(
                "Paths that name this file first and other files further out ({}; write the path from the corpus root with `/` or relative to this file with `./`, or name the meant document with a mention marker in the same block):",
                if corpus.schema.mentions.unresolved_paths
                    == plumb_core::schema::PathRule::Finding
                {
                    "validation errors"
                } else {
                    "advisory"
                }
            )),
            entries: ambiguous_paths
                .iter()
                .map(|a| {
                    format!(
                        "- {}:{} ambiguous path {} ({}): {}",
                        render::esc(a.path.as_str()),
                        a.line,
                        render::esc(&a.text),
                        a.source,
                        render::ambiguous_path_candidates(a)
                    )
                })
                .collect(),
            command: "plumb mentions".into(),
        });
    }
    (head, blocks, run.complete && notlinks_ok)
}

fn stop_error(lines: Vec<String>, errors: Vec<OutputError>) -> HookOutput {
    let (text, omitted) = error_text(
        "plumb could not check completion: ",
        ". Fix the error; the stop stays blocked until plumb can check completion.",
        " (below). Fix the errors; the stop stays blocked until plumb can check completion:",
        lines,
    );
    HookOutput {
        agent_text: Some(text),
        block: true,
        truncated: omitted > 0,
        omitted,
        complete: false,
        errors,
        ..HookOutput::default()
    }
}

/// A command argument as the agent can paste it into a POSIX shell: as is when it has only
/// safe characters, otherwise in single quotes.
pub fn sh(arg: &str) -> String {
    let safe = !arg.is_empty()
        && arg
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._/#:@+=,-".contains(c));
    if safe {
        arg.to_string()
    } else {
        format!("'{}'", arg.replace('\'', "'\\''"))
    }
}

fn origin_arg(e: &plumb_core::stale::StaleEntry) -> String {
    e.passed_on
        .as_ref()
        .map(|p| format!(" --origin {}", p.origin))
        .unwrap_or_default()
}

/// Why the pair is stale, short: `changed` / `deleted`, or for a passed-on pair (002 FR-020)
/// the review reason ([`render::stale_why`]).
fn change_word(e: &plumb_core::stale::StaleEntry) -> String {
    match &e.passed_on {
        Some(_) => render::stale_why(e),
        None if e.current_fp == plumb_core::stale::DELETED => "deleted".into(),
        None => "changed".into(),
    }
}

fn finding_escalate_command(f: &plumb_core::validate::finding::Finding) -> String {
    format!(
        "plumb escalate --finding {} --rule {} --value {} --question \"…\"",
        sh(f.path.as_str()),
        f.rule.as_str(),
        sh(&f.value)
    )
}

/// The user-facing list of caveats of acknowledgements added since the last lock (FR-012,
/// FR-039, research R8), as a capped block.
fn caveat_block(caveats: &[plumb_core::acks::Ack]) -> Option<Block> {
    (!caveats.is_empty()).then(|| Block {
        head: Some("plumb: caveats of acknowledgements added since the last lock:".to_string()),
        entries: caveats
            .iter()
            .map(|a| {
                format!(
                    "- {} on {}: {}",
                    a.dependent,
                    a.dependency,
                    render::esc(a.caveat.as_deref().unwrap_or_default())
                )
            })
            .collect(),
        command: "the caveat fields in plumb.acks".into(),
    })
}

/// FR-027: the direct requirements, with text, of each changed address of the unresolved pairs
/// (the dependency, or the origin of a passed-on pair), once per address, in entry order.
fn requirements_block(unresolved: &[plumb_core::stale::StaleEntry]) -> Option<Block> {
    let mut seen = std::collections::BTreeSet::new();
    let entries: Vec<String> = unresolved
        .iter()
        .map(|e| (e.passed_on.as_ref().map_or(&e.dependency, |p| &p.origin), e))
        .filter(|(changed, _)| seen.insert(*changed))
        .flat_map(|(changed, e)| {
            e.requirements
                .iter()
                .map(move |q| format!("- {changed} requires {}", render::requirement_body(q)))
        })
        .collect();
    (!entries.is_empty()).then(|| Block {
        head: Some(
            "The changed dependencies must stay consistent with their direct requirements (current text):"
                .to_string(),
        ),
        entries,
        command: "plumb stale".into(),
    })
}

/// The stop hook (002 FR-010–FR-012; contracts/cli.md; research R7): translation of the
/// completion check, which is `plumb lock`'s rule (core).
/// - complete: the lock is written (atomically); no text, or a user text listing the caveats of
///   acknowledgements added since the last lock.
/// - waiting on the user: no lock; a user text with every escalated item and its question (and
///   the new caveats), and no block, so the stop proceeds and the agent's own final message is
///   kept.
/// - blocked: a block with the options in FR-011 order, the unresolved pairs, the findings, and
///   one line naming the escalated items as waiting on the user.
pub fn stop(
    cli: &crate::cli::Cli,
    env: &crate::Env<'_>,
    input: Result<HookInput, String>,
) -> HookOutput {
    use plumb_core::completion::Outcome;
    if let Err(e) = input {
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
    let r = &run.result;
    let outcome = r.outcome();
    let caveats = plumb_core::completion::new_caveats(&corpus);
    if outcome == Outcome::Complete {
        let Some(text) = &run.text else {
            return stop_error(vec!["the lock text is missing".into()], vec![]);
        };
        // 002 US2: the snapshot is written together with the lock.
        let snapshot = run.snapshot.as_deref().unwrap_or_default();
        if let Err((_, m)) = crate::fs::write_lock_files(&root, text, snapshot) {
            return stop_error(vec![m], vec![]);
        }
    }
    let message = completion_message(&Items {
        outcome,
        unresolved: &r.refused_by.unresolved,
        findings: &r.refused_by.findings,
        escalated: &r.refused_by.escalated,
        escalated_findings: &r.refused_by.escalated_findings,
        caveats: &caveats,
    });
    let mut output = HookOutput {
        complete: run.complete,
        outcome: Some(outcome),
        ..HookOutput::default()
    };
    if let Some(m) = message {
        output.truncated = m.omitted > 0;
        output.omitted = m.omitted;
        output.block = m.block;
        if m.block {
            output.agent_text = Some(m.text);
        } else {
            output.user_text = Some(m.text);
        }
    }
    output
}

/// The items of a completion check (002 FR-010): what the stop hook shows and `plumb check`
/// prints (FR-034, SC-011).
pub struct Items<'a> {
    pub outcome: plumb_core::completion::Outcome,
    pub unresolved: &'a [plumb_core::stale::StaleEntry],
    pub findings: &'a [plumb_core::validate::finding::Finding],
    pub escalated: &'a [plumb_core::stale::StaleEntry],
    pub escalated_findings: &'a [plumb_core::validate::finding::Finding],
    /// Caveats of acknowledgements added since the last lock (research R8).
    pub caveats: &'a [plumb_core::acks::Ack],
}

impl<'a> Items<'a> {
    pub fn of(c: &'a plumb_core::completion::Completion) -> Items<'a> {
        Items {
            outcome: c.outcome,
            unresolved: &c.unresolved,
            findings: &c.findings,
            escalated: &c.escalated_pairs,
            escalated_findings: &c.escalated_findings,
            caveats: &c.new_caveats,
        }
    }
}

/// The completion message, capped at [`CAP`]: for `blocked` the block reason for the agent,
/// otherwise the message for the user (`None`: nothing to say, i.e. complete without new
/// caveats).
pub struct Message {
    pub block: bool,
    pub text: String,
    pub omitted: usize,
}

/// The completion message of `items` (FR-010–FR-012): shared by the stop hook and `plumb check`.
pub fn completion_message(items: &Items<'_>) -> Option<Message> {
    use plumb_core::completion::Outcome;
    let message = |block: bool, (text, omitted): (String, usize)| {
        Some(Message {
            block,
            text,
            omitted,
        })
    };
    match items.outcome {
        Outcome::Complete => {
            caveat_block(items.caveats).and_then(|b| message(false, cap(&[], &[b])))
        }
        Outcome::WaitingOnUser => {
            let n = items.escalated.len() + items.escalated_findings.len();
            let head = vec![format!(
                "plumb: waiting on your decision — the agent escalated {} to you. plumb lock and the CI checks keep failing until each one is updated, acknowledged or fixed:",
                render::plural(n, "item", "items")
            )];
            let mut blocks = vec![];
            if !items.escalated.is_empty() {
                blocks.push(Block {
                    head: None,
                    entries: items
                        .escalated
                        .iter()
                        .map(|e| {
                            with_change(
                                format!(
                                    "- {} depends on {} ({}): {}",
                                    e.dependent,
                                    e.dependency,
                                    change_word(e),
                                    render::esc(e.question.as_deref().unwrap_or_default())
                                ),
                                &e.change,
                            )
                        })
                        .collect(),
                    command: "plumb stale".into(),
                });
            }
            if !items.escalated_findings.is_empty() {
                blocks.push(Block {
                    head: None,
                    entries: items
                        .escalated_findings
                        .iter()
                        .map(|f| {
                            format!(
                                "- {}:{}: {} [{}]: {}",
                                render::esc(f.path.as_str()),
                                f.line,
                                f.rule.as_str(),
                                render::esc(&f.value),
                                render::esc(f.escalation_question.as_deref().unwrap_or_default())
                            )
                        })
                        .collect(),
                    command: "plumb validate".into(),
                });
            }
            blocks.extend(caveat_block(items.caveats));
            message(false, cap(&head, &blocks))
        }
        Outcome::Blocked => {
            let mut head = vec!["plumb: you cannot finish yet.".to_string()];
            if !items.unresolved.is_empty() {
                head.push("For each unresolved stale dependent below, in this order: (1) update the dependent; (2) acknowledge it only if it still holds, with a true reason: plumb ack <dependent> --on <dependency> --reason \"…\"; (3) if the decision belongs to the user, escalate it with the question for the user: plumb escalate <dependent> --on <dependency> --question \"…\".".to_string());
            }
            if !items.findings.is_empty() {
                head.push("For each validation finding below: (1) fix it; or (2) if only the user can decide, escalate it with the question for the user: plumb escalate --finding <path> --rule <rule> --value <value> --question \"…\".".to_string());
            }
            let mut blocks = Vec::new();
            if !items.unresolved.is_empty() {
                let n = items.unresolved.len();
                blocks.push(Block {
                    head: Some(format!(
                        "{}: {} hard dependency changed since the last lock.",
                        render::plural(
                            n,
                            "unresolved stale dependent",
                            "unresolved stale dependents"
                        ),
                        if n == 1 { "its" } else { "their" }
                    )),
                    entries: items.unresolved
                        .iter()
                        .map(|e| {
                            with_change(
                                format!(
                                    "- {d} depends on {on} ({c}): {ack} | plumb escalate {d} --on {on}{o} --question \"…\"",
                                    d = e.dependent,
                                    on = e.dependency,
                                    c = change_word(e),
                                    ack = render::ack_command(e),
                                    o = origin_arg(e),
                                ),
                                &e.change,
                            )
                        })
                        .collect(),
                    command: "plumb stale".into(),
                });
            }
            blocks.extend(requirements_block(items.unresolved));
            if !items.findings.is_empty() {
                blocks.push(Block {
                    head: Some(format!(
                        "Fix the {} in files you changed:",
                        render::plural(
                            items.findings.len(),
                            "validation finding",
                            "validation findings"
                        )
                    )),
                    entries: items
                        .findings
                        .iter()
                        .map(|f| {
                            format!(
                                "- fix: {} | {}",
                                render::finding_line(f),
                                finding_escalate_command(f)
                            )
                        })
                        .collect(),
                    command: "plumb validate".into(),
                });
            }
            let waiting: Vec<String> = items
                .escalated
                .iter()
                .map(|e| format!("{} on {}{}", e.dependent, e.dependency, origin_arg(e)))
                .chain(items.escalated_findings.iter().map(|f| {
                    format!(
                        "{} {} [{}]",
                        render::esc(f.path.as_str()),
                        f.rule.as_str(),
                        render::esc(&f.value)
                    )
                }))
                .collect();
            if !waiting.is_empty() {
                blocks.push(Block {
                    head: Some(format!(
                        "Already escalated, waiting on the user (not for you to resolve): {}.",
                        waiting.join("; ")
                    )),
                    entries: vec![],
                    command: "plumb stale".into(),
                });
            }
            message(true, cap(&head, &blocks))
        }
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

    /// 009 FR-001: the setup sentence of a `no-corpus` error is never clipped or counted; the
    /// text before it is clipped instead.
    #[test]
    fn the_setup_sentence_survives_clipping() {
        use crate::context::NO_CORPUS_SETUP;
        let short = format!("error (no-corpus): x{NO_CORPUS_SETUP}");
        assert_eq!(clip(&short), short);
        let long = format!(
            "error (no-corpus): {}{NO_CORPUS_SETUP}. Fix it.",
            "x".repeat(600)
        );
        let clipped = clip(&long);
        assert!(
            clipped.ends_with(&format!("…{NO_CORPUS_SETUP}. Fix it.")),
            "{clipped}"
        );
        assert_eq!(visible_len(&clipped), MAX_LINE);
    }

    /// 010 FR-027: the pointer lines while they fit in a quarter of the cap; one more and a
    /// single summary line replaces them.
    #[test]
    fn pointer_lines_fall_back_to_one_line_past_the_share() {
        let id = |i: usize| format!("doc-{i:04}");
        let line_len = pointer_line(&id(0)).chars().count() + 1;
        let fit = POINTER_SHARE / line_len;
        let ids: Vec<String> = (0..fit).map(id).collect();
        let lines = pointer_lines(&ids);
        assert_eq!(lines.len(), fit);
        assert_eq!(lines[0], pointer_line("doc-0000"));
        let ids: Vec<String> = (0..=fit).map(id).collect();
        assert_eq!(
            pointer_lines(&ids),
            [format!(
                "Semantic candidates: `plumb related <id>` for each of the {} edited documents (skill `discover`).",
                fit + 1
            )]
        );
        assert!(pointer_lines(&[]).is_empty());
    }

    /// 010 FR-027 (US2 review N3): one document whose line alone exceeds the share gets the
    /// summary line in the singular.
    #[test]
    fn pointer_summary_of_one_document_is_singular() {
        let id = "x".repeat(POINTER_SHARE);
        assert_eq!(
            pointer_lines(&[id]),
            [
                "Semantic candidates: `plumb related <id>` for the one edited document (skill `discover`)."
            ]
        );
    }
}
