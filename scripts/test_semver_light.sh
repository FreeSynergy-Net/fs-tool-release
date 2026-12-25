#!/usr/bin/env bash
# Pattern: none (test). Self test of actions/semver-baseline/light-gate.sh: checklist-only commits (also two, also from a depth-1 clone like survey 8bd20aa2) = true;
# a code commit followed by a checklist commit = false (the `before` trap); no change, another file next to it, not a repository = false.
#   bash scripts/test_semver_light.sh
set -uo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
gate="$here/../actions/semver-baseline/light-gate.sh"
mkdir -p "$here/../.test-tmp"; tmp="$(TMPDIR="${TEST_TMPDIR:-$here/../.test-tmp}" mktemp -d)"
trap 'rm -rf "$tmp"; rmdir "$here/../.test-tmp" 2>/dev/null' EXIT
export GIT_AUTHOR_NAME=t GIT_AUTHOR_EMAIL=t@t GIT_COMMITTER_NAME=t GIT_COMMITTER_EMAIL=t@t
fails=0
chk() {
  local want="$1" name="$2" dir="$3" got
  got="$(bash "$gate" "$dir")"
  if [ "$got" = "$want" ]; then echo "ok   $name"; else echo "FAIL $name (want $want, got $got)"; fails=$((fails + 1)); fi
}
origin="$tmp/origin.git"; git init -q --bare -b main "$origin"
w="$tmp/w"; git init -q -b main "$w"; cd "$w" || exit 1
git remote add origin "$origin"
echo a >a.rs; echo c1 >CHECKLIST.md; git add -A; git commit -qm base; git push -q origin main
# 1. two checklist-only commits on a branch, depth-1 clone (survey 8bd20aa2) and full clone
git checkout -q -b unreviewed/a; echo c2 >CHECKLIST.md; git commit -qam c2; echo c3 >CHECKLIST.md; git commit -qam c3; git push -q origin unreviewed/a
git clone -q --depth 1 --branch unreviewed/a "file://$origin" "$tmp/shallow" 2>/dev/null
chk true "checklist-only branch, depth-1 clone" "$tmp/shallow"
git clone -q --branch unreviewed/a "$origin" "$tmp/full" 2>/dev/null
chk true "checklist-only branch, full clone" "$tmp/full"
# 2. a code commit, then a checklist-only commit on top: false even from a depth-1 clone (the `before` trap)
git checkout -q main; git checkout -q -b unreviewed/b; echo b >b.rs; git add -A; git commit -qm code; echo c4 >CHECKLIST.md; git commit -qam list; git push -q origin unreviewed/b
git clone -q --depth 1 --branch unreviewed/b "file://$origin" "$tmp/shallow2" 2>/dev/null
chk false "code commit then checklist commit, depth-1 clone" "$tmp/shallow2"
# 3. a head equal to main: false (nothing changed, the full gate runs)
git clone -q --branch main "$origin" "$tmp/same" 2>/dev/null
chk false "no change against main" "$tmp/same"
# 4. the checklist and another file: false
git checkout -q main; git checkout -q -b unreviewed/c; echo x >other.md; echo c5 >CHECKLIST.md; git add -A; git commit -qm both; git push -q origin unreviewed/c
git clone -q --depth 1 --branch unreviewed/c "file://$origin" "$tmp/shallow3" 2>/dev/null
chk false "checklist plus another file" "$tmp/shallow3"
# 5. not a repository: false
# The scratch folder lives inside the checkout of this repository (`$here/../.test-tmp`): without a ceiling git would find THIS repository above
# the folder, and the answer would depend on what the branch under test changed (a checklist-only branch answered `true`).
mkdir "$tmp/none"; GIT_CEILING_DIRECTORIES="$tmp" chk false "not a git repo" "$tmp/none"
if [ "$fails" -eq 0 ]; then echo "test_semver_light: all ok"; else echo "test_semver_light: $fails FAILED"; exit 1; fi
