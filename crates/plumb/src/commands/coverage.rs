//! `plumb coverage` (003 US2, T049; contracts/cli.md "Coverage selectors"; FR-014–FR-019): which
//! X nodes have no path to (upstream) or from (downstream) any Y node. The options, the request
//! they build and the text rendering live here so the shared `cli.rs` and `render.rs` only gain
//! one registration each.

use std::io::Write;

use clap::{ArgGroup, Args, ValueEnum};
use plumb_core::coverage::{
    Condition, CoverageRefusal, CoverageRequest, CoverageResult, Direction, NodeKind, Op, Selector,
    coverage_or_refused, invalid_selector,
};
use plumb_core::graph::CycleStep;
use plumb_core::output::Envelope;

use crate::cli::{Cli, Format};
use crate::exit::Exit;
use crate::render::{esc, plural};
use crate::{Env, load, located_input_errors};

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum KindArg {
    File,
    Section,
    // 006 US6: one table row or list item of a register.
    Entry,
    Any,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum DirectionArg {
    /// X's references lead to Y (as `requirements`).
    Upstream,
    /// Y's references lead to X (as `impact`).
    Downstream,
}

/// The options of `plumb coverage`. At least one `--from*` and one `--to*` option is required.
#[derive(Debug, Args)]
#[command(group(ArgGroup::new("from_set").args(["from", "from_kind", "from_where", "from_where_eq", "from_where_ne"]).required(true).multiple(true)))]
#[command(group(ArgGroup::new("to_set").args(["to", "to_kind", "to_where", "to_where_eq", "to_where_ne"]).required(true).multiple(true)))]
pub struct CoverageArgs {
    /// Document types of X, comma-separated; `--from ''` selects every type.
    #[arg(long, value_name = "TYPE[,TYPE…]")]
    pub from: Option<String>,
    /// Node kind of X.
    #[arg(long, value_enum, value_name = "KIND")]
    pub from_kind: Option<KindArg>,
    /// A field condition on X, `<field>=<value>` or `<field>!=<value>` (repeatable; all must
    /// hold; a list field contains the value).
    #[arg(long, value_name = "FIELD=VALUE")]
    pub from_where: Vec<String>,
    /// An unambiguous `=` condition on X: `<field>=<value>`, split at the first `=` (a value
    /// may contain anything, `!=` included). Repeatable.
    #[arg(long, value_name = "FIELD=VALUE")]
    pub from_where_eq: Vec<String>,
    /// An unambiguous `!=` condition on X: `<field>=<value>`, split at the first `=`.
    #[arg(long, value_name = "FIELD=VALUE")]
    pub from_where_ne: Vec<String>,
    /// Document types of Y, comma-separated; `--to ''` selects every type.
    #[arg(long, value_name = "TYPE[,TYPE…]")]
    pub to: Option<String>,
    /// Node kind of Y.
    #[arg(long, value_enum, value_name = "KIND")]
    pub to_kind: Option<KindArg>,
    /// A field condition on Y (as `--from-where`).
    #[arg(long, value_name = "FIELD=VALUE")]
    pub to_where: Vec<String>,
    /// An unambiguous `=` condition on Y (as `--from-where-eq`).
    #[arg(long, value_name = "FIELD=VALUE")]
    pub to_where_eq: Vec<String>,
    /// An unambiguous `!=` condition on Y (as `--from-where-ne`).
    #[arg(long, value_name = "FIELD=VALUE")]
    pub to_where_ne: Vec<String>,
    /// A reference type to follow, `class:hard` or `class:soft` (repeatable; union; default
    /// `class:hard`).
    #[arg(long, value_name = "REF_TYPE")]
    pub via: Vec<String>,
    /// `upstream`: X's references lead to Y; `downstream`: Y's references lead to X.
    #[arg(long, value_enum, default_value = "upstream")]
    pub direction: DirectionArg,
    /// At most this many references on a path (1 = direct references only).
    #[arg(long, value_name = "N", value_parser = clap::value_parser!(u32).range(1..))]
    pub max_depth: Option<u32>,
    /// Also list the covered X nodes, each with its nearest witness and the path to it.
    #[arg(long)]
    pub covered: bool,
}

fn kind(k: Option<KindArg>) -> NodeKind {
    match k {
        Some(KindArg::File) => NodeKind::File,
        Some(KindArg::Section) => NodeKind::Section,
        Some(KindArg::Entry) => NodeKind::Entry,
        Some(KindArg::Any) | None => NodeKind::Any,
    }
}

/// A condition of `--*-where-eq` / `--*-where-ne`: split at the first `=`.
fn exact(text: &str, op: Op) -> Option<Condition> {
    let (field, value) = text.split_once('=')?;
    Some(Condition {
        field: field.to_string(),
        op,
        value: value.to_string(),
    })
}

/// The request, or the first condition text that has no `=`. A selector's conditions are, in
/// order: `--*-where`, `--*-where-eq`, `--*-where-ne`.
fn request(a: &CoverageArgs) -> (CoverageRequest, Option<CoverageRefusal>) {
    let mut refusal = None;
    let mut selector = |types: &Option<String>,
                        k: Option<KindArg>,
                        wheres: &[String],
                        eq: &[String],
                        ne: &[String]| Selector {
        doc_types: types
            .iter()
            .flat_map(|t| t.split(','))
            .filter(|t| !t.is_empty())
            .map(str::to_string)
            .collect(),
        kind: kind(k),
        where_: wheres
            .iter()
            .map(|w| (w, Condition::parse(w)))
            .chain(eq.iter().map(|w| (w, exact(w, Op::Eq))))
            .chain(ne.iter().map(|w| (w, exact(w, Op::Ne))))
            .filter_map(|(w, c)| match c {
                Some(c) => Some(c),
                None => {
                    refusal.get_or_insert_with(|| invalid_selector(w));
                    None
                }
            })
            .collect(),
    };
    let from = selector(
        &a.from,
        a.from_kind,
        &a.from_where,
        &a.from_where_eq,
        &a.from_where_ne,
    );
    let to = selector(
        &a.to,
        a.to_kind,
        &a.to_where,
        &a.to_where_eq,
        &a.to_where_ne,
    );
    let mut req = CoverageRequest {
        from,
        to,
        direction: match a.direction {
            DirectionArg::Upstream => Direction::Upstream,
            DirectionArg::Downstream => Direction::Downstream,
        },
        max_depth: a.max_depth,
        covered: a.covered,
        ..CoverageRequest::default()
    };
    if !a.via.is_empty() {
        req.via = a.via.clone();
    }
    (req, refusal)
}

/// Exit 0 when computed (uncovered nodes are an answer, not a failure), 1 when a selector or
/// type was refused, 5 when input could not be read (contracts/cli.md).
pub fn run(cli: &Cli, env: &Env<'_>, args: &CoverageArgs, out: &mut dyn Write) -> i32 {
    let corpus = match load(cli, env, out) {
        Ok(c) => c,
        Err(code) => return code,
    };
    let (req, refusal) = request(args);
    let c = coverage_or_refused(&corpus, &req, refusal);
    let mut errors = located_input_errors(cli, env, &c.errors, None);
    let code = Exit::most_severe([
        Exit::when(!corpus.input_errors.is_empty(), Exit::Input),
        Exit::when(c.result.refused.is_some(), Exit::Negative),
    ]);
    match cli.format {
        Format::Json => {
            let _ = write!(
                out,
                "{}",
                Envelope::new("coverage", c.complete, &c.result, errors).to_json()
            );
        }
        Format::Text => {
            for line in lines(&c.result) {
                let _ = writeln!(out, "{line}");
            }
            errors.sort();
            for e in &errors {
                let _ = writeln!(out, "{}", crate::render::error_line(e));
            }
        }
    }
    code.code()
}

/// `procedure sections`, `control or enhancement nodes with status=active`, `nodes`.
fn describe(s: &Selector, count: usize) -> String {
    let noun = match (s.kind, count == 1) {
        (NodeKind::File, true) => "file",
        (NodeKind::File, false) => "files",
        (NodeKind::Section, true) => "section",
        (NodeKind::Section, false) => "sections",
        (NodeKind::Entry, true) => "entry",
        (NodeKind::Entry, false) => "entries",
        (NodeKind::Any, true) => "node",
        (NodeKind::Any, false) => "nodes",
    };
    let mut d = if s.doc_types.is_empty() {
        noun.to_string()
    } else {
        format!("{} {noun}", s.doc_types.join(" or "))
    };
    if !s.where_.is_empty() {
        let conds: Vec<String> = s
            .where_
            .iter()
            .map(|c| {
                let op = match c.op {
                    Op::Eq => "=",
                    Op::Ne => "!=",
                };
                format!("{}{op}{}", c.field, c.value)
            })
            .collect();
        d.push_str(&format!(" with {}", esc(&conds.join(" and "))));
    }
    d
}

/// One path step: `<from> -<type>-> <to>` or `<from> contains <to>`.
fn step(s: &CycleStep) -> String {
    match &s.ref_type {
        Some(t) => format!("{} -{t}-> {}", s.from, s.to),
        None => format!("{} contains {}", s.from, s.to),
    }
}

/// The text rendering (contracts/cli.md): the header with the counts and the resolved request,
/// one line per uncovered node, with `--covered` the "Covered:" block, the warning when the graph
/// misses declarations, and the declared-only line.
pub fn lines(r: &CoverageResult) -> Vec<String> {
    if let Some(e) = &r.refused {
        let rule = serde_json::to_value(e.rule).expect("rules serialize");
        let mut s = format!(
            "error: {}: {} [{}] — fix: {}",
            rule.as_str().unwrap_or_default(),
            esc(&e.message),
            esc(&e.value),
            esc(&e.fix)
        );
        if let Some(sug) = &e.suggestion {
            s.push_str(&format!(" (did you mean `{}`?)", esc(sug)));
        }
        return vec![s, "plumb coverage: query refused".into()];
    }
    let q = &r.request;
    let (direction, toward) = match q.direction {
        Direction::Upstream => ("upstream", "to"),
        Direction::Downstream => ("downstream", "from"),
    };
    let depth = q.max_depth.map_or_else(String::new, |n| {
        format!(" within {}", plural(n as usize, "reference", "references"))
    });
    let mut out = vec![format!(
        "Uncovered: {} of {} {} have no {direction} path over {}{depth} {toward} any of {} {}.",
        r.uncovered_count,
        r.from_count,
        describe(&q.from, r.from_count),
        esc(&q.via.join(", ")),
        r.to_count,
        describe(&q.to, r.to_count),
    )];
    for e in &r.uncovered {
        out.push(format!(
            "  {}  {}:{}",
            e.address,
            esc(e.path.as_str()),
            e.line
        ));
    }
    if let Some(covered) = &r.covered {
        out.push("Covered:".into());
        for e in covered {
            let steps: Vec<String> = e.witness_path.iter().map(step).collect();
            out.push(format!(
                "  {}  {}  {}  via {}",
                e.address,
                e.distance,
                e.witness,
                steps.join(", ")
            ));
        }
    }
    if r.from_count == 0 {
        out.push("No node matches `from`: there is nothing to cover.".into());
    } else if r.to_count == 0 {
        out.push("No node matches `to`: every selected node is uncovered.".into());
    }
    if r.graph_findings > 0 {
        out.push(format!(
            "Warning: {} missing from the graph, so paths may be missing: run `plumb validate`.",
            plural(
                r.graph_findings,
                "declared document, section or reference is",
                "declared documents, sections or references are"
            )
        ));
    }
    out.push(crate::render::DECLARED_ONLY.into());
    out
}
