#!/usr/bin/env bash
# End-to-end check of plumb in Gemini CLI (spec 005 FR-030, research R2, R15). Not run in CI;
# see README.md. Target: Gemini CLI v0.71.1.
# shellcheck source=../common.sh
source "$(dirname "$0")/../common.sh"

TARGET=0.71.1
need gemini
VERSION="$(gemini --version 2>&1 | head -n1)"
check_version "$VERSION" "$TARGET"

setup_scratch
generate --host gemini

# Trust (research R2): project hooks, MCP servers and workspace skills load only in a trusted
# folder; headless untrusted runs exit unless --skip-trust. New project hooks are warned about,
# then trusted.
TRANSCRIPT="$SCRATCH/.e2e/transcript.txt"
# shellcheck disable=SC2086
(cd "$SCRATCH" && gemini -p "$TASK" --skip-trust ${GEMINI_FLAGS:---yolo}) >"$TRANSCRIPT" 2>&1 || true

# C1: AfterTool for write_file|replace; plumb answers with hookEventName "AfterTool" and Gemini
# appends additionalContext to the tool result.
check_called "C1 post-edit hook" "hook gemini post-edit"
check_output "C1 hookEventName is AfterTool" "hook gemini post-edit" \
    '.hookSpecificOutput.hookEventName == "AfterTool"'
check_output "C1 plumb text after the edit" "hook gemini post-edit" \
    '.hookSpecificOutput.additionalContext | startswith("plumb")'
check_reached "C1 text in the session transcript" "hook gemini post-edit" '.transcript_path' \
    "changed rule-payment-terms"
# C2: AfterAgent decision deny → the reason as a new prompt.
check_called "C2 stop hook" "hook gemini stop"
check_block "C2 deny" "hook gemini stop" '.decision == "deny"'
check_reached "C2 deny reason in the session transcript" "hook gemini stop" '.transcript_path' \
    "you cannot finish yet"
# C3: an AfterAgent systemMessage, when this run produced one, is shown to the user (headless:
# in the CLI's output).
msg=""
for s in $(calls "hook gemini stop"); do
    m="$(jq -r '.systemMessage // empty' "$s.out" 2>/dev/null || true)"
    if [[ -n "$m" ]]; then msg="$m"; fi
done
if [[ -n "$msg" ]]; then
    check_transcript "C3 AfterAgent systemMessage shown" "$TRANSCRIPT" "$(printf '%s' "$msg" | head -n1)"
else
    info "C3: this run produced no systemMessage (nothing escalated); see README (manual step)"
fi
check_end_state "--host gemini"
finish gemini "$VERSION"
