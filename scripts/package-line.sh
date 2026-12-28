#!/usr/bin/env bash
# Pattern: none. Step `package-line` of scripts/gates.sh in LIBRARY MODE only (never lock/program): `cargo package --no-verify -p <all publishable packages> --allow-dirty --target-dir <own>` in ONE call, the call of
# crates/fs-crate-index/src/publish.rs (`package`), so "no matching package named X found" (>= 2 packages without `publish = ["freesynergy"]`, as fs-components v0.1.1) is red on the branch, not at the tag.
#   bash scripts/package-line.sh <repo root>
# Publishable = `publish` null (any registry; also red by gate 4) or naming `freesynergy` (cargo metadata --no-deps); `publish = false` is left out. All of them in one call = one line: the allow list of fs-crates
# (which packages form a line) is NOT read here (honest limit: a repo with two lines is packaged as one; harmless, the call only needs the overlay). No publishable package = a line `gates-skipped:`, rc 0.
# Limit: ONE package without the field is NOT found here (no overlay is needed for it, cargo package stays green): only gate 4 of `check-sources` catches that. Runs only where the lock rule says `library`
# (no tracked Cargo.lock): a repo with a lock + binary (fs-components) is not covered (card C4 in FEATURES-OPEN.md).
# --no-verify: no build (the pull job verifies). Metadata that cannot be listed or read (cargo metadata fails, jq missing or fails, not JSON, no `packages`) is red, never `gates-skipped`: an error is read into a variable and its rc checked.
set -uo pipefail
root="$(cd "${1:?usage: package-line.sh <repo root>}" && pwd)"
# patch mode (FS_CI_PATCH_MODE=1, scripts/ci-patch.sh, unreviewed branches only): the siblings of a workspace that was never published are not in the index, so `cargo package` cannot judge it; the gate says so in words and counts as neither green nor red. main and tags run it in full.
if [ "${FS_CI_PATCH_MODE:-}" = 1 ]; then
  # the word alone is not trusted: the skip holds only on an unreviewed branch (GITHUB_REF), anywhere else the variable is red
  case "${GITHUB_REF:-}" in
    refs/heads/unreviewed/*) echo "gates-skipped: package-line (NOT RUN in patch mode: the workspace siblings are not in the index; the tag and release legs run it)"; exit 0 ;;
    *) echo "package-line FAILED: FS_CI_PATCH_MODE=1 outside an unreviewed/* branch (GITHUB_REF='${GITHUB_REF:-}'): the gate is not skipped there" >&2; exit 1 ;;
  esac
fi
command -v jq >/dev/null 2>&1 || { echo "package-line FAILED: jq is missing, the packages cannot be listed" >&2; exit 1; }
meta="$(cd "$root" && cargo metadata --no-deps --format-version 1)" || { echo "package-line FAILED: cargo metadata failed" >&2; exit 1; }
names="$(printf '%s' "$meta" | jq -r '.packages | map(select(.publish == null or (.publish | index("freesynergy"))) | .name) | .[]')" || { echo "package-line FAILED: the metadata could not be read (jq failed)" >&2; exit 1; }
mapfile -t pkgs <<<"$names"; [ -n "$names" ] || pkgs=()
if [ "${#pkgs[@]}" -eq 0 ]; then echo "gates-skipped: package-line (no publishable package)"; exit 0; fi
args=(); for p in "${pkgs[@]}"; do args+=(-p "$p"); done
td="$(mktemp -d "${TMPDIR:-/tmp}/package-line.XXXXXX")" || { echo "package-line FAILED: no target dir" >&2; exit 1; }
trap 'rm -rf "$td"' EXIT
echo "gates: package-line: cargo package --no-verify ${args[*]} --allow-dirty (one line: ${pkgs[*]})"
cd "$root" && cargo package --no-verify "${args[@]}" --allow-dirty --target-dir "$td"
