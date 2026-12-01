# Contract: shipped skills (009)

## Order

`SKILLS`, `list()`, `plumb skill`, `SkillResult.skills` and the MCP enum all use registry order:
onboard, relate, edit, maintain. Install output is in byte order (data-model.md).

## Exact texts not fixed here

The test author of each story sets the wording of the following texts in the goldens, within the
content the FRs require, and the checkpoint review approves it:

- the `onboard`, `relate`, `edit` and `maintain` descriptions;
- the pointer sentence added to the repository skill (FR-026);
- the install and `--check` summary lines;
- the `skill` tool description;
- the next-step, refusal and error messages of contracts/cli.md.

## Sources and fragments (FR-020, FR-026)

`crates/plumb-core/src/skills/<name>.md` for `onboard`, `relate`, `edit`, `maintain`. A line that
is exactly one of these directives expands to the named text; no other templating exists.

| Directive | Expands to | Also used by |
|-----------|-----------|--------------|
| `{{preamble}}` | the FR-021 rules (below) | — |
| `{{workflow}}` | `guide::WORKFLOW` | repository skill |
| `{{rules}}` | `guide::RULES` (rules 1–5, fixed part) | repository skill |
| `{{mention-review}}` | the mention-review steps of `guide::onboarding` in the `Access::Mcp` wording (CLI command and MCP tool), without list numbers; `guide.rs` adds its numbers 2-4 around it, so the repository skill stays byte-identical | repository skill |

Each body starts with `# plumb: <title>` and then `{{preamble}}`. `relate` includes `{{rules}}`
(its mention review cites decision rule 5); `onboard`'s mention-review step is
`{{mention-review}}`, never a second copy.

## Preamble (FR-021)

> This skill covers plumb's workflow. If the repository has plumb's own skill (a skill named
> `plumb`, written by `plumb guide` or `plumb plugin`), it is the authority on document types,
> fields, reference types and syntax; if not, `plumb guide --out <file outside the repository>`
> writes it once `plumb.toml` exists. If you read this from an installed skill file, run
> `plumb skill --install --check` once per session; on exit 1 run `plumb skill --install` (on exit 5, tell the user the file it names) and
> read the skill again.

## Texts set while building US3

- The pointer sentence (FR-026), `guide::ONBOARD_POINTER`: "For setting plumb up from a
  repository without `plumb.toml`, run `plumb skill onboard` (MCP: the `skill` tool) for the
  steps." It follows the heading of the onboarding section in both access variants.
- The `skill` tool description names `edit`, `relate` and `maintain` too.
- `relate` holds the "Make plumb find more relations" section with one ```toml block; every
  ```toml block of a body must parse when added to a minimal schema (`skills_docs.rs`).
- `edit` and `relate` end with `{{rules}}`; `edit` holds `{{workflow}}` after its start-of-session
  step.

## Coverage per skill

Required topics are FR-020's lists; FR-022 for `onboard`. Every command a body names is checked
by FR-030 and run by FR-031.

Until US3, the preamble is the text above up to "…once `plumb.toml` exists."; US3 adds the
install-check sentences.

## Installed file (FR-024)

```markdown
---
name: plumb-<name>
description: "<description>"
metadata:
  generator: plumb
  plumb-version: "<CARGO_PKG_VERSION>"
---
<body>
```

`description` is a fixed sentence per skill that starts with what it does and says when to use
it (for `onboard`: when a repository has markdown documentation and no `plumb.toml`, when plumb
reports `no-corpus`, or when asked to set up plumb).

## docs/onboarding.md

Byte-equal to `plumb skill onboard`; regenerated with `plumb skill onboard > docs/onboarding.md`;
`crates/plumb/tests/skills_docs.rs` fails with that command in its message when they differ.
