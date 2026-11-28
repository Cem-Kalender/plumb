#!/usr/bin/env bash
# End-to-end check of plumb in Codex CLI (spec 005 FR-030, research R1, R15). Not run in CI;
# see README.md. Target: Codex CLI 0.172.0.
# shellcheck source=../common.sh
source "$(dirname "$0")/../common.sh"

TARGET=0.172.0
need codex
VERSION="$(codex --version 2>&1 | head -n1)"
check_version "$VERSION" "$TARGET"

setup_scratch
generate --host codex

# Trust (research R1): project .codex/ layers load only in a trusted project, and every plumb
# hook must be trusted in /hooks (again after each regeneration: trust is tied to the hash).
cat <<STEPS
Trust steps (once, by hand):
  1. cd $SCRATCH && codex
  2. Trust the project when asked.
  3. Run /hooks and trust both plumb hooks (PostToolUse and Stop).
  4. Quit Codex.
STEPS
if [[ "${E2E_NO_PAUSE:-}" != 1 ]]; then read -r -p "Press Enter when done. " _; fi

TRANSCRIPT="$SCRATCH/.e2e/transcript.txt"
# shellcheck disable=SC2086
(cd "$SCRATCH" && codex exec ${CODEX_FLAGS:---full-auto} "$TASK") >"$TRANSCRIPT" 2>&1 || true

# C1 (unverified: issues 26751, 26729): PostToolUse fires for apply_patch and plumb's text reaches
# the agent.
check_called "C1 post-edit hook" "hook codex post-edit"
check_output "C1 plumb text after the patch" "hook codex post-edit" \
    '.hookSpecificOutput.additionalContext | startswith("plumb")'
check_reached "C1 text in the session transcript" "hook codex post-edit" '.transcript_path' \
    "changed rule-payment-terms"
# C2: the stop hook blocks while dependents are open.
check_called "C2 stop hook" "hook codex stop"
check_block "C2 block" "hook codex stop" '.decision == "block"'
check_reached "C2 block reason in the session transcript" "hook codex stop" '.transcript_path' \
    "you cannot finish yet"
# C3 (unverified): systemMessage display needs an escalation; see README (manual step).
check_end_state "--host codex"
finish codex "$VERSION"
