# Quickstart: validating spec 005

Run from the repository root after implementation. Contracts: [cli.md](contracts/cli.md),
[hosts/](contracts/hosts/), [parity.md](contracts/parity.md).

## Prerequisites

- `cargo build --release` → `target/release/plumb` on `PATH` as `plumb`.
- `git` (for the pre-commit tests). No agent host is needed for steps 1–6.

## 1. Claude Code has not changed

```sh
cargo test --test hooks --test hooks_cwd --test hook_cap --test cli_plugin --test claude_guard
plumb --root tests/fixtures/invoicing plugin --check --project-dir examples/claude-code/project   # exit 0, as before
```

Expected: every existing golden passes unchanged; `plumb plugin` without `--host` writes exactly
today's files (`git diff --exit-code examples/claude-code` after regenerating).

## 2. Adapters speak each host's format

```sh
cargo test --test host_gemini --test host_codex --test host_copilot --test host_cursor
```

Expected: for each host, the seven FR-034 situations (post-edit content, block, allow,
waiting-on-user, caveat, version mismatch, input errors) plus the host-specific cases pass; outputs
equal the hand-written files in `crates/plumb/tests/hosts/<host>/expected/`.

By hand (scratch copy of the invoicing fixture with a lock, then an edit to
`rules/payment-terms.md`):

```sh
plumb --root kb hook gemini post-edit < crates/plumb/tests/hosts/gemini/payloads/after_tool_replace.json
plumb --root kb hook codex stop < crates/plumb/tests/hosts/codex/payloads/stop_first.json
```

Expected: one JSON object each; the Gemini context equals `plumb hook claude post-edit`'s
`additionalContext` text; the Codex stop blocks with the reason followed by the digest.

## 3. Nothing is lost on gap hosts

```sh
cargo test --test host_codex stop_deliver --test host_copilot stop_deliver --test host_cursor stop_deliver
```

Expected: with nothing open but files changed since the lock, the first stop (`stop_hook_active:
false` / `loop_count: 0`) continues once with the digest and the user messages to relay; the
continued stop writes the lock.

## 4. Generation per host and for all

```sh
cargo test --test cli_plugin_hosts
cd "$(mktemp -d)" && git init -q && cp -R <repo>/tests/fixtures/invoicing kb
plumb --root kb plugin --host all
plumb --root kb plugin --host all --check      # exit 0
echo '# my notes' >> AGENTS.md; plumb --root kb plugin --host all --check   # exit 0: outside the block
```

Expected: the files of every host contract; root `.mcp.json` only from Claude Code; one
`AGENTS.md` block listing the Codex, Copilot and Cursor gap lines; `GEMINI.md` block; the result
lists each path with its hosts and each host's gaps.

## 5. Pre-commit fallback

```sh
cargo test --test git_hook
plumb --root kb plugin --git-hook
# make a dependent stale, then:
git add -A && git commit -m test   # refused, prints the completion items and options
```

Expected: refused while blocked; allowed with escalations only; refused when complete but
`plumb.lock` is out of date (message names `plumb lock` and the files to stage); a worktree is
refused with `git-hook-location`.

## 6. Parity table and docs agree

```sh
cargo test --test parity_doc
```

Expected: the generated section of docs/hosts.md equals the host table; every named contract test
exists; every e2e script exists and is listed as "not yet run" in tests/e2e/hosts/STATUS.md.

## 7. Later, in real hosts (not run in this spec)

`tests/e2e/hosts/<host>/run.sh` per host (README in each directory): needs the host installed and
logged in. A run records host version, date and result in STATUS.md; only then may a parity entry
become "verified e2e".

## 8. Vendor-neutral Claude eval (lead, branch `002-agent-eval`)

```sh
EVAL_SETUP=neutral evals/agent/run.sh target/release/plumb S1 0 evals/agent/runs/<label>-neutral
```

Expected: results for S1, S4, S5, S7 × 2 in `evals/agent/results/neutral.md` next to the
`plugin` setup; reported, not a gate.
