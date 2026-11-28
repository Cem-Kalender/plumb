# Contract: guide text and wording in 003

Covers FR-026, FR-027, FR-029–FR-034. The guide stays generated from the schema plus fixed text
about plumb's own operations (Principle II); `guide --check` and `plugin --check` cover the new
text. Exact wording below is normative for the goldens; `<…>` parts are schema-derived.

## Guide: new and changed sections (in this order after "Decision rules")

### Scope of plumb's results (new)

```markdown
## What plumb's results cover

`impact`, `requirements` and `coverage` follow declared references only, and `stale` follows
declared hard references only (soft references never make anything stale). plumb never flags a
dependency that nobody declared. Text that names a document, section<, configured name> or defined
term without a declared reference is listed by `plumb mentions` (MCP: `mentions`); never tell the
user that plumb will flag an undeclared dependent.
```

"(MCP: `mentions`)" appears only in the guide generated for MCP access (the plugin); the CLI guide
(`plumb guide`) names only the command.

The parts in `<…>` appear only when `[mentions] names` / `terms` are configured ("defined term" only
with `terms`).

### Unlinked mentions (new; FR-033)

```markdown
## Unlinked mentions

After an edit plumb lists text that names an item without a declared reference. For each one:

- If the text depends on the named item or refers to it, declare the reference<link>. Choose
  hard or soft by decision rule 5<; usually `<addresses type>` for IDs and names, `<terms type>`
  for defined terms>.
- Otherwise mark it as a plain mention in the text itself, in the same paragraph:
  `<!-- plumb:mention <target> -->`, or once for a whole section as a line in the section's marker
  block.
- Never mark a mention to silence a real dependency. Mentions never block finishing.
```

`<link>` is, in the CLI guide, a colon and the command (``: `plumb link <source> <type> <target>` ``);
in the guide generated for MCP access, `` with the `link` tool (`source`, `ref_type`, `target`) ``
(amended in 003 Polish: the MCP guide names the tool where the CLI guide names the command).

### Importing existing material (new; FR-030)

```markdown
## Importing existing material

1. For a structured source (a catalogue, a table, a numbered document), write a conversion script
   that creates the files with frontmatter, markers and references; do not write many files by hand.
   If scripts cannot run here, convert by hand in small batches: run `plumb validate` after each
   batch, do step 3 by hand against the source, and say in your report that you converted by hand.
2. Run the script, then `plumb validate` and fix every finding (in the script, then re-run it).
3. Compare the declared references with the source: count references per type and list missing or
   extra ones from `plumb graph --format json` (see "Scripting against the graph").
4. Run `plumb ref-profile`: look for unexpected (source type → target type) pairs and propose the
   suggested constraints to the user; plumb never adds them itself.
5. Run `plumb check`, then `plumb lock`.
```

(Step 1 amended after the 003 agent eval: it used to say "tell the user and stop; do not continue
by hand silently" when scripts cannot run, and agents then stopped without converting; the guide
never tells the agent to stop an import because scripts cannot run.)

### Scripting against the graph (new; FR-029, FR-031)

```markdown
## Scripting against the graph

Use `requirements`, `impact` and `coverage` first; they answer closure and coverage questions in one
call. For other questions, script against `plumb graph --format json`<shell>:

- `result.nodes[]`: `address`, `kind` (`file` or `section`), `doc_type`, `path`, `line`, `parent`
  (the containing node), `fields` (frontmatter values of a file node; `null` for sections);
- `result.edges[]`: `from`, `to`, `type`, `class` (`hard` or `soft`), `path`, `line`;
- a section has its file's `doc_type`; its `fields` is `null`: read the fields from its file node
  (follow `parent` to the node whose `kind` is `file`); containment is `parent`, not an edge;
- references with findings are missing (`complete` is `false`): fix findings first.
```

`<shell>` is empty in the CLI guide and `; no tool returns the graph, so this needs a shell` in the
guide generated for MCP access (amended in 003 Polish: `graph` has no MCP tool).

### "How to reach plumb" (changed)

The tool list gains `coverage`, `mentions`, `ref_profile` (MCP) / `plumb coverage`,
`plumb mentions`, `plumb ref-profile` (CLI), one line each with the "when to use" sentence of
mcp.md.

### "Sections and markers" (changed)

Adds the mention marker syntax and both scopes (contracts/syntax.md) in two sentences, and the
note that a line starting with an inline mention marker is an HTML block: "Never start a line of
text with an inline mention marker: a line that starts with an HTML comment is an HTML block,
where the marker is misplaced (`marker.misplaced` if alone on the line, `marker.malformed` if
text follows). Write it after text on the line." (the finding codes amended in 003 Polish).

## Output wording (FR-026)

| Output | Fixed text |
|--------|------------|
| `impact`, `requirements` text (last line), MCP `guidance.message` (appended), post-edit dependents block (last line) | `Covers declared references only; text that names an item without a reference: plumb mentions.` |
| `stale` text (last line), MCP `guidance.message` (appended) | `Covers declared hard references only; soft references never make anything stale.` |
| `coverage` text (last line) | same as impact |
| JSON | `covers`: `"declared"` (impact, requirements, coverage) / `"declared-hard"` (stale) |

The text line and the guidance sentence appear on every outcome that has a result (refusals and
argument errors omit the line; JSON `covers` is always present).
