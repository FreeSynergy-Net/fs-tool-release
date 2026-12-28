#!/usr/bin/env bash
# Pattern: none (script). The step "Sheet repos" of the setup-rust action: clones the sheet repos a branch names NEXT TO the workspace (../<repo>) at an exact commit, BEFORE the tests run, so a test row can read a
# module's sheet folder by the relative path ../<repo>. Env: SHEET_REPOS = the input (entries `FreeSynergy-Net/<repo>@<40 hex>`, separated by newlines, spaces or commas), REF = the ref of the run, WD = the workspace directory.
# Rules: only on unreviewed/* branches (a tag or main run with the input is red: the full run of a release must not depend on a side checkout); at most 8 entries, the org is FreeSynergy-Net, the repo name is a
# repo name, the sha is a full lower-case sha, no repo twice; the sha must be a commit that a branch (refs/heads/*) of that org repo contains (a bare blobless clone and `for-each-ref --contains`: GitHub serves
# a commit of any fork of the network by its sha, so the sha alone proves nothing). The input is read as DATA (an env variable, never spliced into a script text). The checkout is shallow, no credentials are
# used or kept (public repos, no token, no remote left in the clone). The sha is a CI detail of the branch and no pin of a dependency.
# Self test: scripts/test_ci_sheet_repos.sh (made-up workspace and a local git server of bare repos).
set -euo pipefail
raw="${SHEET_REPOS:-}"
list="$(printf '%s' "$raw" | tr ',\r' '  ' | tr -s ' \n\t' '\n' | sed '/^$/d')"
[ -n "$list" ] || { echo "no sheet-repos: nothing to check out"; exit 0; }
fail() { echo "::error::sheet-repos refused: $1"; exit 1; }
case "${REF:-}" in refs/heads/unreviewed/*) ;; *) fail "the input is read only on unreviewed/* branches (ref ${REF:-none}); a tag or main run must not depend on a side checkout" ;; esac
[ "$(printf '%s\n' "$list" | wc -l)" -le 8 ] || fail "more than 8 entries"
seen=""
while IFS= read -r e; do
  [[ "$e" =~ ^FreeSynergy-Net/([A-Za-z0-9._-]+)@([0-9a-f]{40})$ ]] || fail "entry '$e' is not FreeSynergy-Net/<repo>@<40 lower-case hex>"
  repo="${BASH_REMATCH[1]}"
  case "$repo" in .|..|.*) fail "repo name '$repo'" ;; esac
  case " $seen " in *" $repo "*) fail "repo $repo twice" ;; esac
  seen="$seen $repo"
done <<<"$list"
# the host: github.com, or a file:// base only for the self test; any other value is red (a step that wrote GITHUB_ENV earlier in the job must not redirect the org proof to another host)
base="${FS_CI_SHEET_BASE:-https://github.com}"
case "$base" in https://github.com) ;; file://*) [ "${FS_CI_SHEET_SELFTEST:-}" = 1 ] || fail "a file:// FS_CI_SHEET_BASE is for the self test only (FS_CI_SHEET_SELFTEST=1)" ;; *) fail "FS_CI_SHEET_BASE is neither https://github.com nor a file:// base of the self test" ;; esac
[ -n "${RUNNER_TEMP:-}" ] || fail "RUNNER_TEMP is not set (the proof clones never go to /tmp)"
wd="$(cd "${WD:-.}" && pwd)"
target="$(dirname "$wd")"
# ../<repo> must lie OUTSIDE the git work tree of the run (a working-directory subfolder would put it inside the checkout)
if git -C "$target" rev-parse --show-toplevel >/dev/null 2>&1; then fail "the target folder $target lies inside a git work tree (a working-directory subfolder?)"; fi
work="$RUNNER_TEMP/ci-sheet-repos.$$"; mkdir -p "$work"
trap 'rm -rf "$work"' EXIT # the proof clones are gone on every exit, red included
while IFS= read -r e; do
  repo="${e#FreeSynergy-Net/}"; repo="${repo%@*}"; sha="${e##*@}"
  [ ! -e "$target/$repo" ] || fail "$target/$repo exists already"
  clone="$work/proof-$repo"
  git clone --quiet --bare --filter=blob:none --no-checkout "$base/FreeSynergy-Net/$repo.git" "$clone" || fail "cannot clone FreeSynergy-Net/$repo"
  git -C "$clone" cat-file -e "$sha^{commit}" 2>/dev/null || fail "$sha is no commit of FreeSynergy-Net/$repo (a commit of a fork or a sha that is not pushed)"
  [ -n "$(git -C "$clone" for-each-ref --contains "$sha" refs/heads/ | head -n 1)" ] || fail "$sha of FreeSynergy-Net/$repo is on no branch of that repo"
  mkdir -p "$target/$repo"
  git -C "$target/$repo" init --quiet
  git -C "$target/$repo" -c protocol.version=2 fetch --quiet --depth 1 "$base/FreeSynergy-Net/$repo.git" "$sha" || fail "cannot fetch $sha of FreeSynergy-Net/$repo"
  git -C "$target/$repo" -c advice.detachedHead=false checkout --quiet FETCH_HEAD
  echo "sheet repo $repo at $sha -> $target/$repo"
done <<<"$list"
rm -rf "$work"
