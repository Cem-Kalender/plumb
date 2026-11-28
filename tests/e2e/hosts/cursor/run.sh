#!/usr/bin/env bash
# End-to-end check of plumb in Cursor's CLI (spec 005 FR-030, research R4, R10, R15). Not run in
# CI; see README.md (also for the manual IDE checklist). Target: cursor-agent v2026.11.19.
# shellcheck source=../common.sh
source "$(dirname "$0")/../common.sh"

TARGET=2026.11.19
need cursor-agent
VERSION="$(cursor-agent --version 2>&1 | head -n1)"
check_version "$VERSION" "$TARGET"

setup_scratch
# Claude Code's project layout too: Cursor also runs .claude/settings.json (the double-run guard,
# FR-013).
generate --host claude-code,cursor --layout project

# Record the edit hooks' payloads (R8): `postToolUse` (which tool names and arguments Cursor's
# edit tool has there) and `afterFileEdit`, added next to plumb's entry in .cursor/hooks.json
# (user entries are kept by plumb plugin).
tmp="$SCRATCH/.e2e/hooks.json"
jq --arg post "$(record_command post_tool_use)" --arg edit "$(record_command after_file_edit)" \
    '.hooks.postToolUse = [{command: $post, timeout: 10}] | .hooks.afterFileEdit = [{command: $edit, timeout: 10}]' \
    "$SCRATCH/.cursor/hooks.json" >"$tmp"
mv "$tmp" "$SCRATCH/.cursor/hooks.json"

cat <<STEPS
Approval steps (once, by hand): cd $SCRATCH && cursor-agent, approve the project MCP server
(plumb) when asked, quit.
STEPS
if [[ "${E2E_NO_PAUSE:-}" != 1 ]]; then read -r -p "Press Enter when done. " _; fi

TRANSCRIPT="$SCRATCH/.e2e/transcript.txt"
# shellcheck disable=SC2086
(cd "$SCRATCH" && cursor-agent -p "$TASK" ${CURSOR_FLAGS:---force}) >"$TRANSCRIPT" 2>&1 || true

# C2: stop followup_message (the cursor-agent CLI's per-event support is unverified).
check_called "C2 stop hook" "hook cursor stop"
check_block "C2 follow-up" "hook cursor stop" '.followup_message | startswith("plumb")'
check_reached "C2 follow-up in the session transcript" "hook cursor stop" '.transcript_path' \
    "you cannot finish yet"

# FR-013 guard: the guard relies on `cursor_version` in the Claude-format payloads Cursor sends
# (unverified); every Claude-format stop must carry it and print nothing.
claude_stops="$(calls "hook claude stop")"
if [[ -z "$claude_stops" ]]; then
    info "guard: Cursor did not run the Claude Code stop hook in this run"
else
    for s in $claude_stops; do
        if ! jq -e 'has("cursor_version")' "$s.in" >/dev/null; then
            fail "guard: a Claude-format stop payload without cursor_version ($s.in): both stop hooks act"
        elif [[ -s "$s.out" ]]; then
            fail "guard: the Claude Code stop hook printed output under Cursor ($s.out)"
        else
            pass "guard: Claude Code stop silent under Cursor ($(basename "$s"))"
        fi
    done
fi
# C1 (gap): whether the Claude Code post-edit text reaches the agent under Cursor.
if [[ -n "$(calls "hook claude post-edit")" ]]; then
    check_reached "C1 (Claude Code hook under Cursor) text in the transcript" "hook claude post-edit" \
        '.transcript_path' "changed rule-payment-terms"
else
    info "C1: Cursor did not run the Claude Code post-edit hook"
fi

# The edit tool's payloads, for a later decision on C1 (research R8).
for f in "$SCRATCH"/.e2e/payloads/*.json; do
    [[ -e "$f" ]] || continue
    info "payload recorded: $f"
    jq -c '{hook_event_name, tool_name, tool_input, file_path}' "$f" 2>/dev/null || true
done

check_end_state "--host claude-code,cursor --layout project"
finish cursor "$VERSION"
