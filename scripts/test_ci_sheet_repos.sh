#!/usr/bin/env bash
# Pattern: none (test). Self test of scripts/ci-sheet-repos.sh (the step `Sheet repos` of actions/setup-rust), run as the runner does in a made-up workspace against a local "GitHub"
# (bare repos under FreeSynergy-Net/, file:// through FS_CI_SHEET_BASE).
# Green: no input; two entries on an unreviewed branch (cloned next to the workspace at the exact commit, no remote left, shallow). Red (rc 1, nothing cloned): the input on main or a tag, a foreign org,
# a repo name with a slash or dots, a short or upper-case sha, a sha that no branch of the org repo contains or that does not exist, a repo twice, more than 8 entries, a target that exists.
#   bash scripts/test_ci_sheet_repos.sh
set -uo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
repo="$(cd "$here/.." && pwd)"
base="${TEST_TMPDIR:-${TMPDIR:-$repo/tmp}}"; mkdir -p "$base"
tmp="$(mktemp -d "$base/sheet-repos.XXXXXX")"
trap 'rm -rf "${tmp:?}"' EXIT
# the work-tree walk of the script must not find the repo this test itself lies in (a TMPDIR under the checkout)
export GIT_CEILING_DIRECTORIES="$tmp"
fails=0
ok() { echo "ok   $1"; }
bad() { echo "FAIL $1"; fails=$((fails + 1)); }
script="$repo/scripts/ci-sheet-repos.sh"
[ -s "$script" ] || { echo "FAIL no scripts/ci-sheet-repos.sh"; exit 1; }
export GIT_AUTHOR_NAME=t GIT_AUTHOR_EMAIL=t@example.org GIT_COMMITTER_NAME=t GIT_COMMITTER_EMAIL=t@example.org
srv="$tmp/srv/FreeSynergy-Net"; mkdir -p "$srv"
mk() { # <name>: a repo with main (commit A), a branch (commit B) and a commit no branch has (C); sets SHA SHB SHC
  git init -q -b main "$tmp/src-$1"; echo a >"$tmp/src-$1/f"; git -C "$tmp/src-$1" add f; git -C "$tmp/src-$1" commit -qm a
  SHA="$(git -C "$tmp/src-$1" rev-parse HEAD)"
  git -C "$tmp/src-$1" checkout -qb topic; echo b >>"$tmp/src-$1/f"; git -C "$tmp/src-$1" commit -qam b; SHB="$(git -C "$tmp/src-$1" rev-parse HEAD)"
  git clone -q --bare "$tmp/src-$1" "$srv/$1.git"; git -C "$srv/$1.git" config uploadpack.allowAnySHA1InWant true
  git -C "$tmp/src-$1" checkout -qb lost; echo c >>"$tmp/src-$1/f"; git -C "$tmp/src-$1" commit -qam c; SHC="$(git -C "$tmp/src-$1" rev-parse HEAD)"
  # a commit the server HAS, but only under a tag (what a fork commit fetched lazily looks like): no branch contains it
  git -C "$tmp/src-$1" checkout -q main; git -C "$tmp/src-$1" checkout -qb tagonly; echo d >>"$tmp/src-$1/f"; git -C "$tmp/src-$1" commit -qam d; SHD="$(git -C "$tmp/src-$1" rev-parse HEAD)"
  git -C "$tmp/src-$1" tag only-a-tag; git -C "$tmp/src-$1" push -q "$srv/$1.git" only-a-tag
  # a commit the server has only under a pull-like ref: the proof clone does not mirror it, so cat-file reaches it by the lazy fetch of the partial clone
  echo e >>"$tmp/src-$1/f"; git -C "$tmp/src-$1" commit -qam e; SHE="$(git -C "$tmp/src-$1" rev-parse HEAD)"
  git -C "$tmp/src-$1" push -q "$srv/$1.git" HEAD:refs/pull/1/head
}
mk fs-module-weather; W_A="$SHA"; W_B="$SHB"; W_C="$SHC"; W_D="$SHD"; W_E="$SHE"
mk fs-module-board; B_A="$SHA"
nothing_cloned() { [ -z "$(find "$tmp/area" -mindepth 1 -maxdepth 1 ! -name w)" ]; } # only the workspace folder stands in the area
ws() { rm -rf "${tmp:?}/area"; mkdir -p "$tmp/area/w" "$tmp/rt"; }
go() { # <ref> <input>: rc in $rc
  SHEET_REPOS="$2" REF="$1" WD="$tmp/area/w" RUNNER_TEMP="$tmp/rt" FS_CI_SHEET_SELFTEST=1 FS_CI_SHEET_BASE="file://$tmp/srv" bash "$script" >"$tmp/out" 2>&1; rc=$?; }
red() { # <name> <ref> <input>
  ws; go "$2" "$3"
  if [ "$rc" = 1 ] && nothing_cloned; then ok "red: $1"; else bad "red: $1 (rc $rc, area: $(find "$tmp/area" -mindepth 1 -maxdepth 1 -printf '%f '))"; fi
}
U=refs/heads/unreviewed/x
ws; go "$U" ""
if [ "$rc" = 0 ] && grep -q "nothing to check out" "$tmp/out"; then ok "no input: nothing to check out"; else bad "no input (rc $rc)"; fi
ws; go "$U" "FreeSynergy-Net/fs-module-weather@$W_A
FreeSynergy-Net/fs-module-board@$B_A"
if [ "$rc" = 0 ] && [ "$(git -C "$tmp/area/fs-module-weather" rev-parse HEAD)" = "$W_A" ] && [ "$(git -C "$tmp/area/fs-module-board" rev-parse HEAD)" = "$B_A" ]; then ok "green: both repos stand next to the workspace at the exact commit"; else bad "green (rc $rc): $(head -c 200 "$tmp/out")"; fi
if [ -z "$(git -C "$tmp/area/fs-module-weather" remote)" ] && [ "$(git -C "$tmp/area/fs-module-weather" rev-list --count HEAD)" = 1 ]; then ok "green: shallow, no remote left"; else bad "green: remote or history left"; fi
ws; go "$U" "FreeSynergy-Net/fs-module-weather@$W_B, FreeSynergy-Net/fs-module-board@$B_A"
if [ "$rc" = 0 ] && [ "$(git -C "$tmp/area/fs-module-weather" rev-parse HEAD)" = "$W_B" ]; then ok "green: a commit of a branch other than main, comma separated"; else bad "green: topic commit (rc $rc): $(head -c 200 "$tmp/out")"; fi
red "input on main" refs/heads/main "FreeSynergy-Net/fs-module-weather@$W_A"
red "input on a tag" refs/tags/v1.0.0 "FreeSynergy-Net/fs-module-weather@$W_A"
red "foreign org" "$U" "evil/fs-module-weather@$W_A"
red "repo name with a slash" "$U" "FreeSynergy-Net/a/b@$W_A"
red "repo name that is a dot folder" "$U" "FreeSynergy-Net/..@$W_A"
red "short sha" "$U" "FreeSynergy-Net/fs-module-weather@${W_A:0:7}"
red "upper-case sha" "$U" "FreeSynergy-Net/fs-module-weather@${W_A^^}"
red "branch name instead of sha" "$U" "FreeSynergy-Net/fs-module-weather@main"
red "sha that does not exist" "$U" "FreeSynergy-Net/fs-module-weather@0123456789abcdef0123456789abcdef01234567"
red "commit the server does not have at all" "$U" "FreeSynergy-Net/fs-module-weather@$W_C"
# the real defense: the server has the commit (under a tag) but no branch contains it: red at the for-each-ref line, not at cat-file
ws; go "$U" "FreeSynergy-Net/fs-module-weather@$W_D"
if [ "$rc" = 1 ] && grep -q "is on no branch of that repo" "$tmp/out" && nothing_cloned; then ok "red: a commit that only a tag holds (no branch contains it)"; else bad "tag-only commit (rc $rc): $(head -c 200 "$tmp/out")"; fi
# a commit only under refs/pull/1/head (a fork or pull commit the server serves by sha): red at the branch proof, whether or not the lazy fetch brought it in
ws; go "$U" "FreeSynergy-Net/fs-module-weather@$W_E"
if [ "$rc" = 1 ] && grep -qE "is on no branch of that repo|is no commit of" "$tmp/out" && nothing_cloned; then ok "red: a commit that only a pull-like ref holds"; else bad "pull-ref commit (rc $rc): $(head -c 200 "$tmp/out")"; fi
red "repo that does not exist" "$U" "FreeSynergy-Net/fs-module-nothing@$W_A"
red "repo twice" "$U" "FreeSynergy-Net/fs-module-weather@$W_A
FreeSynergy-Net/fs-module-weather@$W_B"
many=""; for n in $(seq 1 9); do many="$many FreeSynergy-Net/fs-module-r$n@$W_A"; done
red "more than 8 entries" "$U" "$many"
ws; mkdir -p "$tmp/area/fs-module-weather"; go "$U" "FreeSynergy-Net/fs-module-weather@$W_A"
if [ "$rc" = 1 ] && grep -q "exists already" "$tmp/out"; then ok "red: a target that exists already"; else bad "existing target (rc $rc)"; fi
# the host is fixed: another base is red, nothing is cloned
ws; SHEET_REPOS="FreeSynergy-Net/fs-module-weather@$W_A" REF="$U" WD="$tmp/area/w" RUNNER_TEMP="$tmp/rt" FS_CI_SHEET_BASE="https://evil.example" bash "$script" >"$tmp/out" 2>&1; rc=$?
if [ "$rc" = 1 ] && grep -q "FS_CI_SHEET_BASE" "$tmp/out" && nothing_cloned; then ok "red: a foreign base host"; else bad "foreign base (rc $rc)"; fi
ws; SHEET_REPOS="FreeSynergy-Net/fs-module-weather@$W_A" REF="$U" WD="$tmp/area/w" FS_CI_SHEET_SELFTEST=1 FS_CI_SHEET_BASE="file://$tmp/srv" env -u RUNNER_TEMP bash "$script" >"$tmp/out" 2>&1; rc=$?
if [ "$rc" = 1 ] && grep -q "RUNNER_TEMP" "$tmp/out"; then ok "red: no RUNNER_TEMP (never /tmp)"; else bad "no RUNNER_TEMP (rc $rc)"; fi
# a file:// base on a real run (no self test marker) is red, nothing cloned
ws; SHEET_REPOS="FreeSynergy-Net/fs-module-weather@$W_A" REF="$U" WD="$tmp/area/w" RUNNER_TEMP="$tmp/rt" FS_CI_SHEET_BASE="file://$tmp/srv" env -u FS_CI_SHEET_SELFTEST bash "$script" >"$tmp/out" 2>&1; rc=$?
if [ "$rc" = 1 ] && grep -q "self test only" "$tmp/out" && nothing_cloned; then ok "red: a file:// base without the self test marker"; else bad "file:// without marker (rc $rc)"; fi
# a working-directory subfolder of a git checkout: ../<repo> would lie inside the work tree
ws; git init -q "$tmp/area/co"; mkdir -p "$tmp/area/co/sub"
SHEET_REPOS="FreeSynergy-Net/fs-module-weather@$W_A" REF="$U" WD="$tmp/area/co/sub" RUNNER_TEMP="$tmp/rt" FS_CI_SHEET_SELFTEST=1 FS_CI_SHEET_BASE="file://$tmp/srv" bash "$script" >"$tmp/out" 2>&1; rc=$?
if [ "$rc" = 1 ] && grep -q "inside a git work tree" "$tmp/out" && [ ! -e "$tmp/area/co/fs-module-weather" ]; then ok "red: a target inside the git work tree of the run"; else bad "target in work tree (rc $rc)"; fi
# the input is data: a shell word in it is refused as a bad entry, never run
ws; go "$U" 'FreeSynergy-Net/x@$(touch "$tmp/pwned")'
if [ "$rc" = 1 ] && [ ! -e "$tmp/pwned" ]; then ok "red: a shell word in the input is refused, not run"; else bad "shell word (rc $rc)"; rm -f "$tmp/pwned"; fi
echo "fails: $fails"; [ "$fails" = 0 ]
