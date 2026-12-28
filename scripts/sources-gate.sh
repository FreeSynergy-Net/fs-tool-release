#!/usr/bin/env bash
# Pattern: none. Step `sources` of scripts/gates.sh in library mode: the supply-chain rule a lock would otherwise carry: `fs-ci check-sources --kind library --mode block` (gates 1 to 3).
#   bash scripts/sources-gate.sh <repo root>
# Gate 1 reads a Cargo.lock: there is none committed, so the one cargo made is used, or made HERE (`cargo generate-lockfile`, the same resolution as the build; gates.sh deletes it at the end): no hidden order dependency.
# FS_CI_BIN = a built fs-ci (tests, local); IGNORED in GitHub Actions (an env: of the caller must not turn the step green without a run). Otherwise fs-ci is built from THIS checkout WITH --locked (a tool
# with a committed lock). FS_GATES_ALLOW_SOURCES = path of allowed-sources.txt of fs-crates (optional). A missing binary or a failed build is red, never skipped.
set -uo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd "${1:?usage: sources-gate.sh <repo root>}" && pwd)"
allow=(); [ -z "${FS_GATES_ALLOW_SOURCES:-}" ] || allow=(--allow "$FS_GATES_ALLOW_SOURCES")
bin="${FS_CI_BIN:-}"
if [ -n "$bin" ] && [ -n "${GITHUB_ACTIONS:-}" ]; then echo "gates: FS_CI_BIN ignored in GitHub Actions (fs-ci is built from the action checkout)"; bin=""; fi
echo "gates: library mode, supply-chain rule: fs-ci check-sources --kind library --mode block (no committed Cargo.lock carries it)"
made=""
if [ ! -e "$root/Cargo.lock" ]; then (cd "$root" && cargo generate-lockfile) || { echo "sources gate FAILED: no Cargo.lock could be made for gate 1" >&2; exit 1; }; made=1; fi
trap 'if [ -n "$made" ]; then rm -f "$root/Cargo.lock"; fi' EXIT # a lock this script made is not left behind (gates.sh also removes its own; a run on its own, e.g. a nachpruefung line, must not dirty the tree)
if [ -n "$bin" ]; then "$bin" check-sources "$root" --kind library --mode block "${allow[@]}"; exit $?; fi
cd "$here/.." && bash "$here/tool-cargo.sh" run --locked --quiet -p fs-tool-ci -- check-sources "$root" --kind library --mode block "${allow[@]}"
