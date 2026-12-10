//! plumb-core: the IO-free core of plumb. It takes an in-memory corpus plus the schema and
//! returns results; it never touches the filesystem, git or a terminal.

pub mod acks;
pub mod bindings;
pub mod canon;
pub mod completion;
pub mod coverage;
pub mod draft;
pub mod edit;
pub mod escalations;
pub mod export;
pub mod graph;
pub mod guide;
pub mod heading_names;
pub mod hints;
pub mod impact;
mod json_text;
pub mod lockfile;
pub mod managed_block;
pub mod mcp_tools;
pub mod mention_changes;
pub mod mentions;
pub mod model;
pub mod notlinks;
pub mod numbering;
pub mod output;
pub mod parse;
pub mod passed_on;
pub mod path_resolution;
pub mod plugin;
pub mod profile;
pub mod record_file;
pub mod requirements;
pub mod review;
pub mod schema;
pub mod scope;
pub mod skills;
pub mod snapshot;
pub mod stale;
pub mod status;
pub mod superseded;
pub mod text_change;
pub mod textdiff;
pub mod validate;
pub mod view;
mod work;

/// The schema file at the corpus root (contracts/schema-toml.md).
pub const SCHEMA_FILE: &str = "plumb.toml";
/// The lock file at the corpus root (contracts/lock-format.md).
pub const LOCK_FILE: &str = "plumb.lock";
/// The acknowledgements file at the corpus root (contracts/lock-format.md).
pub const ACKS_FILE: &str = "plumb.acks";
/// The escalations file at the corpus root (002 contracts/files.md).
pub const ESCALATIONS_FILE: &str = escalations::ESCALATIONS_FILE;
/// The snapshot file at the corpus root (002 contracts/files.md).
pub const SNAPSHOT_FILE: &str = snapshot::SNAPSHOT_FILE;

use std::collections::BTreeMap;

use crate::lockfile::Lock;
use crate::model::RelPath;
use crate::schema::Schema;

/// An input problem found while building the corpus (unreadable file, invalid encoding,
/// malformed lock). Validation turns encoding problems into `file.encoding` findings.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct InputError {
    /// Corpus-relative path, lossily converted if it is not UTF-8.
    pub path: String,
    pub kind: InputErrorKind,
    pub line: Option<u32>,
    pub message: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum InputErrorKind {
    /// Path or content is not valid UTF-8 (`file.encoding`).
    Encoding,
    /// The file could not be read.
    Unreadable,
    /// The path cannot be a corpus path (e.g. it contains a backslash).
    InvalidPath,
    /// `plumb.lock` is malformed.
    Lock,
    /// A line of `plumb.acks` is malformed (also reported as `acks.malformed`).
    Acks,
    /// A line of `plumb.escalations` is malformed (also reported as `escalations.malformed`).
    Escalations,
    /// The snapshot belonging to the baseline is malformed (002 contracts/files.md); reported
    /// by the commands that need old text, never by `lock`, which rewrites it.
    Snapshot,
    /// 006 FR-025 (a): a line of `plumb.notlinks` is malformed; raised only by the readers of
    /// the mention state (`mentions`, `status`, `notlink` and their MCP tools).
    Notlinks,
}

/// The in-memory input to every core operation (data-model.md `Corpus`).
#[derive(Clone, Debug)]
pub struct Corpus {
    /// Corpus-relative path → normalized UTF-8 content, in `RelPath` byte order. Private so
    /// normalization (T010) cannot be bypassed: add files with [`Corpus::insert_file`].
    files: BTreeMap<RelPath, String>,
    pub schema: Schema,
    /// The committed `plumb.lock`, if any.
    pub lock: Option<Lock>,
    /// The committed `plumb.lock` text, normalized like corpus files; `lock --check` compares
    /// the regenerated lock with it (FR-025b).
    pub lock_text: Option<String>,
    /// An explicit baseline (`--baseline`); `None` means "use `lock`".
    pub baseline: Option<Lock>,
    /// `plumb.acks` text (normalized); set with [`Corpus::set_acks`] so malformed lines become
    /// input errors.
    pub acks: Option<String>,
    /// `plumb.escalations` text (normalized, 002); set with [`Corpus::set_escalations`] so
    /// malformed lines become input errors. `None` when the file is absent (no escalations).
    pub escalations: Option<String>,
    /// The committed `plumb.snapshot` text (normalized; 002 data-model.md `Corpus.snapshot`),
    /// parsed lazily by its readers (research R13). It belongs to the committed lock; `lock
    /// --check` compares the regenerated snapshot with it. `None` when the file is absent.
    pub snapshot: Option<String>,
    /// The snapshot supplied with an explicit baseline (`--baseline-snapshot`, or the
    /// `plumb.snapshot` next to `--baseline`; FR-017). With an explicit baseline and no
    /// supplied snapshot, the committed one is used (its entries are shown only where their
    /// fingerprints match the baseline).
    pub baseline_snapshot: Option<text_change::SuppliedSnapshot>,
    /// 006 `plumb.notlinks` text (normalized), set with [`Corpus::set_notlinks`] only by the
    /// readers of spec FR-025; `None` for every other command and when the file is absent.
    pub notlinks: Option<String>,
    /// 006: why `plumb.notlinks` could not be read (set by an FR-025 reader).
    pub notlinks_unreadable: Option<String>,
    pub input_errors: Vec<InputError>,
    /// 012 FR-040: `schema.corpus.generated` compiled once, at the first
    /// [`Corpus::is_generated`] (the schema is set before files are read).
    /// With the corpus domain (`[corpus]` include/exclude), so a path outside the corpus is
    /// never generated.
    generated: std::sync::OnceLock<(globset::GlobSet, Option<scope::CorpusPatterns>)>,
}

/// 012 FR-040: the `[corpus] generated` globs of `schema` compiled as one set (`[corpus]`
/// syntax: `*` does not cross `/`). A glob the schema check rejects is left out (it would match
/// nothing). For commands that read `plumb.toml` only (`plumb guide`, `plumb plugin`).
pub fn generated_globs(schema: &Schema) -> globset::GlobSet {
    let mut b = globset::GlobSetBuilder::new();
    for g in &schema.corpus.generated {
        if let Ok(glob) = globset::GlobBuilder::new(g).literal_separator(true).build() {
            b.add(glob);
        }
    }
    b.build().unwrap_or_else(|_| globset::GlobSet::empty())
}

impl Corpus {
    pub fn new(schema: Schema) -> Corpus {
        Corpus {
            files: BTreeMap::new(),
            schema,
            lock: None,
            lock_text: None,
            baseline: None,
            acks: None,
            escalations: None,
            snapshot: None,
            baseline_snapshot: None,
            notlinks: None,
            notlinks_unreadable: None,
            input_errors: Vec::new(),
            generated: std::sync::OnceLock::new(),
        }
    }

    /// 012 FR-040 (data-model.md `CorpusDef.generated`): whether `path` is a corpus file
    /// matching a `[corpus] generated` glob (`[corpus]` syntax: `*` does not cross `/`, as
    /// `scope::CompiledScope`). A corpus file is one read into this corpus or, for a file a
    /// writer is about to create (`plumb new`), a path in the corpus domain (`[corpus]` include
    /// and exclude, `scope::CorpusPatterns::contains`); any other path is never generated. The
    /// globs are compiled once; a glob the schema check rejects never reaches here (an invalid
    /// one would match nothing).
    pub fn is_generated(&self, path: &model::RelPath) -> bool {
        if self.schema.corpus.generated.is_empty() {
            return false;
        }
        let (generated, domain) = self.generated.get_or_init(|| {
            (
                generated_globs(&self.schema),
                scope::CorpusPatterns::compile(&self.schema.corpus).ok(),
            )
        });
        generated.is_match(path.as_str())
            && (self.files.contains_key(path)
                || domain.as_ref().is_some_and(|d| d.contains(path.as_str())))
    }

    /// Add a file; its content is normalized (see [`normalize`]).
    pub fn insert_file(&mut self, path: RelPath, content: &str) {
        self.files.insert(path, normalize(content));
    }

    /// Set the `plumb.acks` text (normalized like corpus files). Malformed lines become input
    /// errors of kind `Acks` (exit 5), replacing those of a previous call.
    pub fn set_acks(&mut self, text: &str) {
        let text = normalize(text);
        self.input_errors.retain(|e| e.kind != InputErrorKind::Acks);
        self.input_errors.extend(acks::input_errors(&text));
        self.input_errors.sort();
        self.acks = Some(text);
    }

    /// Set the `plumb.escalations` text (normalized like corpus files). Malformed lines become
    /// input errors of kind `Escalations` (exit 5), replacing those of a previous call.
    pub fn set_escalations(&mut self, text: &str) {
        let text = normalize(text);
        self.input_errors
            .retain(|e| e.kind != InputErrorKind::Escalations);
        self.input_errors.extend(escalations::input_errors(&text));
        self.input_errors.sort();
        self.escalations = Some(text);
    }

    /// 006 (spec FR-025): set the `plumb.notlinks` text (normalized like corpus files). With
    /// `strict` (the mention-state readers, FR-025 (a)) malformed lines become input errors of
    /// kind `Notlinks` (exit 5), replacing those of a previous call; otherwise (the advisory
    /// readers, FR-025 (b), and `rename-id`) they are only reported in `notlinks_problems`.
    pub fn set_notlinks(&mut self, text: &str, strict: bool) {
        let text = normalize(text);
        self.input_errors
            .retain(|e| e.kind != InputErrorKind::Notlinks);
        if strict {
            self.input_errors.extend(notlinks::input_errors(&text));
            self.input_errors.sort();
        }
        self.notlinks = Some(text);
    }

    /// The normalized files, in `RelPath` byte order.
    pub fn files(&self) -> &BTreeMap<RelPath, String> {
        &self.files
    }

    /// Parse every file and build the graph.
    pub fn parse(&self) -> Parsed {
        let files: Vec<(&RelPath, &str)> =
            self.files.iter().map(|(p, c)| (p, c.as_str())).collect();
        let (mut documents, plumb_owned_files) = parse::parse_all(&files, &self.schema);
        // Sorted by document ID (documents without an ID last), then path (T017, R8).
        documents.sort_by(|a, b| {
            (a.id.is_none(), a.id.as_ref(), &a.path).cmp(&(b.id.is_none(), b.id.as_ref(), &b.path))
        });
        let graph = graph::Graph::build(&documents, &self.schema);
        let superseded = superseded::Superseded::build(&graph, &self.schema);
        Parsed {
            documents,
            graph,
            plumb_owned_files,
            superseded,
        }
    }
}

/// Parsed documents (sorted by ID, then path) and the graph built from them.
#[derive(Debug)]
pub struct Parsed {
    pub documents: Vec<parse::Document>,
    pub graph: graph::Graph,
    /// 006 data-model.md `Parsed.plumb_owned_files` (FR-006): corpus files holding only plumb's
    /// managed block and whitespace, which are not documents.
    pub plumb_owned_files: usize,
    /// 012 US6 (FR-051): the targets of resolved `replaces` references and their replacements.
    pub superseded: superseded::Superseded,
}

/// Normalize file content: `\r\n` → `\n` and a leading UTF-8 byte order mark removed. All
/// parsing and hashing sees only normalized content (R8, FR-024).
pub fn normalize(content: &str) -> String {
    content
        .strip_prefix('\u{feff}')
        .unwrap_or(content)
        .replace("\r\n", "\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_crlf_and_bom() {
        assert_eq!(normalize("\u{feff}a\r\nb\r\n"), "a\nb\n");
        assert_eq!(normalize("a\rb"), "a\rb");
    }

    #[test]
    fn files_are_always_normalized() {
        let schema =
            schema::parse_schema(include_str!("../../../examples/schema/plumb.toml")).unwrap();
        let mut c = Corpus::new(schema);
        c.insert_file(RelPath::new("a.md").unwrap(), "\u{feff}x\r\n");
        assert_eq!(c.files()[&RelPath::new("a.md").unwrap()], "x\n");
    }
}
