#!/usr/bin/env bash
# Self test of the cargo update of a gates run (rule [GATES-FETCH], scripts/lib_gates_fetch.sh): the update runs under one lock that all runs share (two runs never overlap),
# GATES_FETCHED is set afterwards (the read-only steps then run offline), a failing update stops the run (rc 1, not offline), a lock that is never free stops it, CI and the test switch do nothing.
# A stub cargo stands in; no network. Mutant: the flock taken out must turn the overlap case red.
#   bash scripts/test_gates_fetch.sh
set -uo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
unset GITHUB_ACTIONS CI GATES_ONLY_GUARD
fails=0
ok() { echo "ok   $1"; }
bad() { echo "FAIL $1"; fails=$((fails + 1)); }
mkdir -p "$tmp/bin" "$tmp/repo"
# the stub: `cargo fetch` records start and end with a pause between them, so two runs that overlap are seen
cat > "$tmp/bin/cargo" <<'STUB'
#!/usr/bin/env bash
[ "${1:-}" = fetch ] || exit 0
echo "start $$" >> "$STUB_LOG"
sleep "${STUB_PAUSE:-0.4}"
[ -n "${STUB_FAIL:-}" ] && { echo "failed to load object database" >&2; exit 101; }
echo "end $$" >> "$STUB_LOG"
STUB
chmod +x "$tmp/bin/cargo"
export PATH="$tmp/bin:$PATH" STUB_LOG="$tmp/log" GATES_FETCH_LOCK="$tmp/lock"
# shellcheck source=scripts/lib_gates_fetch.sh
. "$here/lib_gates_fetch.sh"
# the lock lib of the mutant: the same function without flock
sed '/flock -w/d' "$here/lib_gates_fetch.sh" > "$tmp/mutant.sh"

overlap() { # <lib> -> prints 1 when two parallel runs overlapped
  : > "$STUB_LOG"
  # shellcheck disable=SC1090
  ( . "$1"; gates_fetch_once "$tmp/repo" ) & a=$!
  # shellcheck disable=SC1090
  ( . "$1"; gates_fetch_once "$tmp/repo" ) & b=$!
  wait "$a" "$b"
  awk '/^start/{n++; if(n>1&&open){o=1}} /^start/{open=1} /^end/{open=0} END{print o+0}' "$STUB_LOG"
}

# 1 two runs at the same time: the updates follow one another (start end start end)
[ "$(overlap "$here/lib_gates_fetch.sh")" = 0 ] && ok "two parallel runs never update at the same time" || bad "two parallel runs overlapped"
[ "$(grep -c '^end' "$STUB_LOG")" = 2 ] && ok "both runs finished their update" || bad "a run did not finish"
# 2 mutant: without the flock the same two runs overlap (the case can fail)
[ "$(overlap "$tmp/mutant.sh")" = 1 ] && ok "mutant: without the flock the runs overlap (the case catches it)" || bad "mutant: the overlap case did not turn red"
# 3 after a good update the run is offline
: > "$STUB_LOG"; unset GATES_FETCHED
gates_fetch_once "$tmp/repo"; rc=$?
[ "$rc" = 0 ] && [ "${GATES_FETCHED:-}" = 1 ] && [ -z "${CARGO_NET_OFFLINE:-}" ] && ok "good update: rc 0, GATES_FETCHED=1, the environment itself is not offline" || bad "good update: rc=$rc fetched=${GATES_FETCHED:-}"
# 4 a failing update stops the run and does not set offline
unset GATES_FETCHED; out="$(STUB_FAIL=1 gates_fetch_once "$tmp/repo" 2>&1)"; rc=$?
[ "$rc" = 1 ] && [ -z "${GATES_FETCHED:-}" ] && printf '%s' "$out" | grep -q 'not a verdict on the head' && ok "failing update: rc 1, not marked fetched, the message says it is not a verdict" || bad "failing update: rc=$rc"
# 5 a lock that is never free stops the run after the wait
( flock 8; sleep 3 ) 8>"$tmp/lock" & holder=$!
sleep 0.3
out="$(GATES_FETCH_WAIT=1 gates_fetch_once "$tmp/repo" 2>&1)"; rc=$?
wait "$holder"
[ "$rc" = 1 ] && printf '%s' "$out" | grep -q 'was not free within 1s' && ok "a lock held too long: rc 1 with the reason" || bad "held lock: rc=$rc out=$out"
# 6 CI and the test switch do nothing (no fetch, not offline)
unset GATES_FETCHED; : > "$STUB_LOG"
CI=1 gates_fetch_once "$tmp/repo"; GATES_ONLY_GUARD=1 gates_fetch_once "$tmp/repo"
[ ! -s "$STUB_LOG" ] && [ -z "${GATES_FETCHED:-}" ] && ok "CI and the test switch: no fetch, not marked fetched" || bad "CI or the test switch fetched"
[ "$fails" -eq 0 ] && echo "test_gates_fetch: all ok" || { echo "test_gates_fetch: $fails failed"; exit 1; }
