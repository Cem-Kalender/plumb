# Exit codes

Every plumb command uses the same exit codes. This page is the user-facing copy of the table in
the CLI contract (`specs/001-plumb-consistency-cli/contracts/cli.md`), which is authoritative.

| Code | Meaning | Examples |
|------|---------|----------|
| 0 | Success; nothing to report. | Valid corpus; no unresolved stale dependents; lock written; check matches. |
| 1 | Negative result. Output lists why. | Findings; unresolved stale dependents; lock or guide check mismatch; `ack`/`link`/`new`/`rename-id` refused; `impact` target refused (unknown, ambiguous, deleted, malformed). `impact` on a valid target exits 0 even when the corpus has findings; it reports their number (`validation_findings`). `graph` exits 1 when findings make the export incomplete (`complete: false`, FR-039); the export is still written. |
| 2 | Usage error. | Unknown flag, missing argument (clap). |
| 3 | Schema error. | `plumb.toml` missing, unparsable, inconsistent, or missing a description. |
| 4 | No baseline. | `stale` or `impact --changed` with no lock and no `--baseline` (FR-023). |
| 5 | Input error; result incomplete. | Unreadable file, non-UTF-8 path, write failure, malformed lock or acks file. |

Precedence when several apply: 3 (schema) before anything else; then 5 whenever any input could
not be read (non-UTF-8 content or path, unreadable file, malformed lock or acks file) — such
content is also reported as `file.encoding` findings where it has a path; otherwise 1 whenever
findings exist, even if `complete` is false because malformed or unsupported frontmatter left
references unprocessed (that is a finding, not an input error); otherwise 0.

Any other code (for example 101 on panic) is a bug. JSON output, when requested, is written for
codes 0, 1, 3, 4 and 5, with `complete: false` whenever input could not be fully processed.

## Per command

| Command | 0 | 1 | 4 | 5 |
|---------|---|---|---|---|
| `validate` | no findings | findings | — | unreadable input, malformed lock or acks |
| `impact <target>` | computed (even with findings in the corpus) | target refused | — | unreadable input |
| `impact --changed <file>` | computed | target refused | no lock and no `--baseline` | unreadable input or baseline |
| `stale` | no unresolved dependents | unresolved dependents | no lock and no `--baseline` | unreadable input or baseline |
| `lock` | written | refused (unresolved dependents, findings in touched files) | — | unreadable input, unreadable lock, write failure |
| `lock --check` | match | mismatch (or no lock) | — | unreadable input |
| `ack`, `ack --prune`, `ack --normalize` | done | refused | — | malformed acks, write failure |
| `new`, `link`, `rename-id` | done | refused | — | unreadable input, write failure |
| `guide`, `guide --check` | written / match | mismatch | — | unreadable or unwritable guide file |
| `graph` | complete export | export incomplete (findings left references out) | — | unreadable input |
| `hook claude post-edit`, `hook claude stop` | always (errors are reported in the output) | — | — | — |

Exit 2 is a usage error (unknown flag, missing or conflicting arguments) and exit 3 a schema
error (no `plumb.toml` found, or one that is invalid) for every command except the hooks, which
always exit 0. With `--format json`, the output is written for codes 0, 1, 3, 4 and 5.
