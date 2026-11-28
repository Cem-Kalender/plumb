# Contract: CLI changes in 003

Delta to [001's CLI contract](../../001-plumb-consistency-cli/contracts/cli.md) and
[002's](../../002-agent-context/contracts/cli.md); everything not mentioned here is unchanged.
Requirement IDs refer to [spec.md](../spec.md). JSON results: [output-json.md](output-json.md).

## New commands

| Command | Purpose | Writes | Exit | Spec |
|---------|---------|--------|------|------|
| `mentions [<target>…] [--touched] [--all]` | Unlinked mentions (with `--all`: also linked, marked, unused markers). `<target>`: a file path (corpus-relative or relative to `--cwd`), document ID or section address; narrows to mentioning items in it (sections included). `--touched`: mentioning items in files changed since the baseline lock (002). | — | 0; 1 a target refused (unknown, ambiguous); 2, 3, 5 | FR-009 |
| `coverage --from … --to … [--via <t>]… [--direction upstream\|downstream] [--max-depth <n>] [--covered]` | Which X nodes have no path to/from any Y node. | — | 0; 1 refused selector; 2, 3, 5 | FR-014–FR-019 |
| `ref-profile [--ref-type <name>]` | Reference profile and constraint suggestions. | — | 0; 1 unknown type; 2, 3, 5 | FR-021–FR-024 |

Exit 0 means "computed"; unlinked mentions and uncovered items are never a failure (FR-008).

### Coverage selectors

| Option | Default | Meaning |
|--------|---------|---------|
| `--from <type>[,<type>…]` / `--to …` | all types | Document types of X / Y. `--from` or `--to` without types: `--from ''`. At least one of the `--from*` and one of the `--to*` options is required (else exit 2). |
| `--from-kind` / `--to-kind` `file\|section\|any` | `any` | Node kind. |
| `--from-where` / `--to-where` `<field>=<value>` or `<field>!=<value>` | none | Repeatable, all must hold. First `!=`, else first `=` splits field and value; a value may contain `=`. |
| `--from-where-eq` / `--from-where-ne` / `--to-where-eq` / `--to-where-ne` `<field>=<value>` | none | Repeatable, unambiguous forms of the conditions (`=` and `!=`): split at the **first** `=` (field names cannot contain `=`; the value may contain anything, `!=` included). A selector's conditions are, in order: `--*-where`, `--*-where-eq`, `--*-where-ne`. The MCP tool always uses these forms. |
| `--via <ref-type>\|class:hard\|class:soft` | `class:hard` | Repeatable; union. |
| `--direction` | `upstream` | `upstream`: X's references lead to Y (as `requirements`). `downstream`: Y's references lead to X (as `impact`). |
| `--max-depth <n>` | none | n ≥ 1; 1 = direct references only. |
| `--covered` | off | Also list covered X nodes with witness and path. |

Refusal (`result.refused.rule`): `unknown-doc-type`, `ref.unknown-type` (001's rule, as every command that refuses a reference type), `unknown-field`
(suggestion: closest name), `invalid-selector` (no `=`, empty field). Usage errors (exit 2):
`--max-depth 0`, a missing `--from*`/`--to*`, an unknown `--direction`.

Examples (invoicing fixture):

```console
$ plumb coverage --from procedure --from-kind section --to regulation
Uncovered: 3 of 14 procedure sections have no upstream path over class:hard to any of <n> regulation nodes.
  proc-credit-note#step-2  procedures/credit-note.md:21
  proc-dunning#step-3  procedures/dunning.md:28
  proc-invoice-issuing#step-2  procedures/invoice-issuing.md:19
Covers declared references only; text that names an item without a reference: plumb mentions.

$ plumb coverage --from regulation --from-kind section --to procedure --direction downstream
```

(Line numbers and counts in this contract are illustrative; the goldens are written by hand from
the fixture.)

Text output: one header line with the counts and the resolved request, one line per uncovered node
(`<address>  <path>:<line>`), with `--covered` a "Covered:" block with one line per node
(`<address>  <distance>  <witness>  via <from> -<type>-> <to> …`), then the warning line when
`graph_findings > 0` (002 wording), then the declared-only line.

### `mentions` text output

```console
$ plumb mentions
procedures/dunning.md:29:49  proc-dunning#step-2 names rule-payment-terms#standard-term (address), no declared reference
  link:  plumb link proc-dunning#step-2 '<requires|see-also|uses-term>' rule-payment-terms#standard-term
  or mark as a plain mention:  <!-- plumb:mention rule-payment-terms#standard-term -->
1 unlinked mention (0 linked, 0 marked). Mentions are advisory: they never fail validate, check, lock or CI.
```

The `link:` line is the entry's `link_command` (shell-quoted as in JSON). With a configured type,
the placeholder is replaced by it. With `--all`, linked and marked entries are one line ending in
their status (`, linked` / `, marked`) instead of `, no declared reference` and the resolutions,
followed by one line per unused marker (`unused mention marker <path>:<line>  <target> (<scope>
scope): <reason>`). One line per ambiguous name (`ambiguous name `<name>` (field <field>):
carried by <documents>; never matched`) follows, with or without `--all`. Every entry is a line
with its continuation lines (indented by two spaces) and no block heading, so the MCP tool can
cut the lists at whole entries. When `graph_findings > 0`, a warning line (002 wording) precedes
the counts line.

### `ref-profile` text output

```console
$ plumb ref-profile --ref-type enhances
enhances (hard): 872 references
  enhancement -> control  870  (870 documents; per enhancement 1..1)  constraints: "Every enhancement enhances exactly one control (at least one)." …
  control -> control  2  (1 document; per control 0..2)
    controls/qx/qx-17.md:9  ctl-qx-17 -> ctl-qx-18
    controls/qx/qx-17.md:10  ctl-qx-17 -> ctl-qx-19
Suggested constraints (copy into plumb.toml if they state your intent; never applied by plumb):
[[constraints]]
…
```

A pair line is `  <from> -> <to>  <count>  (<n> document(s); per <from> <min>..<max>)`, then
`  constraints: "<description>", …` when constraints apply, then up to 3 example lines
`    <path>:<line>  <from> -> <to>`. For an untyped source the pair line says `per untyped document`.
Each suggestion is its TOML block (contracts/syntax.md); without suggestions the line is
`Suggested constraints: none.` The last line is `plumb ref-profile: <n> reference type(s), <m>
suggested constraint(s)` (with the 002 warning when `graph_findings > 0`), or `plumb ref-profile:
reference type `<name>` refused` after the refusal line.

## Changed commands

| Command | Change | Spec |
|---------|--------|------|
| `impact` | Adds the advisory entries (unlinked mentions, in other documents, of the queried items and of every listed dependent, each with the named item and both resolutions) after the dependents and cycles, each entry in the `mentions` form above prefixed by `named without a declared reference:`; the summary line adds `; <n> unlinked mention(s) of these items (advisory)`; the declared-only line last (US4). Dependents, exit codes unchanged. | FR-011, FR-026 |
| `requirements` | Adds the advisory entries (unlinked mentions in the queried item's own text: a file with its sections, a section with its subsections), prefixed by `mention in this text without a declared reference:`; the summary adds `; <n> unlinked mention(s) in this text (advisory)`; the declared-only line (US4). | FR-011, FR-026 |
| `stale` | Adds the line `Covers declared hard references only; soft references never make anything stale.` | FR-026 |
| `status` | Adds `Unlinked mentions: <t> in touched files, <c> in the corpus (plumb mentions --touched).`; new next step (below). | FR-012 |
| `graph` | JSON file nodes gain `fields`; text output unchanged. | FR-028 |
| `rename-id` | Rewrites mention markers. | FR-038 |
| `validate` | Accepts mention markers (inline and marker-block); `[mentions]` schema errors; `mention` reserved. Findings otherwise unchanged; unlinked mentions are never findings. | FR-006–FR-008 |
| `guide`, `plugin` | New guide sections ([guide.md](guide.md)); `--check` covers them. | FR-030–FR-034 |
| `check`, `lock`, `ack`, `escalate`, `new`, `link` | Unchanged (FR-008). `link` resolves a mention by declaring the reference. | — |

### Status next step (002/FR-036 amended)

Priority: fix the input or schema error; fix findings in touched files; review the unresolved
pairs; wait on the user; **link or mark the unlinked mentions in touched files** (kind
`link-mentions`, message `link or mark the <n> unlinked mention(s) in touched files`, command
`plumb mentions --touched`), only when nothing above applies, a lock exists and the touched count
is > 0 (without a lock the counts are shown, never this step); run
`plumb lock`; nothing to do.

## Hook adapters (changed)

### `plumb hook claude post-edit`

After 002's blocks (dependents, requirements) and before the truncation notice, one block:

```text
Named without a declared reference (advisory; link it or mark it as a plain mention):
- procedures/dunning.md:29 proc-dunning#step-2 names rule-payment-terms#standard-term
  link: plumb link proc-dunning#step-2 '<requires|see-also|uses-term>' rule-payment-terms#standard-term
  or mark: <!-- plumb:mention rule-payment-terms#standard-term -->
```

Entries: (a) unlinked mentions in the edited file, then (b) unlinked mentions in other documents of
the innermost changed items of the edited file (002's "changed items"; without a baseline, the
file's items), each list sorted as `Mention`, duplicates listed once. "Innermost changed items":
the changed addresses that contain no other changed address. The block is omitted when both
are empty; its full-list command in the truncation notice is `plumb mentions`. The dependents block ends with the impact declared-only line. Cap and truncation as 001
(whole entries; the mention block is cut before the dependents and requirements). The hook's exit
code and JSON shape are unchanged.

### `plumb hook claude stop`

Unchanged: mentions never block and are not listed (FR-008).

## Exit codes

No new codes. `mentions`, `coverage` and `ref-profile` use 0, 1 (refused argument value), 2, 3, 5.
