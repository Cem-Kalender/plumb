# CLI contract: 0.1.10 additions

Exit codes unchanged: 0 success, 1 refused or findings, 3 schema errors, 5 input errors.

## `plumb anchor <scope> <heading> [--line <n>] [--anchor <name>] [--dry-run]`

`--dry-run`: plan, validate and report; write nothing. MCP `anchor` gains `dry_run` (boolean,
optional). The first text line's choice ("anchored", "would anchor", "already anchored") is the
JSON's `created`, `dry_run` and `already_anchored` (spec FR-006).

Text output (created or dry run; `<verb>` is `anchored` or `would anchor`). The example is one
run: row D15 on `ab012-anchor` (`names = [{ headings = true }]`; the four occurrences under
`## Crossing` move to the new section, each differing only in `source` and the commands built
from it, so all 4 are moves; `note-quay` writes "Crossing" twice; N = 4 documents).
Line numbers depend on T008's fixture; its golden pins them. State after US2: the `Title …`
line is FR-013's (T021); at US1 the output ends with the `added:` line.

```text
anchored note-ferry#crossing (notes/ferry.md:11)
Mention changes: 2 added (2 unlinked), 0 removed, 4 changed (4 moved: decisions kept)
  added: 2 unlinked name mentions of note-ferry#crossing in 1 document
Title `Crossing` is a name of note-ferry#crossing (1 heading): open mentions in 1 of 4 documents.
```

A changed pair that is not a move gets its own line; in row D18 (anchoring `reg-dec`'s `Log`;
the target differs, so none of its 3 changed pairs is a move: the count line is
`Mention changes: 0 added, 0 removed, 3 changed`, with no parenthesis):

```text
  changed: notes/quay.md:9:12 B1 reg-dec → reg-dec#log, linked → unlinked
```

- the count line (always, zeros included, built from `mention_changes.counts`); the
  parenthesis after `added` lists the non-zero statuses and is omitted when nothing is added,
  the one after `changed` gives `counts.moved` and is omitted when it is 0;
- one `added:` line per (list, mentioned item, kind, status) group of added occurrences, with
  its count and its number of documents, and one per added element of any other list;
- one `removed:` line per removed element;
- one `changed:` line per changed pair that is not a move (a move differs only in `source`, the
  mentioning item, and the commands built from it, `link_command` and `notlink_command`; a pair
  that also differs in `target`, `status`, `hint` or any other member is not a move;
  `counts.moved`: moves are counted, not listed);
- JSON carries every element (spec FR-006, same wording);
- the title line only with `{ headings = true }`; for a shared title:
  ``Title `Requirements` is no name: 2 headings have it.``; when common, then the two
  `quiet_names` lines of `plumb mentions` (below), the setting from `title_name.quiet_names`.

An already anchored heading prints its 0.1.9 line, then the count line with zeros:
`Mention changes: 0 added, 0 removed, 0 changed` (spec FR-006, same wording). A refusal prints
the 0.1.9 refusal lines only.

## `plumb notlink <from> <to> --text <text> --reason <why>`

`from` and `to` may contain the occurrence's items (spec FR-003). Codes unchanged.

## `plumb mentions`

New text lines, after the counts and the common-term lines:

```text
Common name `Layout` (#heading of note-a#layout): open mentions in 4 of 9 documents (5 mentions); too common to review one by one.
To stop reporting their mentions, set in plumb.toml under [mentions]:
quiet_names = ["Layout"]
Local key `B1` in notes/plan.md:8 (note-plan's own label): 2 occurrences not read as citations of dec.
Local key `B3` in notes/options.md:10 (note-options's own label): 1 occurrence not read as a citation of dec.
To cite a register's key in such a document, bind the document in the numbering's `binds`.
```

A `not-a-candidate` marker (spec FR-033) is printed in the unused markers' place (after the
mention entries, one line per element of `unused_markers`, in its order), not after the counts:

```text
Marker <!-- plumb:mention note-ferry --> at docs/ops.md:10 names no file its paths can name (`README.md`: README.md); name one, or write the path from the corpus root (/…) or this file's directory (./…).
```

Amended in US4's review (L1): the first draft put this line after the counts. MCP's `content[0]`
reads the text as one block per list element, in list order (002 contracts/mcp.md), so a line
outside its list's place shifted every later block. Over the 9,000-character MCP text cap, the
`mentions` tool drops its mention entries (advisory, `entries`) from the end before any element
of its other lists (amends 002 contracts/mcp.md "whole entries dropped from the end" for this
tool), so unresolved and ambiguous paths, undefined citations and unused markers stay in the
text; the truncation notice counts the dropped entries as before.

A mention in a generated file ends its line with ` (generated file: record it as not a link or
declare the reference in its source)`. Its only resolution line is `  or record as not a link:
…`: no `link:` line, no `or mark as a plain mention:` line and no other-candidate line (spec
FR-045, amended after the whole-PR review: plumb refuses the link and a marker there is
`generated.marker`). The same holds for `impact` and `requirements` mention lines.

A path mention with `other_candidates` (spec FR-030) gets one line per other candidate, after its
first line and before its resolution lines:

```text
svc/guide.md:8:6  svc-guide names agent-svc (path), no declared reference
  another reading names CLAUDE.md (agent-root); if that file is meant: <!-- plumb:mention agent-root -->
  link:  plumb link svc-guide see-also agent-svc
  ...
```

The post-edit hook's mention entries carry the same `another reading names …` line, except for a
mention in a generated file, whose entry has only its `or not a link:` line (no `link:`, no
`or mark:`, no other-candidate line).

`plumb mentions --help` (the `Mentions` doc comment in `crates/plumb/src/cli.rs`) adds: a path
mention lists the other files its readings name (`other_candidates`), and a mention marker in the
same block naming one of them, or any file whose path ends with the written path, selects it
(this also resolves an unresolved path). The guide's "Paths in sub-projects" section (with
`path_roots`) and "File paths" section (with `unresolved_paths = "finding"`) add the same
sentence; the guide's other sections are unchanged by US4.

## `plumb.toml`

```toml
[corpus]
generated = ["api/**"]          # 0.1.10: read, never written by plumb

[mentions]
quiet_names = ["Layout"]        # 0.1.10: names whose mentions are not reported

[ref_types.supersedes]
description = "The source replaces the target; the target is no longer in force."
class = "soft"
replaces = true                 # 0.1.10
```

## Refusal `generated.file`

Every refusal of a write into a generated file is an `edit::Refusal` with `rule`
`generated.file`, `path` and `value` the file, `line` `null` (a file-level refusal), rendered by
the shared refusal line of `link`, `new` and `rename-id` (`<rule>: <message> [<value>] — fix:
<fix>`; amended at US5: the first draft of this example used another layout than the one every
refusal already prints):

```text
plumb link: refused: generated.file: api/orders.md is a generated file ([corpus] generated): plumb never writes into it, and a regeneration would drop the change [api/orders.md] — fix: declare the reference in the source the file is generated from, or record the mention as not a link (plumb notlink)
```

`rename-id` lists every generated file of its plan in `related` (path and the line of its first
edit); its fix: change the source the file is generated from and regenerate it first, then
rename. `anchor` refuses as its other refusals (`refused: generated.file api/orders.md
"api/orders.md"`, then the message and fix as its hint line); `plugin` as its other refusals
(`plumb plugin: refused (generated.file): AGENTS.md is a generated file …`); `adopt` prints
`<path>: skipped (generated)`.

`plumb guide` (with `--out <path>` or the default path) refuses the same way, exit 1, when the
file it would write is a generated file:

```text
plumb guide: refused: generated.file: api/orders.md is a generated file ([corpus] generated): plumb never writes into it [api/orders.md] — fix: choose another --out
```

Without `--out` (the default path `.claude/skills/plumb/SKILL.md` matched by `generated`), the fix
reads `pass --out with a path that is not generated, or remove the glob matching
.claude/skills/plumb/SKILL.md from [corpus] generated` (amended after the US5 review: no `--out`
was given, so "another --out" did not fit).

## Post-edit hook

For an edited generated file, the file's block starts with:

```text
api/orders.md is generated ([corpus] generated in plumb.toml): a regeneration overwrites this edit; change the source it is generated from.
```

`not-a-candidate` markers of the edited file are listed after its unresolved paths. Requirement
and dependent lines of superseded items end with ` (superseded by <addresses>)`.

## `impact`, `requirements`, `graph` (US6)

The same suffix ends every `direct`, `transitive` and `soft` line of `impact` and `requirements`
(and the requirement lines of `stale`, `status` and the hook) whose item is superseded, the
addresses comma-separated. A superseded queried target gets a line of its own after the
`queried`/`changed` lines of `impact` and the `item` lines of `requirements` (the result's
`superseded_by`; amended at US6: the first draft named no text for it):

```text
target reg-dec@B1 (superseded by reg-dec@B3)
```

`plumb graph`'s summary line ends with `, <n> superseded node(s)` when any node has
`superseded_by` (nothing is added otherwise). When every finding of an incomplete export is `ref.superseded`
(its reference is an edge), the last line reads `plumb graph: incomplete: <n> finding(s); every
reference with a finding (ref.superseded) is in the graph` instead of "references and documents
with findings are missing from the graph" (amended at review 012-us6-1; any other mix keeps the
003 wording).

## Findings

| Rule | Where | Value |
|---|---|---|
| `quiet-name.unknown` | `plumb.toml`, line of `quiet_names` | the entry |
| `generated.marker` | the marker's line | the marker as written |
| `generated.unknown` | `plumb.toml`, line of `generated` | the glob |
| `ref.superseded` | the reference's line | the target address |

## Schema errors

`quiet-names-without-names`, `duplicate-quiet-name` (`mentions.quiet_names`); `duplicate-generated`
(`corpus.generated`, two byte-equal entries); `invalid-value` for `corpus.generated`,
`mentions.quiet_names`, `ref_types.<name>.replaces`.
