#!/usr/bin/env bash
# Pattern: none (test). Self test of scripts/ci-patch.sh (the step `Patch by sha` of actions/setup-rust), run as the runner does
# in a made-up workspace, RUNNER_TEMP and GITHUB_ENV, against a local "GitHub" (bare repos under FreeSynergy-Net/, file:// through FS_CI_PATCH_BASE).
# Green: no file; a valid file on an unreviewed branch (job-own CARGO_HOME written, FS_CI_PATCH_MODE set, a tracked Cargo.lock taken away).
# Red (rc 1, GITHUB_ENV empty): the file on main or a tag, a foreign index, a git url outside FreeSynergy-Net, a branch name or short sha as rev, a sha that no branch of the org repo contains,
# an unknown table, a path, a crate twice (- and _), more than 32 crates.
#   bash scripts/test_check_ci_patch.sh
set -uo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
repo="$(cd "$here/.." && pwd)"
base="${TEST_TMPDIR:-${TMPDIR:-$repo/tmp}}"; mkdir -p "$base"
tmp="$(mktemp -d "$base/ci-patch.XXXXXX")"
trap 'rm -rf "${tmp:?}"' EXIT
fails=0
ok() { echo "ok   $1"; }
bad() { echo "FAIL $1"; fails=$((fails + 1)); }
script="$repo/scripts/ci-patch.sh"
[ -s "$script" ] || { echo "FAIL no scripts/ci-patch.sh"; exit 1; }
export GIT_AUTHOR_NAME=t GIT_AUTHOR_EMAIL=t@example.org GIT_COMMITTER_NAME=t GIT_COMMITTER_EMAIL=t@example.org
# the local "GitHub": one org repo with main (commit A) and a branch (commit B on top)
srv="$tmp/srv/FreeSynergy-Net"; mkdir -p "$srv"
git init -q -b main "$tmp/src"; echo a >"$tmp/src/f"; git -C "$tmp/src" add f; git -C "$tmp/src" commit -qm a
SHA="$(git -C "$tmp/src" rev-parse HEAD)"
git -C "$tmp/src" checkout -qb topic; echo b >>"$tmp/src/f"; git -C "$tmp/src" commit -qam b; SHB="$(git -C "$tmp/src" rev-parse HEAD)"
git clone -q --bare "$tmp/src" "$srv/fs-core-registry.git"
# a commit that no branch of the org repo has (what a fork of the network serves by sha)
git -C "$tmp/src" checkout -qb lost; echo c >>"$tmp/src/f"; git -C "$tmp/src" commit -qam c; SHC="$(git -C "$tmp/src" rev-parse HEAD)"
# ws <file text or ->: a fresh git workspace with an optional .fs/ci-patch.toml and a tracked Cargo.lock
ws() {
  rm -rf "${tmp:?}/w" "${tmp:?}/rt"; mkdir -p "$tmp/w/.fs" "$tmp/rt"; : >"$tmp/genv"
  git -C "$tmp/w" init -q; echo lock >"$tmp/w/Cargo.lock"; git -C "$tmp/w" add Cargo.lock
  git -C "$tmp/w" commit -qm init
  [ "$1" = - ] || printf '%s\n' "$1" >"$tmp/w/.fs/ci-patch.toml"
}
# go <ref>: rc in $rc
go() { REF="$1" WD="$tmp/w" RUNNER_TEMP="$tmp/rt" GITHUB_ENV="$tmp/genv" FS_CI_PATCH_BASE="file://$tmp/srv" bash "$script" >"$tmp/out" 2>&1; rc=$?; }
red() { # <name> <ref> <file text>
  ws "$3"; go "$2"
  if [ "$rc" = 1 ] && [ ! -s "$tmp/genv" ]; then ok "red: $1"; else bad "red: $1 (rc $rc, env: $(head -c 80 "$tmp/genv"))"; fi
}
U=refs/heads/unreviewed/x
head='[registries.freesynergy]
index = "https://github.com/FreeSynergy-Net/fs-crates"
[patch.freesynergy]'
entry() { echo "$1 = { git = \"https://github.com/FreeSynergy-Net/fs-core-registry\", rev = \"$2\" }"; }
good="$head
$(entry fs-core-value "$SHA")
$(entry fs-core-code "$SHB")"
ws -; go "$U"
if [ "$rc" = 0 ] && grep -q "nothing to patch" "$tmp/out"; then ok "no file: nothing to patch"; else bad "no file: nothing to patch (rc $rc)"; fi
ws "$good"; go "$U"
cfg="$(sed -n 's/^CARGO_HOME=//p' "$tmp/genv")/config.toml"
if [ "$rc" = 0 ] && grep -q "^fs-core-value = { git = \"https://github.com/FreeSynergy-Net/fs-core-registry\", rev = \"$SHA\" }" "$cfg" && grep -q "^fs-core-code" "$cfg"; then ok "green: valid file writes the job-own config (a commit on main and one on a branch)"; else bad "green: valid file (rc $rc): $(tail -3 "$tmp/out")"; fi
case "$cfg" in "$tmp/rt/"*) ok "green: the config home is under RUNNER_TEMP" ;; *) bad "green: the config home is not under RUNNER_TEMP ($cfg)" ;; esac
grep -q '^FS_CI_PATCH_MODE=1$' "$tmp/genv" && ok "green: FS_CI_PATCH_MODE=1 is exported" || bad "green: FS_CI_PATCH_MODE missing"
if [ ! -e "$tmp/w/Cargo.lock" ] && ! git -C "$tmp/w" ls-files --error-unmatch Cargo.lock >/dev/null 2>&1; then ok "green: the tracked Cargo.lock is taken away in the workspace"; else bad "green: the tracked Cargo.lock stays"; fi
red "file on main" refs/heads/main "$good"
red "file on a tag" refs/tags/v0.1.0 "$good"
red "foreign registry index" "$U" "${good/FreeSynergy-Net\/fs-crates/evil.example\/index}"
red "git url outside the org" "$U" "${good/FreeSynergy-Net\/fs-core-registry/evil\/x}"
red "git url of another host" "$U" "${good//github.com/gitlab.com}"
red "branch name as rev" "$U" "${good/$SHA/main}"
red "short sha as rev" "$U" "${good/$SHA/${SHA:0:7}}"
red "upper-case sha" "$U" "${good/$SHA/${SHA^^}}"
red "sha that is not in the org repo" "$U" "${good/$SHA/0123456789abcdef0123456789abcdef01234567}"
red "commit that no branch of the org repo has" "$U" "$head
$(entry fs-core-value "$SHC")"
red "path patch" "$U" "[patch.freesynergy]
fs-core-value = { path = \"../x\" }"
red "extra key (branch)" "$U" "$head
fs-core-value = { git = \"https://github.com/FreeSynergy-Net/fs-core-registry\", branch = \"main\", rev = \"$SHA\" }"
red "unknown table (build)" "$U" "$good
[build]
rustflags = [\"-C\", \"link-arg=-x\"]"
red "patch of crates-io" "$U" "[patch.crates-io]
serde = { git = \"https://github.com/FreeSynergy-Net/x\", rev = \"$SHA\" }"
red "bad crate name" "$U" "$head
$(entry 'Fs Core' "$SHA")"
red "crate twice (- and _)" "$U" "$head
$(entry fs-core-value "$SHA")
$(entry fs_core_value "$SHA")"
many="$head"; for n in $(seq 1 33); do many="$many
$(entry "fs-crate-$n" "$SHA")"; done
red "more than 32 crates" "$U" "$many"
# Every internal setup-rust ref of the workflows names a commit whose action.yml HAS the step `Patch by sha` (else no job patches at all: a pin on an older sha silently drops the patch).
# Where the history does not hold a sha (a shallow checkout) the row cannot judge and says so locally; with CI set it is red (the lint checkout takes the whole history).
pin_has_step() { git -C "$repo" show "$1:actions/setup-rust/action.yml" 2>/dev/null | grep -q "Patch by sha"; }
refs="$(grep -rhoE 'FreeSynergy-Net/fs-tool-release/actions/setup-rust@[0-9a-f]{40}' "$repo/.github/workflows" | sed 's/.*@//' | sort -u)"
if [ -z "$refs" ]; then bad "no internal setup-rust ref found in the workflows"; fi
for r in $refs; do
  if ! git -C "$repo" cat-file -e "$r^{commit}" 2>/dev/null; then
    if [ -n "${CI:-}" ]; then bad "setup-rust pin ${r:0:8} is not in this clone (CI checks out the whole history)"; else echo "skip setup-rust pin $r: not in this clone (shallow)"; fi
    continue
  fi
  if pin_has_step "$r"; then ok "setup-rust pin ${r:0:8} has the step Patch by sha"; else bad "setup-rust pin ${r:0:8} has NO step Patch by sha"; fi
done
# mutant: a commit from before the step must be seen as without the step
old="$(git -C "$repo" log --format=%H -n 1 --diff-filter=A -- actions/setup-rust/action.yml 2>/dev/null)"
if [ -z "$old" ] && [ -n "${CI:-}" ]; then bad "mutant: no first commit of actions/setup-rust in this clone (CI checks out the whole history)"; fi
if [ -n "$old" ]; then if pin_has_step "$old"; then bad "mutant: the first commit of setup-rust has the step"; else ok "mutant: the first commit of setup-rust has no step (seen)"; fi; fi
if [ "$fails" = 0 ]; then echo "test_check_ci_patch: all ok"; else echo "test_check_ci_patch: $fails failures"; exit 1; fi
