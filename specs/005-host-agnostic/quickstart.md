# Quickstart: validating spec 005

Run from the repository root after implementation. Contracts: [cli.md](contracts/cli.md),
[hosts/](contracts/hosts/), [parity.md](contracts/parity.md).

## Prerequisites

- `cargo build --release` → `target/release/plumb` on `PATH` as `plumb`.
- No agent host is needed for steps 1–4.

## 1. Claude Code has not changed

```sh
cargo test --test hooks --test hooks_cwd --test hook_cap --test cli_plugin --test claude_guard
```

Expected: every existing golden passes unchanged; `plumb plugin` without `--host` writes exactly
today's files (`git diff --exit-code examples/claude-code` after regenerating).

## 2. Adapters speak each host's format

```sh
cargo test --test host_gemini --test host_codex --test host_copilot --test host_cursor --test claude_guard
```

Expected: every applicable situation (post-edit content, block, allow, waiting-on-user, caveat,
version mismatch, input errors) passes for each adapter command; outputs equal the hand-written
files in `crates/plumb/tests/hosts/<host>/expected/`; the guard tests pass in both directions.

By hand (scratch copy of the invoicing fixture with a lock, then an edit to
`rules/payment-terms.md`):

```sh
plumb --root kb hook gemini post-edit < crates/plumb/tests/hosts/gemini/payloads/after_tool_replace.json
plumb --root kb hook cursor stop < crates/plumb/tests/hosts/cursor/payloads/stop_completed.json
```

Expected: one JSON object each; the Gemini context equals `plumb hook claude post-edit`'s
`additionalContext`; the Cursor stop is `{"followup_message":…}` with the Claude Code block reason.

## 3. Generation per host and for all

```sh
cargo test --test cli_plugin_hosts
cd "$(mktemp -d)" && git init -q && cp -R <repo>/tests/fixtures/invoicing kb
plumb --root kb plugin --host all
plumb --root kb plugin --host all --check      # exit 0
echo '# my notes' >> AGENTS.md; plumb --root kb plugin --host all --check   # exit 0: outside the block
```

Expected: the files of every host contract; root `.mcp.json` only from Claude Code; one `AGENTS.md`
block with the Codex, Copilot and Cursor lines; a `GEMINI.md` block; the result in 002's format.

## 4. Parity table and docs agree

```sh
cargo test --test parity_doc
```

Expected: the generated section of docs/hosts.md equals the host modules' entries; every named
contract test exists; every e2e script exists and is "not yet run" in tests/e2e/hosts/STATUS.md;
docs/ci.md has the "stands in for" column.

## 5. Later, in real hosts (not run in this spec)

`tests/e2e/hosts/<host>/run.sh` (README in each directory) needs the host installed and logged in.
A run records host version, date and result in STATUS.md; only then may a parity entry become
"verified e2e".

## 6. Vendor-neutral Claude eval (lead, branch `002-agent-eval`)

```sh
EVAL_SETUP=neutral evals/agent/run.sh target/release/plumb S1 0 evals/agent/runs/<label>-neutral
```

Expected: results for S1, S4, S5, S7 × 2 per setup in `evals/agent/results/neutral.md`; reported,
not a gate.

## Validation (2026-11-28, T068)

Steps 1–4 run on a release build (`cargo build --release`, `plumb 0.1.0` on `PATH`) after Codex
(US2) and US5/US6 were merged:

1. The Claude Code tests pass (`hooks` 18, `hooks_cwd` 11, `hook_cap` 1, `cli_plugin` 37,
   `claude_guard` 8); `examples/claude-code/` unchanged (`git diff --exit-code`).
2. `host_gemini`, `host_codex`, `host_copilot`, `host_cursor`, `claude_guard` pass. By hand, the
   payload files need their `{CWD}` and `{ROOT}` placeholders replaced by the scratch directory
   first (`sed "s|{CWD}|$PWD|g; s|{ROOT}|$PWD|g"`); then the Gemini post-edit context equals
   `plumb hook claude post-edit`'s `additionalContext` byte for byte, and the Cursor stop prints
   `{"followup_message":"plumb: you cannot finish yet.…"}`.
3. `cli_plugin_hosts` passes; in a scratch copy `plumb --root kb plugin --host all` writes 14
   paths, `--check` exits 0, and still 0 after `# my notes` is appended to `AGENTS.md`; one
   `AGENTS.md` block with the Codex, Copilot and Cursor lines; a `GEMINI.md` block; no root
   `.mcp.json`.
4. `parity_doc` passes (10 tests).

Step 5 (e2e) not run: no host installed. Step 6 is the lead's.
