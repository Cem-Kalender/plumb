# Exit codes

Every plumb command uses the same exit codes. This page is the user-facing copy of the table in
the CLI contracts (`specs/001-plumb-consistency-cli/contracts/cli.md`, and for code 6
`specs/002-agent-context/contracts/cli.md`), which are authoritative.

| Code | Meaning | Examples |
|------|---------|----------|
| 0 | Success; nothing to report. | Valid corpus; no unresolved stale dependents; lock written; check matches. |
| 1 | Negative result. Output lists why. | Findings; unresolved stale dependents; `check` blocked; lock or guide check mismatch; `ack`/`link`/`new`/`rename-id` refused; `impact` target refused (unknown, ambiguous, deleted, malformed). `impact` on a valid target exits 0 even when the corpus has findings; it reports their number (`validation_findings`). `graph` exits 1 when findings make the export incomplete (`complete: false`, FR-039); the export is still written. |
| 2 | Usage error. | Unknown flag, missing argument (clap). |
| 3 | Schema error. | `plumb.toml` missing, unparsable, inconsistent, or missing a description. |
| 4 | No baseline. | `stale` or `impact --changed` with no lock and no `--baseline` (FR-023). |
| 5 | Input error; result incomplete. | Unreadable file, non-UTF-8 path, write failure, malformed lock or acks file. |
| 6 | Waiting on the user: nothing is unresolved, and at least one open item is escalated. | `stale` with escalated pairs and no unresolved ones; `check` with every open item escalated. |

Precedence when several apply: 3 (schema) before anything else; then 5 whenever any input could
not be read (non-UTF-8 content or path, unreadable file, malformed lock or acks file) — such
content is also reported as `file.encoding` findings where it has a path; otherwise 1 whenever
findings exist, even if `complete` is false because malformed or unsupported frontmatter left
references unprocessed (that is a finding, not an input error); otherwise 6 when the only open
items are escalated (waiting on the user); otherwise 0. In short: 3, then 5, then 1, then 6,
then 0. Exit 4 (no baseline) comes after 5 and before 1. `lock` refusals stay 1, also when the
refusal is caused by escalated items.

Any other code (for example 101 on panic) is a bug. JSON output, when requested, is written for
codes 0, 1, 3, 4, 5 and 6, with `complete: false` whenever input could not be fully processed.

## Per command

**Corpus input errors** (exit 5 for every command that reads the corpus, i.e. all except `guide`
and the hooks): a corpus file or path that is not UTF-8 or cannot be read, a directory that
cannot be listed, a `plumb.lock` that is malformed or cannot be read, a `plumb.acks` or
`plumb.escalations` line that is malformed (also reported by `validate` as `acks.malformed` /
`escalations.malformed`), a `plumb.acks`, `plumb.escalations` or `plumb.snapshot` that cannot be
read. A malformed `plumb.snapshot` is an input error for `stale` only (exit 5); every other
command keeps its exit code and shows the old texts as unavailable. Path errors carry the
working directory and the resolved path (`cwd`, `resolved` in JSON). They are collected while loading the corpus (`crates/plumb/src/fs.rs`), and each command
exits 5 when any exists.

**Write failures** (exit 5, nothing or not everything written): the target is a symbolic link
(refused, never written through), is not a regular file, or the temporary file or the rename
fails. `lock`, `ack` and `escalate` use the atomic writer; `new`, `link` and `rename-id` also refuse a target
whose path contains a symbolic link below the corpus root, or a file that changed since it was
read, and report which files were replaced if a rename fails partway.

| Command | 0 | 1 | 4 | 5 |
|---------|---|---|---|---|
| `validate` | no findings | findings | — | corpus input errors |
| `impact <target>` | computed (even with findings in the corpus) | target refused | — | corpus input errors |
| `requirements <target>` | computed | target refused (also a file outside the corpus root) | — | corpus input errors |
| `mentions [<target>…]` (003) | computed (unlinked mentions are advisory, never a failure) | a narrowing target refused (unknown, ambiguous, malformed) | — | corpus input errors |
| `mentions --review` (006) | review lines written to stdout | a narrowing target refused | — | corpus input errors; a malformed `plumb.notlinks` line (also for `mentions` in every mode and `status`: the result is still printed, `complete: false`) |
| `mentions --apply <file\|->` (006) | applied, or nothing to do | refused: a bad review line (`review.*`) or conflicting `plumb.notlinks` records (`notlinks.conflict`); nothing written | — | corpus input errors (a malformed `plumb.notlinks` line included); the review file cannot be read; write failures |
| `notlink`, `notlink --prune`, `notlink --normalize` (006) | done | refused: an empty `--reason` (`notlink.reason`), no current mention or open undefined citation with the key, a strict numbering's citation (`notlink.strict-numbering`), a `path:` record under `unresolved_paths = "finding"` (`notlink.strict-paths`, 0.1.7), conflicting records (`notlink.conflict`) | — | corpus input errors (a malformed `plumb.notlinks` line included); write failures |
| `notlink <a> <b> --related` (010) | recorded | refused, nothing written: an empty `--reason` (`notlink.reason`), an address that does not resolve (`notlink.unknown`), a pair already recorded in either order (`notlink.already-dismissed`), the same item twice or one item inside the other (`notlink.never-listed`) | — | corpus input errors (a malformed `plumb.notlinks` line included); write failures |
| `anchor <scope> <heading>` (010) | anchored, or already anchored (nothing written); with `--dry-run` (012) nothing is written; a malformed `plumb.notlinks` line only makes the result incomplete | refused, nothing written: `anchor.no-document`, `anchor.no-heading`, `anchor.ambiguous-heading` (with one command per heading), `anchor.not-a-section`, `anchor.name-required`, `anchor.exists`, or a finding the new anchor would introduce (`anchor.format`, `anchor.duplicate`, `marker.level1` in their 001 meaning) | — | corpus input errors (nothing written); write failures |
| `related <subject>`, `related --all` (010) | a list, possibly empty (candidates are advisory, never a failure) | `related.no-subject`: the subject names no document or section with a usable ID | — | corpus input errors. A malformed `plumb.notlinks` line is not one: the list is printed with `complete: false` |
| `sections [<file\|id>…]` (010) | the export | `sections.unknown`: an argument names no document ID or corpus file (a section address included; the hint names its document) | — | corpus input errors |
| `impact --changed <file>` | computed | target refused | no lock and no `--baseline` | corpus input errors; `--baseline` missing, unreadable or malformed |
| `stale` | no unresolved or escalated dependents | unresolved dependents (exit 6 instead when the only open pairs are escalated) | no lock and no `--baseline` | corpus input errors; `--baseline` missing, unreadable or malformed |
| `lock` | written | refused (unresolved or escalated dependents, findings in touched files, escalated or not) | — | corpus input errors (a malformed or empty `plumb.lock` included: nothing is written); write failures |
| `lock --check` | match | mismatch (or no lock) | — | corpus input errors |
| `ack`, `ack --prune`, `ack --normalize` | done | refused (also for conflicting `plumb.acks` entries) | — | corpus input errors (a malformed `plumb.acks` line included); write failures |
| `escalate`, `escalate --finding`, `escalate --prune`, `escalate --normalize` | done | refused (codes in the 002 CLI contract) | — | corpus input errors (nothing is written); write failures |
| `new`, `link`, `rename-id` | done | refused | — | corpus input errors (a malformed `plumb.acks` or `plumb.lock` included); write failures |
| `guide`, `guide --check` | written / match | mismatch | — | the guide file cannot be read (`--check`) or written, or the default target is a symbolic link |
| `graph` | complete export | export incomplete (findings left references out) | — | corpus input errors |
| `view` (004) | written; no findings | written; findings (as `graph`; `complete: false` only when they kept documents or references out) | — | corpus input errors (the file is still written from the rest); the write refused (`symlink`, `not-a-file`, `missing-parent`, `plumb-file`) or failed (`write`), nothing written |
| `check` | complete: nothing is open (exit 6 instead when every open item is escalated: waiting on the user) | blocked: unresolved dependents or non-escalated findings in changed files | — | corpus input errors (no outcome is computed; `result` is `null`) |
| `status` | the overview was computed, whatever the state (no lock included) | — | — | corpus input errors (the overview is still printed, with the next step "fix the error") |
| `plugin`, `plugin --check` (with `--host`, spec 005) | written or unchanged / match | refused (`root-outside-project`, `plugin-in-corpus` for a planned path inside the corpus other than `AGENTS.md` and `GEMINI.md`, for example `.agents/skills/plumb/SKILL.md` (spec 006: plumb's block in `AGENTS.md` and `GEMINI.md` is plumb's own, so these may be corpus files), `marketplace-name`) / mismatch | — | a generated or shared file cannot be read, parsed (invalid JSON; an unparseable `.codex/config.toml`) or written, or a path contains a symbolic link; damaged plumb block markers in `AGENTS.md`, `GEMINI.md` or `.codex/config.toml` (code `managed-block`); spec 006: for an `AGENTS.md` or `GEMINI.md` in the corpus, plumb's line-based block location and the corpus reading disagree (marker lines in a code block, blockquote or list item), or the block it would append would not be read as a block (the file ends inside an unclosed code fence or HTML comment) (code `managed-block`); a first block write into such a file is planned and `plumb.lock` or `plumb.snapshot` exists but cannot be read or parsed (kind `lock` or `snapshot`); `mcp_servers.plumb` defined outside plumb's block in `.codex/config.toml`; a `.cursor/hooks.json` whose `version` is not 1. Nothing is written in any of these cases, except when the final batch (the corpus block files with `plumb.lock` and `plumb.snapshot`) fails after the paths outside the corpus were written: those stay `written`, the batch's paths are `not-written` |
| `init` (009) | the draft was written (or printed with `--out -`) | `init-exists`: the target file exists, or (without `--root` and `--out`) a parent directory has `plumb.toml`; nothing written. Also exit 1 when the draft was written but a file's frontmatter cannot be parsed (`unparsed`, `complete: false`) | — | a markdown file cannot be read, or its content or path is not UTF-8 (the draft is still written from the rest, `complete: false`); `--root` is not a directory, or the write fails (nothing written) |
| `adopt` (009) | the files were given frontmatter, or there was nothing to do (every matched file has an `id`) | refused, nothing written: `adopt.no-match` (a pattern matches no corpus file), `adopt.collision`, `adopt.slug-empty`, `adopt.type-conflict`, `adopt.frontmatter`, or an unknown document type (`type.unknown`, with the closest declared type) | — | a corpus file cannot be read or is not UTF-8 (nothing written), or the write fails |
| `skill`, `skill <name>` (009) | listed / printed (no `plumb.toml` needed) | — | — | — |
| `skill --install`, `skill --install --check` (009) | written or unchanged / match (no `plumb.toml` needed) | — / mismatch: an installed skill is missing, differs (another plumb version included) or would be removed | — | `no-home` (neither `--home` nor `HOME`, `USERPROFILE` on Windows, or the home is not a directory); `skill-foreign`: a target `SKILL.md` that plumb did not write (no `metadata.generator: plumb`), one error per file, nothing written, for `--check` too; a skill folder cannot be read; a write fails midway (running install again repairs it) |
| `mcp` | end of input (stdin closed); tool results carry the command's exit code in `structuredContent.exit_code` | — | — | stdin or stdout fails |
| `hook claude post-edit`, `hook claude stop`, and the spec 005 adapters (`hook codex post-edit\|stop`, `hook gemini post-edit\|stop`, `hook copilot stop`, `hook cursor stop`) | always (errors are reported in the output, in the host's format) | — | — | — |

Exit 2 is a usage error (unknown flag, missing or conflicting arguments, e.g. `plugin --layout
project --project`; spec 005: an unknown `--host` name, `--layout`, `--project` or `--out` without
`claude-code` among the hosts, an event a host does not have such as `hook copilot post-edit`;
spec 009: `init --depth 0`, `skill <name>` with a name that is not a shipped skill, `skill <name>` with `--install`, `--check` or `--home`, `--check` or `--home` without `--install`, `adopt <doc-type>` without a pattern or with a pattern that is not a glob; spec 010:
`related` with both a subject and `--all` or with neither (`related.usage`: `plumb: --all takes
no subject` / `plumb: related needs a subject or --all`), `notlink --related` with `--text` or
without both items and `--reason`) and exit 3 a schema error (no `plumb.toml` found, or one that is invalid) for
every command except the hooks, which always exit 0, and `init` and `skill`, which need no
`plumb.toml`. A `schema.draft` finding (009: an open `draft` entry of `plumb.toml`) is a finding
like any other (exit 1). Exit 6 is listed in the rows of `stale` and
`check`; no other command returns it. With `--format json`, the output is written for codes 0, 1, 3, 4, 5 and 6.
