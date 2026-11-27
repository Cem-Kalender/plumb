# snapshot-malformed fixture (002 T032)

`snapshot-basic/base` without a snapshot; tests copy one of `snapshots/` in as
`plumb.snapshot`:

- `no-prefix.snapshot`: line 6 has no `| ` prefix;
- `duplicate.snapshot`: `rule-late-interest#rate` appears twice (line 9).

Either makes the whole snapshot malformed: `stale` reports the error (exit 5) and every old
text is `malformed`; `lock` is not refused and rewrites the file.
