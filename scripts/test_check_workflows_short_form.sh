#!/usr/bin/env bash
# Self test of scripts/check_workflows.py for a folder of shipped flows in the TOML short form (a module's `workflows/`): such a file is
# not read as the structural form, a folder of only short-form files passes, a broken structural file next to them is still an error.
#   bash scripts/test_check_workflows_short_form.sh
set -uo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
tool="$here/check_workflows.py"
mkdir -p "$here/../.test-tmp"; tmp="$(TMPDIR="${TEST_TMPDIR:-$here/../.test-tmp}" mktemp -d)"  # never /tmp (RAM)
trap 'rm -rf "$tmp"; rmdir "$here/../.test-tmp" 2>/dev/null' EXIT
fails=0
ok() { echo "ok   $1"; }
bad() { echo "FAIL $1"; fails=$((fails + 1)); }

short() { # <file>
  cat >"$1" <<'TOML'
[workflow]
name = "object.archive.direct"
profile = "data"
version = "0.0.1"
kind = "Object"
word = "archive"

[[step]]
id = "archive"
call = "archive:0.0.1@fs"
TOML
}

mkdir -p "$tmp/a/run"; cp "$here/../workflows/run/rules.toml" "$tmp/a/run/"
short "$tmp/a/object.archive.direct.toml"
python3 -I "$tool" "$tmp/a" >"$tmp/o" 2>&1; r=$?
[ "$r" -eq 0 ] && grep -q "short form, checked by the short-form reader" "$tmp/o" && ok "a folder of only short-form files passes (rc 0)" || { cat "$tmp/o"; bad "short form only (rc=$r)"; }

mkdir -p "$tmp/b/run"; cp "$here/../workflows/run/rules.toml" "$tmp/b/run/"
short "$tmp/b/x.toml"
printf 'form = "structural"\nnot a toml line\n' >"$tmp/b/broken.toml"
python3 -I "$tool" "$tmp/b" >"$tmp/o" 2>&1; r=$?
[ "$r" -eq 1 ] && ok "a broken structural file next to a short-form file is still an error (rc 1)" || { cat "$tmp/o"; bad "broken next to short (rc=$r)"; }

mkdir -p "$tmp/c/run"; cp "$here/../workflows/run/rules.toml" "$tmp/c/run/"
printf 'form = "structural"\n[workflow]\nname = "x"\n' >"$tmp/c/both.toml"
python3 -I "$tool" "$tmp/c" >"$tmp/o" 2>&1
! grep -q "short form, checked" "$tmp/o" && ok "a file with the structural marker is never taken for the short form" || { cat "$tmp/o"; bad "marker file taken for short form"; }

mkdir -p "$tmp/d"
python3 -I "$tool" "$tmp/d" >"$tmp/o" 2>&1; r=$?
[ "$r" -eq 1 ] && grep -q "no workflow files" "$tmp/o" && ok "an empty folder is still 'no workflow files' (rc 1)" || { cat "$tmp/o"; bad "empty folder (rc=$r)"; }

[ "$fails" -eq 0 ] && echo "all ok" || { echo "$fails failed"; exit 1; }
