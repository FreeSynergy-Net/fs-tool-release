#!/usr/bin/env bash
# Pattern: none. Step `doors` of scripts/gates.sh: the guarded doors (settings writes, run seats) only where configs/doors/allow.toml says so; the tool is crates/fs-door-check, the list configs/doors/clippy.toml; test-only features (configs/doors/features.toml) only in dev-dependencies.
#   bash scripts/doors-gate.sh <repo root> [-p <package>]...
# The tool is built from THIS checkout with --locked, the list and the exceptions come from it too: nothing of the repo under test chooses them. rc 0 green, 1 findings, 2 NOT RUN (never green).
set -uo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd "${1:?usage: doors-gate.sh <repo root>}" && pwd)"
shift
lock=(--locked); [ "${FS_GATES_LOCK_MODE:-}" = library ] && lock=() # library mode (set by gates.sh only: no committed lock)
made=""; [ -e "$root/Cargo.lock" ] || made=1
trap 'if [ -n "$made" ]; then rm -f "$root/Cargo.lock"; fi' EXIT # a lock this run made is not left behind
tool="$(cd "$here/.." && bash "$here/tool-cargo.sh" build --locked --quiet -p fs-door-check --message-format=json | sed -n 's/.*"executable":"\([^"]*fs-door-check[^"]*\)".*/\1/p')"
[ -x "$tool" ] || { echo "doors gate NOT RUN: fs-door-check could not be built" >&2; exit 2; }
"$tool" "$root" --conf "$here/../configs/doors" ${lock[@]+"${lock[@]}"} "$@"
