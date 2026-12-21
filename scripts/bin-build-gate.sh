#!/usr/bin/env bash
# Pattern: none. Step `bin-build` of scripts/gates.sh: every binary crate builds with default features only (data: configs/bin-build/platforms.toml); the tool is crates/fs-bin-build.
#   bash scripts/bin-build-gate.sh <repo root>
# The tool is built from THIS checkout with --locked, the rows come from it too. rc 0 green, 1 a crate does not build, 2 NOT RUN (never green).
set -uo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd "${1:?usage: bin-build-gate.sh <repo root>}" && pwd)"
lock=(--locked); [ "${FS_GATES_LOCK_MODE:-}" = library ] && lock=() # library mode (set by gates.sh only: no committed lock)
made=""; [ -e "$root/Cargo.lock" ] || made=1
trap 'if [ -n "$made" ]; then rm -f "$root/Cargo.lock"; fi' EXIT # a lock this run made is not left behind
tool="$(cd "$here/.." && cargo build --locked --quiet -p fs-bin-build --message-format=json | sed -n 's/.*"executable":"\([^"]*fs-bin-build[^"]*\)".*/\1/p')"
[ -x "$tool" ] || { echo "bin-build gate NOT RUN: fs-bin-build could not be built" >&2; exit 2; }
"$tool" "$root" --conf "$here/../configs/bin-build/platforms.toml" ${lock[@]+"${lock[@]}"}
