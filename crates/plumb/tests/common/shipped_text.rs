//! Command mentions in shipped texts (009 spec FR-030, FR-031; research R8).
//!
//! A mention is a code span, or a line of a fenced code block, that starts with `plumb ` (also
//! after `$ `). Its words are split shell-like (`'…'`, `"…"` and `<…>` placeholders are one
//! word); a word starting with `#` ends it, and so do `|`, `>`, `<` redirections, `&&`, `||` and
//! `;` (a second command after `&&` in a code block line is a mention of its own). From the words
//! come the subcommand path (`hook <host> <event>` included), every `--flag` (the name before
//! `=`) and the positional words.
//!
//! [`check`] compares a mention with the clap definition (`Cli::command()`): the subcommand
//! exists, every long flag is defined on it or global, and, unless the mention is a bare
//! `plumb <command>` reference, every required positional is present (a value or a
//! `<placeholder>`). A mention of root flags only (`plumb --version`) is checked against the
//! root command.
//!
//! [`Recorder`] collects the argument vectors of the commands a scenario ran, so FR-031 can
//! compare what ran with what the texts mention.

#![allow(dead_code)]

use std::sync::Mutex;

use clap::CommandFactory;

/// One command mention.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mention {
    /// The mention as written (from `plumb` to where it ends).
    pub text: String,
    /// The subcommand path, e.g. `["skill"]` or `["hook", "claude-code", "stop"]`; empty for a
    /// root-flags mention.
    pub path: Vec<String>,
    /// Long flag names without `--`, in order.
    pub flags: Vec<String>,
    /// Words after the subcommand path that are neither flags nor flag values.
    pub positionals: Vec<String>,
    /// Nothing follows the subcommand path: a reference to the command.
    pub bare: bool,
}

/// Every mention in a markdown text: inline code spans and fenced code block lines.
pub fn mentions(text: &str) -> Vec<Mention> {
    let mut out = Vec::new();
    let mut fence: Option<String> = None;
    let mut continued = String::new();
    for line in text.lines() {
        let trimmed = line.trim_start();
        if let Some(f) = &fence {
            if trimmed.starts_with(f.as_str()) {
                fence = None;
                continue;
            }
            // `\`-continued lines are joined.
            if let Some(head) = line.strip_suffix('\\') {
                continued.push_str(head);
                continued.push(' ');
                continue;
            }
            let full = std::mem::take(&mut continued) + line;
            out.extend(command_mentions(&full, true));
            continue;
        }
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            let marker: String = trimmed
                .chars()
                .take_while(|c| *c == '`' || *c == '~')
                .collect();
            fence = Some(marker);
            continue;
        }
        for span in code_spans(line) {
            out.extend(command_mentions(&span, false));
        }
    }
    // Code spans may span lines in markdown; the texts plumb ships keep them on one line, but a
    // span broken across lines is still found by scanning the joined text.
    out.extend(
        multiline_spans(text)
            .into_iter()
            .flat_map(|s| command_mentions(&s, false)),
    );
    out
}

/// The mention a bare command string is (a `NextStep.command`, an `init` next step): the whole
/// string must be one mention.
pub fn command(text: &str) -> Option<Mention> {
    let mut m = command_mentions(text, false);
    (m.len() == 1).then(|| m.remove(0))
}

/// Inline code spans of one line (backtick runs of equal length).
fn code_spans(line: &str) -> Vec<String> {
    let b = line.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] != b'`' {
            i += 1;
            continue;
        }
        let n = b[i..].iter().take_while(|c| **c == b'`').count();
        let start = i + n;
        let mut j = start;
        let mut found = None;
        while j < b.len() {
            if b[j] == b'`' {
                let m = b[j..].iter().take_while(|c| **c == b'`').count();
                if m == n {
                    found = Some(j);
                    break;
                }
                j += m;
            } else {
                j += 1;
            }
        }
        match found {
            Some(end) => {
                out.push(line[start..end].trim().to_string());
                i = end + n;
            }
            None => i = start,
        }
    }
    out
}

/// Code spans that start on one line and end on a later one (outside fenced blocks).
fn multiline_spans(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut in_fence = false;
    let mut paragraph: Vec<&str> = Vec::new();
    let flush = |para: &mut Vec<&str>, out: &mut Vec<String>| {
        if para.len() > 1 {
            let joined = para.join(" ");
            let single: Vec<String> = para.iter().flat_map(|l| code_spans(l)).collect();
            for s in code_spans(&joined) {
                if !single.contains(&s) {
                    out.push(s);
                }
            }
        }
        para.clear();
    };
    for line in text.lines() {
        let t = line.trim_start();
        if t.starts_with("```") || t.starts_with("~~~") {
            flush(&mut paragraph, &mut out);
            in_fence = !in_fence;
            continue;
        }
        if in_fence {
            continue;
        }
        if t.is_empty() {
            flush(&mut paragraph, &mut out);
        } else {
            paragraph.push(line);
        }
    }
    flush(&mut paragraph, &mut out);
    out
}

/// Split shell-like: quotes and `<…>` placeholders group words; operators are their own words.
fn words(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut chars = text.chars().peekable();
    let mut has = false;
    while let Some(c) = chars.next() {
        match c {
            '\'' => {
                has = true;
                for d in chars.by_ref() {
                    if d == '\'' {
                        break;
                    }
                    cur.push(d);
                }
            }
            '"' => {
                has = true;
                while let Some(d) = chars.next() {
                    match d {
                        '"' => break,
                        '\\' => {
                            if let Some(e) = chars.next() {
                                cur.push(e);
                            }
                        }
                        _ => cur.push(d),
                    }
                }
            }
            '<' => {
                // A placeholder `<…>` (part of a word, e.g. `<id>#<anchor>`); a redirection `<`
                // otherwise (followed by whitespace, or no `>` follows).
                let rest: String = chars.clone().collect();
                match rest.find('>') {
                    Some(end)
                        if !rest[..end].contains('<') && !rest.starts_with(char::is_whitespace) =>
                    {
                        cur.push('<');
                        cur.push_str(&rest[..=end]);
                        for _ in 0..rest[..=end].chars().count() {
                            chars.next();
                        }
                        has = true;
                    }
                    _ => {
                        if has {
                            out.push(std::mem::take(&mut cur));
                            has = false;
                        }
                        out.push("<".to_string());
                    }
                }
            }
            // A shell escape (`'\''` inside a quoted pattern).
            '\\' if chars.peek().is_some() => {
                has = true;
                cur.extend(chars.next());
            }
            c if c.is_whitespace() => {
                if has {
                    out.push(std::mem::take(&mut cur));
                    has = false;
                }
            }
            '|' | '>' | ';' | '&' => {
                if has {
                    out.push(std::mem::take(&mut cur));
                    has = false;
                }
                let mut op = c.to_string();
                if let Some(&d) = chars.peek()
                    && d == c
                {
                    op.push(d);
                    chars.next();
                }
                out.push(op);
            }
            _ => {
                has = true;
                cur.push(c);
            }
        }
    }
    if has {
        out.push(cur);
    }
    out
}

fn is_operator(w: &str) -> bool {
    matches!(w, "|" | "||" | ">" | ">>" | "<" | ";" | "&" | "&&")
}

/// The mentions in one span or code line: the first command if it starts with `plumb ` (after
/// an optional `$ `), and in a code line every further command after `&&`, `||` or `;`.
fn command_mentions(text: &str, code_line: bool) -> Vec<Mention> {
    let t = text.trim();
    let t = t.strip_prefix("$ ").unwrap_or(t);
    let all = words(t);
    let mut out = Vec::new();
    let mut i = 0;
    let mut first = true;
    while i < all.len() {
        let starts = all[i] == "plumb" && (first || code_line);
        if !starts {
            if !first && !code_line {
                break;
            }
            if first {
                break;
            }
            i += 1;
            continue;
        }
        // The words of this command: up to an operator or a comment.
        let mut j = i + 1;
        while j < all.len() && !is_operator(&all[j]) && !all[j].starts_with('#') {
            j += 1;
        }
        if j > i + 1 || t == "plumb" {
            out.push(parse(&all[i + 1..j], &all[i..j].join(" ")));
        }
        first = false;
        // Continue after `&&`, `||` or `;` only.
        let mut k = j;
        while k < all.len() && !matches!(all[k].as_str(), "&&" | "||" | ";") {
            k += 1;
        }
        i = k + 1;
    }
    // A span `plumb` alone is not a command mention.
    out.retain(|m| !(m.path.is_empty() && m.flags.is_empty() && m.positionals.is_empty()));
    out
}

/// Build a mention from the words after `plumb`, using clap to tell subcommands, flags that take
/// a value, and positionals apart.
fn parse(ws: &[String], text: &str) -> Mention {
    let mut cmd = plumb::cli::Cli::command();
    cmd.build();
    let mut path = Vec::new();
    let mut cur = &cmd;
    let mut k = 0;
    while k < ws.len() {
        match cur.find_subcommand(&ws[k]) {
            Some(sub) if !ws[k].starts_with('-') => {
                path.push(ws[k].clone());
                cur = sub;
                k += 1;
            }
            _ => break,
        }
    }
    let bare = k == ws.len() && !path.is_empty();
    let (mut flags, mut positionals) = (Vec::new(), Vec::new());
    while k < ws.len() {
        let w = &ws[k];
        if let Some(rest) = w.strip_prefix("--") {
            let (name, inline) = match rest.split_once('=') {
                Some((n, _)) => (n, true),
                None => (rest, false),
            };
            flags.push(name.to_string());
            let takes = cur
                .get_arguments()
                .find(|a| a.get_long() == Some(name))
                .is_some_and(|a| a.get_action().takes_values());
            k += 1;
            if takes && !inline && k < ws.len() {
                k += 1;
            }
            continue;
        }
        positionals.push(w.clone());
        k += 1;
    }
    Mention {
        text: text.to_string(),
        path,
        flags,
        positionals,
        bare,
    }
}

/// Check one mention against the clap definition.
pub fn check(m: &Mention) -> Result<(), String> {
    let mut cmd = plumb::cli::Cli::command();
    cmd.build();
    let mut cur = &cmd;
    for p in &m.path {
        cur = cur
            .find_subcommand(p)
            .ok_or_else(|| format!("`{}`: no subcommand `{p}`", m.text))?;
    }
    if m.path.is_empty() && !m.positionals.is_empty() {
        return Err(format!(
            "`{}`: no subcommand `{}`",
            m.text, m.positionals[0]
        ));
    }
    if cur.has_subcommands() && !m.bare && cur.get_name() != "plumb" {
        return Err(format!(
            "`{}`: `{}` needs a subcommand",
            m.text,
            m.path.join(" ")
        ));
    }
    for f in &m.flags {
        let defined = cur
            .get_arguments()
            .any(|a| a.get_long() == Some(f.as_str()))
            || matches!(f.as_str(), "help")
            || (m.path.is_empty() && f == "version");
        if !defined {
            return Err(format!(
                "`{}`: `plumb {}` has no flag `--{f}`",
                m.text,
                m.path.join(" ")
            ));
        }
    }
    if !m.bare {
        let required: Vec<&clap::Arg> = cur
            .get_arguments()
            .filter(|a| a.is_positional() && a.is_required_set())
            .collect();
        if m.positionals.len() < required.len() {
            return Err(format!(
                "`{}`: `plumb {}` requires {} positional argument(s) ({}), found {}",
                m.text,
                m.path.join(" "),
                required.len(),
                required
                    .iter()
                    .map(|a| a.get_id().as_str())
                    .collect::<Vec<_>>()
                    .join(", "),
                m.positionals.len()
            ));
        }
    }
    Ok(())
}

/// Check every mention of `text` (named `name` in failures); returns the failures.
pub fn check_text(name: &str, text: &str) -> Vec<String> {
    mentions(text)
        .iter()
        .filter_map(|m| check(m).err())
        .map(|e| format!("{name}: {e}"))
        .collect()
}

/// The argument vectors of the commands a scenario ran (FR-031).
#[derive(Default)]
pub struct Recorder {
    runs: Mutex<Vec<Vec<String>>>,
}

impl Recorder {
    /// Record one run (`args` without the program name).
    pub fn record(&self, args: &[&str]) {
        self.runs
            .lock()
            .unwrap()
            .push(args.iter().map(|s| s.to_string()).collect());
    }

    /// Whether some run had the mention's subcommand path and at least the flags it names.
    pub fn covers(&self, m: &Mention) -> bool {
        self.runs.lock().unwrap().iter().any(|run| {
            let words: Vec<String> = run.clone();
            let ran = parse(&words, &words.join(" "));
            ran.path == m.path && m.flags.iter().all(|f| ran.flags.contains(f))
        })
    }

    /// The recorded runs.
    pub fn runs(&self) -> Vec<Vec<String>> {
        self.runs.lock().unwrap().clone()
    }
}

/// 010 US2 (tasks.md T010–T013): the commands the `discover` skill names that arrive with US3
/// and US4 (`plumb related`, `plumb sections`, `plumb notlink --related`). Until then they are
/// the only mentions exempt from the command checks, and only in `discover`; T013 removes this
/// exemption once the commands exist.
pub fn pending_010(skill: &str, m: &Mention) -> bool {
    let word =
        |w: &str| m.text == format!("plumb {w}") || m.text.starts_with(&format!("plumb {w} "));
    skill == "discover"
        && (word("related")
            || word("sections")
            || (word("notlink") && m.flags.iter().any(|f| f == "related")))
}
