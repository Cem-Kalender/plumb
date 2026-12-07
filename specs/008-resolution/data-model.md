# Data model (008)

Delta to 007's data model; types in `plumb-core`, grouped by story. No new file; lock and snapshot
formats unchanged.

## US1: path ranking (`path_resolution.rs`, NEW; `resolve_path` moves here)

| Item | Meaning |
|------|---------|
| `Reading { path: Option<String> }` (in rank order) | one base applied to the decoded, normalized path; `None` when it leaves the root or decodes badly |
| `readings(roots, from, c) -> Vec<Reading>` | contracts/syntax.md "path readings" |
| `resolve_path(index, roots, from, c)` | the nearest-ranked candidate over the readings (no marker, no self tie), as the existing unit tests call it |
| `PathOutcome` | `Mention { target, marked }`, `SelfMention`, `Ambiguous(Vec<PathCandidate>)`, `NoCandidate` |
| `AmbiguousPath { path, line, column, source, text, candidates: Vec<PathCandidate> }` | NEW; sorted by (`path`, `line`, `column`) |
| `PathCandidate { path, address, link_command: Option<String> }` | `None` for the mentioning file |
| `MentionsResult.ambiguous_paths`, `MentionCounts.ambiguous_paths`, `StatusMentions.ambiguous_paths` | NEW, skipped when empty or zero |

## US2: missing files

| Item | Meaning |
|------|---------|
| `scope::CorpusPatterns { include, exclude }`, `contains(path)` | NEW; compiled from `[corpus]`; `plumb/src/fs.rs` `is_corpus_path` delegates to it |
| `MentionsConfig.unresolved_paths: PathRule` | NEW; `Advisory` (default) or `Finding` |
| `UnresolvedPath { path, line, column, source, text, status, hint, notlink_command }` | NEW; sorted by (`path`, `line`, `column`); `MentionsResult.unresolved_paths`, counts `unresolved_paths`, `unresolved_dismissed`, `StatusMentions.unresolved_paths` |
| `Notlink.to = "path:"`; review kind `unresolved` | NEW |
| refusal codes `notlink.strict-paths`, `review.strict-paths`, `review.accept-unresolved` | NEW |
| `RuleCode::{PathUnresolved, PathAmbiguous}` | NEW; `validate/paths.rs` |

## US3: key bindings (`bindings.rs`, NEW)

| Item | Meaning |
|------|---------|
| `Numbering.binds: Vec<BindEntry>`, `BindEntry::{Glob, Type, Doc, Section}` | NEW schema fields |
| `Numbering.ambiguous: AmbiguousRule` | NEW; `Advisory` (default) or `Finding` |
| `Region { docs: DocSet, range: Option<(usize, Range<usize>)> }`, `strictly_inside` | compiled once per index; empty when the entry names nothing |
| `Bindings::read_at(doc, at, matching: &[usize]) -> Option<Vec<usize>>` | `Some(innermost binders)` when one binds a region containing the token, else `None` (0.1.4) |
| `RuleCode::{NumberingUnknownBind, CitationAmbiguous}` | NEW; `validate/numbering.rs` |

## US4: titles and code spans

| Item | Meaning |
|------|---------|
| `MentionsConfig.headings: Option<HeadingNames { scope, case }>` | NEW; the `{ headings = true }` entry of `names` (`None` without one); the field sources stay `MentionsConfig.names: Vec<NameSource>` (006), unchanged |
| `MentionsConfig.code_spans: bool` | NEW, default `false` |
| `heading_names.rs` (NEW) `title(heading, defined_key) -> Option<String>` | contracts/syntax.md |
| `MentionIndex` name carriers | `(doc, source, section: Option<usize>)`; the heading source's index is `names.len()` |
| `ScopeGroups`, `NameRes` | mentioning documents grouped by name-source scope membership; a value's candidate set computed once per group, the own-document case derived from it (FR-031, research R7) |
| `AmbiguousName.sections: Vec<Address>` | NEW, skipped when empty; the heading source's entry (`field` `#heading`) |
