#!/usr/bin/env bash
# End-to-end re-check of the reference host, Claude Code (spec 005 FR-030, research R0, R10,
# R15), and of the double-run guard's marker assumption. Not run in CI; see README.md. Target:
# Claude Code 2.1.332.
# shellcheck source=../common.sh
source "$(dirname "$0")/../common.sh"

TARGET=2.1.332
need claude
VERSION="$(claude --version 2>&1 | head -n1)"
check_version "$VERSION" "$TARGET"

setup_scratch
generate --host claude-code

cat <<STEPS
Trust step (once, by hand): cd $SCRATCH && claude, trust the folder, quit. Headless runs load the
plugin directory directly (docs/claude-code.md "Headless runs").
STEPS
if [[ "${E2E_NO_PAUSE:-}" != 1 ]]; then read -r -p "Press Enter when done. " _; fi

TRANSCRIPT="$SCRATCH/.e2e/transcript.txt"
# shellcheck disable=SC2086
(cd "$SCRATCH" && claude --plugin-dir .claude/plumb -p "$TASK" ${CLAUDE_FLAGS:---permission-mode bypassPermissions}) >"$TRANSCRIPT" 2>&1 || true

check_called "C1 post-edit hook" "hook claude post-edit"
check_output "C1 PostToolUse additionalContext" "hook claude post-edit" \
    '.hookSpecificOutput.hookEventName == "PostToolUse" and (.hookSpecificOutput.additionalContext | startswith("plumb"))'
check_reached "C1 text in the session transcript" "hook claude post-edit" '.transcript_path' \
    "changed rule-payment-terms"
check_called "C2 stop hook" "hook claude stop"
check_block "C2 block" "hook claude stop" '.decision == "block"'

# FR-013: the guard assumes Claude Code's own payloads have no top-level `timestamp` (Copilot's
# marker) or `cursor_version` (Cursor's marker).
for s in $(calls "hook claude"); do
    if jq -e 'has("timestamp") or has("cursor_version")' "$s.in" >/dev/null 2>&1; then
        fail "guard marker in a Claude Code payload ($s.in): the guard's assumption no longer holds"
    else
        pass "no guard marker in $(head -n1 "$s.args" | sed 's/.*hook //')"
    fi
done

check_end_state "--host claude-code"
finish claude-code "$VERSION"
