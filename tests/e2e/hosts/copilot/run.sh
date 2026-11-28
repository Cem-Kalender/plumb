#!/usr/bin/env bash
# End-to-end check of plumb in GitHub Copilot CLI (spec 005 FR-030, research R3, R10, R15). Not
# run in CI; see README.md (also for the manual VS Code checklist). Target: Copilot CLI 1.0.117.
# shellcheck source=../common.sh
source "$(dirname "$0")/../common.sh"

TARGET=1.0.117
need copilot
VERSION="$(copilot --version 2>&1 | head -n1)"
check_version "$VERSION" "$TARGET"

setup_scratch
# Claude Code's project layout too: Copilot also runs the hooks in .claude/settings.json, which
# exercises the double-run guard (FR-013) and CLAUDE_PROJECT_DIR under Copilot.
generate --host claude-code,copilot --layout project

# Record every postToolUse payload (the edit tool's arguments are not documented; R8): a
# separate hook file, not plumb's, removed from nothing plumb checks.
jq -n --arg cmd "$(record_command post_tool_use)" \
    '{version: 1, hooks: {postToolUse: [{type: "command", bash: $cmd, timeoutSec: 10}]}}' \
    >"$SCRATCH/.github/hooks/e2e-record.json"

cat <<STEPS
Trust steps (once, by hand): cd $SCRATCH && copilot, trust the folder when asked (project hooks
and MCP servers load only in a trusted folder), quit.
STEPS
if [[ "${E2E_NO_PAUSE:-}" != 1 ]]; then read -r -p "Press Enter when done. " _; fi

# The session starts in a subdirectory: the Claude Code hooks (run by Copilot) find the project
# through CLAUDE_PROJECT_DIR, plumb's own stop hook through git (R9).
CWD="${COPILOT_CWD:-kb/rules}"
TRANSCRIPT="$SCRATCH/.e2e/transcript.txt"
# shellcheck disable=SC2086
(cd "$SCRATCH/$CWD" && copilot -p "$TASK" ${COPILOT_FLAGS:---allow-all-tools}) >"$TRANSCRIPT" 2>&1 || true

# C2: agentStop decision block → another agent turn.
check_called "C2 stop hook" "hook copilot stop"
check_block "C2 block" "hook copilot stop" '.decision == "block"'
check_reached "C2 block reason in the session transcript" "hook copilot stop" '.transcriptPath' \
    "you cannot finish yet"

# FR-013 guard: every Claude-format stop Copilot ran carries the `timestamp` marker and printed
# nothing (plumb's Copilot stop hook acted instead).
claude_stops="$(calls "hook claude stop")"
if [[ -z "$claude_stops" ]]; then
    info "guard: Copilot did not run the Claude Code stop hook in this run"
else
    for s in $claude_stops; do
        if ! jq -e 'has("timestamp")' "$s.in" >/dev/null; then
            fail "guard: a Claude-format stop payload without the timestamp marker ($s.in): both stop hooks act"
        elif [[ -s "$s.out" ]]; then
            fail "guard: the Claude Code stop hook printed output under Copilot ($s.out)"
        else
            pass "guard: Claude Code stop silent under Copilot ($(basename "$s"))"
        fi
    done
fi

# CLAUDE_PROJECT_DIR when Copilot runs the Claude Code hooks from a subdirectory session.
for s in $(calls "hook claude"); do
    if grep -qx "CLAUDE_PROJECT_DIR=$SCRATCH" "$s.env"; then
        pass "CLAUDE_PROJECT_DIR is the repository root ($(head -n1 "$s.args"))"
    else
        fail "CLAUDE_PROJECT_DIR under Copilot: $(tr '\n' ' ' <"$s.env")"
    fi
done
# C1 (gap): whether the Claude Code post-edit text reaches the agent under Copilot.
if [[ -n "$(calls "hook claude post-edit")" ]]; then
    check_reached "C1 (Claude Code hook under Copilot) text in the transcript" "hook claude post-edit" \
        '.transcript_path // .transcriptPath' "changed rule-payment-terms"
else
    info "C1: Copilot did not run the Claude Code post-edit hook"
fi

# The edit tool's payloads, for a later decision on C1 (research R8).
for f in "$SCRATCH"/.e2e/payloads/post_tool_use-*.json; do
    [[ -e "$f" ]] || continue
    if jq -e '(.toolName // .tool_name) as $t | ["edit", "create", "str_replace_editor", "apply_patch"] | index($t)' "$f" >/dev/null 2>&1; then
        info "edit payload recorded: $f"
        jq -c '{toolName: (.toolName // .tool_name), toolArgs: (.toolArgs // .tool_input)}' "$f" || true
    fi
done

check_end_state "--host claude-code,copilot --layout project"
finish copilot "$VERSION"
