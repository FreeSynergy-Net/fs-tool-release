#!/usr/bin/env bash
# Pattern: none (short caller). The per-repo test cfg of scripts/gates.sh (steps `cfg-test` and `cfg-clippy`): for a repo that data/test-cfg.toml lists, the SAME test or clippy
# command runs once more with `--cfg <name>` appended to RUSTFLAGS, in its own target dir, and with FS_TEST_CFG=<name> set (one row of the repo asserts that the cfg is on, so kit rows are
# never silently empty). The cfg is on in this process only: the normal test leg is untouched. A repo that is not listed, and a tag run, are skipped with a `test-cfg gate: nothing to run:` line (never on in a
# release leg). Names come from the tool data only (regex, no duplicates; a bad file is rc 2); a RUSTFLAGS the caller already carries stays and the cfg is appended after it;
# CARGO_ENCODED_RUSTFLAGS is refused (two ways to say the same thing).
#   bash scripts/test-cfg-gate.sh <test|clippy> <repo checkout> [--repo OWNER/NAME] [--data FILE] -- <arguments of test-gate.sh (test) or cargo clippy (clippy)>
set -uo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
mode="${1:-}"; root="${2:-}"; shift 2 2>/dev/null || { echo "test-cfg gate: usage: test-cfg-gate.sh <test|clippy> <checkout> ... -- <args>" >&2; exit 2; }
[ "$mode" = test ] || [ "$mode" = clippy ] || { echo "test-cfg gate REFUSED: mode must be test or clippy" >&2; exit 2; }
repo="${GITHUB_REPOSITORY:-}"; data="$here/../data/test-cfg.toml"
while [ $# -gt 0 ] && [ "$1" != -- ]; do
  case "$1" in --repo) repo="${2:-}"; shift 2;; --data) data="${2:-}"; shift 2;; *) echo "test-cfg gate REFUSED: unknown option $1" >&2; exit 2;; esac
done
[ "${1:-}" = -- ] && shift
[ -n "$repo" ] || repo="$(git -C "$root" remote get-url origin 2>/dev/null | sed -E 's#.*github.com[:/]##; s#\.git$##')"
cfgs="$(python3 -I - "$data" "$repo" <<'PY'
import re, sys, tomllib
path, repo = sys.argv[1:3]
try:
    with open(path, "rb") as f:
        doc = tomllib.load(f)
except (OSError, tomllib.TOMLDecodeError) as e:
    print(f"test-cfg gate: {path}: {e}", file=sys.stderr); sys.exit(2)
seen, out = set(), []
for c in doc.get("cfg", []):
    name, repos = c.get("name", ""), c.get("repos", [])
    if not re.fullmatch(r"[a-z][a-z0-9_]{0,63}", name) or name in seen or not isinstance(repos, list) or not all(isinstance(r, str) for r in repos):
        print(f"test-cfg gate: bad or repeated entry {name!r} in {path}", file=sys.stderr); sys.exit(2)
    seen.add(name)
    if repo in repos:
        out.append(name)
print("\n".join(out))
PY
)" || exit 2
if [ -z "$cfgs" ]; then echo "test-cfg gate: nothing to run, ${mode}-cfg (repo ${repo:-unknown} is not listed in data/test-cfg.toml)"; exit 0; fi
case "${GITHUB_REF:-}" in refs/tags/*) echo "test-cfg gate: nothing to run, ${mode}-cfg (tag run: the cfg is never on in a release leg)"; exit 0;; esac
[ -z "${CARGO_ENCODED_RUSTFLAGS:-}" ] || { echo "test-cfg gate REFUSED: CARGO_ENCODED_RUSTFLAGS is set (the cfg is appended to RUSTFLAGS only)" >&2; exit 2; }
base="${RUNNER_TEMP:-${FS_TEST_CFG_DIR:-}}"
[ -n "$base" ] || { echo "test cfg gate NOT RUN: set RUNNER_TEMP or FS_TEST_CFG_DIR (a folder below /srv/FreeSynergy/.scratch, never /tmp) for the own target dir" >&2; exit 64; }
rc=0
for cfg in $cfgs; do
  echo "test-cfg gate: $mode leg with --cfg $cfg (own target dir $base/target-cfg-$cfg)"
  cd "$root" || exit 2
  if [ "$mode" = test ]; then cmd=(bash "$here/test-gate.sh" "$@"); else cmd=(cargo clippy "$@"); fi
  env RUSTFLAGS="${RUSTFLAGS:+$RUSTFLAGS }--cfg $cfg" CARGO_TARGET_DIR="$base/target-cfg-$cfg" FS_TEST_CFG="$cfg" "${cmd[@]}" || rc=$?
done
exit "$rc"
