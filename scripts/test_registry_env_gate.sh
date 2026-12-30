#!/usr/bin/env bash
# Self test of scripts/registry-env-gate.sh: the real repo is green, a line without the variable is red (mutant), a comment line is not looked at.
set -euo pipefail
here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd); root=$(cd "$here/.." && pwd)
fails=0; ok() { echo "ok   $1"; }; bad() { echo "FAIL $1"; fails=$((fails + 1)); }
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
bash "$here/registry-env-gate.sh" "$root" && ok "this repo is green" || bad "this repo is red"
mkdir -p "$tmp/.github/workflows"; cp "$root"/.github/workflows/*.yml "$tmp/.github/workflows/"
sed -Ei '0,/CARGO_REGISTRIES_FREESYNERGY_INDEX=[^ ]* (\$\{FS_NET_RETRY[^}]*\} )?cargo install/s//\1cargo install/' "$tmp/.github/workflows/blueprint-e2e.yml"
if bash "$here/registry-env-gate.sh" "$tmp" 2>/dev/null; then bad "mutant (variable removed) stayed green"; else ok "mutant (variable removed) is red"; fi
# an install of the package fs-ci without the variable is red as well (the CI half of the tool, M3 of the split)
mkdir -p "$tmp/ci/.github/workflows"
printf '      - run: cargo install --git https://github.com/FreeSynergy-Net/fs-tool-release --rev "$REV" --locked --root "$RUNNER_TEMP/x" fs-ci\n' >"$tmp/ci/.github/workflows/c.yml"
if bash "$here/registry-env-gate.sh" "$tmp/ci" 2>/dev/null; then bad "fs-ci install without the variable stayed green"; else ok "fs-ci install without the variable is red"; fi
printf '      # cargo install --git https://github.com/FreeSynergy-Net/fs-release --rev x fs-blueprint\n' >"$tmp/.github/workflows/c.yml"
rm "$tmp/.github/workflows/check.yml"
for f in "$tmp"/.github/workflows/*.yml; do [ "$f" = "$tmp/.github/workflows/c.yml" ] || rm "$f"; done
bash "$here/registry-env-gate.sh" "$tmp" && ok "a comment line is not looked at" || bad "a comment line is red"
[ "$fails" -eq 0 ] && echo "test_registry_env_gate: all ok" || { echo "test_registry_env_gate: $fails failed"; exit 1; }
