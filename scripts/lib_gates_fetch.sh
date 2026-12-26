#!/usr/bin/env bash
# [GATES-FETCH] The cargo home of a machine is shared by every run on it (the registry index, the downloaded crates). Two runs that update it at the same time, or a run killed
# in the middle of an update, leave "failed to load object database" or a missing crate behind: a false red in a gate that has nothing to do with the head. So the update
# is done ONCE per run, under a lock that all runs of the machine share (flock on a file of the cargo home), and the steps that only read the dependencies (clippy, clippy-windows)
# then run offline (`step` in gates.sh). The tests are NOT offline: their fixtures run cargo and fetch crates of their own (the environment would reach their child processes).
# CI is not touched (a clean home per job). Test switch: GATES_ONLY_GUARD (the self tests have no cargo).
#   gates_fetch_once <repo root>   rc 0 = fetched and GATES_FETCHED=1 set (or nothing to do), rc 1 = the lock was not got in time or the fetch failed (the run stops: no number from a half cache)

gates_fetch_once() { # <repo root>
  local root="$1" lock wait_s rc=0
  if [ -n "${CI:-}" ] || [ -n "${GATES_ONLY_GUARD:-}" ]; then return 0; fi
  lock="${GATES_FETCH_LOCK:-${CARGO_HOME:-$HOME/.cargo}/gates-fetch.lock}"
  wait_s="${GATES_FETCH_WAIT:-1200}"
  mkdir -p "$(dirname "$lock")" || return 1
  (
    flock -w "$wait_s" 9 || { echo "gates FAILED: the lock $lock of the cargo update was not free within ${wait_s}s" >&2; exit 3; }
    cd "$root" && cargo fetch --locked
  ) 9>"$lock" || rc=$?
  if [ "$rc" != 0 ]; then
    echo "gates FAILED: cargo fetch under the lock $lock failed (rc=$rc): the cargo home is not usable, not a verdict on the head" >&2
    return 1
  fi
  export GATES_FETCHED=1
  return 0
}
