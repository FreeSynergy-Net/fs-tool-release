#!/usr/bin/env bash
# Pattern: none (test). Self test of scripts/net-retry.sh with a fake command that fails a chosen number of times with a chosen text.
#   bash scripts/test_net_retry.sh
set -uo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
tmp="$(mktemp -d "${TEST_TMPDIR:-$here/../.test-tmp}.XXXXXX" 2>/dev/null || mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
fails=0
ok() { echo "ok   $1"; }
bad() { echo "FAIL $1"; fails=$((fails + 1)); }
# fake FAILS TEXT: fails FAILS times (counter file), printing TEXT, then succeeds
cat > "$tmp/fake" <<'SH'
#!/usr/bin/env bash
n=$(cat "$COUNT" 2>/dev/null || echo 0); n=$((n + 1)); echo "$n" > "$COUNT"
if [ "$n" -le "$FAILS" ]; then echo "$TEXT" >&2; exit 101; fi
echo "fine"
SH
chmod +x "$tmp/fake"
run() { # <fails> <text> [waits]
  echo 0 > "$tmp/count"
  COUNT="$tmp/count" FAILS="$1" TEXT="$2" FS_NET_RETRY_WAITS="${3:-0 0 0}" bash "$here/net-retry.sh" -- "$tmp/fake" >"$tmp/out" 2>&1
}
run 0 "x"; rc=$?; [ "$rc" -eq 0 ] && [ "$(cat "$tmp/count")" = 1 ] && ok "green at once: one run" || bad "green at once: rc $rc count $(cat "$tmp/count")"
run 2 "warning: spurious network error (3 tries remaining): <title>503 Backend.max_conn reached</title>"; rc=$?
[ "$rc" -eq 0 ] && [ "$(cat "$tmp/count")" = 3 ] && ok "two 503 bursts, then green: three runs" || bad "503 then green: rc $rc count $(cat "$tmp/count")"
run 9 "spurious network error: HTTP/2 503"; rc=$?
[ "$rc" -eq 101 ] && [ "$(cat "$tmp/count")" = 4 ] && grep -q "no wait is left" "$tmp/out" && ok "always 503: waits used up (4 runs), the exit code of the last run" || bad "always 503: rc $rc count $(cat "$tmp/count")"
run 1 "error: checksum for foo changed between lock files"; rc=$?
[ "$rc" -eq 101 ] && [ "$(cat "$tmp/count")" = 1 ] && grep -q "not the network" "$tmp/out" && ok "a checksum error is never retried" || bad "checksum retried: rc $rc count $(cat "$tmp/count")"
run 1 "error[E0308]: mismatched types (and a spurious network error word)"; rc=$?
[ "$rc" -eq 101 ] && [ "$(cat "$tmp/count")" = 1 ] && ok "a compile error is never retried, even next to a network word" || bad "compile error retried: count $(cat "$tmp/count")"
run 1 "something else broke"; rc=$?
[ "$rc" -eq 101 ] && [ "$(cat "$tmp/count")" = 1 ] && grep -q "names no network error" "$tmp/out" && ok "an unknown failure is not retried" || bad "unknown failure retried: count $(cat "$tmp/count")"
bash "$here/net-retry.sh" "$tmp/fake" >/dev/null 2>&1; [ $? -eq 2 ] && ok "no -- : usage error rc 2" || bad "no --: not rc 2"
[ "$fails" -eq 0 ] && echo "test_net_retry: all ok" || { echo "test_net_retry: $fails failed"; exit 1; }
