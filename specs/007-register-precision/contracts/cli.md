# Contract: commands, findings, JSON Schemas and guide text (007)

Covers spec FR-003, FR-022, FR-024, FR-030–FR-032. Delta to 006's
[cli.md](../../006-corpus-onboarding/contracts/cli.md).

## Commands

No command, argument, exit code or JSON field is added or changed (one new `rename-id` refusal,
FR-008). What changes, only for schemas that use the new keys (apart from the entry fingerprint fix, spec
FR-011, which applies to every schema with `entries = true` and can change `stale`, `lock`, the
stop hook and the written lock and snapshot once for an affected 0.1.2 lock):

| Command | Change |
|---------|--------|
| `validate`, `check`, the stop hook, MCP `validate` | Definitions follow `forms` and `sections` (`numbering.duplicate`, `citation.undefined`); new findings `numbering.unknown-section`, `path-root.unknown`. |
| `lock` | Refuses on the new findings like on every error finding; with fewer false duplicates it succeeds where 0.1.2 refused (spec SC-002). Entry lines for emphasis-line entries (format unchanged). |
| `mentions` (all modes), `status`, `impact`, `requirements`, post-edit hook, MCP | `key` mentions and undefined citations follow the counting definitions; path mentions follow the resolution order with path roots. |
| `graph`, `view`, `stale`, `ack`, `escalate`, `link`, `rename-id`, `coverage` | Entry nodes from counting definitions only, including emphasis-line entries; `link` writes an emphasis-line entry's marker per [syntax.md](syntax.md). |
| `rename-id` (and MCP `rename_id`) | Refuses (exit 1, nothing changed) to rename an ID that is the document of a `sections` address, or a section address named in `sections` (spec FR-008), rule `numbering.unknown-section`, message ``"`<old>` is named in `sections` of [numberings.<name>] in plumb.toml (its ID is the document of a section address / it is a section address); with a new ID / anchor that address would name no section; nothing was changed"``, fix ``"change the ID / anchor in the document and in `sections` of plumb.toml by hand, then run plumb rename-id <old> <new> to rewrite the references"``. Checked after 006's `registers` guard; also after a hand edit (old address only in the lock). |
| `guide`, `plugin` (generated guide), MCP guide sections | Text below, only when the keys are declared; `plugin --check` compares the regenerated guide as before. |

## Findings (delta to 001 findings contract)

| Rule | When | Path, line | Value |
|------|------|------------|-------|
| `numbering.unknown-section` | a `sections` address names no section of a register of its numbering ([schema-toml.md](schema-toml.md)) | `plumb.toml`, 1 | the address |
| `path-root.unknown` | a path root contains no corpus file ([schema-toml.md](schema-toml.md)) | `plumb.toml`, 1 | the `dir` |

Both are errors (exit 1 from `validate`), sorted with the other findings by (path, line, rule,
value) as today, and escalatable like other findings (an escalated finding still blocks
`plumb lock`, unchanged).

## JSON Schemas

Every committed schema under `schemas/` that enumerates rule codes (today `check`, `graph`,
`impact`, `link`, `lock`, `mentions`, `mentions-apply`, `mentions-review`, `new`,
`ref-profile`, `rename-id`, `requirements`, `status`, `validate`, `view`) gains the two values;
regenerated with `cargo test -p plumb-core --features json-schema`. Format version stays 1;
the change is additive (Principle IV).

## Guide text (`plumb guide`, MCP guide sections)

In "Numbered items" (006 contracts/mcp.md "Guide sections" 3), the definitions paragraph is
unchanged.
Per numbering, as `- ` list lines after its existing lines (like `- Pattern:`), and only when
declared:

- with `forms` other than the default set: `- Defined by: <forms>` where each form is written as
  `` `table-row` `` (a table row whose first cell starts with the key), `` `list-item` `` (a
  top-level list item that starts with it), `` `heading` `` (a heading of level 2 to 6 that starts
  with it), `` `emphasis-line` `` (a paragraph that starts with emphasized text that starts with
  it, or whose first line is a bold title and whose second line starts with such emphasized text;
  0.1.4), in that order, joined by `; `, ending with: `A key at the start of any other block is a
  citation.`
- with `sections`: `- Definitions only in: <addresses, sorted, as code spans>. A key elsewhere in
  those registers is a citation.`
- with `entries = true` and `emphasis-line` in `forms`: the per-numbering line reads
  ``- Entries: <list>, addressed as `<register>@<key>` `` (the 0.1.2 suffix kept), where `<list>`
  names, for the listed forms in table order, `table rows`, `list items` and `emphasized lines
  (each with its bold title line, if any, and its text up to the next heading or definition)`, joined by `, ` with ` and ` before
  the last (e.g. `table rows and emphasized lines (…)`; with `forms = ["emphasis-line"]` alone:
  `emphasized lines (…)`); and the entries paragraph gains, after its sentence on markers, the sentence: `For
  an entry defined by an emphasized line (under a bold title line, the line after it), write the
  marker inline on that line or anywhere inline in the entry's text; plumb link writes it at the
  end of the emphasized line.` (0.1.4: the parenthetical and `bold title line, if any, and` in
  `<list>` were added with the title-line layout.) For every other
  numbering both texts are 0.1.2's byte for byte.

Fix texts (only when any `entries = true` numbering of which the document is a register lists
`emphasis-line`, the condition of research R4; otherwise 0.1.2's): in both variants of
`numbering::unknown_entry`'s fix, "table-row and list-item" becomes "table-row, list-item and
emphasized-line", the rest unchanged; the misplaced-marker fix says
"move the marker into the row, list item or emphasized-line entry it belongs to (inline, within
the entry's text), or directly under the heading of its section".

When `path_roots` is non-empty, a section `## Paths in sub-projects`, placed directly after the
guide's "Unlinked mentions" section:

```text
A file path written in a file below one of these directories is resolved relative to the file's
own directory first, then relative to the directory listed below, then relative to the knowledge
base root (a leading `/` means the root only). Write paths the way the sub-project's own files do.

- `services/billing`: Billing service sub-project; its instruction file and docs write paths relative to services/billing.
```

(one list line per root, sorted by `dir`, the description as written). For schemas without
`forms`, `sections` and `path_roots`, the guide is byte-identical to 0.1.2's.

## Version

The release is 0.1.3; generated hook and MCP commands carry `--expect-version 0.1.3`, so
`plumb plugin --check` reports the version mismatch after an upgrade until `plumb plugin` is run
again (as for every release). The version bump updates the version strings pinned in the plugin,
host and hook tests and their snapshots in one commit; that is the only expected difference in
`plugin` and hook output for unchanged schemas, apart from the entry fingerprint fix (spec
FR-011), which can make the stop hook report unresolved pairs once for an affected 0.1.2 lock. `guard_007` covers `validate`, `graph`,
`mentions --all`, `status`, `lock` and `guide`, whose outputs carry no version string.
