#!/usr/bin/env bash
# Pattern: Specification (rows of scripts/index_allow_from_sources.py: only the crates of the asked repo, one line each, exact repo url, bad input is refused).
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd); tool=$here/index_allow_from_sources.py
d=$(mktemp -d "${TMPDIR:-/srv/FreeSynergy/.scratch}/test-allow.XXXXXX"); trap 'rm -rf "$d"' EXIT
cat > "$d/sources.toml" <<'T'
[[crate]]
name = "fs-aaa"
repository = "https://github.com/FreeSynergy-Net/fs-one"

[[crate]]
name = "fs-bbb"
repository = "https://github.com/FreeSynergy-Net/fs-one/"

[[crate]]
name = "fs-ccc"
repository = "https://github.com/FreeSynergy-Net/fs-one-more"

[[crate]]
name = "fs-ddd"
repository = "https://github.com/OtherOrg/fs-one"
T
fail() { echo "FAIL: $*"; exit 1; }
out=$(python3 -I "$tool" "$d/sources.toml" FreeSynergy-Net/fs-one 0.1.0)
[ "$out" = "$(printf 'FreeSynergy-Net/fs-one 0.1.0 fs-aaa\nFreeSynergy-Net/fs-one 0.1.0 fs-bbb')" ] || fail "row 1: only the two crates of exactly this repo, got: $out"
rc=0; python3 -I "$tool" "$d/sources.toml" FreeSynergy-Net/fs-none 0.1.0 >/dev/null || rc=$?; [ "$rc" = 1 ] || fail "row 2: a repo without a line gives rc 1, got $rc"
rc=0; python3 -I "$tool" "$d/sources.toml" FreeSynergy-Net/fs-one v0.1.0 >/dev/null 2>&1 || rc=$?; [ "$rc" = 2 ] || fail "row 3: a version with a leading v is refused, got $rc"
rc=0; python3 -I "$tool" "$d/sources.toml" 'FreeSynergy-Net/fs-one;x' 0.1.0 >/dev/null 2>&1 || rc=$?; [ "$rc" = 2 ] || fail "row 4: a repo with other characters is refused, got $rc"
rc=0; python3 -I "$tool" "$d/missing.toml" FreeSynergy-Net/fs-one 0.1.0 >/dev/null 2>&1 || rc=$?; [ "$rc" = 2 ] || fail "row 5: a missing file is refused, got $rc"
echo "test_index_allow_from_sources: all ok"
