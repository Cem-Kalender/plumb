# Changelog

## 0.1.10 — spec 012: gaps from the 0.1.9 trial

Six gaps found by a trial of 0.1.9 on a real knowledge base, each closed by one general rule
stated on structure (no word lists, any language).

- **Anchoring keeps every decision and reports what it changes**
  ([docs/mentions.md](docs/mentions.md#not-a-link-plumbnotlinks)). A not-a-link record of
  `plumb.notlinks` now **applies by containment**: to every occurrence with its `text` whose
  mentioning item `from` contains (the document, or a section or entry inside it) and whose
  mentioned item `to` contains (for an undefined citation or unresolved path, `to` must be equal).
  So a decision survives `plumb anchor`, an anchor written by hand, `rename-id` and merges;
  `plumb anchor` writes no record. A record is used when it dismisses at least one current
  occurrence; `unused_notlinks` and `notlink --prune` follow that. `plumb notlink <from> <to>
  --text <x>` accepts a `from` whose sections hold the occurrences (same refusal codes and order;
  `--review` and `--apply` keep exact keys). `plumb anchor` (CLI and MCP) now returns
  `mention_changes`: every element of `plumb mentions --all` (apart from `common_terms` and
  `common_names`) that the write adds, removes or changes, plus `counts`, where a change only in
  the mentioning item and its commands counts as `moved`. The text prints a count line (always,
  `Mention changes: 0 added, 0 removed, 0 changed` for an existing anchor), grouped `added:`
  lines and one `removed:`/`changed:` line per element. New `--dry-run` (MCP `dry_run: true`)
  plans, validates and reports exactly as the write would and writes nothing (`created: false`,
  `dry_run: true`). New `already_anchored` (always present) is `true` when the heading already had
  its anchor. `anchor` reads `plumb.notlinks` as an advisory reader: a malformed line gives
  `complete: false` and a `notlinks_problems` entry, with the exit code and the write unchanged.
  A reference marker written under an unanchored heading (`anchor.required`) counts once the
  heading is anchored, and the report shows its occurrence turning `linked`. The `discover`
  skill says to read `mention_changes` or run `--dry-run` first, and to reject a whole document
  pair with document addresses.
- **Section titles cannot flood the corpus with name mentions**
  ([docs/mentions.md](docs/mentions.md#common-names)). With `{ headings = true }`, an anchored
  section's title is a name only when no other level-2 to level-6 heading of a document with a
  usable ID has the same title (compared under the entry's `case`). A shared title is no name: no
  mention and no `ambiguous_names` entry. This replaces 008 rows H4 and H5 ("Archive rules",
  "Exceptions": were ambiguous names, now nothing). A name (a field value or a title) is
  **common** when D² > N (D: documents with an open mention of it, N: scanned documents), the rule
  0.1.9 applies to terms. `plumb mentions` lists each in `common_names` (`name`, `field` or
  `#heading`, `names`, `documents`, `scanned`, `mentions`), and the text prints the
  `quiet_names = [...]` line to paste. Advisory only. The new optional `[mentions] quiet_names`
  makes a name value produce no mention in any status, and it is never common. Quietness is per
  value and carrying source: a quiet case-`ignore` title does not quiet an exact `code` with the
  same spelling. A quiet value still competes in the scan and consumes its text, so nothing
  shorter inside it is reported; it stays a name for ambiguity and 008's resolution. Schema errors
  (exit 3): `invalid-value`, `quiet-names-without-names`, `duplicate-quiet-name`. An entry that no
  item carries is the new finding `quiet-name.unknown` at the `quiet_names` line of `plumb.toml`,
  with the closest carried value as its suggestion. With headings on, `plumb anchor` adds
  `title_name`: the title, `carries_name`, `headings`, and for a name its `documents`, `scanned`
  and `common` after the write (exact over the report's affected documents), with `quiet_names`
  when it is common. `plumb guide` states the title rule and lists `quiet_names`.
- **A document's own key labels are not citations**
  ([docs/mentions.md](docs/mentions.md#numberings)). In a document that is a register of no
  numbering, a key K is a **local label** when one of the document's blocks of a defining shape (a
  top-level table row other than the header, a top-level list item, a level-2 to level-6 heading)
  starts with it. This uses 006's definition rule; the numbering's `forms` and `sections` do not
  apply here. Every occurrence of K in that document is then no citation: no key mention, no
  undefined citation, no ambiguous key, and so no `citation.undefined` or `citation.ambiguous`
  finding. The same rule holds in validation, `status`, the hooks, `impact`, `requirements`,
  `related` and `view`. **`binds` wins**: inside a region that a matching numbering binds, a key is
  a citation by the binding rule, and a defining block there makes no label for the rest of the
  document either. A trace matrix that cites the register row by row is fixed with `binds =
  ["doc:<id>"]`. `plumb mentions` lists the labels that change a result in `local_keys` (`path`,
  `document`, `key`, `line`, `numberings`, `occurrences`); the text adds a line on how to cite the
  register instead.
- **Paths with several readings, markers that choose**
  ([docs/mentions.md](docs/mentions.md#path-resolution)). No path changes its target: the
  nearest-ranked candidate is still the mention. When other readings name other files, the mention
  lists them in the advisory `other_candidates` (`{ path, address }`, sorted by path). This
  appears in every listing mode and over MCP, in the `--review` line of its key (the union over
  its locations), and as one text line per candidate under the mention, also in the post-edit
  hook. That line names the file and the marker that selects it. Status, counts, findings,
  `--apply`, `lock` and exit codes are unchanged. A mention marker in the path's block that names
  a **suffix match** now selects it: a corpus file with a usable ID whose path ends with the
  written path's components. The occurrence becomes a marked mention, also when no reading names
  any file, so the path is no longer unresolved. A marker naming a candidate keeps priority, as
  0.1.9 did. A plumb comment after a table row's last cell, on the row's line, belongs to that row:
  0.1.9 dropped it silently. A mention marker in a block with paths that names no candidate and no
  suffix match, and covers nothing, is an unused marker with the new reason `not-a-candidate` and
  its `paths`. Such markers are listed in every listing mode (not only `--all`) and by the
  post-edit hook. This replaces 008 rows P17 and U10 (their markers now get this reason; U10's
  path stays unresolved). `mentions --help` says how to write a path: `/` from the corpus root,
  `./` from the file, or a marker naming the meant file. `plumb guide` says the same where it
  has path sections (with `unresolved_paths = "finding"` or `path_roots`).
- **Generated files are read, never written** ([docs/mentions.md](docs/mentions.md)). The new
  optional `[corpus] generated = ["<glob>", ...]` declares generated files. They are read as
  every corpus file: IDs, definitions, references and mentions count. plumb never writes into one.
  The new refusal `generated.file` (exit 1, nothing written) covers `link` and `mentions --apply`
  (`review.link-refused` with rule `generated.file`) when the edit touches one, `anchor` (also
  `--dry-run`) for a heading in one, and `rename-id` when its plan touches one (all are listed;
  regenerate first). It also covers `new` for such a path, `plugin` for an instruction file that
  is generated, and `guide` when the file it would write is generated (0.1.9 overwrote any file
  `--out` named; `guide` JSON gains `refused`). `adopt` skips a generated file with reason
  `generated`. A plumb marker in a generated file is the new finding `generated.marker`: a
  regeneration drops it, though its reference still counts. A `generated` entry that matches no
  file is `generated.unknown` at the key's line. Schema errors (exit 3): `invalid-value`,
  `duplicate-generated`. Outputs say it: a mention from a generated file has `generated: true`
  (also in its review line and text). It offers only the notlink command: no `link_command` and
  no `marker` (members omitted, no `link:` or `or mark …:` line, also in the post-edit hook),
  no "if that file is meant" line for its other candidates, and `suggested_type: null` in its
  review line. A segment of `related`/`sections` in one has `generated:
  true` and no `anchor_command` or `anchor:` line. The post-edit hook starts with a line saying the
  file is generated, and `plumb guide` lists the globs. `plumb init`'s `[corpus]` draft question
  names the setting; plumb never sets it itself.
- **Superseded items** ([docs/reference-types.md](docs/reference-types.md)). A reference type
  with the new `replaces = true` (optional boolean; another value is `invalid-value`, exit 3)
  states that its source replaces its target. A **superseded** node is the target, or anything
  inside it. Its replacements are the sources, sorted. Only resolved references count: an
  unknown target or a self-reference supersedes nothing, and there is no inference from words or
  table columns. A hard reference to a superseded item is the new finding `ref.superseded`, naming
  the replacements. It is not raised when the reference's own type replaces, when the source is
  superseded, or when the source is, or is inside, a replacement (a node that merely contains one
  is not exempt). Soft references are never findings. Its suggestion is the first replacement
  that is not itself superseded and not in the referencing document, or none when no replacement
  qualifies. No suggestion of any finding names a target that would be `ref.superseded`, and a
  `plumb rename-id` suggestion is checked for every reference the command would rewrite.
  `impact`, `requirements` and `graph` show `superseded_by` (results, entries and graph nodes),
  and their text lines and the post-edit hook append "(superseded by …)". `graph`'s text counts
  the superseded nodes, and when every finding is `ref.superseded` its incomplete line says that
  every reference with a finding is in the graph. The example schema declares a commented
  `[ref_types.supersedes]`, and `plumb guide` names the replacing types.
- **JSON Schemas** (format 1, additive): `anchor` gains `mention_changes`, `already_anchored`,
  `dry_run`, `title_name`, `notlinks_problems`; `mentions` gains `common_names`, `local_keys`,
  `config.quiet_names`, `unused_markers[].paths`, `entries[].generated`,
  `entries[].other_candidates`; review lines `generated` and `other_candidates`; segments
  `generated`; `impact`, `requirements` and `graph` `superseded_by`; `guide` `refused`. New rule
  codes `quiet-name.unknown`, `generated.marker`, `generated.unknown`, `ref.superseded`; refusal
  `generated.file`; unused reason `not-a-candidate`; schema error codes
  `quiet-names-without-names`, `duplicate-quiet-name`, `duplicate-generated`.
- **Skills**: `discover` (anchoring keeps decisions, `--dry-run`, quiet a common title), `edit`
  (never edit a generated file, `other_candidates`, `ref.superseded`) and `maintain`
  (`quiet_names`, `generated`, `replaces`, `binds` for a trace matrix) name the new behaviour;
  `relate` and `onboard` changed only for accuracy, with no net growth.
- **Compatibility and upgrade effect**: exit codes are unchanged except where a new finding or
  refusal applies. Output differs from 0.1.9's, apart from the version string, in these ways:
  - A 0.1.9 record keyed on a document now also dismisses the occurrences with its text in that
    document's sections. One whose `to` is a document also dismisses those naming its sections
    and entries. They leave the unlinked lists.
  - With `{ headings = true }`, titles that several headings share are no longer names, and their
    ambiguous-name entries go.
  - Occurrences of a document's own labels are no longer key mentions, undefined citations or
    ambiguous keys. A record written for one becomes unused (`notlink --prune` removes it).
  - Path mentions gain `other_candidates`, but no outcome changes.
  - Table-row markers are read, a marker naming a suffix match selects it, and `not-a-candidate`
    markers are listed by default.
  - `anchor` gains its report.

  Effect on `plumb related` (0.1.9 excludes a pair joined by an unlinked or marked mention, and
  a dismissed one is no evidence):
  - A mention that a record now dismisses by containment, that a shared title or `quiet_names`
    removes, or that a local label removes no longer excludes its pair. The pair may now be
    listed, ranked on its other evidence.
  - A marker that selects a suffix match moves the excluded pair to the selected file.
  - `other_candidates`, generated files and superseded items change no pair.

  A schema without `quiet_names`, `generated` or `replaces` reads as before. plumb 0.1.9 and
  earlier reject these keys as unknown, so upgrade every plumb that reads the repository before
  adding them.
- Generated hook and MCP commands carry `--expect-version 0.1.10`: after upgrading, run
  `plumb plugin` (with your `--host` options) again and commit the result, and run
  `plumb skill --install` again (`plumb skill --install --check` exits 1 until then).

## 0.1.9 — spec 011: follow-ups from the 0.1.8 trial

Three fixes from a trial of 0.1.8 on a real knowledge base, each one general rule.

- **`plumb related` lists only relations the text does not state**
  ([docs/semantic-linking.md](docs/semantic-linking.md)). Textual traces belong to
  `plumb mentions`: a mention that is open (`unlinked`) or `marked` now excludes a pair exactly as
  a declared reference between its mentioning item and its target does (both orientations; with
  `--all`, a document pair with such a mention anywhere is never listed). The pairs left out this
  way are counted in the new `excluded.mentioned` (text footer: `excluded: <n> linked, <n> not
  related, <n> mentioned`); an entry counts once, as `linked`, else `notlinked`, else `mentioned`.
  A mention recorded as not a link (`dismissed`) is no evidence at all: the pair may return,
  ranked on other evidence only. The `mention` family is gone from the ranking (the JSON schema
  keeps the optional member; it is never produced). In practice: decide `plumb mentions` first,
  then use `related` for what remains. The `discover` skill says so.
- **Suffix hints for unresolved paths** ([docs/mentions.md](docs/mentions.md#missing-files)). A
  written path that names no file, but whose components are the trailing components of exactly
  one corpus file other than the mentioning file (a bare file name such as `Glas.md`, or a
  partial path such as `concepts/Glas.md`), now gets that file as its `hint` (compared whole
  component by component, case-sensitive, after normalising `.` and `..` as a reading does).
  When two or three files match, they are listed in the new `matches` (sorted; text: one
  `  matches: …` line, also in the post-edit hook) and `hint` stays 0.1.8's closest path by edit
  distance; with more than three, no suffix suggestion. Under `unresolved_paths = "finding"` the
  `path.unresolved` finding's `suggestion` is the same `hint`; `matches` never enter a finding.
  Advisory only: statuses, findings and exit codes are unchanged.
- **Common terms and `[mentions] quiet_terms`**
  ([docs/mentions.md](docs/mentions.md#common-terms)). A defined term is **common** when more
  than √N of the N scanned documents hold an open mention of it (D² > N, the rule `related` uses
  for words that are not distinctive). `plumb mentions` lists each in `common_terms` (`term`,
  `defined_in`, `documents`, `scanned`, `mentions`; a narrowed or `--touched` run counts over the
  whole corpus and lists only terms with an open mention in its result) and, in text, one line
  per term followed by the `quiet_terms = [...]` line to put in the `[mentions]` table. Advisory:
  plumb never quiets a term on its own. The new optional `[mentions] quiet_terms = ["<term>",
  ...]` (needs `[mentions] terms`; matched as declared terms are, ignoring case and whitespace)
  makes a term produce no mentions in any status while it stays a defined term for every other
  rule. A value that is not a list of strings, a list without `terms`, an empty entry or a term
  listed twice is a schema error (exit 3); a listed term no document declares is the new
  validation error `quiet-term.unknown` at the `quiet_terms` line of plumb.toml, with the closest
  declared term as suggestion. `plumb guide` names the quiet terms when there are any.
- **JSON Schemas** (format 1, additive): `related` gains `excluded.mentioned`; `mentions` gains
  `unresolved_paths[].matches`, `common_terms` and `config.quiet_terms`; every schema that
  enumerates rule codes gains `quiet-term.unknown`. **Fix**: members omitted from the output when
  empty or zero (008's `ambiguous_paths`, `unresolved_paths` and their counts, `notlinks_problems`,
  `anchor_name_required` and the new members) were listed as `required`, so a strict validator
  rejected normal output; they are optional now, and a test keeps every such member optional.
- **MCP**: the `mentions` tool's guidance explains `hint`, `matches` and common terms.
- **Compatibility**: exit codes are unchanged. Output differs from 0.1.8's, apart from the version
  string, only in `related` (the pairs mentions now exclude, `excluded.mentioned`, no `mention`
  family), in unresolved-path hints that a single suffix match replaces and their `matches` (in
  `mentions`, the post-edit hook and the strict `path.unresolved` suggestion), in `common_terms`
  for schemas with `[mentions] terms`, in the `discover` skill body and in the MCP guidance
  text. A schema without `quiet_terms` reads as before; plumb 0.1.8 and earlier reject
  `quiet_terms` as an unknown key, so upgrade every plumb that reads the repository before
  adding it.
- Generated hook and MCP commands carry `--expect-version 0.1.9`: after upgrading, run
  `plumb plugin` (with your `--host` options) again and commit the result, and run
  `plumb skill --install` again (`plumb skill --install --check` exits 1 until then).

## 0.1.8 — spec 010: semantic linking

plumb still never infers a reference: these commands rank where to read and give sections an
address; every link stays the agent's judgment
([docs/semantic-linking.md](docs/semantic-linking.md)).

- **`plumb anchor <scope> <heading> [--line <n>] [--anchor <name>]`** gives a section an address:
  it writes one anchor marker under the level-2 to level-6 heading with that text in a file,
  document or section, its name derived from the heading (ASCII letters and digits, at most 48
  bytes and the schema's `max_len`, `-2`, `-3`… when taken) or given with `--anchor`. An
  existing anchor is reported, never changed. Refusals (exit 1, nothing written):
  `anchor.no-document`, `anchor.no-heading` (with the closest heading's command),
  `anchor.ambiguous-heading` (one command per heading, with `--line`), `anchor.not-a-section`,
  `anchor.name-required` (a heading with a letter or digit outside ASCII, or none),
  `anchor.exists`, and `anchor.format`, `anchor.duplicate`, `marker.level1` in their 001
  meaning. Every printed `plumb anchor` command has one form, options first, then `--`, scope
  and heading, each word quoted where the shell needs it.
- **`plumb related <subject> [--limit <n>]`**: a reading list for a document, section or file path:
  the sections of other documents (and, for a section subject, of its own document outside it)
  ranked by fused evidence families — `lexical` (shared rare words; a word counts only when
  distinctive, df² ≤ N, and boilerplate sections are left out), `mention`, `vocabulary` (shared keys
  and terms), `neighbourhood` (shared reference targets and sources) and `schema` (an unmet `min`
  constraint between the two documents' types) — each entry with its score, per-family rank and
  reasons. Pairs already linked, or recorded as not related, are left out by one containment rule
  (`excluded.linked`, `excluded.notlinked`); an unanchored section comes with the `plumb anchor`
  command that gives it an address. `related.no-subject` (exit 1) for a subject without a usable ID.
- **`plumb related --all [--limit <n>]`** ranks the strongest unlinked document pairs of the
  corpus; a pair linked anywhere between the two documents is never listed. `related.usage`
  (exit 2) for a subject with `--all`, or neither.
- **`plumb sections [<file|id>…]`** exports every section with its address or anchor command,
  heading path, lines, the exact prose `plumb related` indexes, and its signals (references in
  and out, mentions, keys, terms), for an external retriever; files without a usable ID are
  listed in `skipped`. `sections.unknown` (exit 1) for an argument naming no document ID or
  corpus file (for an address inside a document the hint names that document). The embedding
  recipe in docs/semantic-linking.md maps a retriever's hits back to addresses.
- **`plumb notlink <a> <b> --related --reason <why>`** records that two items are not related
  (`{"from","to","kind":"related","reason"}` in `plumb.notlinks`, no `text`), so `plumb related`
  never lists the pair. Refusals: `notlink.unknown` (an address that does not resolve),
  `notlink.already-dismissed`, `notlink.never-listed` (the same item twice, or one inside the
  other). `--prune` removes a related record only when an address no longer resolves.
- **Skill `discover`** (`plumb skill discover`, installed as `plumb-discover`): the loop for
  references the text does not state — mentions first, `plumb related`, read both ends, classify
  with a rubric, an independent check before every link, anchor, link or record as not related,
  and a reading budget. `relate` and `onboard` point to it.
- **Post-edit hook pointer**: for each edited document with a usable ID, every host's post-edit
  text ends with `` Semantic candidates: `plumb related <id>` (skill `discover`). `` (one summary
  line when the lines would take more than a quarter of the cap). Static text: the hook ranks
  nothing; exit code and decision unchanged.
- **MCP**: three new tools, `anchor`, `related` and `sections` (the same results; `related` and
  `sections` cut long lists with `truncation`).
- **JSON Schemas** (format 1): new `anchor`, `related` and `sections`; `notlink` gains the
  record `kind` (`related`) and an optional `text`.
- **Evaluation**: a synthetic gold corpus (`tests/fixtures/semantic-gold/`) with planted links and
  decoys; `cargo test -p plumb --test semantic_eval` asserts recall, mean reciprocal rank and decoy
  order floors and prints the measured table (docs/semantic-linking.md "Evaluation").
- **Compatibility (FR-060)**: every existing command and MCP tool gives 0.1.7's output and exit
  codes apart from the version string, except:
  - `plumb skill` and `plumb skill --install` (the skill `discover`, `plumb-discover`);
  - the post-edit hook of every host: the added pointer lines (a post-edit text near the cap
    keeps fewer entries, and its truncation notice counts them);
  - MCP `tools/list` (the three new tools; the `skill` tool's description and name list gain
    `discover`) and the `initialize` instructions' skill list (gains `discover`);
  - the `relate` and `onboard` skill bodies (and docs/onboarding.md): shortened wording and one
    sentence pointing to `discover`;
  - `plumb notlink` accepts `--related`;
  - `plumb.notlinks` readers: a `related` record is never counted as an unused mention record,
    so `mentions` counts stay as in 0.1.7.

  plumb 0.1.7 and earlier do not know the `related` kind: they read such a record as a
  malformed `plumb.notlinks` line (`notlinks.malformed`, exit 5 for `mentions`, `status` and
  `notlink`). Upgrade every plumb that reads the repository, CI included, before recording one.
  Lock, snapshot and every other record format are unchanged.
- Generated hook and MCP commands carry `--expect-version 0.1.8`: after upgrading, run
  `plumb plugin` (with your `--host` options) again and commit the result, and run
  `plumb skill --install` again (`plumb skill --install --check` exits 1 until then).

## 0.1.7 — spec 008: resolution fixes

- **Paths are read by declared structure** ([docs/mentions.md](docs/mentions.md#path-resolution)):
  a path in a code span or a link or image destination is percent-decoded and read against its
  **readings**, nearest first: the mentioning file's directory, every declared path root that
  contains the file (longest first), then the corpus root; `/x` reads the corpus root only,
  `./x` and `../x` the file's directory only. The nearest candidate wins. A mention marker in the
  path's own block (paragraph, heading, list item or table row) that names a candidate selects
  it, whatever its rank.
- **Ambiguous paths**: when the nearest candidate is the mentioning file itself and a farther
  reading names another file (`CLAUDE.md` in a sub-project's own `CLAUDE.md`), the path is no
  longer dropped as a self mention: `plumb mentions` lists it in `ambiguous_paths` with its
  candidates and a `link_command` each (`counts.ambiguous_paths`). Resolve it with `/`, `./` or a
  mention marker in the same block.
- **Unresolved paths** ([docs/mentions.md](docs/mentions.md#missing-files)): a path that names no
  file while every reading lies in the corpus domain (inside the root, matched by `[corpus]
  include` and by no `exclude`) is listed in `unresolved_paths` with a `hint` (the closest corpus
  path) and a `notlink_command` (`counts.unresolved_paths`, `counts.unresolved_dismissed`).
  Paths to excluded or non-corpus files, or out of the root, stay silent.
  `plumb notlink <from> path: --text <path as written> --reason <why>` records one as meant as
  written; `--review` writes reject-only lines of kind `unresolved` (an accept is
  `review.accept-unresolved`).
  `plumb status` counts both kinds in `mentions.unresolved_paths` and
  `mentions.ambiguous_paths` and a `Paths:` line (never the next step); the post-edit hook lists
  those of the edited file.
- **`[mentions] unresolved_paths = "finding"`** (default `"advisory"`): unresolved and ambiguous
  paths are the validation errors `path.unresolved` and `path.ambiguous`; `plumb lock` refuses
  them, `plumb notlink … path:` is refused (`notlink.strict-paths`), and a review line naming one
  is `review.strict-paths`. The guide gains a `## File paths` section.
- **Key bindings** ([docs/mentions.md](docs/mentions.md#key-bindings)): `[numberings.<name>]
  binds` lists the regions (globs, `type:<doc_type>`, `doc:<id>`, `doc:<id>#<anchor>`) in which
  that numbering's keys are the ones meant; at a key token inside bound regions only the
  numberings binding the innermost region are read, elsewhere resolution is unchanged. A `binds`
  entry naming no part of the corpus is `numbering.unknown-bind` (with the closest ID or anchor);
  `plumb rename-id` refuses to rename an ID or section address named in `binds`.
  `ambiguous = "finding"` on a numbering makes a citation that matches several definitions, one
  of them that numbering's, the error `citation.ambiguous`.
- **Section titles and code spans**: an entry `{ headings = true }` in `[mentions] names` (with
  `scope` and `case`) makes the title of every anchored section a name of that section, the
  mentioning document's own sections first; `ambiguous_names` entries for it have `field`
  `#heading` and `sections`. `[mentions] code_spans = true` makes a code span that holds exactly
  an ID, a key, a name or a term a mention of it; a span naming a corpus file stays a path (also
  a self tie or a file without an ID), and a span matched this way is never an unresolved path.
  Section numbers are keys of a numbering whose `forms` include `heading`.
- **New rule codes** `path.unresolved`, `path.ambiguous`, `citation.ambiguous`,
  `numbering.unknown-bind` (errors); refusal codes `notlink.strict-paths`,
  `review.accept-unresolved`, `review.strict-paths`. **JSON Schemas** (format 1, additive): every
  schema that enumerates rule codes gains the four codes; `mentions` gains `ambiguous_paths`,
  `unresolved_paths`, their counts and `ambiguous_names[].sections`; `mentions-review` the kind
  `unresolved`; `status` the path counts. New members are omitted when empty or zero.
- The shipped skills `relate`, `edit` and `onboard` (and [docs/onboarding.md](docs/onboarding.md))
  describe ambiguous and unresolved paths, the reject-only review lines and the new keys.
- **Compatibility**: for a schema without `unresolved_paths`, `binds`, `ambiguous`, a
  `{ headings = true }` entry and `code_spans`, output and exit codes of `validate`, `check`,
  `lock`, `stale`, `graph`, `view`, `ack`, `escalate`, `link`, `rename-id`, `coverage`, `guide`,
  `plugin`, the stop hook and their MCP tools are 0.1.6's apart from the version string. Advisory
  mention output (`mentions`, `status`, hook lists, `impact`/`requirements` mention lists, review
  lines) is 0.1.6's apart from the version string and these classes:
  - C1: paths are percent-decoded (`my%20notes.md` names `my notes.md`);
  - C2: `./x` and `../x` are read from the mentioning file's directory only;
  - C3: a path naming the mentioning file first and another file further out is an ambiguous
    path, no longer a dropped self mention;
  - C4: paths that name no file of the corpus are listed as unresolved;
  - C5: a mention marker in the path's own block selects the candidate it names;
  - C6: every path root containing the file is a reading, not only the nearest;

  and the fields derived from them (counts, the `status` next step, unused markers and unused
  not-a-link records). Upgrade step: run `plumb mentions`; resolve ambiguous paths with `/`, `./`
  or a mention marker; correct unresolved paths or record them with
  `plumb notlink <from> path: --text <text> --reason <why>`; review the unused records
  `plumb mentions --all` lists before
  `plumb notlink --prune`. `plumb skill --install --check` reports a mismatch until
  `plumb skill --install` is run again (the `relate`, `edit` and `onboard` skills changed).

  plumb 0.1.6 rejects a schema using a new key with `unknown-key` (exit 3) and reports a
  `path:` record in `plumb.notlinks` as malformed. Lock, snapshot and record formats are
  otherwise unchanged.
- Generated hook and MCP commands carry `--expect-version 0.1.7`: after upgrading, run
  `plumb plugin` (with your `--host` options) again and commit the result, and run
  `plumb skill --install` again.

## 0.1.6 — spec 009: agent-ready plumb

- **Set up from nothing**: in a repository without `plumb.toml`, every `no-corpus` error (CLI,
  JSON, hooks and MCP tools) ends with one sentence: run `plumb skill onboard` for the steps and
  `plumb init` for a draft schema (MCP: the `skill` tool). The hooks never clip that sentence.
- **`plumb init [--out <path>|-] [--depth <n>]`** drafts `plumb.toml` from the repository
  layout: a document type per folder that holds markdown (folders deeper than `--depth`, default
  2, belong to their ancestor), `instructions` for `CLAUDE.md`, `AGENTS.md` and `GEMINI.md` in
  any folder, fields from the frontmatter keys in use with their kinds, `[corpus] exclude` for
  dot folders, git-ignored paths and symbolic links (never followed), and a `draft` entry at every
  spot that needs a decision. It prints the groups with one `plumb adopt` command each, and the
  next commands. Needs no `plumb.toml`; refuses (`init-exists`, exit 1, nothing written) when the
  target exists or, without `--root` and `--out`, a parent directory has one. A file whose
  frontmatter cannot be parsed is counted and listed (`unparsed`, exit 1).
- **Draft entries** (`draft = "<question>"`) in `[corpus]`, `[doc_types.<t>]`,
  `[doc_types.<t>.fields.<f>]` and `[ref_types.<r>]`: each open one is a `schema.draft` finding
  at its line of `plumb.toml` (exit 1), so `plumb check` stays blocked and `plumb lock` refuses
  until the decision is made and the line deleted. A `draft` value that is not a non-empty string
  is a schema error (exit 3).
- **`plumb adopt <doc-type> <pattern>…`** gives existing files of one document type their
  frontmatter: `id` (the type's `id_prefix`, a hyphen and a slug of the file name; of the whole
  path when that ID would collide with another file's or an existing ID), `type`, and `title`
  from the first heading. Files that already have an `id` are skipped; an instruction file is
  adopted only by a pattern that names it. All or nothing: a pattern that matches no corpus file
  (`adopt.no-match`), an ID that still collides (`adopt.collision`), an empty slug
  (`adopt.slug-empty`), a file whose frontmatter has another `type` (`adopt.type-conflict`) or
  cannot be parsed (`adopt.frontmatter`), or an unknown document type (`type.unknown`) refuses
  with exit 1 and writes nothing.
- **`plumb skill`** ships four workflow skills in the binary: `onboard` (setup from a repository
  without `plumb.toml` to a locked, connected corpus), `relate` (links, mentions and their
  configuration), `edit` (changing documents consistently) and `maintain` (staleness, schema
  changes, renames, upgrades, CI, the view). `plumb skill` lists them, `plumb skill <name>`
  prints one, `plumb skill --install [--home <dir>]` writes them as `plumb-<name>/SKILL.md` into
  every user-level skill folder of the host registry (`~/.claude/skills`, `~/.agents/skills`),
  and `--check` compares instead (exit 1 when they differ from the binary, for example after an
  upgrade). It never overwrites a `SKILL.md` that plumb did not write (`skill-foreign`, exit 5);
  without `--home` and `HOME` (`USERPROFILE` on Windows) it fails with `no-home`.
  [docs/onboarding.md](docs/onboarding.md) is now the text of `plumb skill onboard`.
- **MCP**: a `skill` tool, listed last in every `tools/list` with or without a schema, returns
  the same text as `plumb skill <name>` (exempt from the text caps; needs no corpus).
  `initialize` resolves the root: with a corpus, `instructions` gains one sentence naming the
  `skill` tool; without one, it says plumb is not set up there, to call `skill` with `onboard`
  and run `plumb init`, and to restart the server afterwards.
- **`plumb status`**: two next steps before `fix-findings`: `decide-schema` (open `draft`
  entries) and `adopt` (touched files without an ID: `frontmatter.missing`, `id.missing` or an
  empty `id`, with their folders and counts, at most 10).
- **New rule code** `schema.draft` (error). **JSON Schemas** (format 1, additive): every schema
  that enumerates rule codes gains `schema.draft`; `status` gains the next-step kinds
  `decide-schema` and `adopt`; new `schemas/init.schema.json`, `schemas/adopt.schema.json` and
  `schemas/skill.schema.json`. Exit codes of the new commands are in
  [docs/exit-codes.md](docs/exit-codes.md).
- **Compatibility**: for an existing corpus, output and exit codes are 0.1.5's apart from the
  version string and these changes:
  - `plumb status` names `adopt` instead of `fix-findings` as the next step while a touched file
    has no ID (`frontmatter.missing`, `id.missing`, an empty `id`);
  - the repository skill that `plumb guide` and `plumb plugin` write gains one sentence in
    "Onboarding an existing knowledge base", pointing to `plumb skill onboard` (MCP: the `skill`
    tool): `plumb guide --check` and `plumb plugin --check` report a mismatch until you run
    `plumb plugin` (with your `--host` options) or `plumb guide` again and commit the result;
  - every `no-corpus` message ends with the setup sentence above;
  - MCP: `tools/list` has the `skill` tool, and `initialize.instructions` the extra sentence;
    every tool's `outputSchema` allows the new `guidance.kind` values `decide-schema` and
    `adopt`;
  - `plumb --help` ends with a line for agents pointing to `plumb skill`.

  A schema without `draft` keys parses as before; plumb 0.1.5 rejects a `draft` key with
  `unknown-key` (exit 3). Lock, snapshot and record formats are unchanged.
- Generated hook and MCP commands carry `--expect-version 0.1.6`: after upgrading, run
  `plumb plugin` (with your `--host` options) again and commit the result, and run
  `plumb skill --install` again.

## 0.1.5 — onboarding walkthrough

- **Docs**: [docs/onboarding.md](docs/onboarding.md) takes an existing repository with markdown
  files from survey through schema, IDs (frontmatter added to existing files), links
  (`plumb mentions`, one at a time or in bulk with `--review`/`--apply`), lock, and connecting the
  agent and CI, using only existing commands. The README's "Set up" links to it.
- No behaviour change: output and exit codes are 0.1.4's, apart from the version string.

## 0.1.4 — emphasis-line definitions under a bold title line

- **Fix**: with `forms = ["emphasis-line"]`, a register paragraph whose first line is a bold
  title (`**Records are kept for seven years.**`, also followed by text on the same line) and
  whose second line starts with the emphasized key (`*ADR-12 · accepted · 2026-03-01*`) now
  defines the key; 0.1.3 read only a key at the paragraph's start, so this common layout gave
  undefined citations. Only the first and second line count: a key on a third line, or after a
  first line that is not bold, stays a citation. With `entries = true` the title line belongs to
  its entry (the previous entry ends before it), and `plumb link` writes the marker at the end of
  the key line. The guide's `emphasis-line` texts describe the layout.
- Schemas without `emphasis-line` give exactly 0.1.3's output.

## 0.1.3 — spec 007: register precision

- **Declared definition forms** (`forms` on `[numberings.<name>]`): the block forms that define a
  key, a non-empty set of `table-row`, `list-item`, `heading` and the new `emphasis-line`.
  Without `forms` a numbering keeps 0.1.2's three forms. A key at the start of any other block of
  a register is a citation: of the register's own definition when there is one, otherwise an
  undefined citation.
- **Definition sections** (`sections`): section addresses `<doc-id>#<anchor>`; in a register
  named by one of them, only blocks inside the named sections (subsections included) define keys.
  An "Open questions" table or reading list that starts rows with keys no longer gives false
  `numbering.duplicate` findings, so `plumb lock` is no longer refused for them. `forms` and
  `sections` decide every use of definitions: citations, `key` mentions, duplicates, entries, the
  lock and snapshot entry lines, and the guide.
- **Emphasized definition lines** (`forms = ["emphasis-line"]`, opt-in): a top-level paragraph
  whose first inline element is emphasis or strong emphasis starting with the key
  (`*RFC-12 · accepted*`) defines it. With `entries = true` such a definition is an entry whose
  text runs to the next heading or definition; an inline reference marker anywhere in that text
  is the entry's marker, and `plumb link` writes it at the end of the emphasized line.
- **Path roots** (`[mentions] path_roots = [{ dir, description }]`): a path written in a file
  below a declared sub-project directory is resolved relative to the file's directory, then
  relative to the nearest root, then relative to the corpus root (a leading `/`: the corpus root
  only). plumb never detects sub-projects itself.
- **New rule codes** (errors, at `plumb.toml` line 1, with a hint): `numbering.unknown-section` (a
  `sections` address that names no section of a register of the numbering) and
  `path-root.unknown` (a path root that contains no corpus file). The JSON Schemas that enumerate
  rule codes gain both values (format 1, additive).
- **`plumb rename-id`** (and MCP `rename_id`) refuses, exit 1 and nothing changed, to rename an ID
  or anchor that a `sections` address names (rule `numbering.unknown-section`): it never edits
  `plumb.toml`, so the address would name no section afterwards. Change the ID or anchor in the
  document and in `plumb.toml` by hand, then run `plumb rename-id` to rewrite the references.
- **Guide**: "Numbered items" names declared forms, definition sections and emphasized-line
  entries; a "Paths in sub-projects" section lists the path roots. Only for schemas that declare
  them.
- **Compatibility**: every 0.1.2 schema behaves unchanged (output and exit codes byte-identical,
  apart from the version string; pinned by `guard_007` on every pre-007 fixture), except for the
  entry fingerprint fix below, and the default
  example schema is unchanged. plumb 0.1.2 rejects a schema that uses `forms`, `sections` or
  `path_roots` with `unknown-key` (exit 3). Lock and snapshot formats are unchanged.
- **Fixed: entry fingerprints inside tables and lists.** A table-row or list-item entry (006), or
  an emphasized-line entry ending at a table row, could take tokens of the next row or item into
  its fingerprint, depending on layout (for example the last items of a list followed by a
  paragraph). Editing one
  entry could then mark a neighbouring entry's dependents stale, while the edited entry's own
  dependents were not marked stale. Each entry's fingerprint now covers exactly its own text.
  Section fingerprints are unchanged. Upgrade step: with a lock written by 0.1.2 for an affected
  layout, `plumb stale` can list dependents of such an entry as unresolved although the old and new
  text are identical, and `plumb lock` refuses until they are resolved. Review each listed pair
  (an edit made under 0.1.2 may have been missed), then `plumb ack <dependent> --on <entry>
  --reason "..."` it, run `plumb lock`, and commit `plumb.acks` with the lock. The locks of this
  repository's fixtures are unaffected.
- Generated hook and MCP commands carry `--expect-version 0.1.3`: after upgrading, run
  `plumb plugin` (with your `--host` options) again and commit the result.

## 0.1.2 — spec 006: onboarding an existing knowledge base

- **Instruction files in the corpus**: `examples/schema/plumb.toml` no longer excludes
  `AGENTS.md`, `CLAUDE.md` and `GEMINI.md` and declares the `instructions` document type
  (`dir = "."`). plumb's managed block in any corpus file is plumb's own: it is left out of
  fingerprints, source hashes, `plumb.snapshot` texts, sections, mentions and markers, so
  rewriting it never makes a file touched or stale. New findings `managed-block.damaged`
  (damaged markers) and `marker.in-managed-block` (a `plumb:` marker inside the block). A
  corpus file holding only the block is plumb-owned, not a document: `validate` counts it in
  the new field `plumb_owned_files`. A block written before the frontmatter gives
  `frontmatter.missing` with the fix "move plumb's block below the frontmatter".
- **`plumb plugin`**: no longer refused with `plugin-in-corpus` for `AGENTS.md` and `GEMINI.md`
  (other generated paths keep the refusal). On a first block write into a locked, untouched
  corpus file it also refreshes that file's `src` in `plumb.lock` and its `plumb.snapshot`
  records in the same write; the result's `paths` then lists them with the new kinds `lock` and
  `snapshot` (only when their bytes change; never with `--check`). New exit-5 refusals (code
  `managed-block`) when its line-based block location and the corpus reading disagree, or when
  an appended block would not be read as a block; and when such a first write is planned and
  `plumb.lock` or `plumb.snapshot` cannot be read. Paths outside the corpus are written first,
  exactly as before; the corpus block files with `plumb.lock`/`plumb.snapshot` last, in one
  batch.
- **Upgrading from 0.1.1**: a schema that still excludes the instruction files behaves exactly
  as in 0.1.1. To include them: remove them from `[corpus] exclude`, add the `instructions`
  type, run `plumb validate` and follow its fixes (frontmatter first in each file), run
  `plumb plugin` again, then `plumb lock`. Nothing is migrated automatically and no file is
  rewritten by an upgrade.
- **`frontmatter.missing`**: the fix shows the frontmatter to add and lists the schema's
  document types.
- **Fix, `plumb new`**: a document type with `dir = "."` writes `<slug>.md` at the corpus root;
  it panicked before.
- **Not-a-link records** (`plumb.notlinks`): `plumb notlink <from> <to> --text <text> --reason
  <why>` records that a mention is not a link, without editing the text; `--prune` removes
  records whose mention is gone, `--normalize` repairs a union merge (add `plumb.notlinks
  merge=union` to `.gitattributes`). A recorded mention has the new status `dismissed`: listed
  only by `plumb mentions --all`, never by the hooks, `impact`, `requirements` or MCP, and not
  counted as unlinked by `status`. Mentions gain `notlink_command`; the `mentions` result gains
  `counts.dismissed`, `unused_notlinks` and `notlinks_problems`; `impact`, `requirements` and
  `status` gain `notlinks_problems` (only when there are problems), `rename-id` too for the
  malformed lines it kept. New MCP tool `notlink`. Only the mention commands, the advisory lists
  of `impact`, `requirements` and the post-edit hook, and `rename-id` read the file: `validate`,
  `lock`, `stale`, `check` and the stop hook never do.
- **Scoped and case-insensitive names**: an entry of `[mentions] names` may be a table
  `{ field, scope, case }`; `scope` lists path globs and `type:<doc_type>` entries of the
  mentioning files, `case = "ignore"` matches every spelling. A value is ambiguous only in the
  files that see several of its documents.
- **Path mentions**: a code span or link destination that names a corpus file (relative to the
  file, or to the corpus root with a leading `/`; a `#fragment` naming an anchor names the
  section) is a mention of kind `path`, advisory like every mention.
- **Numberings** (`[numberings.<name>]`): keys such as `ADR-12` defined in register documents
  (top-level table rows, list items, headings) and cited anywhere in scope; a citation is a
  mention of kind `key`, an undefined key an undefined citation (`undefined` in the `mentions`
  and `status` results, the finding `citation.undefined` only with `undefined = "finding"`).
  New findings `numbering.duplicate`, `numbering.unknown-register`.
- **Review and apply**: `plumb mentions --review` writes one line per suggestion;
  `plumb mentions --apply <file|->` links every accept as `plumb link` would and records every
  reject as `plumb notlink` would, all or nothing (`review.*` refusals). MCP: `mentions` with
  `review: true`, `mentions_apply`.
- **Entries** (`entries = true` on a numbering): table-row and list-item definitions are graph
  nodes with the address `<doc-id>@<key>`, accepted by every command that takes an address; a
  reference marker may stand inside an entry.
- **Changed rule code**: a reference target `<id>@<key>` is now an entry address in every
  corpus. One that names no entry is `ref.unknown-target` (it was `ref.malformed` in 0.1.1),
  also in corpora without numberings; the exit code is unchanged.
- **New input error**: `plumb mentions`, `plumb status` and `plumb notlink` exit 5 when
  `plumb.notlinks` has a malformed line or cannot be read (their MCP tools return `isError` with
  `exit_code: 5`); `impact` and `requirements` report it in `notlinks_problems` with
  `complete: false` instead, and the post-edit hook adds a notice line.
- **Format 1, additive**: new mention kinds `path` and `key`, the status `dismissed`, node kind
  `entry`, and the result fields listed above; no existing field or exit code changed (pinned by
  `sc010_only_additive_differences_from_0_1_1` against 0.1.1 on every pre-006 fixture).
- **Forward compatibility**: a lock or snapshot with entry lines, produced only by schemas with
  `entries = true`, is rejected by plumb older than 006 (which also rejects such a schema).
  Corpora without entries keep a lock every earlier plumb reads.
- **Performance**: on the 2,000-file onboarding corpus, validation, `mentions` and the post-edit
  hook stay far below their budgets. `mentions --apply` of 1,500 decisions is 444 ms of plumb's
  work; end to end it takes about 2.5 s on macOS, because every written file is flushed to disk
  as with any other plumb write. The spec's apply budget excludes that flush (FR-063;
  docs/benchmarks.md, "T067"). On corpora without the 006 features, the instruction-count
  benchmarks stay within 3% of 0.1.1.
- Generated hook and MCP commands carry `--expect-version 0.1.2`: after upgrading, run
  `plumb plugin` (with your `--host` options) again and commit the result.

## 0.1.1

- **Example schema**: `examples/schema/plumb.toml` excludes the agent instruction files
  `AGENTS.md`, `CLAUDE.md` and `GEMINI.md`. They are not knowledge base documents; with the
  knowledge base at the repository root they were corpus files (`frontmatter.missing`), and
  `plumb plugin --host all` was refused with `plugin-in-corpus`. If you copied the example
  before, add them to `[corpus] exclude` yourself.
- **Fix, `plugin-in-corpus`**: the refusal's fix now names exclude patterns that really exclude
  the generated files: `**/.*/**` for a file in a hidden directory, otherwise the file's path
  with glob characters escaped (for example `"AGENTS.md", "GEMINI.md"`), all in one message,
  written so they can be copied into `plumb.toml` as they are. It suggested `**/.*/**` for every
  file before, which does not exclude `AGENTS.md` or `GEMINI.md` at the corpus root.
- Generated hook and MCP commands carry `--expect-version 0.1.1`: after upgrading, run
  `plumb plugin` (with your `--host` options) again and commit the result.

## 0.1.0 — spec 005: other agent hosts

Additive within JSON output format 1; Claude Code output unchanged. Specification:
`specs/005-host-agnostic/spec.md`; contracts: `specs/005-host-agnostic/contracts/`; user
documentation: [docs/hosts.md](docs/hosts.md). Ports plumb's existing hooks, MCP server and guide
to other hosts; no new plumb behaviour.

- **`plumb plugin --host <list>`**: `claude-code`, `codex`, `gemini`, `copilot`, `cursor` or
  `all`, comma-separated or repeated; output in that order, each shared path once. Without
  `--host`, exactly the previous behaviour and bytes. `--layout`, `--project` and `--out` apply to
  Claude Code only (exit 2 without `claude-code`). New managed blocks in `AGENTS.md`, `GEMINI.md`
  and `.codex/config.toml` (result `kind: "block"`); the host-neutral guide at
  `.agents/skills/plumb/SKILL.md`. New exit-5 refusals: damaged block markers (code
  `managed-block`), an unparseable `.codex/config.toml`, `mcp_servers.plumb` outside plumb's
  block, a `.cursor/hooks.json` whose `version` is not 1 ([docs/exit-codes.md](docs/exit-codes.md)).
- **New hook adapters**: `plumb hook codex post-edit|stop`, `hook gemini post-edit|stop`,
  `hook copilot stop`, `hook cursor stop`: the Claude Code texts in each host's documented
  format; exit 0 always. With `--format json` the payload is in `result.output`.
- **Fix, `plumb plugin --layout project`**: the MCP entry in the project `.mcp.json` now has the
  relative `--root <kb>` instead of `--root ${CLAUDE_PROJECT_DIR}/<kb>`, which Claude Code does
  not expand in a project `.mcp.json` (every tool call failed with `no-corpus`). The plugin
  layout is unchanged. Regenerate with `plumb plugin --layout project`.
- **`plumb hook claude stop`** stays silent (JSON: `result.silent: true`) when Cursor or Copilot
  runs it from `.claude/settings.json` and that host's own plumb stop hook is present, so the stop
  check does not run twice (FR-013).
- **Gaps are stated, not hidden**: the parity table in [docs/hosts.md](docs/hosts.md) is generated
  from the host modules and checked by a test; every gap is also in the host's pointer block;
  [docs/ci.md](docs/ci.md) lists which hook guarantee each CI check stands in for. Copilot and
  Cursor get no post-edit feedback and no message for the user; Codex post-edit feedback is
  unverified. End-to-end scripts per host in `tests/e2e/hosts/` (not yet run). How well
  non-Anthropic models act on plumb's feedback is not measured.

## 0.1.0 — spec 004: knowledge graph view

Additive within JSON output format 1. Specification: `specs/004-knowledge-graph-view/spec.md`;
contracts: `specs/004-knowledge-graph-view/contracts/`; user documentation:
[docs/view.md](docs/view.md).

- **New command `plumb view [--out <path>] [--no-text]`**: writes one self-contained HTML file
  (default `plumb-view.html` in the working directory) that shows the corpus as a knowledge
  graph: groups (folders by default) as circles at the group level, with a deterministic layout
  computed by plumb. The file embeds its data, renderer, style sheet and fonts (Inter and Source
  Serif 4, SIL OFL 1.1) and loads nothing. Exit 0 when written without findings, 1 when written
  with findings (as `graph`), 3 on schema errors, 5 on corpus input errors (still written) or a
  refused or failed write. JSON Schema `schemas/view.schema.json`. No MCP tool.
- **`plumb.toml`:** optional `[view]` table (`title`, `group_by`, `exclude`, `hide_ref_types`),
  validated for every command (exit 3).

## 0.1.0 — spec 003: agent knowledge access

Additive within JSON output format 1. Specification: `specs/003-agent-knowledge-access/spec.md`;
contracts: `specs/003-agent-knowledge-access/contracts/`; user documentation:
[docs/mentions.md](docs/mentions.md).

- **New command `plumb mentions [<target>…] [--touched] [--all]`** and MCP tool `mentions`:
  text that names a document, section, configured name or defined term without a declared
  reference, each with the `plumb link` command and the mention marker that resolve it. Exit 0
  whenever computed, 1 for a refused narrowing target. JSON Schema `schemas/mentions.schema.json`.
- **New command `plumb coverage --from … --to … [--via …] [--direction …] [--max-depth <n>]
  [--covered]`** and MCP tool `coverage`: which X nodes have no path to (or from) any Y node,
  in one call. Exit 0 whenever computed, 1 for a refused selector. JSON Schema
  `schemas/coverage.schema.json` (`covers: "declared"`).
- **New command `plumb ref-profile [--ref-type <name>]`** and MCP tool `ref_profile`: the
  (source type → target type) pairs per reference type, with counts and examples, and
  constraint suggestions in `[[constraints]]` syntax (never applied). Exit 0, 1 for an unknown
  type. JSON Schema `schemas/ref-profile.schema.json`.
- **New fields:** `impact` and `requirements`: `mentions` (unlinked mentions; advisory, never
  part of the dependents or requirements) and `covers: "declared"`; `stale`:
  `covers: "declared-hard"`; `status`: `mentions: {touched, corpus}`; `graph`: file nodes'
  `fields` (declared frontmatter values, string or array of strings; `null` for sections).
- **Fixed wording (text and MCP guidance):** `impact`, `requirements` and `coverage` end with
  `Covers declared references only; text that names an item without a reference: plumb
  mentions.`; `stale` with `Covers declared hard references only; soft references never make
  anything stale.`
- **New next-step kind `link-mentions`** in `status` (`next_step.kind`) and in the MCP
  `guidance.kind` enum, between `wait-on-user` and `lock`. Consumers that switch exhaustively
  on the kind must handle it.
- **Post-edit hook:** the dependents block ends with the line `Covers declared references only;
  text that names an item without a reference: plumb mentions.`, and a block "Named without a
  declared reference" lists the unlinked mentions in the edited file and of its changed items
  (cut first under the 9,000-character cap). Its exit code and JSON shape are unchanged; the
  stop hook and `check` never consider mentions.
- **`plumb.toml`:** optional `[mentions]` table (`addresses`, `terms`, `names`); `mention` is a
  reserved marker keyword and reference-type name (`[ref_types.mention]` is the schema error
  `reserved-name`).
- **Markers:** `<!-- plumb:mention <id>[#<anchor>] -->`, inline in a paragraph, heading, list
  item or table row, or as a line of a heading's marker block, is valid (it was
  `marker.misplaced` inline before); it is not a reference and creates no edge. `rename-id`
  rewrites it.
- **Guide and plugin:** new sections "What plumb's results cover", "Unlinked mentions",
  "Importing existing material" and "Scripting against the graph", the three new tools or
  commands, and the mention marker syntax; `guide --check` and `plugin --check` report
  committed guides generated before 003 as out of date (regenerate with `plumb guide` /
  `plumb plugin`).

## 0.1.0 — spec 002: agent context

Everything below is additive within JSON output format 1 (`plumb_format: 1`); 001's outputs,
files and exit codes keep their meaning. Specification: `specs/002-agent-context/spec.md`;
contracts: `specs/002-agent-context/contracts/`.

### Format 1: additive changes consumers must know about

- **New stale status `escalated`.** A `StaleEntry.status` can now be `escalated` (the decision
  was handed to the user and is recorded in `plumb.escalations`). Consumers that switch
  exhaustively on `status` must handle it.
- **New exit code 6: waiting on the user.** `stale` and `check` exit 6 when nothing is
  unresolved and at least one open item is escalated. Precedence: 3, then 5, then 4, then 1,
  then 6, then 0 ([docs/exit-codes.md](docs/exit-codes.md)).
- **New fields** (`specs/002-agent-context/contracts/output-json.md`):
  - every `errors[]` entry: `cwd` and `resolved` (absolute; set on path errors only, otherwise
    `null`);
  - `stale`: `StaleEntry.passed_on`, `question`, `caveat`, `change` (old and new text),
    `requirements`; `counts.escalated`; `result.snapshot`;
  - `lock`: `refused_by.escalated`, `refused_by.escalated_findings`, `snapshot_written`,
    `snapshot_check`;
  - `ack`: `origin`, `origin_fp`, `caveat` on acknowledgements; `removed_escalations`;
  - `impact`: `graph_findings`, `queried`;
  - `validate`: `Finding.escalation_question`;
  - `hook claude stop --format json`: `result.outcome`;
  - `new`, `link`, `rename-id`: `edits` may list `plumb.escalations` and `plumb.snapshot`.
- **New results:** `escalate`, `requirements`, `check`, `status`, `plugin`. JSON Schemas for all
  of them are in `schemas/`.

### `plumb.acks` version 2 header rule

The header is `{"plumb_acks":2}` exactly when at least one entry has `origin`, `origin_fp` (the
acknowledgement of a passed-on pair) or `caveat`; otherwise it stays `{"plumb_acks":1}`, so a
file with only 001-style entries is byte-identical to before. plumb reads both versions.

### New files at the corpus root (all committed)

- `plumb.snapshot`: the text of every hard-reference target at the last lock, written with
  `plumb.lock` by `plumb lock` and checked by `plumb lock --check`. It supplies the old text of
  each stale pair (no git needed). On the generated 2,000-file corpus: 1,038,826 bytes, 2,547
  entries ([docs/benchmarks.md](docs/benchmarks.md)).
- `plumb.escalations`: questions waiting on the user (pairs and validation findings), one JSON
  line per entry, union-mergeable like `plumb.acks` (add `plumb.escalations merge=union` to
  `.gitattributes`).

Formats: [docs/lock-format.md](docs/lock-format.md).

### New commands and options

- `plumb escalate` (pairs, `--finding`, `--prune`, `--normalize`), `plumb requirements`,
  `plumb check`, `plumb status`, `plumb mcp` (MCP server with one tool per command),
  `plumb plugin` (generated Claude Code integration, `--check` for CI).
- `plumb ack --origin`, `--caveat`; `plumb stale --baseline-snapshot`; global `--cwd`,
  `--project-dir`, `--expect-version`.
- The stop hook has three outcomes: complete, blocked, waiting on the user; the post-edit hook
  shows the old → new text of what the edit changed.
- `plumb guide` writes the review workflow and decision rules besides the schema; the guide
  names the corpus root relative to the project directory.

### CI

Add `plumb plugin --check` (when the integration is committed) and copy the target branch's
`plumb.snapshot` next to its lock for `plumb stale --baseline` ([docs/ci.md](docs/ci.md),
[examples/github-actions/plumb.yml](examples/github-actions/plumb.yml)).

### Agent eval follow-ups

- Requirement lines in `stale` text and in the post-edit hook use the label `direct <distance>`
  (as `plumb requirements` and the dependents block), not `requirement 1`.
- A whole-document requirement's `text` (JSON and text) is the document without its
  frontmatter; the snapshot still holds the whole file.
- `plumb lock`'s refusal summary uses the counts and words of `stale`
  (`n unresolved, m escalated, …`); the MCP `lock` tool's guidance for a refusal caused only by
  escalated items is `wait-on-user`.
- The guide and docs/claude-code.md say that `plumb.snapshot` is plumb's record of old texts,
  not live content.
