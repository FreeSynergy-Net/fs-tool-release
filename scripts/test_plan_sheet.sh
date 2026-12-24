#!/usr/bin/env bash
# Pattern: none (test).
# Self test of module data mode in actions/plan/plan.py: kind module + empty binaries + a root commands.toml (no Cargo.toml) = a SHEET plan (no cargo, one noarch Linux job,
# one Windows MSI job, tag = <release> of metainfo.xml); a wrong tag, a missing release, a bad name and the old module without binaries are refused.
#   bash scripts/test_plan_sheet.sh
set -uo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
tmp="$(mktemp -d "${TEST_TMPDIR:-$here/../.test-tmp}.XXXXXX" 2>/dev/null || mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
fails=0
bp="${FS_BLUEPRINT:-$(ls "${CARGO_TARGET_DIR:-$here/../target}/debug/fs-blueprint" 2>/dev/null)}"
[ -x "$bp" ] || { echo "skipped: no built fs-blueprint (cargo build -p fs-blueprint, or FS_BLUEPRINT=path): the plan asks it"; exit 2; }
ok() { echo "ok   $1"; }
bad() { echo "FAIL $1"; fails=$((fails + 1)); }
mk() { mkdir -p "$1"; printf 'module = "demo"\n' >"$1/commands.toml"; printf '<component><releases><release version="%s"/></releases></component>' "$2" >"$1/metainfo.xml"; }
plan() { # <dir> <tag> <name> [binaries]
  : >"$tmp/out"
  env -i PATH="$(dirname "$bp"):$PATH" GITHUB_OUTPUT="$tmp/out" GITHUB_REPOSITORY=O/fs-module-demo TAG="$2" KIND=module NAME="$3" BINARIES="${4:-}" WORKDIR="$1" LINUX_TARGETS=x86_64,aarch64 WINDOWS_TARGETS=x86_64 MACOS=true \
    python3 -I "$here/../actions/plan/plan.py" >"$tmp/log" 2>&1
}
mk "$tmp/ok" 0.0.4
plan "$tmp/ok" v0.0.4 demo; rc=$?
[ "$rc" -eq 0 ] && ok "sheet plan: rc 0" || bad "sheet plan: rc $rc: $(tail -3 "$tmp/log")"
p="$(sed -n 's/^plan=//p' "$tmp/out")"
for q in '.sheet == true' '.kind == "module"' '.binaries == []' '.has_linux == true' '.has_macos == false' '(.linux_matrix | length) == 1' '.windows_formats == "msi"'; do
  jq -e "$q" <<<"$p" >/dev/null 2>&1 && ok "sheet plan: $q" || bad "sheet plan: $q in $p"
done
mkdir -p "$tmp/carrier/crates/x"; cp "$tmp/ok/"* "$tmp/carrier/"; : >"$tmp/carrier/crates/x/lib.rs"
plan "$tmp/carrier" v0.0.4 demo; [ $? -ne 0 ] && grep -q "lib.rs" "$tmp/log" && ok "a carrier crate anywhere: refused by the tool" || bad "a carrier crate anywhere: accepted"
plan "$tmp/ok" v0.0.5 demo; [ $? -ne 0 ] && grep -q "one version" "$tmp/log" && ok "tag differs from metainfo: refused" || bad "tag differs from metainfo: not refused"
plan "$tmp/ok" v0.0.4 fs-demo; [ $? -ne 0 ] && ok "a name with fs-: refused" || bad "a name with fs-: accepted"
plan "$tmp/ok" v0.0.4 3d-figure; [ $? -eq 0 ] && ok "a name that starts with a digit (3d-figure): accepted" || bad "a name that starts with a digit: refused"
plan "$tmp/ok" v0.0.4 -demo; [ $? -ne 0 ] && ok "a name that starts with a dash: refused" || bad "a name that starts with a dash: accepted"
plan "$tmp/ok" v0.0.4 3; [ $? -ne 0 ] && ok "an all-digit name: refused" || bad "an all-digit name: accepted"
mk "$tmp/nometa" 0.0.4; printf '<component/>' >"$tmp/nometa/metainfo.xml"
plan "$tmp/nometa" v0.0.4 demo; [ $? -ne 0 ] && ok "no <release>: refused" || bad "no <release>: accepted"
mkdir -p "$tmp/code"; printf 'module = "demo"\n' >"$tmp/code/commands.toml"; printf '[package]\nname="x"\n' >"$tmp/code/Cargo.toml"
plan "$tmp/code" v0.0.4 demo; [ $? -ne 0 ] && ok "with a Cargo.toml and no binaries: still refused (not a sheet)" || bad "with a Cargo.toml and no binaries: accepted"
# HYBRID repo (natives library, no service binary): root Cargo.toml + the sheet in sheet/ = a sheet plan marked hybrid, tag = <release> of sheet/metainfo.xml
mkh() { mkdir -p "$1/sheet" "$1/crates/x/src"; printf '[workspace]\nmembers = ["crates/x"]\n' >"$1/Cargo.toml"; printf '[package]\nname = "x"\n' >"$1/crates/x/Cargo.toml"; : >"$1/crates/x/src/lib.rs"; mk "$1/sheet" "$2"; }
mkh "$tmp/hyb" 0.0.4
plan "$tmp/hyb" v0.0.4 demo; rc=$?
[ "$rc" -eq 0 ] && ok "hybrid plan: rc 0" || bad "hybrid plan: rc $rc: $(tail -3 "$tmp/log")"
p="$(sed -n 's/^plan=//p' "$tmp/out")"
for q in '.sheet == true' '.hybrid == true' '.blueprint == "sheet/commands.toml"' '.binaries == []' '.has_linux == true' '.has_macos == false' '.windows_formats == "msi"'; do
  jq -e "$q" <<<"$p" >/dev/null 2>&1 && ok "hybrid plan: $q" || bad "hybrid plan: $q in $p"
done
plan "$tmp/hyb" v0.0.5 demo; [ $? -ne 0 ] && grep -q "one version" "$tmp/log" && ok "hybrid: tag differs from sheet/metainfo: refused" || bad "hybrid: tag differs: not refused"
mkh "$tmp/hybcode" 0.0.4; : >"$tmp/hybcode/sheet/lib.rs"
plan "$tmp/hybcode" v0.0.4 demo; [ $? -ne 0 ] && grep -q "lib.rs" "$tmp/log" && ok "hybrid: a .rs file inside sheet/: refused by the tool" || bad "hybrid: a .rs inside sheet/: accepted"
mkh "$tmp/hybroot" 0.0.4; printf 'module = "demo"\n' >"$tmp/hybroot/commands.toml"
plan "$tmp/hybroot" v0.0.4 demo; [ $? -ne 0 ] && ok "a root commands.toml beside the root Cargo.toml: still refused (use sheet/)" || bad "root commands.toml + Cargo.toml: accepted"
plan "$tmp/ok" v0.0.4 demo; p="$(sed -n 's/^plan=//p' "$tmp/out")"; jq -e '.hybrid == false' <<<"$p" >/dev/null 2>&1 && ok "a pure sheet plan says hybrid false" || bad "pure sheet plan hybrid flag: $p"
[ "$fails" -eq 0 ] && echo "test_plan_sheet: all ok" || { echo "test_plan_sheet: $fails failed"; exit 1; }
