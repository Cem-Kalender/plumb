# Data Model: 002 agent context

Additions and changes to [001's data model](../001-plumb-consistency-cli/data-model.md). Every
rule of 001 holds: all types live in `plumb-core`, every collection that reaches output is a
`BTreeMap`, `BTreeSet` or sorted `Vec` (001 research R8), and paths are corpus-relative except
in the path-resolution errors of FR-030. Requirement IDs refer to [spec.md](spec.md).

## Input (changed)

### Corpus

| Field | Type | Notes |
|-------|------|-------|
| `files`, `schema`, `lock`, `baseline` | as in 001 | |
| `acks` | `Acks` | Now with optional `caveat`, `origin`, `origin_fp` per entry (R4). |
| `escalations` | `Escalations` | Parsed `plumb.escalations` (empty if absent). New. |
| `snapshot` | `Option<Snapshot>` | The committed `plumb.snapshot` (belongs to the committed lock; `lock --check` compares the regenerated snapshot with it). `None` = file absent. Parsed lazily (R13). New. |
| `baseline_snapshot` | `Option<Snapshot>` | The snapshot supplied with an explicit `--baseline`: `--baseline-snapshot <file>`, else the `plumb.snapshot` next to the baseline lock (FR-017). With an explicit baseline and no supplied snapshot, `snapshot` is consulted; its entries are shown only where their fingerprints match the baseline. Old text comes from `baseline_snapshot` with an explicit baseline, else `snapshot`; neither = `no-snapshot` (FR-018). New. |

The CLI reads the three new or changed files exactly as 001 reads `plumb.acks`: a symbolic link
to a regular file is followed; a dangling link or anything that is not a regular file is an input
error. plumb never *writes* through a symbolic link (the atomic writer refuses a link target).
Malformed content is an input error (exit 5) except where noted.

## Escalations (FR-001–FR-013)

### Escalation

An enum with two kinds, one line each in `plumb.escalations`
([contracts/files.md](contracts/files.md)).

| Kind | Fields | Key | Applies while |
|------|--------|-----|---------------|
| `Pair` | `dependent: Address`, `dependency: Address`, `fp: Fingerprint`, `origin: Option<Address>`, `origin_fp: Option<Fingerprint>`, `question: NonEmptyText` | (`dependent`, `dependency`, `fp`, `origin`, `origin_fp`) | the pair is stale against the baseline, `dependency`'s current fp = `fp`, the origin's current fp = `origin_fp` (passed-on pairs), and the pair is neither `updated` nor `acknowledged` |
| `Finding` | `path: RelPath`, `rule: RuleCode`, `value: String`, `question: NonEmptyText` | (`path`, `rule`, `value`) | at least one current finding with that key exists, in a touched file |

`origin` and `origin_fp` are both present or both absent. `NonEmptyText`: not empty after trimming
Unicode whitespace; stored as written (FR-001).

**State transitions (pair)**: `unresolved` → `escalated` (escalate) → `acknowledged` (ack; the
escalation entry is removed in the same write, FR-007) or `updated` (dependent changed; the entry
becomes inert) or `unresolved` (dependency or origin changed again; the entry becomes inert).
Inert entries are listed by `status` and removed by `escalate --prune` (FR-006, FR-013).

**State transitions (finding)**: blocking → escalated (escalate) → gone (fixed, value changed or
file moved; the entry becomes inert). Validation results never change (FR-004b).

## Acknowledgement (changed, FR-022, FR-039)

| Field | Type | Notes |
|-------|------|-------|
| `dependent`, `dependency`, `fp`, `reason` | as in 001 | |
| `origin` | `Option<Address>` | Set for passed-on pairs: the address whose change started the review chain. |
| `origin_fp` | `Option<Fingerprint>` | The origin's current fingerprint at acknowledgement time. |
| `caveat` | `Option<NonEmptyText>` | Shown to the user (FR-039); never changes a status. |

Key: (`dependent`, `dependency`, `fp`, `origin`, `origin_fp`). A passed-on acknowledgement applies
while `fp` and `origin_fp` are both current. `ack --prune` removes entries whose `fp` or
`origin_fp` differs from the current lock. The file's header version is `2` exactly when at least
one entry has a new field (FR-053, R4).

## Staleness (changed, FR-004, FR-020–FR-024)

### StaleEntry

| Field | Type | Notes |
|-------|------|-------|
| `dependent`, `dependency`, `baseline_fp`, `current_fp` | as in 001 | |
| `status` | `updated` \| `acknowledged` \| `escalated` \| `unresolved` | `escalated` is new; order of precedence FR-004. |
| `passed_on` | `Option<PassedOn>` | Set for passed-on pairs (below). |
| `question` | `Option<String>` | The escalation's question when `escalated`. |
| `caveat` | `Option<String>` | The acknowledgement's caveat when `acknowledged`. |
| `change` | `TextChange` | Old and new text of the changed address: the dependency, or the origin for a passed-on pair (FR-016). |
| `requirements` | `Vec<RequirementEntry>` | Direct requirements of the changed address with current text (FR-027). |

### PassedOn

| Field | Type | Notes |
|-------|------|-------|
| `reviewed` | `Address` | The acknowledged intermediate I. `dependency` is the address the dependent actually references: I, an enclosing section of I, or I's file (FR-020). |
| `origin` | `Address` | The address whose change started the chain. |
| `origin_fp` | `Fingerprint` | Its current fingerprint. |

Identity of a passed-on pair: (`dependent`, `dependency`, `origin`). It is not created when the
same (`dependent`, `dependency`) is already directly stale (the direct pair already requires
review).

**Computation** (R5): after 001's direct pairs and their statuses are known, a worklist starts
from every `acknowledged` pair (I = its dependent, origin = its origin or its dependency). For each,
every hard reference whose target is I, an enclosing section of I or I's file yields a passed-on
pair for its source X; the pair's status is computed with FR-004; an `acknowledged` passed-on pair
puts (X, origin) on the worklist. A visited set of (address, origin) makes it terminate and keeps
it linear per origin. Entries are sorted by (`dependent`, `dependency`, `origin`).

### TextChange

| Field | Type | Notes |
|-------|------|-------|
| `address` | `Address` | The changed address whose texts are shown. |
| `old` | `OldText` | `Text(String)` or `Unavailable { reason: no-snapshot \| no-entry \| fingerprint-mismatch, fix }` (FR-018). |
| `new` | `NewText` | `Text(String)` or `Deleted`. |

Texts are the section's or file's normalized source text (FR-014). The line diff shown in text
and hook output is computed from `old` and `new` at render time (R6); it is not part of the JSON.

## Snapshot (FR-014–FR-019)

| Entity | Fields | Rules |
|--------|--------|-------|
| `Snapshot` | `entries: BTreeMap<Address, SnapshotEntry>` | One entry per address that is the target of at least one hard reference in the locked graph. |
| `SnapshotEntry` | `fp: Fingerprint`, `text: String` | `fp` equals the lock's `fp` for that address at lock time; `text` = normalized source of the file or of the section's byte range (001 `Section.range`, subsections included). |

Written only by `lock` and `rename-id`. `rename-id` re-keys entries and keeps each entry's fp;
an entry whose fp still equals its node's fingerprint after the rename takes the node's text
after the rename (it differs only in rewritten markers and IDs, which the fingerprint ignores),
so the snapshot stays what `lock` would write and `lock --check` keeps passing; every other entry
keeps its text. A malformed snapshot is left as it is. Old text for a
stale pair is used only when the baseline lock's `fp` for the address equals the entry's `fp`.
A hard reference added after the lock may point at an address without an entry: its old text is
`Unavailable { no-entry }` (R2, confirmed behavior for the clarify note).

## Requirements (FR-025–FR-028)

### RequirementEntry

| Field | Type | Notes |
|-------|------|-------|
| `address` | `Address` | A hard (or, on request, soft) reference target. |
| `distance` | `u32` | 1 for targets of the item, its subsections, its enclosing sections and its file; +1 per further hard reference. |
| `via` | `Vec<RefSite>` | The references (source address, file, line, type) that reached it at its shortest distance. |
| `class` | `hard` \| `soft` | Soft entries only at distance 1 and only on request. |
| `text` | `Option<String>` | Current normalized source text, for distance-1 entries only: a section from its heading (as the snapshot); a file without its frontmatter block, from the first non-blank line after it (the snapshot keeps the whole file, FR-014). |

Ordered like impact: (`distance`, `address`). Cycles are reported as `CycleComponent` (001).

## Completion check and status (FR-010, FR-034–FR-036)

### Completion

| Field | Type | Notes |
|-------|------|-------|
| `outcome` | `complete` \| `waiting-on-user` \| `blocked` | FR-010. |
| `unresolved` | `Vec<StaleEntry>` | Blocking pairs. |
| `findings` | `Vec<Finding>` | Non-escalated findings in touched files (block). |
| `escalated_pairs` | `Vec<StaleEntry>` | With question. |
| `escalated_findings` | `Vec<EscalatedFinding>` | Finding plus question. |
| `new_caveats` | `Vec<Ack>` | Acknowledgements with a caveat that are not in the baseline's acks state: entries whose `fp` is not the baseline fp of their dependency are new (R8). |
| `untouched_findings` | `n` | As 001 lock. |

`plumb check` renders this; the stop hook translates it (R7). Exit codes: 0, 6, 1.

### StatusReport

| Field | Type | Notes |
|-------|------|-------|
| `baseline` | `committed` \| `explicit` \| `null` | |
| `changed` | `Vec<Address>` | Addresses whose fp differs from the baseline or that it lacks; deleted ones marked. |
| `review` | `Vec<StaleEntry>` | Unresolved, passed-on marked. |
| `escalated` | as in Completion | |
| `caveats` | `Vec<Ack>` | Every acknowledgement with a caveat in `plumb.acks` (FR-039). A caveat stays listed while its acknowledgement is in `plumb.acks`; `ack --prune` keeps an acknowledgement while the lock records its fingerprint, so it is removed only after the dependency changed again and was locked. |
| `inert_escalations` | `Vec<Escalation>` | FR-013. |
| `touched_findings` | `n` plus the list in JSON | |
| `next_step` | `NextStep` | `{ kind, message, command? }`; `kind` ∈ `fix-error`, `fix-findings`, `review`, `wait-on-user`, `lock`, `none` (FR-036 order). |

## Path resolution (FR-029–FR-033)

### InvocationContext

| Field | Type | Notes |
|-------|------|-------|
| `cwd` | absolute path | The process working directory, or `--cwd` (R9). The only source of absolute paths in output. |
| `project_dir` | `Option<path>` | `--project-dir`, else (hook and mcp only) `CLAUDE_PROJECT_DIR` (R7, R9); MCP without either: the server's start directory. |
| `expect_version` | `Option<String>` | `--expect-version`; a difference from the binary's version adds a mismatch notice to every hook output and tool result (FR-046). |
| `root_arg` | `Option<String>` | `--root` as given. |
| `root` | resolved absolute path | Relative `root_arg` → against `project_dir` in hooks and MCP, against `cwd` otherwise. |

### OutputError (additive)

001's fields plus `cwd: string | null` and `resolved: string | null`, set only for kinds
`no-corpus` and path errors: of kind `input` (a corpus file or directory, `plumb.acks` or
`plumb.escalations` that cannot be read) and of kind `lock` without a line (`plumb.lock` or a
`--baseline` that cannot be found or read) (FR-030). Messages use relative paths where possible
and end with the fix; the text rendering appends the working directory and the resolved path.

## MCP (FR-040–FR-044)

### ToolDef

| Field | Type | Notes |
|-------|------|-------|
| `name` | string | `status`, `check`, `validate`, `impact`, `requirements`, `stale`, `ack`, `escalate`, `new`, `link`, `rename_id`, `lock`. |
| `description` | string | Fixed text + schema-derived parts (R1, contracts/mcp.md). |
| `input_schema` | JSON Schema | Doc-type and ref-type parameters as `enum` with per-value descriptions (`oneOf` of `const` + `description`). |
| `output_schema` | JSON Schema | The CLI command's generated schema (`schemas/`). |

The tool list is derived from `(Schema, plumb version)` and cached with the BLAKE3 hash of
`plumb.toml`'s normalized content; a different hash on the next call regenerates it and emits
`notifications/tools/list_changed` (FR-043).

## Plugin (FR-045, FR-045a)

### PluginBundle

The generated files (contracts/plugin.md), each a `(RelPath from project dir, content)` pair,
produced by the core from `(Schema, corpus root relative to project dir, plumb version)` only, so
`plugin --check` compares bytes like `guide --check`.
