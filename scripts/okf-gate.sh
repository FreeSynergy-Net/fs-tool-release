#!/usr/bin/env bash
# Pattern: none. Step `okf` of scripts/gates.sh: the OKF knowledge bundle of a repo (<root>/knowledge) is checked by crates/fs-okf (spec conformance, types, sources, links, indexes, generated hashes, public text, English names).
#   bash scripts/okf-gate.sh <repo root>
# The tool is built from THIS checkout with --locked, its data (data/okf-forbidden.toml, data/okf-old-stock.tsv, the English-names glossary) comes from it too: the repo under test chooses nothing.
# A repo without knowledge/ has nothing to check (said out loud, rc 0). rc 0 green, 1 findings, 2 NOT RUN (never green).
set -uo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd "${1:?usage: okf-gate.sh <repo root>}" && pwd)"
if [ ! -d "$root/knowledge" ]; then echo "okf gate: no knowledge/ folder in $root, nothing to check"; exit 0; fi
tool="$(cd "$here/.." && cargo build --locked --quiet -p fs-okf --message-format=json | sed -n 's/.*"executable":"\([^"]*fs-okf\)".*/\1/p')"
[ -x "$tool" ] || { echo "okf gate NOT RUN: fs-okf could not be built" >&2; exit 2; }
"$tool" check "$root/knowledge" --data "$here/../data"
