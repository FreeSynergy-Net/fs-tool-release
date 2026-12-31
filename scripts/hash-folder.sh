#!/usr/bin/env bash
# Pattern: none. hash-folder.sh <folder>: the reproducible SHA-256 of a folder (the hash a frozen folder lock holds, see docs/usage.md).
#   Input of the hash: one line per regular file, sorted by relative path (LC_ALL=C): "<relative path>\0<sha256 of the content>\n".
#   Root path, times, permissions and locale do not go in; links are not followed or counted. Output: the hash. rc 2: not a folder.
set -euo pipefail
export LC_ALL=C
dir="${1:?usage: hash-folder.sh <folder>}"
[ -d "$dir" ] || { echo "not a folder: $dir" >&2; exit 2; }
cd "$dir"
find . -type f -printf '%P\0' | sort -z | while IFS= read -r -d '' f; do
  printf '%s\0%s\n' "$f" "$(sha256sum -- "$f" | cut -d' ' -f1)"
done | sha256sum | cut -d' ' -f1
