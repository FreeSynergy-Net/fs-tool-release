#!/usr/bin/env bash
# Pattern: none (short caller). Step `package-probe` before a module tag (ff-and-tag): the SAME `fs-blueprint package module` the release package jobs run, on a throw-away dummy binary, so a missing metainfo.xml / catalog/settings.toml / texts file is red BEFORE the tag (fs-module-table v0.0.1 and v0.0.2 were tagged dead).
#   bash scripts/module-package-probe.sh <module repo checkout> [fs-blueprint binary]   (needs a built fs-blueprint on PATH or as 2nd argument)
set -euo pipefail
repo=$(cd "${1:?usage: module-package-probe.sh <module repo checkout> [fs-blueprint]}" && pwd); bp=${2:-$(command -v fs-blueprint || true)}; [ -x "${bp:-/nonexistent}" ] || { echo "module-package-probe RED: fs-blueprint not found (build it or pass it as 2nd argument)"; exit 1; }
name=${repo##*/}; name=${name#fs-module-}   # the host module name, as the plan gives it (not the repo name)
d=${FS_PROBE_DIR:-/srv/FreeSynergy/.scratch/probe}; mkdir -p "$d"; w=$(mktemp -d "$d/run.XXXXXX"); trap 'rm -rf "$w"' EXIT
# module data mode: ONE answer, the tool's (`commands --sheet`, rc 0 = a sheet module, 2 = refused); a sheet module has no binary and its version is the <release> of metainfo.xml
sheet=$("$bp" commands --sheet "$repo") && rc=0 || rc=$?
if [ "$rc" = 2 ]; then echo "module-package-probe RED: $sheet"; exit 1; fi
if [ "$rc" = 0 ]; then
  v=$(printf '%s' "$sheet" | sed -n 's/.*"version":"\([^"]*\)".*/\1/p')
  (cd "$repo" && "$bp" package module . --name "$name" --pkg-version "$v" --out "$w/out") && echo "module-package-probe GREEN: $repo packs (sheet module)"
  exit 0
fi
cp /usr/bin/true "$w/bin"
(cd "$repo" && "$bp" package module . --name "$name" --pkg-version 0.0.0 --binary "$w/bin" --arch x86_64 --out "$w/out") && echo "module-package-probe GREEN: $repo packs"
