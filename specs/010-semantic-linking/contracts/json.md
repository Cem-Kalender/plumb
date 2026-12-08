# JSON contract: semantic linking

Envelope as every command (`format: 1`, `command`, `complete`, `result`). Schemas:
`schemas/anchor.schema.json`, `related.schema.json`, `sections.schema.json` (generated, committed,
compiled into MCP `outputSchema`). Members per data-model.md; empty lists are `[]`, absent
optionals are omitted.

## `anchor`

```json
{"address":"policy-retention#retention-periods","path":"policies/retention.md","line":12,"created":true}
```

## `related`

```json
{
  "subject": {"address": "proc-archive", "path": "procedures/archive.md"},
  "entries": [
    {
      "path": "policies/retention.md", "id": "policy-retention", "type": "policy",
      "address": "policy-retention#retention-periods", "level": 2,
      "heading": "Retention periods", "heading_path": ["Retention periods"],
      "lines": [12, 30], "score": "0.032266",
      "families": {
        "lexical": {"score": "4.118200", "rank": 1, "reasons": ["tape", "cold", "storage"]},
        "neighbourhood": {"score": "2.302585", "rank": 3, "reasons": ["reg-storage-act"]}
      }
    }
  ],
  "excluded": {"linked": 3, "notlinked": 1},
  "omitted": 0,
  "link_hint": {"link": "plumb link <source> <reference type> <target>",
                "notlink": "plumb notlink proc-archive <candidate> --related --reason <why>"}
}
```

Scores are strings with exactly 6 decimals (byte-stable formatting). Every entry has
`heading_path` (the heading texts from the document down; `[]` for a head segment). An
unanchored entry has `"address": null`, `within`, `anchor_command`; when its heading has no
derived name (D1 or empty) `anchor_command` is `null` and `"anchor_name_required": true`. A
refused subject (`related.no-subject`, exit 1) has no `subject`, empty `entries` and
`refused` {rule, value, hint}.

## `related --all`

```json
{
  "all": true,
  "pairs": [
    {
      "score": "0.032787",
      "subject": {"path": "procedures/archive.md", "id": "proc-archive", "type": "procedure",
                  "address": "proc-archive", "lines": [1, 40]},
      "candidate": {"path": "policies/retention.md", "id": "policy-retention", "type": "policy",
                    "address": "policy-retention#retention-periods", "level": 2,
                    "heading": "Retention periods", "heading_path": ["Retention periods"],
                    "lines": [12, 30]},
      "families": {"lexical": {"score": "4.118200", "rank": 1, "reasons": ["tape", "cold", "storage"]}}
    }
  ],
  "excluded": {"linked": 41, "notlinked": 2},
  "omitted": 17,
  "link_hint": {"link": "plumb link <source> <reference type> <target>",
                "notlink": "plumb notlink <subject> <candidate> --related --reason <why>"}
}
```

Same schema file (`related.schema.json`, one of the two shapes). Refusal `related.usage` (exit 2)
uses the standard refusal envelope.

## `sections`

```json
{"segments":[{"path":"policies/retention.md","id":"policy-retention","type":"policy","level":0,
 "heading":null,"heading_path":[],"lines":[1,11],"address":"policy-retention","prose":"…",
 "signals":{"refs_out":[],"refs_in":[],"mentions":[],"keys":[],"terms":[]}}],"skipped":[]}
```

A segment has the `related` entry's segment fields (`within`, `anchor_command`,
`anchor_name_required` as there) plus `prose` and `signals`: `refs_out`/`refs_in`
`[{address, type}]` (sorted, once each), `mentions` `[{kind, target, text}]` (each distinct one
once, in source order), `keys` and `terms` (strings, the key as defined, the term as declared).
A refused argument (`sections.unknown`, exit 1) gives empty `segments` and `skipped` and
`refused` {rule, value, hint}. MCP truncation adds `result.omitted.segments`.

## `plumb.notlinks` related record

```json
{"from":"proc-archive","to":"policy-backup","kind":"related","reason":"same topic, no dependency"}
```
