#!/usr/bin/env bash
# Pattern: none. The light gate of the semver check (CLAUDE.md section 6): prints `true` when EVERY file the head changed against the landing base is exactly `CHECKLIST.md`,
# else `false` (fail closed: an unreadable history, an empty list or anything else is `false`).
#   light-gate.sh <source dir>
# The base is the MERGE BASE of HEAD with origin/main (the landing base), never the `before` of the push: a code commit pushed earlier followed by a checklist-only push
# must not turn the last run green for a head that changed code against main. A shallow checkout (depth 1) is deepened until the merge base exists.
set -uo pipefail
src="${1:?usage: light-gate.sh <source dir>}"
g() { git -C "$src" "$@"; }
if [ "$(g rev-parse --is-shallow-repository 2>/dev/null)" = true ]; then
  g fetch --quiet --no-tags --unshallow origin 2>/dev/null || g fetch --quiet --no-tags --depth=2147483647 origin 2>/dev/null || true
fi
g fetch --quiet --no-tags origin main:refs/remotes/origin/main 2>/dev/null || true
files="$(g diff --name-only origin/main...HEAD 2>/dev/null)" || files=""
if [ -n "$files" ] && ! grep -qvx 'CHECKLIST\.md' <<<"$files"; then echo true; else echo false; fi
