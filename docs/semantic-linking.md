# Semantic linking

plumb states only the connections the text declares. Relations the text does not state (a
procedure that carries out a rule without naming it) are found in three steps, none of which
moves judgment into plumb:

1. `plumb related <subject>` (and `plumb related --all`) ranks candidate sections by shared rare
   words, mentions, keys and terms, shared references and unmet schema constraints: a reading
   list with reasons, never an edge.
2. `plumb sections` exports every section with its address, prose and structural signals, so an
   external retriever (a host's semantic search, a local embedding model) can find what shares
   no words.
3. The agent judges every candidate by the skill `discover` (`plumb skill discover`): read both
   texts, then link a real dependency (`plumb anchor` first when the section has no address,
   then `plumb link`) or record that the pair is not related (`plumb notlink <a> <b> --related
   --reason <why>`).

`related` and `sections` read the corpus and write nothing. Their results never enter
`validate`, `graph`, `impact`, `lock`, `stale`, `status` or the hooks.

## The section export: `plumb sections`

```sh
plumb sections                       # every document with an ID
plumb sections policy-retention      # one document, by ID
plumb sections policies/retention.md notes/quay.md   # several, by ID or corpus file path
plumb --format json sections         # the JSON a retriever reads
```

The unit is the **segment**, the same unit `plumb related` ranks: the text from a section
heading (a top-level heading of level 2–6, anchored or not) to the next such heading of any
level; the text before a document's first such heading is its **head segment**. A heading
inside a list item, blockquote or footnote does not start a segment; its text belongs to the
enclosing one. Every segment of every document with a usable ID is listed, sorted by path, then
line; a selected file without a usable ID (no frontmatter, no or a malformed ID, an ID declared
twice) has no segments and is listed in `skipped`. An argument that names no document ID and no
corpus file is refused: `sections.unknown`, exit 1 (a section address is not an argument; export
its document).

Text output, one line per segment (`<path>:<line>  <address or (within › heading)>  <n> words`),
then the skipped files:

```text
notes/quay.md:1  note-quay  2 words
notes/quay.md:9  note-quay#archive  4 words
notes/quay.md:14  (note-quay#archive › Old berths)  5 words
notes/quay.md:18  note-quay#sources  4 words
notes/quay.md:28  (note-quay › Tasks)  8 words
skipped: notes/scratch.md (no usable ID)
```

Each JSON segment (`schemas/sections.schema.json`):

| Member | Meaning |
|---|---|
| `path`, `id`, `type` | the document |
| `level` | 0 for the head segment, else 2–6 |
| `heading`, `heading_path` | the heading text (`null` for the head segment) and the heading texts from the document down |
| `lines` | first and last line |
| `address` | the anchored section's address (`<id>#<anchor>`), the document ID for the head segment, `null` for an unanchored heading |
| `within` | with `address: null`: the innermost anchored section, else the document, containing the heading |
| `anchor_command` | with `address: null`: the `plumb anchor` command that gives the heading its address (`--line <n>` when `within` has two such headings with the same text) |
| `anchor_name_required` | `true` instead of `anchor_command` when the heading has no ASCII name (a letter or digit outside ASCII): run `plumb anchor --anchor <name> -- <within> <heading>` with a name you choose |
| `prose` | exactly the text `plumb related` indexes: the segment's text blocks joined by a line break; link text is kept; frontmatter, markers, code, code spans, HTML, link destinations and every ID, key or path the mention scanner matches are left out (each excluded inline element as one space) |
| `signals` | `refs_out` and `refs_in` (address and type of each declared reference: out on the segment holding its declaration, so frontmatter references on the head segment and a marker on the anchored section whose marker block holds it; in on the segment holding the target), `mentions` (kind, target, text; any status), `keys` and `terms` cited or defined in the segment |

```json
{"path": "notes/quay.md", "id": "note-quay", "type": "note", "address": "note-quay#sources",
 "level": 2, "heading": "Sources", "heading_path": ["Sources"], "lines": [18, 27],
 "prose": "Sources\nSource \nGantry \nHoist ",
 "signals": {"refs_out": [{"address": "note-wharf", "type": "see-also"},
                          {"address": "note-wharf#crane", "type": "see-also"}],
             "refs_in": [],
             "mentions": [{"kind": "path", "target": "note-wharf", "text": "wharf.md"},
                          {"kind": "path", "target": "note-wharf#crane", "text": "wharf.md"}],
             "keys": [], "terms": []}}
```

The MCP tool `sections` (`targets`: IDs or paths) returns the same JSON; a corpus too large for
one result is cut at whole segments, with `truncation` and `result.omitted.segments`: call it
again with `targets` to page through the documents, or run `plumb --format json sections`.

## Embedding recipe

plumb ships no model, makes no network call and has no embedding dependency: its output is the
same bytes on every run. The recipe below runs entirely in your tools; plumb's addresses are the
common key between them.

1. **Export.** `plumb --format json sections > sections.json`.
2. **Embed each `prose`** with the retriever you have: a host's semantic search over the
   exported text, or a local embedding model. Keep the key with each vector: `address` when it
   is set, else (`within`, `heading`, `path`, first line) together with `anchor_command`. Skip
   segments whose `prose` has no words.

   ```sh
   jq -c '.result.segments[]
          | {key: (.address // "\(.within) › \(.heading) @ \(.path):\(.lines[0])"),
             address, anchor_command, anchor_name_required, path, text: .prose}' \
     sections.json > segments.jsonl
   ```

   ```python
   import json
   rows = [json.loads(line) for line in open("segments.jsonl")]
   vectors = embed([r["text"] for r in rows])   # your local model, normalized vectors
   ```

3. **Query by the subject's prose**: the subject's own segments (`plumb --format json sections
   <id>`; for a section subject, its segment) joined, embedded the same way. Rank the other
   documents' segments by cosine similarity and keep the top few; drop segments of the
   subject's own document and pairs already linked (the subject's `refs_out`/`refs_in`, or
   whatever `plumb related <subject>` reports as `excluded`).
4. **Map hits back to plumb.** A hit with an `address` is linkable as it is. A hit with
   `address: null` gets one by its `anchor_command` (or, with `anchor_name_required`, by
   `plumb anchor --anchor <name> -- <within> <heading>`); the command prints the new address.
5. **Judge with the `discover` loop**, exactly as for `plumb related`'s entries: read both
   texts; link a real dependency (`plumb link <source> <reference type> <target>`, choosing the
   direction and type by the schema); record the rest with `plumb notlink <subject> <candidate>
   --related --reason <why>` so `plumb related` never lists the pair again. Then `plumb check`.

A retriever finds relations that share no words (the class `related` cannot see); it also
returns look-alikes. Similarity is a reading list, never a link: every hit is judged before
anything is written.
