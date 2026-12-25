#!/usr/bin/env bash
# Pattern: none (script). Runs a command; when it fails ONLY because the network or a download host answered badly (the raw host's 503 "Backend.max_conn reached", a
# spurious network error, a timeout), it waits and runs it again; every other failure (a checksum, a lock, a compile error) is returned at once, unretried.
#   scripts/net-retry.sh [--waits "30 60 120 240"] -- COMMAND [ARGS...]
# The waits are in seconds (the env FS_NET_RETRY_WAITS overrides the default, the tests use "0 0"); after the last wait the exit code of the last run is the result.
# Why: a TAG run is a cold run (no cache) and every job of the check matrix downloads every crate of its lock from raw.githubusercontent.com at the same moment; cargo's own
# retries (net.retry) are used up within milliseconds, so one 503 burst turned a good tag red (fs-kernel-interfaces v0.10.1 and v0.10.2). The output (stdout and stderr together) is passed through.
set -uo pipefail
waits="${FS_NET_RETRY_WAITS:-30 60 120 240}"
if [ "${1:-}" = "--waits" ]; then waits="${2:?--waits needs a list of seconds}"; shift 2; fi
[ "${1:-}" = "--" ] || { echo "net-retry: usage: net-retry.sh [--waits \"30 60\"] -- COMMAND [ARGS...]" >&2; exit 2; }
shift
[ $# -gt 0 ] || { echo "net-retry: no command" >&2; exit 2; }
log="$(mktemp "${TMPDIR:-/tmp}/net-retry.XXXXXX")"
trap 'rm -f "$log"' EXIT
# a failure of OURS or of the data (never the network): returned at once
never='checksum|did not match|failed to verify|failed to select a version|the lock file .* needs to be updated|error\[E[0-9]+\]|could not compile|test result: FAILED'
# a failure of the network or of the download host
net='spurious network error|Backend\.max_conn|Error 5[0-9][0-9]|HTTP/[0-9.]+ 5[0-9][0-9]|[^0-9]50[0-4] (Service|Bad Gateway|Gateway|Backend|Internal)|Could not resolve host|Connection (reset|timed out|refused)|SSL connect error|Operation timed out|timed out after|failed to download from|unable to update registry'
attempt=0
for wait in $waits ""; do
  attempt=$((attempt + 1))
  "$@" 2>&1 | tee "$log"
  rc=${PIPESTATUS[0]}
  [ "$rc" -eq 0 ] && exit 0
  if grep -Eq "$never" "$log"; then echo "net-retry: attempt $attempt failed for a reason that is not the network: not retried" >&2; exit "$rc"; fi
  if ! grep -Eq "$net" "$log"; then echo "net-retry: attempt $attempt failed, and the output names no network error: not retried" >&2; exit "$rc"; fi
  [ -n "$wait" ] || { echo "net-retry: attempt $attempt failed on the network and no wait is left" >&2; exit "$rc"; }
  echo "net-retry: attempt $attempt failed on the network (rc $rc), waiting $wait s" >&2
  sleep "$wait"
done
exit "$rc"
