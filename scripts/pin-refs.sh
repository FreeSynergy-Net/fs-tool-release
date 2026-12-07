#!/usr/bin/env bash
# Pin all internal fs-release references (workflows and composite actions) to one ref (a full commit SHA, or a tag).
# Usage: scripts/pin-refs.sh <40-char-sha>   (the SHA of a reviewed state of main, a fast-forward commit, not a merge commit;
# a tag also works). Only `uses:` lines are rewritten, comments and docs are left alone.
# GitHub cannot resolve "same ref as the caller" for nested reusable workflows and composite
# actions across repositories, so the references are explicit and rewritten at release time.
#
# Option `--dir <repo>` (before or after the ref): work in ANOTHER repository (a program or library that calls fs-release).
# Only `<repo>/.github/workflows/*.yml` is touched, only `uses: <owner>/fs-tool-release/<path>@<old>` (or the old repo name fs-release; owner = one of the two known owners) becomes `fs-tool-release/<path>@<ref>`; other
# actions (actions/checkout@..., ...) stay as they are. No `.github/workflows/` there = rc 2. Prints the changed files, rc 0.
# Before writing, `fs-release check-pin-chain <sha>` (hard, without --melden) must be green in the fs-release clone ($FS_RELEASE_REPO); red or not runnable = rc 4, nothing written ($FS_RELEASE_BIN names a built `fs-release`, else `fs-release` on PATH, else rc 4; the lift sets FS_RELEASE_BIN to itself).
# A pin is never lowered (rc 3, nothing written; the whole run is red, not line by line): every existing `@<old>` (tag or SHA) must resolve in the fs-release clone ($FS_RELEASE_REPO, default: this repo) and <ref> must be equal to it or a descendant (git merge-base --is-ancestor). Unknown, older or unrelated = rc 3. `@main` is raised. The owner name is rewritten to FreeSynergy-Net.
# Without `--dir` the script rewrites this repository (workflows and actions) and prints `git diff --stat`; the never-lower check holds there too (rc 3, nothing written).
set -euo pipefail
# The two known owners of fs-release, exactly (never "any owner"): the old one stays until part 2 of the address wave is done.
owners='FreeSynergy-Net|FreeSynergy'
# Both names of the release repo: it was renamed on 07.12.2026, older pins still say fs-release. A rewritten line gets fs-tool-release.
repos='fs-tool-release|fs-release'
usage="pin-refs: usage: pin-refs.sh [--dir <repo>] <40-char-sha or vX.Y.Z>"
ref=""
dir=""
while [ $# -gt 0 ]; do
  case $1 in
    --dir)
      [ $# -ge 2 ] || { echo "pin-refs: --dir needs a path. $usage" >&2; exit 2; }
      dir=$2
      shift 2
      ;;
    *)
      [ -z "$ref" ] || { echo "$usage (extra argument: $1)" >&2; exit 2; }
      ref=$1
      shift
      ;;
  esac
done
# The ref goes into a sed expression (`#` is the delimiter, `&` and flags are special): only a full SHA or vX.Y.Z is accepted.
[[ $ref =~ ^([0-9a-f]{40}|v[0-9]+\.[0-9]+\.[0-9]+)$ ]] || { echo "pin-refs: usage: pin-refs.sh [--dir <repo>] <40-char-sha or vX.Y.Z> (got: ${ref:-nothing})" >&2; exit 2; }

# One `uses:` line at a time (awk, POSIX; the owner needs a left boundary: line start, blank, tab or quote): `<owner>/fs-release/<path>@<old>` becomes `@<ref>`, everything else on the line and in the file stays.
pin_file() {
  local f=$1 tmpf="$1.pin-new"
  awk -v ref="$ref" -v owners="$owners" -v repos="$repos" -v q="'" '
    BEGIN { re = "(" owners ")/(" repos ")/[A-Za-z0-9_./-]+@[A-Za-z0-9_.-]+" }
    $0 ~ "^[[:space:]]*(-[[:space:]]+)?uses:" {
      out = ""; rest = $0
      while (match(rest, re)) {
        # left boundary: the owner starts a word (line start, blank, tab or quote); `Not-FreeSynergy/fs-release/...` is a foreign owner and stays as it is
        if (RSTART > 1) { c = substr(rest, RSTART - 1, 1); if (c !~ /[[:space:]"]/ && c != q) { out = out substr(rest, 1, RSTART + RLENGTH - 1); rest = substr(rest, RSTART + RLENGTH); continue } }
        tok = substr(rest, RSTART, RLENGTH)
        sub(/^[A-Za-z-]+\/[A-Za-z-]+\//, "FreeSynergy-Net/fs-tool-release/", tok); tok = substr(tok, 1, index(tok, "@")) ref
        out = out substr(rest, 1, RSTART - 1) tok; rest = substr(rest, RSTART + RLENGTH)
      }
      print out rest; next
    }
    { print }' "$f" >"$tmpf" && cat "$tmpf" >"$f"
  local rc=$?
  rm -f "$tmpf"
  return $rc
}

# Never lower (rc 3, nothing written): every existing pin must equal <ref> or be an ancestor of it, checked in the fs-release clone.
check_no_lower() {
  local repo=${FS_RELEASE_REPO:-$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)} old n o rc=0
  n=$(git -C "$repo" rev-parse --verify -q "$ref^{commit}") || { echo "pin-refs: target $ref not found in $repo" >&2; return 3; }
  local olds
  mapfile -t olds < <(cat "$@" | grep -E "^[[:space:]]*(-[[:space:]]+)?uses:" | grep -oE "(^|[[:space:]'\"])($owners)/($repos)/[A-Za-z0-9_./-]+@[A-Za-z0-9_.-]+" | sed 's/.*@//' | sort -u)
  for old in "${olds[@]}"; do
    if [ "$old" = main ] || [ "$old" = "$ref" ]; then continue; fi
    o=$(git -C "$repo" rev-parse --verify -q "$old^{commit}") || { echo "pin-refs: existing pin @$old not resolvable in $repo (not overwritten)" >&2; rc=3; continue; }
    [ "$o" = "$n" ] || git -C "$repo" merge-base --is-ancestor "$o" "$n" || { echo "pin-refs: $ref is older than or unrelated to the existing pin @$old (never lowered)" >&2; rc=3; }
  done
  return $rc
}

# Chain gate (HARD, never --melden): `fs-release check-pin-chain --repo <fs-release clone> <sha>` must be green BEFORE a caller is re-pinned to <ref>
# (a pin whose chain is red makes the caller's release fail late, e.g. planning v0.0.4). rc != 0 (red, or the tool missing/failing) = rc 4, nothing written.
# The tool: $FS_RELEASE_BIN (a built `fs-release`), else `fs-release` on PATH, else rc 4 with a clear message (no silent local build: it would run outside
# build-slot and check with the code of the clone's HEAD, not with the tool of the caller).
chain_gate() {
  local repo=${FS_RELEASE_REPO:-$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)} sha rc=0
  sha=$(git -C "$repo" rev-parse --verify -q "$ref^{commit}") || { echo "pin-refs: target $ref not found in $repo (chain gate)" >&2; return 4; }
  if [ -n "${FS_RELEASE_BIN:-}" ]; then
    "$FS_RELEASE_BIN" check-pin-chain --repo "$repo" "$sha" || rc=$?
  elif command -v fs-release >/dev/null 2>&1; then
    fs-release check-pin-chain --repo "$repo" "$sha" || rc=$?
  else
    echo "pin-refs: no fs-release tool for the chain gate: set FS_RELEASE_BIN to a built fs-release or put fs-release on PATH (nothing written)" >&2
    return 4
  fi
  [ "$rc" -eq 0 ] || echo "pin-refs: chain gate red or not runnable (check-pin-chain $sha rc $rc): nothing written" >&2
  return "$rc"
}

if [ -n "$dir" ]; then
  wf="$dir/.github/workflows"
  [ -d "$wf" ] || { echo "pin-refs: no .github/workflows in '$dir' (is it a repository?)" >&2; exit 2; }
  check_no_lower "$wf"/*.yml || exit 3
  chain_gate || exit 4
  changed=0
  for f in "$wf"/*.yml; do
    [ -f "$f" ] || continue
    before=$(cksum <"$f")
    pin_file "$f"
    if [ "$before" != "$(cksum <"$f")" ]; then
      echo "pin-refs: changed ${f}"
      changed=$((changed + 1))
    fi
  done
  echo "pin-refs: $changed file(s) changed in $dir (ref $ref)"
  exit 0
fi

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
FS_RELEASE_REPO=${FS_RELEASE_REPO:-$root}
cd "$root"
mapfile -t selfs < <(grep -rlE "($owners)/($repos)/.+@" .github actions || true)
# Self mode never lowers either (review pin-chain-gate r4 S5): rc 3, nothing written, the message names the pin.
[ "${#selfs[@]}" -eq 0 ] || check_no_lower "${selfs[@]}" || exit 3
for f in "${selfs[@]}"; do
  pin_file "$f"
done
git diff --stat
