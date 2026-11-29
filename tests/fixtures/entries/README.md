# Entries fixture (006 US6, T060)

Synthetic registers whose numberings set `entries = true` (spec FR-050–FR-055,
contracts/syntax.md "Entries"). Every name and sentence is invented. `README.md` and `expected/`
are not part of the corpus (`expected/` holds JSON only).

- `docs/decisions.md` (`register-decisions`, numbering `adr`): a table; rows `ADR-1` … `ADR-13`
  are entries `register-decisions@ADR-<n>` in the section `log`. Row `ADR-3` declares a reference
  with an inline marker in its first cell. The level-2 heading `ADR-7 Retired decisions`
  defines `ADR-7` but is no entry: its anchored section `retired` keeps its section marker.
- `docs/checks.md` (`register-checks`, numbering `chk`): a list; items `CHK-1` … `CHK-3` are
  entries, `CHK-2` with nested items (part of its text) and an inline marker.
- `docs/standards.md` (`register-standards`, numbering `std`): headings only, so no entries
  although `entries = true`; `STD-1`'s anchored section is referenced by `rule-logging#scope`.
- `policies/retention.md`: references the entries `register-checks@CHK-2` (frontmatter) and
  `register-decisions@ADR-12` (marker), cites `ADR-12`, `CHK-2`, `STD-1`, `STD-2` and names
  `register-decisions@ADR-13` in prose.

`plumb.lock` and `plumb.snapshot` are what `plumb lock` writes; `expected/graph.json` is `plumb
graph --format json`, checked by hand against the files.
