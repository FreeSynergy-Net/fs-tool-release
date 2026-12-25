#!/usr/bin/env bash
# Pattern: none (test). Self test of the pointer probe (scripts/rename_lib/probe.py): a BREAKING step of the new crate removes public paths on purpose, so the paths the compiler
# refuses are listed as deliberate breaks and the rest must still compile; a step that is not breaking keeps every removal red. A fake `cargo` on PATH answers `semver-checks` (the path list)
# and `check` (one refused path), so the loop is run for real. Also: the version rule, workspace-inherited versions, the diagnostic parser.
#   bash scripts/test_probe_breaking.sh      (needs bash and python3; no network, no real cargo)
set -uo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
tmp="$(mktemp -d "${TEST_TMPDIR:-${TMPDIR:-/tmp}}/probe-breaking.XXXXXX")" || { echo "FAIL no temp folder"; exit 1; }
trap 'rm -rf "$tmp"' EXIT
fails=0
ok() { echo "ok   $1"; }
bad() { echo "FAIL $1"; fails=$((fails + 1)); }

mkdir -p "$tmp/bin" "$tmp/base" "$tmp/new" "$tmp/ptr" "$tmp/work"
printf '[package]\nname = "old-crate"\nversion = "0.5.2"\n' >"$tmp/base/Cargo.toml"
printf '[workspace.package]\nversion = "0.6.0"\n' >"$tmp/Cargo.toml"
printf '[package]\nname = "new-crate"\nversion.workspace = true\n' >"$tmp/new/Cargo.toml"
cat >"$tmp/bin/cargo" <<'F'
#!/usr/bin/env bash
# fake cargo: `semver-checks` lists three removed functions; `check` refuses the path `gone` while the file still has it
if [ "$1" = "semver-checks" ]; then
  echo "--- failure function_missing: pub function removed or renamed ---"; echo "Failed in:"
  echo "    function old_crate::kept, previously in file src/lib.rs:1"
  echo "    function old_crate::gone, previously in file src/lib.rs:2"
  echo "    function old_crate::also_kept, previously in file src/lib.rs:3"
  exit 1
fi
if [ "$1" = "check" ]; then
  if grep -q 'old_crate::gone' src/lib.rs; then
    n=$(grep -n 'old_crate::gone' src/lib.rs | head -1 | cut -d: -f1)
    printf '{"reason":"compiler-message","message":{"level":"error","rendered":"error[E0432]: unresolved import `old_crate::gone`\\n","spans":[{"file_name":"src/lib.rs","line_start":%s,"is_primary":true}]}}\n' "$n"
    exit 101
  fi
  exit 0
fi
exit 0
F
chmod +x "$tmp/bin/cargo"
run() { PATH="$tmp/bin:$PATH" python3 -I - "$here" "$tmp" "$1" <<'PY'
import sys
sys.path.insert(0, sys.argv[1])
from rename_lib.probe import run_probe, breaking_step, version_of, failed_items, without_items
tmp, which = sys.argv[2], sys.argv[3]
if which == "units":
    assert breaking_step("0.5.2", "0.6.0") and not breaking_step("0.5.2", "0.5.3") and breaking_step("1.2.3", "2.0.0") and not breaking_step("1.2.3", "1.3.0")
    assert not breaking_step("0.6.0", "0.5.0") and not breaking_step(None, "0.6.0")
    assert version_of(tmp + "/new") == "0.6.0" and version_of(tmp + "/base") == "0.5.2"
    src = "use old_crate::kept as _p0;\nuse old_crate::gone as _p1;\nfn _id1() {}\nuse old_crate::also_kept as _p2;\n"
    diag = '{"reason":"compiler-message","message":{"level":"error","spans":[{"file_name":"src/lib.rs","line_start":2,"is_primary":true}]}}\nnot json\n'
    assert failed_items(diag, src) == {1}, failed_items(diag, src)
    assert without_items(src, {1}) == "use old_crate::kept as _p0;\nuse old_crate::also_kept as _p2;\n"
    print("UNITS-OK")
else:
    if which == "notbreaking":
        open(tmp + "/Cargo.toml", "w").write('[workspace.package]\nversion = "0.5.3"\n')
    ok, lines = run_probe(tmp + "/work", "old-crate", "new-crate", tmp + "/ptr", tmp + "/new", tmp + "/base", [], None)
    print("RESULT", ok, " | ".join(lines))
PY
}
[ "$(run units 2>&1 | tail -1)" = "UNITS-OK" ] && ok "version rule, inherited version, parser, line removal" || bad "units: $(run units 2>&1 | tail -2)"
r=$(run breaking 2>&1 | tail -1)
case "$r" in "RESULT True probe old-crate: 2 paths"*"1 path(s) removed by the breaking step 0.5.2 -> 0.6.0: gone"*) ok "breaking step: the refused path is a deliberate break, the others compile" ;; *) bad "breaking: $r" ;; esac
r=$(run notbreaking 2>&1 | tail -1)
case "$r" in "RESULT False red: probe old-crate: 3 paths"*"E0432"*) ok "not a breaking step: the removed path stays red and the error is readable" ;; *) bad "notbreaking: $r" ;; esac
[ "$fails" -eq 0 ] && echo "test_probe_breaking: all ok" || { echo "test_probe_breaking: $fails failed"; exit 1; }
