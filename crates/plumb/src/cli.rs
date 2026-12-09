//! Command-line definitions (contracts/cli.md).

use std::path::PathBuf;

use clap::{Parser, Subcommand, ValueEnum};

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum Format {
    Text,
    Json,
}

/// 009 FR-027: the starting point for agents, after the top-level help.
pub const AFTER_HELP: &str = "Agents: start with `plumb skill` (workflow skills; `plumb skill onboard` when the repository has no plumb.toml).";

/// A pattern of `plumb adopt` (009 FR-011): a glob in the `[corpus]` syntax; any other text is a
/// usage error.
fn corpus_glob(s: &str) -> Result<String, String> {
    globset::GlobBuilder::new(s)
        .literal_separator(true)
        .build()
        .map(|_| s.to_string())
        .map_err(|e| format!("not a glob in the [corpus] syntax: {e}"))
}

/// The names of the shipped skills (009 FR-023): any other name is a usage error.
fn skill_names() -> clap::builder::PossibleValuesParser {
    clap::builder::PossibleValuesParser::new(plumb_core::skills::list().iter().map(|s| s.name))
}

#[derive(Debug, Parser)]
#[command(
    name = "plumb",
    version,
    about = "Deterministic consistency checks for markdown knowledge bases",
    after_help = AFTER_HELP
)]
pub struct Cli {
    /// Corpus root (default: nearest ancestor of the working directory containing plumb.toml).
    /// Relative to the working directory; in hooks, relative to the project directory.
    #[arg(long, global = true)]
    pub root: Option<PathBuf>,
    /// Working directory for relative paths and path errors (default: the process working
    /// directory).
    #[arg(long, global = true)]
    pub cwd: Option<PathBuf>,
    /// Project directory for hooks (default: CLAUDE_PROJECT_DIR); relative to the working
    /// directory.
    #[arg(long, global = true)]
    pub project_dir: Option<PathBuf>,
    /// The plumb version the calling configuration was generated for (`plumb plugin` writes it
    /// into every hook and MCP command). A different running version is reported in every hook
    /// output and MCP tool result; the command otherwise runs normally (002 FR-046).
    #[arg(long, global = true, value_name = "VERSION")]
    pub expect_version: Option<String>,
    /// Output format.
    #[arg(long, global = true, value_enum, default_value = "text")]
    pub format: Format,
    #[command(subcommand)]
    pub command: Command,
    /// Set by the MCP server only (002 US6), never from the command line: a command run with
    /// `--format json` also renders its text output into this buffer, so a write tool writes
    /// once and still gets both renderings (`crate::emit`).
    #[arg(skip)]
    pub text_copy: Option<std::sync::Mutex<Vec<u8>>>,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Draft plumb.toml for a repository without one: document types from the folders that hold
    /// markdown, fields from the frontmatter keys in use, and a `draft` entry at every spot that
    /// needs a decision (009). The directory is --root (relative to the working directory, no
    /// plumb.toml needed), else the working directory.
    Init {
        /// Where to write the draft, relative to the working directory (default
        /// <root>/plumb.toml); `-` writes it to stdout.
        #[arg(long, value_name = "PATH")]
        out: Option<String>,
        /// Folders deeper than this many segments belong to their ancestor's document type.
        #[arg(long, default_value_t = 2, value_parser = clap::value_parser!(u32).range(1..))]
        depth: u32,
    },
    /// Give existing files of one document type their frontmatter (`id`, `type`, `title`), as
    /// the commands `plumb init` lists (009). Files that already have an `id` are skipped; an
    /// instruction file is adopted only by a pattern naming it. All or nothing.
    Adopt {
        doc_type: String,
        /// Corpus-relative globs in the [corpus] syntax (quote them in the shell).
        #[arg(required = true, num_args = 1.., value_name = "PATTERN", value_parser = corpus_glob)]
        patterns: Vec<String>,
    },
    /// plumb's workflow skills (009): without a name, list them; with a name, print that skill;
    /// with --install, write them into every user-level skill folder (`<home>/.claude/skills`,
    /// `<home>/.agents/skills`). Needs no plumb.toml.
    Skill {
        /// The skill to print.
        #[arg(value_parser = skill_names(), conflicts_with_all = ["install", "check", "home"])]
        name: Option<String>,
        /// Write every skill as `<home>/<folder>/plumb-<name>/SKILL.md`; removes plumb's skills
        /// that are no longer shipped; never overwrites a SKILL.md that plumb did not write.
        #[arg(long)]
        install: bool,
        /// With --install: write nothing; exit 1 when an installed skill is missing, differs or
        /// would be removed.
        #[arg(long, requires = "install")]
        check: bool,
        /// With --install: the home directory, relative to the working directory (default: HOME,
        /// or USERPROFILE on Windows).
        #[arg(long, requires = "install", value_name = "DIR")]
        home: Option<PathBuf>,
    },
    /// Report every finding.
    Validate,
    /// Dependents of a file ID, file path or section address.
    Impact {
        target: String,
        #[arg(long)]
        soft: bool,
        #[arg(long)]
        changed: bool,
        #[arg(long)]
        baseline: Option<PathBuf>,
    },
    /// What a file ID, file path or section address requires (upstream), with the text of each
    /// direct requirement.
    Requirements {
        target: String,
        #[arg(long)]
        soft: bool,
    },
    /// Which X nodes have no path to (upstream) or from (downstream) any Y node (003).
    Coverage(crate::commands::coverage::CoverageArgs),
    /// Text that names a document, section, configured name or defined term, or a path in a code
    /// span or link that names a corpus file, without a declared reference (advisory; never a
    /// failure). Also lists ambiguous paths, which name the mentioning file first and another file
    /// further out (write the path from the corpus root with `/` or relative to the file with
    /// `./`, or put a mention marker in the same block), and unresolved paths, which name no file
    /// (correct the path, or `plumb notlink <from> path: --text <path> --reason <why>`); with
    /// `[mentions] unresolved_paths = "finding"` both are validation errors. A path mention lists
    /// the other files its readings name (`other_candidates`); a mention marker in the same block
    /// naming one of them, or any file whose path ends with the written path, selects it (this
    /// also resolves an unresolved path), and a marker naming a file no path there can name is
    /// listed as `not-a-candidate`. Targets narrow to the mentioning items in a file path,
    /// document ID or section address.
    Mentions {
        targets: Vec<String>,
        /// Only mentioning items in files changed since the baseline lock.
        #[arg(long)]
        touched: bool,
        /// Also list linked, marked and dismissed mentions, unused mention markers (those naming
        /// no file their block's paths can name are listed always) and unused not-a-link records.
        #[arg(long, conflicts_with_all = ["review", "apply"])]
        all: bool,
        /// Write the unlinked mentions as a review file (JSON Lines) to stdout, one line per
        /// suggestion with `"decision": null`, to decide and pass to --apply.
        #[arg(long, conflicts_with = "apply")]
        review: bool,
        /// Apply a reviewed file (`-` reads stdin): each accept is linked as `plumb link`
        /// would, each reject recorded as `plumb notlink` would; all or nothing.
        #[arg(long, value_name = "FILE", conflicts_with_all = ["targets", "touched"])]
        apply: Option<String>,
    },
    /// Stale dependents and their status.
    Stale {
        #[arg(long)]
        baseline: Option<PathBuf>,
        /// The snapshot belonging to --baseline (default: plumb.snapshot next to it).
        #[arg(long, requires = "baseline")]
        baseline_snapshot: Option<PathBuf>,
    },
    /// The completion check of the stop hook, by hand; read-only. Exit 0 complete, 6 waiting on
    /// the user, 1 blocked.
    Check,
    /// Plain-language overview: what changed since the lock, what needs review, what waits on
    /// the user, caveats, and the next step.
    Status,
    /// Write plumb.lock (or compare with --check).
    Lock {
        #[arg(long)]
        check: bool,
    },
    /// Acknowledge a stale edge, prune or normalize plumb.acks.
    Ack {
        dependent: Option<String>,
        #[arg(long)]
        on: Option<String>,
        /// Select a passed-on pair by its origin (needed when there are several).
        #[arg(long)]
        origin: Option<String>,
        #[arg(long)]
        reason: Option<String>,
        /// Something the user should know although no change is needed (002 FR-039).
        #[arg(long)]
        caveat: Option<String>,
        #[arg(long)]
        prune: bool,
        #[arg(long)]
        normalize: bool,
    },
    /// Record that a mention is not a link, or (--related) that two items are not related
    /// (plumb.notlinks); prune or normalize the records.
    Notlink {
        /// The mentioning item (`<id>` or `<id>#<anchor>`); with --related, one item of the pair.
        from: Option<String>,
        /// The mentioned item; `path:` for an unresolved path (a path that names no file); with
        /// --related, the other item.
        to: Option<String>,
        /// The mention's text, exactly as `plumb mentions` shows it.
        #[arg(long)]
        text: Option<String>,
        #[arg(long)]
        reason: Option<String>,
        /// Remove the records that no longer apply to a mention.
        #[arg(long)]
        prune: bool,
        /// Rewrite plumb.notlinks in canonical form (after a union merge).
        #[arg(long)]
        normalize: bool,
        /// Record that the two items are not related, so `plumb related` never lists the pair
        /// (no --text).
        #[arg(long)]
        related: bool,
    },
    /// Escalate a stale pair or a finding to the user; prune or normalize plumb.escalations.
    Escalate {
        dependent: Option<String>,
        #[arg(long)]
        on: Option<String>,
        /// Select a passed-on pair by its origin (needed when there are several).
        #[arg(long)]
        origin: Option<String>,
        /// The question for the user (non-empty).
        #[arg(long)]
        question: Option<String>,
        /// Escalate the finding in this file (corpus-relative or relative to the working
        /// directory); needs --rule and --value.
        #[arg(long)]
        finding: Option<PathBuf>,
        #[arg(long)]
        rule: Option<String>,
        #[arg(long)]
        value: Option<String>,
        #[arg(long)]
        prune: bool,
        #[arg(long)]
        normalize: bool,
    },
    /// Create a file of a document type.
    New {
        doc_type: String,
        #[arg(long)]
        title: String,
        #[arg(long)]
        id: Option<String>,
    },
    /// Insert a typed reference.
    Link {
        source: String,
        ref_type: String,
        target: String,
    },
    /// Rename an ID or section address everywhere.
    RenameId { old: String, new: String },
    /// Give a section an address (010): the heading with this text in the scope gets an anchor
    /// marker, its name derived from the heading text (or --anchor). An existing anchor is
    /// reported, never changed; several headings with the text are refused with one command per
    /// heading (--line). Reports the mention changes of the write (012): not-a-link decisions
    /// are kept
    Anchor {
        /// A corpus file path, a document ID or a section address `<id>#<anchor>`.
        scope: String,
        /// The heading text, byte for byte (a code span as its content).
        heading: String,
        /// The line the heading starts on (when several headings in the scope have the text).
        #[arg(long)]
        line: Option<u32>,
        /// The anchor to use as given (needed when the heading has a letter or digit outside
        /// ASCII, or none at all).
        #[arg(long)]
        anchor: Option<String>,
        /// Plan, validate and report the mention changes; write nothing.
        #[arg(long)]
        dry_run: bool,
    },
    /// Rank where to read (010): the sections of other documents most related to a subject
    /// (shared rare words, keys and terms, shared references, schema constraints), excluding
    /// pairs already linked, recorded as not related or joined by an open or marked mention
    /// (those are `plumb mentions`'). Advisory: a reading list, never a link. --all ranks the
    /// strongest unlinked document pairs of the corpus.
    Related {
        /// A document ID, a section address `<id>#<anchor>` or a corpus file path.
        subject: Option<String>,
        /// Rank pairs across the whole corpus instead of one subject's candidates.
        #[arg(long)]
        all: bool,
        /// The most entries (default 20) or, with --all, pairs (default 50) to list.
        #[arg(long, value_parser = clap::value_parser!(u32).range(1..))]
        limit: Option<u32>,
    },
    /// Export every section (010): its address or the command that gives it one, heading path,
    /// lines, prose (the text `plumb related` ranks) and signals (references, mentions, keys,
    /// terms), for an external retriever. Files without an ID are listed as skipped.
    Sections {
        /// Document IDs or corpus file paths (default: every document).
        targets: Vec<String>,
    },
    /// Generate agent guidance from the schema.
    Guide {
        #[arg(long)]
        out: Option<PathBuf>,
        #[arg(long)]
        check: bool,
    },
    /// Generate the agent host integration (default: Claude Code): a plugin (default) or the
    /// project files.
    Plugin {
        /// The agent hosts, comma-separated, or `all` (default: claude-code).
        #[arg(long, value_delimiter = ',', value_parser = crate::hook::hosts::parse_host)]
        host: Vec<crate::hook::hosts::HostSel>,
        /// Claude Code: `plugin` (default): a plugin directory (--out); `project`: hooks in
        /// .claude/settings.json, the MCP server in .mcp.json and the guide in
        /// .claude/skills/plumb/SKILL.md.
        #[arg(long, value_enum)]
        layout: Option<PluginLayout>,
        /// Also write the repository marketplace and the project settings keys that enable the
        /// plugin for everyone (--layout plugin).
        #[arg(long)]
        project: bool,
        /// The plugin directory, relative to the project directory (default .claude/plumb).
        #[arg(long)]
        out: Option<String>,
        /// Write nothing; exit 1 when a generated file or plumb's settings keys differ.
        #[arg(long)]
        check: bool,
    },
    /// Export the full graph.
    Graph,
    /// Write the knowledge graph view: one self-contained HTML file (004).
    View {
        /// The view file, relative to the working directory (default plumb-view.html).
        #[arg(long)]
        out: Option<PathBuf>,
        /// Leave every document's text out of the file.
        #[arg(long)]
        no_text: bool,
    },
    /// Reference profile: which (source type -> target type) pairs occur per reference type,
    /// and constraint suggestions to copy into plumb.toml (never applied).
    RefProfile {
        /// Only this reference type.
        #[arg(long)]
        ref_type: Option<String>,
    },
    /// MCP server over stdio for agent clients (002 contracts/mcp.md).
    Mcp,
    /// Agent hook adapters.
    Hook {
        #[command(subcommand)]
        agent: HookCall,
    },
    /// Internal: dump the parsed corpus (testing aid, not part of the output contract).
    #[command(name = "debug-parse", hide = true)]
    DebugParse,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum PluginLayout {
    Plugin,
    Project,
}

/// `plumb hook <host> <event>`: the subcommands come from the host registry (spec 005 FR-033);
/// an event a host does not list is a usage error.
#[derive(Clone, Copy, Debug)]
pub struct HookCall {
    pub host: &'static crate::hook::hosts::Host,
    pub event: &'static crate::hook::hosts::EventDef,
}

impl clap::FromArgMatches for HookCall {
    fn from_arg_matches(m: &clap::ArgMatches) -> Result<Self, clap::Error> {
        let missing = || clap::Error::new(clap::error::ErrorKind::MissingSubcommand);
        let (name, sub) = m.subcommand().ok_or_else(missing)?;
        let host = crate::hook::hosts::HOSTS
            .iter()
            .find(|h| h.hook_name == name)
            .ok_or_else(|| clap::Error::new(clap::error::ErrorKind::InvalidSubcommand))?;
        let (event, _) = sub.subcommand().ok_or_else(missing)?;
        let event = host
            .event(event)
            .ok_or_else(|| clap::Error::new(clap::error::ErrorKind::InvalidSubcommand))?;
        Ok(HookCall { host, event })
    }

    fn update_from_arg_matches(&mut self, m: &clap::ArgMatches) -> Result<(), clap::Error> {
        *self = Self::from_arg_matches(m)?;
        Ok(())
    }
}

impl Subcommand for HookCall {
    fn augment_subcommands(cmd: clap::Command) -> clap::Command {
        crate::hook::hosts::HOSTS.iter().fold(cmd, |cmd, h| {
            cmd.subcommand(
                clap::Command::new(h.hook_name)
                    .about(h.about)
                    .subcommand_required(true)
                    .arg_required_else_help(true)
                    .subcommands(h.events.iter().map(|e| clap::Command::new(e.name))),
            )
        })
    }

    fn augment_subcommands_for_update(cmd: clap::Command) -> clap::Command {
        Self::augment_subcommands(cmd)
    }

    fn has_subcommand(name: &str) -> bool {
        crate::hook::hosts::HOSTS
            .iter()
            .any(|h| h.hook_name == name)
    }
}

impl Command {
    /// The command name as written in output envelopes.
    pub fn name(&self) -> &'static str {
        match self {
            Command::Init { .. } => "init",
            Command::Adopt { .. } => "adopt",
            Command::Skill { .. } => "skill",
            Command::Validate => "validate",
            Command::Impact { .. } => "impact",
            Command::Requirements { .. } => "requirements",
            Command::Coverage(_) => "coverage",
            Command::Mentions { .. } => "mentions",
            Command::Stale { .. } => "stale",
            Command::Check => "check",
            Command::Status => "status",
            Command::Lock { .. } => "lock",
            Command::Ack { .. } => "ack",
            Command::Notlink { .. } => "notlink",
            Command::Escalate { .. } => "escalate",
            Command::New { .. } => "new",
            Command::Link { .. } => "link",
            Command::RenameId { .. } => "rename-id",
            Command::Anchor { .. } => "anchor",
            Command::Related { .. } => "related",
            Command::Sections { .. } => "sections",
            Command::Guide { .. } => "guide",
            Command::Graph => "graph",
            Command::View { .. } => "view",
            Command::RefProfile { .. } => "ref-profile",
            Command::Mcp => "mcp",
            Command::Plugin { .. } => "plugin",
            Command::Hook { agent } => agent.event.command,
            Command::DebugParse => "debug-parse",
        }
    }
}
