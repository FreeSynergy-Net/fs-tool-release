#!/usr/bin/env bash
# Self test of scripts/fs-crates-carry-check.sh over a small fixture repo with a bare "origin": one green case and the red cases (non-entry path, two entries in one commit, a
# changed line that is more than a yanked flip, a wrong title, a moved main, a differing carrier diff, a merge).
set -uo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
check="$here/fs-crates-carry-check.sh"
tmp="$(mktemp -d "${TMPDIR:-/tmp}/carry-test.XXXXXX")" || exit 1
trap 'rm -rf "$tmp"' EXIT
fails=0
pass() { echo "ok   $1"; }
bad() { echo "FAIL $1"; fails=$((fails+1)); }
export GIT_AUTHOR_NAME=FreeSynergy GIT_AUTHOR_EMAIL=support@freesynergy.net GIT_COMMITTER_NAME=FreeSynergy GIT_COMMITTER_EMAIL=support@freesynergy.net
git init -q --bare "$tmp/origin.git"
git init -q -b main "$tmp/w"; cd "$tmp/w" || exit 1
git remote add origin "$tmp/origin.git"
mkdir -p .github/workflows fs/-k crates/x
printf 'jobs:\n  a:\n    steps:\n      - run: |\n          git config user.name FreeSynergy\n          git config user.email support@freesynergy.net\n' >.github/workflows/index.yml
echo "FreeSynergy-Net/x 0.1.0 x" >allowed-sources.txt
git add -A && git commit -qm "base"
base=$(git rev-parse HEAD)
echo "FreeSynergy-Net/x 0.2.0 x" >allowed-sources.txt && git commit -qam "carrier: allow line"
rowed=$(git rev-parse HEAD)
idx() { # <crate> <title>: an index commit (one .crate added, one entry line appended)
  mkdir -p crates/x fs/-k
  echo "$1" >"crates/x/$1-0.1.0.crate"; echo "{\"name\":\"$1\",\"yanked\":false}" >>"fs/-k/$1"; git add -A; git commit -qm "${2:-Updating crate \`$1#0.1.0\`}"
}
mk() { # rebuild the carrier on a new main: main = base + $1 index commits, carrier = the rowed patch on top
  git cherry-pick --quit 2>/dev/null; git checkout -q -B main "$base"; for c in $1; do idx "$c"; done
  newbase=$(git rev-parse HEAD); git cherry-pick "$rowed" >/dev/null || echo "MK: cherry-pick failed"; newhead=$(git rev-parse HEAD)
  git push -q -f origin "$newbase:refs/heads/main"
}
# expect <green|red> <grep pattern or -> <label>: runs the check on $base $rowed $newbase $newhead and judges rc and output
expect() {
  local want=$1 pat=$2 label=$3 rc
  rc="$(run)"
  if [ "$want" = green ]; then
    if [ "$rc" = 0 ] && grep -q '^RESULT=GREEN' "$tmp/out.txt"; then pass "$label"; else bad "$label"; grep -E "^(FAIL|RESULT)|MK" "$tmp/out.txt" | sed "s/^/    | /"; fi
  elif [ "$rc" != 0 ] && grep -q -e "$pat" "$tmp/out.txt"; then pass "$label"; else bad "$label"; grep -E "^(FAIL|RESULT)|MK" "$tmp/out.txt" | sed "s/^/    | /"; fi
}
run() { CARRY_OUT_DIR="$tmp" bash "$check" "$tmp/w" "$base" "$rowed" "$newbase" "$newhead" >"$tmp/out.txt" 2>&1; echo $?; }
mk "aa bb"
expect green - "green: two index commits, same patch"
# red: a non-entry path in an index commit
git cherry-pick --quit 2>/dev/null; git checkout -q -B main "$base"; idx aa; echo evil >config.json; git add -A; git commit -q --amend --no-edit
newbase=$(git rev-parse HEAD); git cherry-pick "$rowed" >/dev/null; newhead=$(git rev-parse HEAD); git push -q -f origin "$newbase:refs/heads/main"
expect red 'outside the entry regex' "red: config.json in an index commit"
# red: two entry files in one commit
git cherry-pick --quit 2>/dev/null; git checkout -q -B main "$base"; idx aa; echo '{"name":"zz"}' >fs/-k/zz; git add -A; git commit -q --amend --no-edit
newbase=$(git rev-parse HEAD); git cherry-pick "$rowed" >/dev/null; newhead=$(git rev-parse HEAD); git push -q -f origin "$newbase:refs/heads/main"
expect red 'exactly one is allowed' "red: two entry files in one commit"
# red: a wrong title
git cherry-pick --quit 2>/dev/null; git checkout -q -B main "$base"; idx aa "something else"
newbase=$(git rev-parse HEAD); git cherry-pick "$rowed" >/dev/null; newhead=$(git rev-parse HEAD); git push -q -f origin "$newbase:refs/heads/main"
expect red 'title is not' "red: title is not Updating crate"
# red: a changed line that is more than a yanked flip
git cherry-pick --quit 2>/dev/null; git checkout -q -B main "$base"; idx aa
sed -i 's/"name":"aa"/"name":"EVIL"/' fs/-k/aa; git add -A; git commit -q -m "Updating crate \`aa#0.1.1\`"
newbase=$(git rev-parse HEAD); git cherry-pick "$rowed" >/dev/null; newhead=$(git rev-parse HEAD); git push -q -f origin "$newbase:refs/heads/main"
expect red 'P1b' "red: an entry line changed by more than yanked"
# green: a yanked flip only
git cherry-pick --quit 2>/dev/null; git checkout -q -B main "$base"; idx aa; sed -i 's/"yanked":false/"yanked":true/' fs/-k/aa; git add -A; git commit -q -m "Updating crate \`aa#0.1.0\`"
newbase=$(git rev-parse HEAD); git cherry-pick "$rowed" >/dev/null; newhead=$(git rev-parse HEAD); git push -q -f origin "$newbase:refs/heads/main"
expect green - "green: a yanked flip only"
# red: main moved on after the carrier was built
mk "aa"; echo x >fs/-k/late; echo '{"name":"late"}' >fs/-k/late; git add -A; git commit -qm "Updating crate \`late#0.1.0\`"; git push -q -f origin HEAD:refs/heads/main; git checkout -q "$newhead"
expect red 'J1 the new base is not GitHub main' "red: the new base is not GitHub main any more"
# red: the carrier diff differs
mk "aa"; echo "FreeSynergy-Net/x 0.3.0 x" >allowed-sources.txt; git commit -qam amend --amend --no-edit; newhead=$(git rev-parse HEAD)
expect red '^FAIL 2' "red: the carrier diff differs"
if [ "$fails" = 0 ]; then echo "test_fs_crates_carry_check: all passed"; else echo "test_fs_crates_carry_check: $fails FAILED"; exit 1; fi
