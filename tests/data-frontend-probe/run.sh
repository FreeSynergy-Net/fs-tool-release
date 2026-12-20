#!/usr/bin/env bash
# Pattern: none (test caller). The release path of kind `data` WITH a frontend, with the REAL plan.py, package.sh/package_blueprint.sh and fs-blueprint (no stubs; tests/packaging/kinds.sh has the stubs) and WITHOUT a tag:
# two RPMs come out (fs-probe + fs-frontend-probe-board, both of the tag version) and are read back with rpm -qp. The data twin of tests/module-probe/run.sh.
# Needs fs-blueprint, jq, rpm, python3 on PATH. Optional: REPOSITORY_DIR = a clone of FreeSynergy-Net/Repository -> its gate unowned-dirs.sh runs on exactly these two RPM + freesynergy-filesystem (else said out loud: not run).
# DIST_OUT=DIR keeps the two RPMs there (for tests/data-frontend-probe/container.sh). The rest (dnf in a Fedora 45 container, createrepo gate) is container.sh.
set -euo pipefail
root=$(cd "$(dirname "$0")/../.." && pwd); here=$root/tests/data-frontend-probe
cd "$here"; rm -rf dist; out=$(mktemp); runner_tmp=$(mktemp -d)
trap 'rm -rf "$out" "$runner_tmp" "$here/dist"' EXIT
fail() { echo "data-frontend-probe: RED: $*" >&2; exit 1; }
plan() { # TAG -> the plan JSON of the real plan.py for kind data
  : >"$out"; env TAG="$1" NAME=probe KIND=data BINARIES="" LINUX_TARGETS=x86_64 WINDOWS_TARGETS="" MACOS=false GITHUB_OUTPUT="$out" python3 -I "$root/actions/plan/plan.py" >/dev/null
  sed -n 's/^plan=//p' "$out"
}
package() { # PLAN -> runs package.sh of the Linux job (its own output goes to the caller: the mutant check reads the die text)
  PLAN=$1 ARCH=x86_64 TRIPLE=x86_64-unknown-linux-gnu RUNNER_TEMP=$runner_tmp GITHUB_WORKSPACE="$here" bash "$root/actions/package-linux/package.sh"
}
PLAN=$(plan v0.1.1); [[ "$(jq -r .kind <<<"$PLAN")" == data ]] || fail "plan kind"
package "$PLAN" >/dev/null
prog=$(find dist -name 'fs-probe-0.1.1-*.rpm'); fe=$(find dist -name 'fs-frontend-probe-board-0.1.1-*.rpm')
[[ -n "$prog" && -n "$fe" && "$(find dist -name '*.rpm' | wc -l)" == 2 ]] || fail "dist must hold exactly the program RPM and the frontend RPM of 0.1.1: $(ls dist)"
# D-2: the same two packages as debs (plan rpm,deb), named <name>_<version>-<release>_all.deb; the virtual RPM capability fs-frontend(probe) is the deb virtual package fs-frontend-probe
[[ -n "$(find dist -name 'fs-probe_0.1.1-1_all.deb')" && -n "$(find dist -name 'fs-frontend-probe-board_0.1.1-1_all.deb')" && "$(find dist -name '*.deb' | wc -l)" == 2 ]] || fail "dist must hold exactly the two debs of 0.1.1: $(ls dist)"
q() { rpm -qp "$@"; }
[[ "$(q --qf '%{NAME} %{VERSION} %{ARCH}' "$prog")" == "fs-probe 0.1.1 noarch" ]] || fail "program RPM name/version/arch"
[[ "$(q --qf '%{NAME} %{VERSION} %{ARCH}' "$fe")" == "fs-frontend-probe-board 0.1.1 noarch" ]] || fail "frontend RPM name/version/arch"
q --provides "$fe" | grep -qx 'fs-frontend(probe) = 0.1.1' || fail "frontend lacks Provides: fs-frontend(probe) = 0.1.1"
q --requires "$fe" | grep -qx 'fs-probe >= 0.1.1' || fail "frontend lacks Requires: fs-probe >= 0.1.1"
q --recommends "$prog" | grep -qx 'fs-frontend-probe-board >= 0.1.1' || fail "program RPM lacks Recommends: fs-frontend-probe-board >= 0.1.1 (recommended = true)"
q --recommends "$fe" | grep -q . && fail "the frontend RPM must recommend nothing"
# layout: the same layout file may lie in both packages (until N3) but never at the SAME path (a file conflict at install); every file path appears in one package only
# directories are not files: rpm -qpl lists them too, so ask for the file list with modes and compare regular files only
comm -12 <(q --qf '[%{FILEMODES:perms} %{FILENAMES}\n]' "$prog" | grep '^-' | sort) <(q --qf '[%{FILEMODES:perms} %{FILENAMES}\n]' "$fe" | grep '^-' | sort) >"$out"
[[ ! -s "$out" ]] || fail "both packages own the same file (conflict at install): $(cat "$out")"
q -l "$fe" | grep -qx '/usr/share/freesynergy/frontends/probe/forms/board.toml' || fail "frontend RPM lacks its layout forms/board.toml"
q -l "$fe" | grep -q '/usr/share/freesynergy/frontends/probe/.*metainfo.xml' || fail "frontend RPM lacks its manifest"
q -l "$prog" | grep -q '/usr/share/freesynergy/programs/probe/' || fail "program RPM lacks /usr/share/freesynergy/programs/probe/"
q -l "$prog" | grep -qx '/usr/share/freesynergy/programs/probe/catalog/settings.toml' || fail "program RPM lacks catalog/settings.toml"
echo "== program RPM"; q --provides --requires --recommends "$prog" | sed 's/^/  /'; echo "== frontend RPM"; q --provides --requires --recommends "$fe" | sed 's/^/  /'
# version mutant: the tag names another version than the blueprint -> the packager must stop, never publish a wrong version
rm -rf dist; PLAN2=$(plan v0.1.2); mrc=0; { package "$PLAN2"; } >"$out" 2>&1 || mrc=$?
[[ $mrc -ne 0 ]] || fail "a tag of another version than the blueprint passed (v0.1.2 against 0.1.1)"
grep -q 'is not of version 0.1.2' "$out" || fail "the packager stopped, but not on the version check: $(tail -3 "$out")"
rm -rf dist; package "$PLAN" >/dev/null
if [[ -n "${DIST_OUT:-}" ]]; then rm -rf "$DIST_OUT"; mkdir -p "$DIST_OUT"; cp dist/*.rpm "$DIST_OUT/"; fi
# repository gate: unowned-dirs.sh over exactly these two RPM + freesynergy-filesystem (the one package both Require)
if [[ -n "${REPOSITORY_DIR:-}" ]]; then
  gd=$(mktemp -d); cp dist/*.rpm "$gd/"; fs-blueprint package filesystem --out "$gd" >/dev/null
  un=$(bash "$REPOSITORY_DIR/scripts/unowned-dirs.sh" "$gd"); rm -rf "$gd"
  [[ -z "$un" ]] || fail "unowned-dirs.sh: $un"
  echo "unowned-dirs: empty (two RPM + freesynergy-filesystem)"
else echo "unowned-dirs: NOT RUN (REPOSITORY_DIR not set)"; fi
echo "data-frontend-probe: ok ($(basename "$prog"), $(basename "$fe"))"
