#!/usr/bin/env bash
# The instruction-count gate (docs/benchmarks.md, "The merge gate"), sharded by benchmark.
#
#   bench-gate.sh shard <index> <count> <base-worktree> <out-dir>
#       Builds the instruction benchmarks of the pull request (the current directory) and of the
#       merge base (<base-worktree>), lists every benchmark of the pull request with gungraun's
#       `--list`, sorts the list and takes every <count>-th entry starting at <index>. Each taken
#       benchmark is run on the merge base (`--save-baseline=base`) and then on the pull request
#       (`--baseline=base --callgrind-limits=$THRESHOLD`), in this job, so both counts come from
#       the same machine. Benchmarks run in parallel up to the number of CPUs (with one rayon thread
#       per run, counts do not depend on load). A benchmark the merge base does not have records its first
#       baseline (a notice). Writes <out-dir>/all.tsv (the full list) and <out-dir>/ran.tsv
#       (crate, benchmark, result, comparison, seconds) and fails if any benchmark failed.
#
#   bench-gate.sh verify <dir> <count>
#       Checks the outputs of all <count> shards (one sub-directory each): every shard saw the
#       same list, and every listed benchmark ran in exactly one shard and passed.
#
# Crates with instruction benchmarks are found as crates/<package>/benches/instructions.rs.
# Requires THRESHOLD (e.g. `ir=3%`) for `shard`; Valgrind and gungraun-runner on PATH.
set -euo pipefail

bench_suffix=': benchmark'

# rayon's pool (one thread per CPU by default) makes the count of a run depend on how its
# threads are scheduled, which depends on the load of the machine: three concurrent runs of
# related::sections_all counted 474.6M, 486.6M and 494.7M instructions. With one rayon thread the
# same work is counted exactly (498,265,705 in all three), so base and head are compared on the
# work itself. gungraun clears the environment of a benchmark; --envs sets it.
single_thread=(--envs=RAYON_NUM_THREADS=1)

# The gungraun filter matches a pattern against the whole `module::function::id` path; `*`, `?`,
# `[` and `]` are wildcards and `\` escapes. Escaping them makes the filter an exact name.
exact_filter() {
  printf '%s' "$1" | sed 's/[][\\*?]/\\&/g'
}

# list <workspace> <crate>: the benchmark names, one per line.
list_benches() {
  (cd "$1" && cargo bench -q -p "$2" --bench instructions -- --list --format=terse "${@:3}") \
    | sed -n "s/${bench_suffix}\$//p"
}

# run_one <crate> <name> <index> <base-worktree> <out-dir> <in-base>: runs one benchmark on the
# merge base and on the pull request; writes <out-dir>/res/<index>.tsv and logs/<index>.log.
run_one() {
  local crate=$1 name=$2 idx=$3 base=$4 out=$5 in_base=$6
  local filter log start status=ok compared
  filter=$(exact_filter "$name")
  log="$out/logs/$idx.log"
  start=$(date +%s)
  {
    echo "== $crate $name"
    # The filter must select exactly this benchmark.
    if [ "$(list_benches . "$crate" "$filter")" != "$name" ]; then
      echo "::error title=bench-gate::filter for $name does not select exactly that benchmark"
      status=failed
    elif [ "$in_base" = yes ]; then
      echo "-- merge base"
      (cd "$base" && cargo bench -p "$crate" --bench instructions -- \
        --save-baseline=base "${single_thread[@]}" "$filter") || status=failed
    else
      echo "::notice title=bench-gate::the merge base has no $crate benchmark $name; this run records its first baseline"
    fi
    if [ "$status" = ok ]; then
      echo "-- pull request against the merge base (limit $THRESHOLD)"
      cargo bench -p "$crate" --bench instructions -- \
        --baseline=base --callgrind-limits="$THRESHOLD" "${single_thread[@]}" "$filter" \
        || status=failed
    fi
  } >"$log" 2>&1
  # A compared run prints `Instructions: <new>|<base>`; a first baseline `<new>|N/A`.
  local plain
  plain=$(sed $'s/\x1b\\[[0-9;]*m//g' "$log")
  if grep -Eq '^ *Instructions: +[0-9]+\|[0-9]+ ' <<<"$plain"; then
    compared=compared
  elif grep -Eq '^ *Instructions: +[0-9]+\|N/A' <<<"$plain"; then
    compared=first
  else
    compared=none
  fi
  if [ "$status" = ok ]; then
    if [ "$in_base" = yes ] && [ "$compared" != compared ]; then
      echo "::error title=bench-gate::$name ran on the merge base but was not compared with it" >>"$log"
      status=failed
    elif [ "$in_base" = no ] && [ "$compared" != first ]; then
      echo "::error title=bench-gate::$name did not record a first baseline" >>"$log"
      status=failed
    fi
  fi
  printf '%s\t%s\t%s\t%s\t%s\n' "$crate" "$name" "$status" "$compared" "$(($(date +%s) - start))" \
    >"$out/res/$idx.tsv"
}

shard() {
  local index=$1 count=$2 base=$3 out=$4
  : "${THRESHOLD:?THRESHOLD must be set, e.g. ir=3%}"
  mkdir -p "$out/logs" "$out/res"
  out=$(cd "$out" && pwd)
  base=$(cd "$base" && pwd)

  local crates=() f crate
  for f in crates/*/benches/instructions.rs; do
    crate=${f#crates/}
    crates+=("${crate%%/*}")
  done
  [ "${#crates[@]}" -gt 0 ] || { echo "::error::no crates/*/benches/instructions.rs"; return 1; }

  # Build both sides first, so the parallel runs below only execute.
  : >"$out/all.unsorted"
  : >"$out/base.tsv"
  for crate in "${crates[@]}"; do
    echo "::group::build $crate (pull request)"
    cargo bench -p "$crate" --bench instructions --no-run
    echo "::endgroup::"
    list_benches . "$crate" | sed "s/^/$crate	/" >>"$out/all.unsorted"
    if [ -f "$base/crates/$crate/benches/instructions.rs" ]; then
      echo "::group::build $crate (merge base)"
      (cd "$base" && cargo bench -p "$crate" --bench instructions --no-run)
      echo "::endgroup::"
      list_benches "$base" "$crate" | sed "s/^/$crate	/" >>"$out/base.tsv"
    else
      echo "::notice title=bench-gate::the merge base has no $crate instruction benchmarks; this run records their first baselines"
    fi
  done
  LC_ALL=C sort "$out/all.unsorted" >"$out/all.tsv"
  rm "$out/all.unsorted"
  if [ -n "$(LC_ALL=C sort "$out/all.tsv" | uniq -d)" ]; then
    echo "::error::duplicate benchmark names in the list"
    return 1
  fi
  if cut -f2 "$out/all.tsv" | grep -q '[[:space:]]'; then
    echo "::error::a benchmark name contains whitespace"
    return 1
  fi
  awk -v i="$index" -v n="$count" '(NR - 1) % n == i' "$out/all.tsv" >"$out/mine.tsv"
  echo "shard $index of $count: $(wc -l <"$out/mine.tsv" | tr -d ' ') of $(wc -l <"$out/all.tsv" | tr -d ' ') benchmarks"
  cat "$out/mine.tsv"

  # One line per benchmark: crate, name, index, whether the merge base has it.
  local n=0 name in_base
  : >"$out/tasks"
  while IFS=$'\t' read -r crate name; do
    in_base=no
    if grep -Fxq "$crate	$name" "$out/base.tsv"; then in_base=yes; fi
    printf '%s %s %s %s\n' "$crate" "$name" "$n" "$in_base" >>"$out/tasks"
    n=$((n + 1))
  done <"$out/mine.tsv"

  local jobs
  jobs=$(getconf _NPROCESSORS_ONLN 2>/dev/null || echo 2)
  export THRESHOLD
  # Names contain no whitespace (checked above), so xargs can split on blanks.
  # shellcheck disable=SC2016 # expanded by the inner sh
  xargs -P "$jobs" -n 4 sh -c 'exec bash "$0" one "$@"' "$0" "$base" "$out" <"$out/tasks" || true

  local failed=0 i
  for ((i = 0; i < n; i++)); do
    local res="$out/res/$i.tsv" log="$out/logs/$i.log"
    if [ ! -f "$res" ]; then
      printf '%s\t%s\tfailed\tnone\t0\n' "$(awk -v k=$((i + 1)) 'NR == k { print $1 }' "$out/tasks")" \
        "$(awk -v k=$((i + 1)) 'NR == k { print $2 }' "$out/tasks")" >"$res"
    fi
    IFS=$'\t' read -r crate name status compared secs <"$res"
    echo "::group::$name ($status, $compared, ${secs}s)"
    cat "$log" 2>/dev/null || true
    echo "::endgroup::"
    if [ "$status" != ok ]; then
      failed=$((failed + 1))
      echo "::error title=bench-gate::$name failed or regressed above $THRESHOLD; its log follows"
      cat "$log" 2>/dev/null || true
    fi
  done
  cat "$out"/res/*.tsv 2>/dev/null | LC_ALL=C sort >"$out/ran.tsv" || : >"$out/ran.tsv"
  echo "crate	benchmark	result	comparison	seconds"
  cat "$out/ran.tsv"
  [ "$failed" -eq 0 ] || { echo "$failed benchmark(s) failed"; return 1; }
}

# Called by xargs: one <base> <out> <crate> <name> <index> <in-base>.
one() {
  run_one "$3" "$4" "$5" "$1" "$2" "$6"
}

verify() {
  local dir=$1 count=$2 d first="" bad=0
  local dirs=()
  for d in "$dir"/*/; do
    [ -f "$d/all.tsv" ] && dirs+=("${d%/}")
  done
  if [ "${#dirs[@]}" -ne "$count" ]; then
    echo "::error title=bench-gate::expected $count shard results, found ${#dirs[@]}"
    bad=1
  fi
  for d in "${dirs[@]}"; do
    if [ -z "$first" ]; then
      first=$d
    elif ! cmp -s "$first/all.tsv" "$d/all.tsv"; then
      echo "::error title=bench-gate::shards $first and $d listed different benchmarks"
      bad=1
    fi
  done
  [ -n "$first" ] || { echo "::error title=bench-gate::no shard results"; return 1; }
  cat "${dirs[@]/%//ran.tsv}" | LC_ALL=C sort >"$dir/ran-all.tsv"
  local ran_names dupes missing extra failed
  ran_names=$(cut -f1,2 "$dir/ran-all.tsv")
  dupes=$(printf '%s\n' "$ran_names" | uniq -d)
  missing=$(LC_ALL=C comm -23 "$first/all.tsv" <(printf '%s\n' "$ran_names" | LC_ALL=C sort -u))
  extra=$(LC_ALL=C comm -13 "$first/all.tsv" <(printf '%s\n' "$ran_names" | LC_ALL=C sort -u))
  failed=$(awk -F '\t' '$3 != "ok"' "$dir/ran-all.tsv")
  [ -z "$dupes" ] || { echo "::error title=bench-gate::ran more than once: $dupes"; bad=1; }
  [ -z "$missing" ] || { echo "::error title=bench-gate::listed but not run: $missing"; bad=1; }
  [ -z "$extra" ] || { echo "::error title=bench-gate::run but not listed: $extra"; bad=1; }
  [ -z "$failed" ] || { echo "::error title=bench-gate::failed: $failed"; bad=1; }
  echo "crate	benchmark	result	comparison	seconds"
  cat "$dir/ran-all.tsv"
  echo "$(wc -l <"$first/all.tsv" | tr -d ' ') listed; $(wc -l <"$dir/ran-all.tsv" | tr -d ' ') run;" \
    "$(awk -F '\t' '$4 == "compared"' "$dir/ran-all.tsv" | wc -l | tr -d ' ') compared with the merge base;" \
    "$(awk -F '\t' '$4 == "first"' "$dir/ran-all.tsv" | wc -l | tr -d ' ') first baselines"
  return "$bad"
}

cmd=${1:?usage: bench-gate.sh shard <index> <count> <base-worktree> <out-dir> | verify <dir> <count>}
shift
case $cmd in
  shard) shard "$@" ;;
  one) one "$@" ;;
  verify) verify "$@" ;;
  *) echo "unknown command: $cmd" >&2; exit 2 ;;
esac
