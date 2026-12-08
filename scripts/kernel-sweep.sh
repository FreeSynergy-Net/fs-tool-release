#!/usr/bin/env bash
# kernel-sweep.sh <fs-release binary> <stock file> <empty work dir>: the architecture gate over the default branch of every repo of the
# stock (reads only, no cargo on their content). NEW places are noted (rc 0); a repo or check that was not looked at is rc 1.
set -euo pipefail
bin=$1 stock=$(realpath "$2") work=$3 summary=${GITHUB_STEP_SUMMARY:-/dev/null}
mkdir -p "$work/src" "$work/taken" "$work/all/data"
while read -r repo id; do
  name=${repo##*/}
  git clone -q --depth 1 "${SWEEP_BASE:-https://github.com}/$repo" "$work/src/$name" || continue
  head=$(git -C "$work/src/$name" rev-parse --short HEAD)
  echo "looked at $repo $head" | tee -a "$summary"
  "$bin" gate "$work/src/$name" --repo-id "$id" --repo "$repo" --stock-out "$work/taken/$name.toml" || true
done < <(awk -F' = ' '$1=="repo"{r=$2} $1=="repository_id"{print r, $2}' "$stock" | tr -d '"' | sort -u)
cat /dev/null "$work"/taken/*.toml >"$work/all/data/gate-stock.toml" 2>/dev/null || true
rc=0
out=$("$bin" gate "$work/all" --list-ratchet --baseline "$stock") || rc=$?
[ "$rc" -le 1 ] || exit "$rc"
{ echo "### Architecture gate: new places against the old stock"; echo '```'
  sed -e 's/^red: \[gate-ratchet\] \(.*\): place added: /NEW \1: /' -e 's/^red: \[gate-ratchet\] \(.*\): entry removed.*/NOT LOOKED AT \1/' \
      -e 's/^gate: ratchet.*/(end)/' <<<"$out"
  echo '```'; } | tee -a "$summary"
! grep -q 'entry removed' <<<"$out"
