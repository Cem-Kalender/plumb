# Synthetic agent-ready fixture (009)

An invented repository as an agent finds it before plumb is set up: markdown in folders,
frontmatter written by another tool, instruction files at two levels, a dot folder, git-ignored
paths, and no `plumb.toml`. Every name and sentence is invented; nothing is taken from a real
project.

## `repo/`: the un-onboarded repository

- `README.md`: the only markdown file in the root (the root group `doc`).
- `CLAUDE.md`, `AGENTS.md`, `services/billing/AGENTS.md`: instruction files at two levels (the
  group `instructions`).
- `docs/decisions/`: four files with `status` and `date` frontmatter from another tool;
  `0003-report-cache.md` also has `type: adr`, which differs from its group (the `[corpus]`
  draft entry names it).
- `docs/guides/`: two files with the same stem (`setup/intro.md`, `deploy/intro.md`), one with a
  `tags` list; `published.draft.md` is git-ignored by the root `*.draft.md` rule and re-included
  by the nested `docs/guides/.gitignore` (`!` negation).
- `docs/overview.md`: a group with one directory segment (not cut at `--depth`).
- `services/billing/docs/`: three files, the deepest below `internal/`, so the group
  `services/billing` is cut at the default `--depth` 2.
- `.github/notes.md`: a dot folder, excluded by `**/.*/**` and never listed again.
- `.gitignore`: ignores `build/`, `.venv/`, `docs/scratch.md` and `*.draft.md`.
- Backticked paths between the documents, for `plumb mentions --review`.

## `variants/`: one small repository per `init` edge case

- `no-markdown/`: no markdown at all (the fallback `doc` type).
- `ignored-only/`: markdown only in a dot folder and in a git-ignored folder.
- `claude-only/`: only `CLAUDE.md`.
- `claude-symlink/`: `AGENTS.md`; the test links `CLAUDE.md` to it.
- `malformed/`: one file whose frontmatter cannot be parsed (`unparsed`, exit 1).
- `mixed-kinds/`: a key with mixed kinds, null values, a date key with a `TBD` value, an empty
  list.
- `foreign-keys/`: `id` and `refs` keys from another tool.
- `reserved/`: folders named `doc/` and `instructions/` next to a root file.
- `collisions/`: two folders named `notes` and a folder whose whole-path slug equals one of
  their names (`a-notes`).
- `odd-folders/`: folder names with `'`, `[a]` and `{b}`, a frontmatter key that is not a bare
  TOML key (`Last Updated`), and a `.gitignore` that ignores the folder `[gen]`.

## Created at run time

Git cannot hold some of these files as they are (they are git-ignored, or not portable to every
platform), so the tests create them in a temporary copy and assert that they exist:

- `repo/build/out.md`, `repo/docs/scratch.md`, `repo/docs/guides/wip.draft.md`: git-ignored
  files (the topmost ignored directory, a single ignored file, a file ignored by a pattern).
- `repo/.venv/lib/readme.md`: a git-ignored dot folder.
- `repo/docs/link-to-overview.md` (a symbolic link to a file) and `repo/docs/linked-guides` (a
  symbolic link to a directory); Unix only.
- `variants/ignored-only/generated/out.md`, `variants/odd-folders/[gen]/x.md`: git-ignored
  files.
- `variants/claude-symlink/CLAUDE.md`: a symbolic link to `AGENTS.md`; Unix only.
- `variants/odd-folders/x:y/d.md` and `variants/odd-folders/back\slash/e.md`: folder names that
  `dir` cannot hold; Unix only.
- An unreadable file, a file with a non-UTF-8 byte in its body, a non-UTF-8 path (Linux only)
  and CRLF files.

## `judgments/`: the scripted judgment (SC-002)

- `plumb.toml.patch`: the draft entries of `expected/draft.toml` decided (descriptions written,
  every `draft` line deleted, init's type names kept) and the field `kind` declared for
  `decisions`. Its hunks carry no leading context before the `[corpus]` draft line, because the
  `exclude` line above it differs where symbolic links cannot be created; the test helper
  `apply_patch` locates hunks by content.
- `frontmatter.patch`: the foreign `type: adr` of `docs/decisions/0003-report-cache.md` renamed
  to `kind`, as the `[corpus]` draft entry asks (without it, `plumb adopt decisions` refuses the
  file with `adopt.type-conflict`).

- `review.jsonl`: the decisions of the mention review on the adopted repository (US3,
  `agent_ready_e2e.rs`): every suggestion of `plumb mentions --review`, twelve accepted with a
  reference type (`requires` along the chain 0003 → 0002 → 0001, so the edit scenario has a
  passed-on pair) and one rejected (the README naming the overview, later linked by the relate
  scenario, which leaves a not-a-link record for `plumb notlink --prune`).

## `expected/`

Hand-written goldens per step. The expected draft is `expected/draft.toml`, not `plumb.toml`, so
the tests that scan `tests/fixtures/**/plumb.toml` do not take it for a corpus.
