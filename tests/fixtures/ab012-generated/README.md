# ab012-generated

012 US5 (spec FR-040–FR-046, rows G1–G22): a file matched by `[corpus] generated` is read like
every corpus file (its ID, definitions, references and mentions count); plumb never writes into
it, reports plumb markers in it, and says so in its outputs. Synthetic content only. This file is
excluded by `plumb.toml`. The base validates with exit 0.

## Files and IDs

| File | ID | Notes |
|------|----|-------|
| `api/orders.md` | `api-orders` | generated (`generated = ["api/**"]`); `defines: [order line]`, no `refs`; unanchored `## Fields` (line 11); line 9 names `note-ferry` with no reference |
| `notes/ferry.md` | `note-ferry` | line 8 writes "order line" (a term mention of `api-orders`) |

## Rows

| Row | Where | Expected |
|-----|-------|----------|
| G1 | `plumb link api-orders see-also note-ferry` | `generated.file`, exit 1, nothing written |
| G2 | `plumb link note-ferry see-also api-orders` | written into `notes/ferry.md` |
| G3 | `plumb anchor api-orders Fields`, with and without `--dry-run` | `generated.file`, exit 1, nothing written |
| G4 | `mentions --review` line `api-orders` → `note-ferry` accepted as `see-also`; `--apply` | `review.link-refused`, rule `generated.file`; nothing written |
| G5 | variant: `api-orders` frontmatter `refs: {see-also: [note-ferry]}`; `plumb rename-id note-ferry note-boat` | `generated.file` listing `api/orders.md`; nothing written |
| G6 | `plumb rename-id api-orders api-items` | `generated.file`; nothing written |
| G7 | `plumb new api --title Shipments` | `generated.file`; no file created |
| G8 | variant: `api/new.md` without frontmatter; `plumb adopt api "api/**"` | skipped, reason `generated` |
| G9, G10 | `../ab012-generated-errors/markers/` | `generated.marker` at the reference marker and at the anchor marker |
| G11 | `../ab012-generated-errors/unknown-glob/` | `generated.unknown` |
| G12 | `../ab012-generated-errors/{not-a-list,empty-entry,bad-glob,duplicate}/` | schema errors, exit 3 |
| G13 | `plumb mentions` | `api/orders.md:9:68` has `generated: true`; its review line too; `plumb notlink api-orders note-ferry --text note-ferry --reason r` writes a record |
| G14 | post-edit hook for `api/orders.md` | the block starts with the generated-file line |
| G15 | `plumb mentions` | `notes/ferry.md:8:21` is a term mention of `api-orders` |
| G16 | variant: `AGENTS.md` (`agent-codex`) in the corpus, `generated = ["api/**", "AGENTS.md"]`; `plumb plugin --host codex` | `generated.file` for `AGENTS.md`; nothing written |
| G17 | `plumb init` in a fresh repository | the `[corpus]` question names `generated` |
| G18 | `plumb guide` | `## Generated files` directly after `## What plumb's results cover`, listing `api/**` |
| G19 | variant: `notes/quay.md` (`note-quay`) sharing the rare words of `## Fields` (quantity, unit price, berth code), no mention to or from `api-orders`; `plumb sections api-orders`, `plumb related note-quay` | the `## Fields` segment has `generated: true` and no `anchor_command`, `anchor_name_required` or `anchor_hint`; no `anchor:` line |
| G20 | `plumb guide --out api/orders.md`; `plumb view --out api/orders.md` | guide: `generated.file`, exit 1, bytes unchanged; view: refused as a corpus file, exit 5 |
| G21 | `plumb mentions` (text, `--all`, JSON), `--review`, post-edit hook for `api/orders.md` | `api/orders.md:9:68` has no `link_command` or `marker`, no `link:` or `or mark …:` line, only the notlink line; review line `suggested_type: null`; `notes/ferry.md:8:21` keeps all three |
| G22 | `../ab012-paths` with `generated = ["svc/guide.md"]` (crates/plumb/tests/cli_paths_012.rs) | PA1's mention keeps `other_candidates` in JSON, prints no "if that file is meant" line, offers no `link` or marker |
