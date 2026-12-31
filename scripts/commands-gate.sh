#!/usr/bin/env bash
# Pattern: none. Step `commands` of scripts/gates.sh (module data mode): a module repo whose only source is `commands.toml` (or a hybrid one: sheet/commands.toml beside Cargo crates) (no Cargo.toml, no crate around data,
# no committed generated file) must have a `commands.toml` that `fs-blueprint commands --check` accepts.
#   bash scripts/commands-gate.sh <repo root>
# The tool is built from THIS checkout with --locked (the same way as doors-gate.sh): nothing of the repo under test chooses it. rc 0 green, 1 findings, 2 NOT RUN (never green).
set -uo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd "${1:?usage: commands-gate.sh <repo root>}" && pwd)"
# a pure sheet module has the root commands.toml; a HYBRID module repo (natives: Cargo crates at the root, the sheet in sheet/) is checked the same way (the tool tells them apart: `commands --hybrid`)
[ -f "$root/commands.toml" ] || [ -f "$root/sheet/commands.toml" ] || { echo "commands gate: no commands.toml (or sheet/commands.toml) in $root, nothing to check"; exit 0; }
tool="$(cd "$here/.." && bash "$here/tool-cargo.sh" build --locked --quiet -p fs-blueprint --message-format=json | sed -n 's/.*"executable":"\([^"]*fs-blueprint[^"]*\)".*/\1/p' | tail -1)" # as doors-gate.sh: on Windows the path has backslashes and ends in .exe, so no "/fs-blueprint" end anchor
[ -x "$tool" ] || { echo "commands gate NOT RUN: fs-blueprint could not be built" >&2; exit 2; }
"$tool" commands "$root" --check
