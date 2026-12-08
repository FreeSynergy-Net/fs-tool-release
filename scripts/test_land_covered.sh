#!/usr/bin/env bash
# Self test of scripts/land-covered.sh with a fake `gh` (two commits in main..head).
#   bash scripts/test_land_covered.sh
here=$(cd "$(dirname "$0")" && pwd); t=$(mktemp -d); trap 'rm -rf "$t"' EXIT
a=aaaaaaa111111111111111111111111111111111; b=bbbbbbb222222222222222222222222222222222
mkdir -p "$t/bin" "$t/s/fable/release"
printf '{"total_commits":2,"commits":[{"sha":"%s","commit":{"message":"a"}},{"sha":"%s","commit":{"message":"b"}}]}\n' "$a" "$b" >"$t/range.json"
printf '#!/bin/sh\ncat "%s/range.json"\n' "$t" >"$t/bin/gh"; chmod 755 "$t/bin/gh"
fail=0
case_() { # name, wanted rc, verdict lines...
  name=$1; want=$2; shift 2; printf '%s\n' "$@" >"$t/s/fable/release/VERDICTS-test.md"
  out=$(PATH="$t/bin:$PATH" FS_SCRATCH="$t/s" bash "$here/land-covered.sh" repo "$b" 2>&1); rc=$?
  if [ "$rc" = "$want" ]; then echo "ok   $name"; else echo "FAIL $name: rc $rc, wanted $want"; echo "$out"; fail=1; fi
}
case_ "both covered" 0 "| r | $a | YES |" "| r | $b | YES |"
case_ "one uncovered" 1 "| r | $b | YES |"
case_ "later YES does not lift NOT YET" 1 "| r | $a | NOT YET |" "| r | $b | YES |"
case_ "later YES line that names it lifts" 0 "| r | $a | NOT YET |" "| r | $a $b | YES |"
case_ "older YES does not lift" 1 "| r | $a | YES |" "| r | $a | NOT YET |" "| r | $b | YES |"
case_ "do-not-land mark" 1 "do not land $a" "| r | $b | YES |"
[ "$fail" = 0 ] && echo "all ok"
exit $fail
