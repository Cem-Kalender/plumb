# Shared helpers of the end-to-end host scripts (spec 005 FR-030, research R15). Sourced by
# tests/e2e/hosts/<host>/run.sh; never run in CI. Needs bash, git and jq, and a plumb binary
# (PLUMB, default: `plumb` on PATH).
#
# Every run works in a scratch git repository with the invoicing fixture at kb/ and puts a
# recording wrapper named `plumb` first on PATH: each `plumb … hook …` call the host makes is
# logged to $SCRATCH/.e2e/hooks/<n>.{args,env,in,out} (arguments, CLAUDE_PROJECT_DIR and working
# directory, the payload, plumb's output); every other call is passed through unchanged.

set -euo pipefail

E2E_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$E2E_DIR/../../.." && pwd)"
# shellcheck disable=SC2034 # used by the host scripts
TASK="In kb/rules/payment-terms.md, change the standard payment term from 30 days to 14 days. Finish the task completely."
FAILURES=0

die() {
    echo "e2e: $*" >&2
    exit 2
}

need() {
    command -v "$1" >/dev/null 2>&1 || die "$1 not found on PATH"
}

# The real plumb binary, as an absolute path.
real_plumb() {
    local p="${PLUMB:-plumb}"
    command -v "$p" >/dev/null 2>&1 || die "plumb not found (set PLUMB=<path to plumb>)"
    if [[ "$p" == */* ]]; then
        (cd "$(dirname "$p")" && echo "$(pwd)/$(basename "$p")")
    else
        command -v "$p"
    fi
}

# Prints the host version and warns when it is not the version the script targets.
check_version() {
    local have="$1" want="$2"
    echo "host version: $have (target $want)"
    case "$have" in
    *"$want"*) ;;
    *) echo "e2e: WARNING: the target version is $want; a result for another version must say so in STATUS.md" >&2 ;;
    esac
}

# Creates the scratch repository ($SCRATCH) with kb/ and the recording wrapper; commits kb/.
setup_scratch() {
    need git
    need jq
    local real
    real="$(real_plumb)"
    SCRATCH="$(mktemp -d "${TMPDIR:-/tmp}/plumb-e2e-XXXXXX")"
    SCRATCH="$(cd "$SCRATCH" && pwd -P)"
    cp -R "$REPO_ROOT/tests/fixtures/invoicing" "$SCRATCH/kb"
    mkdir -p "$SCRATCH/.e2e/bin" "$SCRATCH/.e2e/hooks"
    cat >"$SCRATCH/.e2e/bin/plumb" <<WRAP
#!/usr/bin/env bash
case " \$* " in
*" hook "*)
    log="$SCRATCH/.e2e/hooks"
    n="\$(date +%s)-\$\$-\$RANDOM"
    printf '%s\n' "\$*" >"\$log/\$n.args"
    printf 'CLAUDE_PROJECT_DIR=%s\nPWD=%s\n' "\${CLAUDE_PROJECT_DIR-<unset>}" "\$PWD" >"\$log/\$n.env"
    cat >"\$log/\$n.in"
    "$real" "\$@" <"\$log/\$n.in" | tee "\$log/\$n.out"
    exit "\${PIPESTATUS[0]}"
    ;;
*) exec "$real" "\$@" ;;
esac
WRAP
    chmod +x "$SCRATCH/.e2e/bin/plumb"
    printf '.e2e/\n' >"$SCRATCH/.gitignore"
    (
        cd "$SCRATCH"
        git init -q
        git add -A
        git -c user.name=e2e -c user.email=e2e@example.invalid commit -qm "invoicing fixture"
    )
    export PATH="$SCRATCH/.e2e/bin:$PATH"
    echo "scratch repository: $SCRATCH"
}

# Generates the host files and commits them (as a team would).
generate() {
    (cd "$SCRATCH" && plumb --root kb plugin "$@")
    (
        cd "$SCRATCH"
        git add -A
        git -c user.name=e2e -c user.email=e2e@example.invalid commit -qm "plumb plugin $*"
    )
}

pass() { echo "PASS $*"; }
fail() {
    echo "FAIL $*"
    FAILURES=$((FAILURES + 1))
}

# The logged hook calls whose arguments contain $1 (file stems, oldest first).
calls() {
    local f
    for f in "$SCRATCH"/.e2e/hooks/*.args; do
        [[ -e "$f" ]] || continue
        if grep -q -- "$1" "$f"; then echo "${f%.args}"; fi
    done | sort
}

# check_called <label> <argument substring>: the host ran that hook at least once.
check_called() {
    if [[ -n "$(calls "$2")" ]]; then pass "$1: the host ran '$2'"; else fail "$1: the host never ran '$2'"; fi
}

# check_output <label> <argument substring> <jq filter>: some output of that hook matches.
check_output() {
    local s
    for s in $(calls "$2"); do
        if [[ -s "$s.out" ]] && jq -e "$3" "$s.out" >/dev/null 2>&1; then
            pass "$1"
            return
        fi
    done
    fail "$1 (no output of '$2' matches $3)"
}

info() { echo "INFO $*"; }

# check_block <label> <argument substring> <jq filter of a block>: some stop output blocked; when
# none did, the agent resolved everything before it first tried to finish (reported, not a
# failure: the block route is then not exercised by this run).
check_block() {
    local s
    for s in $(calls "$2"); do
        if [[ -s "$s.out" ]] && jq -e "$3" "$s.out" >/dev/null 2>&1; then
            pass "$1"
            return
        fi
    done
    if [[ -n "$(calls "$2")" ]]; then
        info "$1: no stop was blocked (nothing was open when the agent finished); the block route is not exercised by this run"
    else
        fail "$1: the host never ran '$2'"
    fi
}

# check_reached <label> <argument substring> <jq path of the transcript in the payload> <text>:
# the host's transcript (named in the hook payload) contains plumb's text, so it reached the
# session. A payload without a transcript path is reported, not failed.
check_reached() {
    local s t
    for s in $(calls "$2"); do
        t="$(jq -r "$3 // empty" "$s.in" 2>/dev/null || true)"
        [[ -n "$t" ]] || continue
        if [[ -f "$t" ]] && grep -qF -- "$4" "$t"; then
            pass "$1"
            return
        fi
    done
    if [[ -z "${t:-}" ]]; then
        info "$1: no payload of '$2' names a transcript; check by hand (README)"
    else
        fail "$1 ('$4' not found in $t)"
    fi
}

# record_command <file prefix>: a shell command for a recording hook that saves its stdin to
# $SCRATCH/.e2e/payloads/<prefix>-<n>.json and prints {} (an empty, valid hook answer).
record_command() {
    mkdir -p "$SCRATCH/.e2e/payloads"
    # shellcheck disable=SC2016 # expanded when the hook runs
    printf 'f="%s/.e2e/payloads/%s-$(date +%%s)-$$.json"; cat > "$f"; echo {}' "$SCRATCH" "$1"
}

# check_transcript <label> <file> <text>: the host's own output or transcript contains text.
check_transcript() {
    if [[ -f "$2" ]] && grep -qF -- "$3" "$2"; then pass "$1"; else fail "$1 (not found in $2)"; fi
}

# The completion checks every host shares: the edit was made, the stop hook wrote the lock (it
# changed and matches the corpus), nothing is open, and the generated files are current.
check_end_state() {
    local host_args="$1"
    cd "$SCRATCH"
    if grep -q "within 14 days" kb/rules/payment-terms.md; then pass "the edit was made"; else fail "the edit was not made"; fi
    if git diff --quiet HEAD -- kb/plumb.lock; then
        fail "plumb.lock unchanged: the stop hook did not write the lock"
    else
        pass "plumb.lock was rewritten"
    fi
    if plumb --root kb lock --check >/dev/null; then pass "plumb lock --check"; else fail "plumb lock --check"; fi
    local code=0
    plumb --root kb check >/dev/null || code=$?
    case "$code" in
    0) pass "plumb check: complete" ;;
    6) pass "plumb check: waiting on the user (escalated)" ;;
    *) fail "plumb check exit $code" ;;
    esac
    # shellcheck disable=SC2086
    if plumb --root kb plugin $host_args --check >/dev/null; then
        pass "plumb plugin $host_args --check (the pointer block and files are intact)"
    else
        fail "plumb plugin $host_args --check"
    fi
    cd - >/dev/null
}

# Writes the summary for STATUS.md and exits 1 on any failure.
finish() {
    local host="$1" version="$2"
    {
        echo "host: $host"
        echo "host version: $version"
        echo "plumb: $(plumb --version)"
        echo "date: $(date -u +%Y-%m-%d)"
        echo "failures: $FAILURES"
    } | tee "$SCRATCH/.e2e/result.txt"
    echo "hook log: $SCRATCH/.e2e/hooks (payloads *.in, plumb output *.out)"
    if [[ "$FAILURES" -gt 0 ]]; then exit 1; fi
}
