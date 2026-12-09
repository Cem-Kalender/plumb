# plumb: discovering links

{{preamble}}

Use this skill to find the references the text does not state: a section that depends on another
document without naming it. plumb only ranks where to read; every link is your judgment, made
with the rubric below and confirmed by an independent check. Connections the text states (an ID,
a path, a name) are the `relate` skill's.

## The loop

For a subject, a new or changed document, or the next one by priority (below):

1. Run `plumb mentions <file or id>` for the subject and decide its mentions first, as the
   `relate` skill says: every connection the text states (an ID, a path, a name, a key, a
   term) is decided there, never in `plumb related`.
2. Run `plumb related <subject>` for the ranked candidates: sections of other documents with no
   textual trace of the subject, each with a score and the reasons (shared rare words, shared
   keys and terms, shared link targets or sources, unmet schema constraints). Pairs already
   linked, recorded as not related, or joined by a mention still open or marked are left out;
   `excluded.mentioned` (text: `mentioned`) counts the candidates with evidence such a mention
   kept out: they are `plumb mentions`' to decide (a marked one is decided already).
   Where the host has its own retriever (embeddings or semantic search), also run it over the
   sections `plumb sections` exports and add what it finds.
3. Read both ends of each candidate in full: the subject's section and the candidate's. The
   reasons say where to look; never decide from the score or the reasons alone.
4. Classify the pair with the rubric, have it checked, then link, mark or reject it.

## Rubric

- **Reference**: one side's correctness depends on, implements, constrains or derives from the
  other. Link it with `plumb link <source> <reference type> <target>`, from the dependent side
  (source) to the side it depends on (target), whichever of the two is the subject. Choose the
  reference type from the descriptions in the repository's own skill: a hard type when a change
  in the target could make the source wrong, as in the `relate` skill.
- **Plain mention**: the text names the other without depending on it. Write a mention marker
  (the `relate` skill, "Unlinked mentions").
- **Topic only**: a similar subject without a dependency. Shared words are not a dependency;
  reject it (below).

## Independent check

Before every link, check it a second time, independently. Where the host supports subagents,
give a verifier only the two addresses, both texts, the proposed reference type and the rubric,
not your reasoning; it confirms or rejects. Otherwise, re-read both ends against the rubric as a
separate step, as if someone else had proposed the link. A disagreement is a rejection or a
question for the user, never a link.

## Sections without an address

`plumb related` prints a section that has no anchor with an `anchor:` line (in JSON,
`address: null` and the command in `anchor_command`). Run that command first: it gives the
section an address. Then link with section addresses (`<id>#<anchor>`) where only that part
matters: a change elsewhere in the target document then makes nothing stale. Anchoring keeps
every decision (a not-a-link record of the document still applies inside its sections); read
the result's `mention_changes` for what the anchor added or changed, or run the command with
`--dry-run` first when unsure. When its `title_name` says `common`, the title is now a name
mentioned in too many documents to review one by one: quiet it with `quiet_names` (see
`plumb skill maintain`).

## Rejecting a candidate

Record every rejected candidate, so no agent proposes it again:
`plumb notlink <subject> <candidate> --related --reason <why>`. Both must be addresses that
resolve (else `notlink.unknown`); the pair need not be listed by `plumb related` at the time.
When the whole pair of documents is unrelated, record it with the two document addresses: it
then covers every section of both.

## Reading budget

Read in this order:

1. the subject's own candidates;
2. documents `plumb coverage` reports as gaps;
3. hubs: the documents with the most incoming references in `plumb graph`.

Stop when the user's budget or the candidate list is exhausted, and report what you did not read.
For the whole knowledge base at once, `plumb related --all` lists the strongest unlinked pairs.

After linking, run `plumb validate`, then `plumb check` and `plumb lock`.
