#!/usr/bin/env bash
# Pattern: none (test). Self test of the step `Patch by sha` of .github/workflows/check.yml: the run block is cut out of the workflow (awk) and run as the runner does
# (bash -eo pipefail) in a made-up workspace with its own CARGO_HOME. Green: no file, a valid file on an unreviewed branch (config written, a tracked Cargo.lock taken away).
# Red (rc 1, nothing written): the file on main or a tag, a foreign registry index, a git url outside FreeSynergy-Net, a branch name or short sha as rev, an unknown table, a path.
#   bash scripts/test_check_ci_patch.sh
set -uo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
repo="$(cd "$here/.." && pwd)"
base="${TEST_TMPDIR:-${TMPDIR:-$repo/tmp}}"; mkdir -p "$base"
tmp="$(mktemp -d "$base/ci-patch.XXXXXX")"
trap 'rm -rf "$tmp"' EXIT
fails=0
ok() { echo "ok   $1"; }
bad() { echo "FAIL $1"; fails=$((fails + 1)); }
wf="$repo/.github/workflows/check.yml"
awk '
  /^      - name: Patch by sha / { s = 1; next }
  s && /^        run: \|$/ { r = 1; next }
  s && r { if ($0 ~ /^          /) { print substr($0, 11); next } else exit }
' "$wf" >"$tmp/block.sh"
[ -s "$tmp/block.sh" ] || { echo "FAIL no run block for the step Patch by sha"; exit 1; }
SHA=0123456789abcdef0123456789abcdef01234567
# ws <file text or ->: a fresh git workspace with an optional .fs/ci-patch.toml and a tracked Cargo.lock
ws() {
  rm -rf "${tmp:?}/w" "${tmp:?}/home"; mkdir -p "$tmp/w/.fs" "$tmp/home"
  git -C "$tmp/w" init -q; echo lock >"$tmp/w/Cargo.lock"; git -C "$tmp/w" add Cargo.lock
  git -C "$tmp/w" -c user.name=t -c user.email=t@example.org commit -qm init
  [ "$1" = - ] || printf '%s\n' "$1" >"$tmp/w/.fs/ci-patch.toml"
}
# go <ref>: rc in $rc
go() { REF="$1" WD="$tmp/w" CARGO_HOME="$tmp/home" bash -eo pipefail "$tmp/block.sh" >"$tmp/out" 2>&1; rc=$?; }
red() { # <name> <ref> <file text>
  ws "$3"; go "$2"
  if [ "$rc" = 1 ] && [ ! -s "$tmp/home/config.toml" ]; then ok "red: $1"; else bad "red: $1 (rc $rc, config: $(head -c 80 "$tmp/home/config.toml" 2>/dev/null))"; fi
}
U=refs/heads/unreviewed/x
good='[registries.freesynergy]
index = "https://github.com/FreeSynergy-Net/fs-crates"
[patch.freesynergy]
fs-core-value = { git = "https://github.com/FreeSynergy-Net/fs-core-registry", rev = "'$SHA'" }'
ws -; go "$U"
if [ "$rc" = 0 ] && grep -q "nothing to patch" "$tmp/out"; then ok "no file: nothing to patch"; else bad "no file: nothing to patch (rc $rc)"; fi
ws "$good"; go "$U"
if [ "$rc" = 0 ] && grep -q "fs-core-value = { git = \"https://github.com/FreeSynergy-Net/fs-core-registry\", rev = \"$SHA\" }" "$tmp/home/config.toml"; then ok "green: valid file on an unreviewed branch writes the config"; else bad "green: valid file (rc $rc)"; fi
if [ ! -e "$tmp/w/Cargo.lock" ] && ! git -C "$tmp/w" ls-files --error-unmatch Cargo.lock >/dev/null 2>&1; then ok "green: the tracked Cargo.lock is taken away in the workspace"; else bad "green: the tracked Cargo.lock stays"; fi
red "file on main" refs/heads/main "$good"
red "file on a tag" refs/tags/v0.1.0 "$good"
red "foreign registry index" "$U" "${good/FreeSynergy-Net\/fs-crates/evil.example\/index}"
red "git url outside the org" "$U" "${good/FreeSynergy-Net\/fs-core-registry/evil\/x}"
red "git url of another host" "$U" "${good/github.com/gitlab.com}"
red "branch name as rev" "$U" "${good/$SHA/main}"
red "short sha as rev" "$U" "${good/$SHA/0123456}"
red "upper-case sha" "$U" "${good/$SHA/0123456789ABCDEF0123456789ABCDEF01234567}"
red "path patch" "$U" "[patch.freesynergy]
fs-core-value = { path = \"../x\" }"
red "extra key (branch)" "$U" "${good/rev = /branch = \"main\", rev = }"
red "unknown table (build)" "$U" "$good
[build]
rustflags = [\"-C\", \"link-arg=-x\"]"
red "patch of crates-io" "$U" "[patch.crates-io]
serde = { git = \"https://github.com/FreeSynergy-Net/x\", rev = \"$SHA\" }"
red "bad crate name" "$U" "${good/fs-core-value/Fs Core}"
if [ "$fails" = 0 ]; then echo "test_check_ci_patch: all ok"; else echo "test_check_ci_patch: $fails failures"; exit 1; fi
