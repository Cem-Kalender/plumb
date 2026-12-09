# Semantic linking

plumb states only the connections the text declares. Relations the text does not state (a
procedure that carries out a rule without naming it) are found in three steps, none of which
moves judgment into plumb:

1. `plumb related <subject>` (and `plumb related --all`) ranks candidate sections by shared rare
   words, keys and terms, shared references and unmet schema constraints: a reading list with
   reasons, never an edge. It lists only relations the text does not state (0.1.9, below).
2. `plumb sections` exports every section with its address, prose and structural signals, so an
   external retriever (a host's semantic search, a local embedding model) can find what shares
   no words.
3. The agent judges every candidate by the skill `discover` (`plumb skill discover`): read both
   texts, then link a real dependency (`plumb anchor` first when the section has no address,
   then `plumb link`) or record that the pair is not related (`plumb notlink <a> <b> --related
   --reason <why>`).

`related` and `sections` read the corpus and write nothing. Their results never enter
`validate`, `graph`, `impact`, `lock`, `stale`, `status` or the hooks.

**Textual traces belong to `plumb mentions`** (0.1.9). Every connection the text states (an ID,
a path, a name, a key, a term) is a mention, decided in `plumb mentions` (link, mark or record
as not a link). `related` leaves those pairs alone, by one rule: an `unlinked` or `marked`
mention excludes a pair exactly as a declared reference between its mentioning item and its
target does (the same containment rule, both orientations; with `--all`, a document pair with
such a mention anywhere is never listed). The excluded entries with evidence are counted in
`excluded.mentioned` (text: `N mentioned`), after `linked` and `notlinked` (an entry counts
once, in the first that applies). A `dismissed` mention (a not-a-link record applies) is no
evidence at all; its key or term does not count for the vocabulary family. Two documents
citing the same third item (both writing key `E4`) still share vocabulary: neither names the
other. So no pair `related` lists has a mention, and the `mention` family of 0.1.8 is gone
(the JSON schema keeps the member, never produced). In practice: decide `plumb mentions`
first, then read `related`.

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
corpus file is refused: `sections.unknown`, exit 1, with the closest document ID in the hint (a
section or entry address is not an argument: the hint names its document; export that).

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
| `signals` | `refs_out` and `refs_in` (address and type of each declared reference: out on the smallest segment holding its declaration line, so frontmatter references on the head segment, a marker on the anchored section whose marker block holds it, and an inline entry reference (a marker in a register row or list item) on the segment of the heading above it, anchored or not; in on the segment holding the target), `mentions` (kind, target, text; any status), `keys` and `terms` cited or defined in the segment |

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
   <id>`; for a section subject, its segment and the segments inside it) joined, embedded the
   same way. Rank the other segments by cosine similarity and keep the top few. Drop what
   `plumb related` never lists: for a document subject, every segment of its document; for a
   section subject, its own segments and the sections enclosing it (the other sections of its
   document stay candidates); and pairs already linked, recorded as not related or mentioned
   (the subject's `refs_out`/`refs_in` and `mentions`, or whatever `plumb related <subject>`
   reports as `excluded`).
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

## Evaluation

The semantic layers are measured on a synthetic gold corpus, `tests/fixtures/semantic-gold/`
(45 documents in an invented domain). Its truth set, `expected/gold.json`, was written by hand
before the harness and is never derived from `plumb related`. It plants links of three
classes and decoys of two:

| Class | Planted as | Count |
|---|---|---|
| E1 | link, two or more shared rare words | 6 |
| E2 | link, structure only: a shared key, a rare shared target or a common source; no two shared words | 5 |
| E3 | link, meaning only: no shared word, no structure | 4 |
| E4 | decoy: the same words with another meaning | 4 |
| E5 | decoy: only an identical boilerplate section in common | 4 |

`cargo test -p plumb --test semantic_eval -- --nocapture` prints the table and asserts the
floors (SC-005). The layers are L0, the items the subject's open mentions join it with (as
`plumb mentions` lists them; 0.1.8 took the entries of `related` with `mention` evidence, a
family 0.1.9 removed); L1, L0 together with the `related` list; and L2, L1 together with the
embedding recipe's hits, when `PLUMB_EVAL_EMBEDDINGS=<file>` names a JSON list of
`{"subject", "address"}` hits in rank order.
A planted target is met by a listed section whose address (or `within`) is the target, or by any
section of a target document.

Measured with plumb 0.1.10 (mentions exclude a pair, the `mention` family removed),
with the distinctive-word rule; every number equals 0.1.8's and 0.1.9's (the gold corpus has no unlinked
mention, and no `related` entry had `mention` evidence):

| Layer | Measure | E1 | E2 | E3 | E4 listed | E5 listed |
|---|---|---|---|---|---|---|
| L0 | recall@5 | 0% (0/6) | 0% (0/5) | 0% (0/4) | 0/4 | 0/4 |
| L0 | recall@10 | 0% (0/6) | 0% (0/5) | 0% (0/4) | 0/4 | 0/4 |
| L1 | recall@5 | 100% (6/6) | 100% (5/5) | 0% (0/4) | 4/4 | 0/4 |
| L1 | recall@10 | 100% (6/6) | 100% (5/5) | 0% (0/4) | 4/4 | 0/4 |
| L1 | precision@5 (recorded) | 22% (6/27) | 21% (5/24) | 0% (0/10) | | |
| L1 | precision@10 (recorded) | 12% (6/52) | 12% (5/40) | 0% (0/10) | | |

- **L0** finds nothing: the corpus has no unlinked mention, so every planted link is found by
  `related` or not at all.
- **Rank of the planted target** (L1, over the 11 E1 and E2 links): 10 at rank 1 and one at rank
  2 (`proc-tower-approach`, whose structural target ties with a lexical candidate, ordered by
  path). The mean reciprocal rank is 0.955; the floor is 0.8.
- **Decoy order**: all four E4 decoys are listed (ranks 2 to 4), and none above the planted target
  of its subject. The agent rejects them with `plumb notlink --related`.
- **E5**: no boilerplate decoy is in any `lexical` top 10.
- **E3** is not found by L0 or L1, as expected. The embedding recipe (L2) is the layer meant
  for it.
- **Precision** counts every listed section that is not a planted target as a miss. With one
  planted target per subject and a full list, precision@5 cannot exceed 1/5. It is therefore
  recorded, not asserted: the owner replaced its floor by the rank and decoy-order floors on
  2026-12-08. Before the distinctive-word rule, the same corpus measured L1 precision@5 at 20%
  (11/54) and precision@10 at 11% (11/100), with identical recall and ranks.

**Distinctive words.** Lexical evidence needs a shared word with df² ≤ N, where df is the number
of sections containing the word (boilerplate sections, which the index leaves out, not counted)
and N the number of sections. One word joins df(df − 1)/2 pairs
of sections, so with this bound the candidates that words make grow linearly with the corpus.
A shared word in more sections than that still adds to the score, but it cannot make a candidate
on its own. In the gold corpus (N = 69) the bound is df ≤ 8, so function words such as `and`
(22), `a` (20) and `of` (12) no longer make candidates. On the generated 2,000-file corpus
(`plumb-fixtures generate --seed 7 --files 2000 --mentions`), one subject's list fell from 3,173
candidates to 29, and `related --all` from 959,828 pairs to 29,038.

### Owner-run agent evaluation

The agent loop (skill `discover`) is judged by the same truth set. The owner runs it with Claude
only, outside CI:

1. **Copy the corpus without the answers.**
   `cp -R tests/fixtures/semantic-gold /tmp/gold && rm -rf /tmp/gold/expected /tmp/gold/README.md`,
   then `cd /tmp/gold && git init -q && git add -A && git commit -qm base`.
2. **Record the graph before.** `plumb --format json graph | jq -c '[.result.edges[] | {subject:
   .from, target: .to}]' > /tmp/before.json`.
3. **Run the agent** in `/tmp/gold` with the plumb skills installed (`plumb skill --install`).
   Give it one prompt: "Connect these documents to the rest of the knowledge base by following
   the skill `discover`: proc-cell-refill, note-mast-icing, bul-storm-cutoff, proc-crate-lashing,
   note-galley-stores, note-propeller-wobble, proc-acid-stowage, bul-flare-carriage,
   note-goat-escape, proc-tower-approach, proc-hull-varnish, note-herder-complaints,
   proc-ballast-release, note-sickbay-log, note-recruit-mentoring." Name no candidate and no
   class.
4. **Collect the judgments.**

   ```sh
   plumb --format json graph | jq -c '[.result.edges[] | {subject: .from, target: .to}]' > /tmp/after.json
   grep '"kind":"related"' plumb.notlinks | jq -s '[.[] | {subject: .from, candidate: .to}]' > /tmp/rejections.json
   jq -n --slurpfile b /tmp/before.json --slurpfile a /tmp/after.json --slurpfile r /tmp/rejections.json \
     '{links: ($a[0] - $b[0]), rejections: $r[0]}' > /tmp/judgments.json
   ```

5. **Score.** From the plumb repository, run `PLUMB_EVAL_JUDGMENTS=/tmp/judgments.json cargo test
   -p plumb --test semantic_eval agent_judgments -- --nocapture`. It prints the links that hit a
   planted target, the recall per class E1–E3, the E4 and E5 decoys linked and rejected, and the
   rejections of planted links. A link or rejection counts in either direction.
6. **Record** the printed numbers here with the date, the plumb version and the model.

No agent run has been recorded yet.
