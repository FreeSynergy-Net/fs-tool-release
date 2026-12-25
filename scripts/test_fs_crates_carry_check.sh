#!/usr/bin/env bash
# shellcheck disable=SC2016 # the backticks of the index commit titles are literal text
# Self test of scripts/fs-crates-carry-check.sh over a small fixture repo. The fixed GitHub URL of data/fs-crates-carry-remote.txt is mapped to a fixture "GitHub" (a bare repo) with
# a test-only url.<fixture>.insteadOf (GIT_CONFIG_COUNT env); the clone's own `origin` is a SECOND bare repo, so a local-path origin cannot pass J1 by itself.
# Cases: green (two index commits, a yanked flip) and red (non-entry path, two entry files, wrong title, a changed line that is more than a yanked flip, an entry name that does not fit
# the crate, a moved GitHub main, a local origin that is ahead of GitHub, a differing carrier diff, a line that is added in the middle).
set -uo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
tmp_base="${TMPDIR:-${RUNNER_TEMP:-}}"
[ -n "$tmp_base" ] || { echo "test_fs_crates_carry_check: TMPDIR (or RUNNER_TEMP in Actions) must be set" >&2; exit 2; }
tmp="$(mktemp -d "$tmp_base/carry-test.XXXXXX")" || exit 1
trap 'rm -rf "$tmp"' EXIT
fails=0
pass() { echo "ok   $1"; }
bad() { echo "FAIL $1"; fails=$((fails+1)); }
export GIT_AUTHOR_NAME=FreeSynergy GIT_AUTHOR_EMAIL=support@freesynergy.net GIT_COMMITTER_NAME=FreeSynergy GIT_COMMITTER_EMAIL=support@freesynergy.net
# a COPY of the script beside a fixture data folder: the remote data file names the fixture "GitHub" by a file:// URL (no insteadOf anywhere)
mkdir -p "$tmp/tool/scripts" "$tmp/tool/data"
cp "$here/fs-crates-carry-check.sh" "$tmp/tool/scripts/"; cp "$here/../data/fs-crates-entry-paths.regex" "$tmp/tool/data/"
check="$tmp/tool/scripts/fs-crates-carry-check.sh"
git init -q --bare "$tmp/github.git"; git init -q --bare "$tmp/origin.git"
echo "file://$tmp/github.git" >"$tmp/tool/data/fs-crates-carry-remote.txt"
git init -q -b main "$tmp/w"; cd "$tmp/w" || exit 1
git remote add origin "$tmp/origin.git"
mkdir -p .github/workflows
printf 'jobs:\n  a:\n    steps:\n      - run: |\n          git config user.name FreeSynergy\n          git config user.email support@freesynergy.net\n' >.github/workflows/index.yml
echo "FreeSynergy-Net/x 0.1.0 x" >allowed-sources.txt
git add -A && git commit -qm "base"
base=$(git rev-parse HEAD)
echo "FreeSynergy-Net/x 0.2.0 x" >allowed-sources.txt && git commit -qam "carrier: allow line"
rowed=$(git rev-parse HEAD)
sparse() { local n=$1; echo "${n:0:2}/${n:2:2}/$n"; }
idx() { # <crate> [title]: an index commit (one .crate added, one entry line appended)
  local n=$1 p; p="$(sparse "$n")"
  mkdir -p "crates/$n" "$(dirname "$p")"
  echo "$n" >"crates/$n/$n-0.1.0.crate"; echo "{\"name\":\"$n\",\"vers\":\"0.1.0\",\"yanked\":false}" >>"$p"
  git add -A; git commit -qm "${2:-Updating crate \`$n#0.1.0\`}"
}
start() { git cherry-pick --quit 2>/dev/null; git checkout -q -B main "$base"; }
carry() { # put the carrier on the current HEAD, publish the base to the fixture GitHub and to the local origin
  newbase=$(git rev-parse HEAD); git cherry-pick "$rowed" >/dev/null || echo "MK: cherry-pick failed"; newhead=$(git rev-parse HEAD)
  git push -q -f "$tmp/github.git" "$newbase:refs/heads/main"; git push -q -f origin "$newbase:refs/heads/main"
}
run() { CARRY_OUT_DIR="$tmp" bash "$check" "$tmp/w" "$base" "$rowed" "$newbase" "$newhead" >"$tmp/out.txt" 2>&1; echo $?; }
expect() { # <green|red> <grep pattern> <label>
  local want=$1 pat=$2 label=$3 rc; rc="$(run)"
  if [ "$want" = green ]; then
    if [ "$rc" = 0 ] && grep -q '^RESULT=GREEN' "$tmp/out.txt"; then pass "$label"; else bad "$label"; grep -E '^(FAIL|RESULT)' "$tmp/out.txt" | sed 's/^/    | /'; fi
  elif [ "$rc" != 0 ] && grep -q -e "$pat" "$tmp/out.txt"; then pass "$label"; else bad "$label"; grep -E '^(FAIL|RESULT)' "$tmp/out.txt" | sed 's/^/    | /'; fi
}
start; idx crate-aa; idx crate-bb; carry
expect green - "green: two index commits, same patch"
start; idx crate-aa; sed -i 's/"yanked":false/"yanked":true/' "$(sparse crate-aa)"; git add -A; git commit -q -m 'Updating crate `crate-aa#0.1.0`'; carry
expect green - "green: a yanked flip only"
start; idx crate-aa; echo evil >config.json; git add -A; git commit -q --amend --no-edit; carry
expect red 'outside the entry regex' "red: config.json in an index commit"
start; idx crate-aa; echo '{"name":"zz"}' >fs/-k/zz 2>/dev/null || { mkdir -p fs/-k; echo '{"name":"zz"}' >fs/-k/zz; }; git add -A; git commit -q --amend --no-edit; carry
expect red 'exactly one is allowed' "red: two entry files in one commit"
start; idx crate-aa "something else"; carry
expect red 'title is not' "red: title is not Updating crate"
start; idx crate-aa; sed -i 's/"name":"crate-aa"/"name":"EVIL"/' "$(sparse crate-aa)"; git add -A; git commit -q -m 'Updating crate `crate-aa#0.1.1`'; carry
expect red 'P1b' "red: an entry line changed by more than yanked"
start; idx crate-aa; git mv "$(sparse crate-aa)" "cr/at/crate-zz"; git commit -q --amend --no-edit; carry
expect red 'K1' "red: the entry file does not fit the crate named by its line"
start; idx crate-aa; printf '{"name":"crate-aa","vers":"0.1.1","yanked":false}\n' >>"$(sparse crate-aa)"; sed -i '1{h;d};${G}' "$(sparse crate-aa)"; git add -A; git commit -q -m 'Updating crate `crate-aa#0.1.1`'; carry
expect red 'not its last line' "red: a line that is not appended at the end"
start; idx crate-aa; carry; git push -q -f "$tmp/github.git" "$base:refs/heads/main"
expect red 'J1 the new base is not GitHub main' "red: the local origin is ahead of GitHub (GitHub main is the base)"
start; idx crate-aa; carry; start; idx crate-bb; git push -q -f "$tmp/github.git" HEAD:refs/heads/main; git checkout -q "$newhead"
expect red 'J1 the new base is not GitHub main' "red: GitHub main moved on after the carrier was built"
# the clone is not trustworthy: insteadOf, refs/replace, grafts, shallow
start; idx crate-aa; carry; git push -q -f "$tmp/github.git" "$base:refs/heads/main"; git config url."$tmp/origin.git".insteadOf "file://$tmp/github.git"
expect red 'M3' "red: an insteadOf in the clone config redirects the GitHub URL to a local ahead repo"
git config --unset-all url."$tmp/origin.git".insteadOf
start; idx crate-aa; echo evil >config.json; git add -A; git commit -q --amend --no-edit; carry; hidden=$(git rev-parse "$newbase"); git replace "$hidden" "$(git rev-parse "$hidden"~1)"
expect red 'M4 the clone has refs/replace' "red: a refs/replace entry hides a non-index commit"
git replace -d "$hidden"
start; idx crate-aa; carry; echo "$base" >"$(git rev-parse --git-path shallow)"
expect red 'M4 the clone is shallow' "red: a shallow clone"
rm -f "$(git rev-parse --git-path shallow)"
start; idx crate-aa; carry; printf '%s %s\n' "$newbase" "$base" >"$(git rev-parse --git-path info/grafts)" 2>/dev/null || { mkdir -p "$(git rev-parse --git-path info)"; printf '%s %s\n' "$newbase" "$base" >"$(git rev-parse --git-path info/grafts)"; }
expect red 'M4 the clone has info/grafts' "red: info/grafts"
rm -f "$(git rev-parse --git-path info/grafts)"
start; idx crate-aa; carry; echo "FreeSynergy-Net/x 0.3.0 x" >allowed-sources.txt; git commit -qam amend --amend --no-edit; newhead=$(git rev-parse HEAD)
expect red '^FAIL 2' "red: the carrier diff differs"
if [ "$fails" = 0 ]; then echo "test_fs_crates_carry_check: all passed"; else echo "test_fs_crates_carry_check: $fails FAILED"; exit 1; fi
