# Quickstart: validating agent-ready plumb

Runs on a copy of `tests/fixtures/agent-ready/repo/` with a temporary home. The steps are the
ones `agent_ready_e2e.rs` automates (spec FR-031); expected outputs are in
`tests/fixtures/agent-ready/expected/`.

## US1: from nothing to a valid draft

```sh
cp -R tests/fixtures/agent-ready/repo "$T/repo" && cd "$T/repo"
# the files git cannot hold (tests/fixtures/agent-ready/README.md); without them the draft
# lacks their exclusions and differs from expected/draft.toml
mkdir -p build .venv/lib && echo '# Generated' > build/out.md && echo '# Vendored' > .venv/lib/readme.md
echo '# Scratch' > docs/scratch.md && echo '# Work in progress' > docs/guides/wip.draft.md
ln -s overview.md docs/link-to-overview.md && ln -s guides docs/linked-guides   # Unix only
plumb validate            # exit 3, no-corpus; message names `plumb skill onboard`, `plumb init`
plumb skill onboard       # the onboarding workflow
plumb init                # writes plumb.toml (= expected/draft.toml); lists groups with adopt commands
plumb validate            # exit 1: schema.draft findings + frontmatter.missing / id.missing
                          # (= expected/validate-after-init.txt)
plumb status              # next step: decide-schema
```

## US2: IDs

Apply `$FIX/judgments/plumb.toml.patch` and `$FIX/judgments/frontmatter.patch`
(`FIX`: the absolute path of `tests/fixtures/agent-ready`, set before the `cd`), then:

```sh
plumb status              # next step: adopt, folders with counts
# every adopt command init listed, in its order, for example:
plumb adopt instructions '**/CLAUDE.md' '**/AGENTS.md'
plumb adopt billing 'services/billing/**/*.md'
plumb adopt decisions 'docs/decisions/**/*.md'  # ... then doc, docs and guides
plumb validate            # exit 0 (= expected/validate-after-adopt.txt)
```

## Relations, lock, connect

```sh
plumb mentions --review > "$T/review.jsonl"   # decisions: $FIX/judgments/review.jsonl
plumb mentions --apply "$FIX/judgments/review.jsonl"
plumb check && plumb lock && plumb lock --check
plumb plugin --project && plumb plugin --check
```

## US3: skills

```sh
plumb skill --install --home "$T/home"          # 4 skills x 2 folders
plumb skill --install --check --home "$T/home"  # exit 0
diff <(plumb skill onboard) docs/onboarding.md  # in the plumb repository: no output
```

## US4: MCP

Send `initialize` and `tools/call` `{"name":"skill","arguments":{"name":"onboard"}}` to
`plumb mcp` in `$T/empty` (no plumb.toml): instructions name the `skill` tool; the tool text
equals `plumb skill onboard`.
