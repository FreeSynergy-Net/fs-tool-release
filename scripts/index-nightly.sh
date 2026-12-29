#!/usr/bin/env bash
# index-nightly.sh <fs-release binary> <tool checkout> <work dir> <site out dir> [<meta out dir>]: the nightly proof of the generated crate repository (R4) and the
# site the deploy takes (R3). Reads only: GH_TOKEN (the run's own read token) asks GitHub, the old index is cloned read-only, nothing is pushed.
#   0. `fs-release index fetch-locks` -> the root and nested Cargo.lock of every live repo (rc 3 = could not ask, anything else red: a missing lock must
#      never make the pruning bigger)
#   1. `fs-release index generate --locks` -> the FILTERED index files + crates-class.tsv + config.json + MANIFEST.sha256 (rc 3 = could not ask: the
#      night does not count). `--served` is the index deployed last (env SERVED_INDEX_DIR; none yet = an empty folder), `--dropped-in` the dropped file
#      stored with it (env DROPPED_IN_FILE; none yet = an empty file). The import triples and the new dropped file go to the meta folder.
#   2. `fs-release index compare --dropped` -> rc 0 only when every row equals the old index (result=equal), except the generated-only rows that
#      data/expected-additions.toml lists with the same checksum and the reference-only rows that the dropped file lists with the reference checksum
#   3. the `.crate` files (imported ones from the old index, attested ones from the downloads of step 1) are copied to crates/<name>/<name>-<vers>.crate
#      INSIDE the site folder, after the list was written: MANIFEST.sha256 covers the index files and config.json, never the `.crate` files
#      (the assembling job of the Repository publish workflow checks the `.crate` files by the index rows).
# The last stdout line is `result=equal|different|red|could-not-ask tool_sha=... old_index_commit=... generated_rows=...`; the exit code is 0 only for equal.
set -euo pipefail
bin=$1 tool=$2 work=$3 site=$4 meta=${5:-$3/meta}
old_url=${OLD_INDEX_URL:-https://github.com/FreeSynergy-Net/fs-crates}
summary=${GITHUB_STEP_SUMMARY:-/dev/null}
mkdir -p "$work"; chmod 700 "$work"; mkdir -p "$meta"
scratch=$work/scratch; mkdir -p "$scratch"; chmod 700 "$scratch"
old=$work/old-index
finish() { echo "result=$1 tool_sha=$tool_sha old_index_commit=$old_sha ${2:-}"; { echo "### index-nightly: $1"; echo "tool $tool_sha, old index $old_sha ${2:-}"; } >>"$summary"; }
tool_sha=$(git -C "$tool" rev-parse HEAD)
old_sha=none
git clone -q --no-tags "$old_url" "$old"
# The comparison is made against EXACTLY the commit of the old index that the import list names (`# source: fs-crates commit <sha>` in data/crate-import.toml):
# versions the old index took after that commit are not imported yet, and the import refresh is its own reviewed head.
import_sha=$({ sed -n 's/^# source: fs-crates commit \([0-9a-f]\{40\}\)$/\1/p' "$tool/data/crate-import.toml" 2>/dev/null || true; } | head -1)
[ -n "$import_sha" ] || { finish red "data/crate-import.toml names no source commit"; exit 1; }
git -C "$old" checkout -q --detach "$import_sha" || { old_sha=$import_sha; finish red "the old index has no commit $import_sha"; exit 1; }
old_sha=$(git -C "$old" rev-parse HEAD)
# the locks of every live repo: no partial folder is ever used (rc 3 = could not ask, the night does not count)
lrc=0; "$bin" index fetch-locks --out "$work/locks" | tee "$work/fetch-locks.out" || lrc=$?
if [ "$lrc" -eq 3 ]; then finish could-not-ask; exit 3; fi
if [ "$lrc" -ne 0 ]; then finish red "fetch-locks failed"; exit 1; fi
# the index that was deployed last and the dropped file stored with it: the first deploy has none, so it passes an empty folder and an empty file
served=${SERVED_INDEX_DIR:-$work/no-served}; dropped_in=${DROPPED_IN_FILE:-$work/no-dropped}
[ -n "${SERVED_INDEX_DIR:-}" ] || mkdir -p "$served"
[ -n "${DROPPED_IN_FILE:-}" ] || : >"$dropped_in"
rc=0
"$bin" index generate --tool-checkout "$tool" --old-index "$old" --scratch "$scratch" --out "$site" --locks "$work/locks" --served "$served" --dropped-in "$dropped_in" --import-triples "$meta/import-triples.toml" --dropped-out "$meta/dropped.tsv" | tee "$work/generate.out" || rc=$?
if [ "$rc" -eq 3 ]; then finish could-not-ask; exit 3; fi
if [ "$rc" -ne 0 ]; then finish red; exit 1; fi
rows=$(grep -E '^result=written' "$work/generate.out" | tail -1 | sed -n 's/.*files=\([0-9]*\).*/\1/p')
[ -s "$tool/data/expected-additions.toml" ] || { finish red "data/expected-additions.toml is missing or empty"; exit 1; }
crc=0; "$bin" index compare "$site" "$old" --additions "$tool/data/expected-additions.toml" --dropped "$meta/dropped.tsv" | tee "$work/compare.out" || crc=$?
if [ "$crc" -ne 0 ] || ! grep -q '^result=equal' "$work/compare.out"; then finish different "$(tail -1 "$work/compare.out")"; exit 1; fi
# The index files are picked by the index LAYOUT (1/<name>, 2/<name>, 3/<c>/<name>, <ab>/<cd>/<name>), never by a deny list: crates-class.tsv, config.json, the
# manifest and the next file a site may hold are no index files, and their lines never reach the reader.
# Only the files the generated index rows name are copied, each checked against the row's cksum (sha256 of the .crate): a download that generate
# refused but left in the scratch folder is never published; a missing file, a wrong checksum, or two files of one name with other bytes is red.
freeze=$({ sed -n 's/^# freeze: fs-crates commit \([0-9a-f]\{40\}\)$/\1/p' "$tool/data/expected-additions.toml" 2>/dev/null || true; } | head -1)
n=0; used=$work/used.txt; : >"$used"
while IFS= read -r row; do
  name=$(jq -r '.name' <<<"$row"); vers=$(jq -r '.vers' <<<"$row"); want=$(jq -r '.cksum' <<<"$row")
  file=$name-$vers.crate; found=""
  # an `old-index` addition of the list was taken by the old index AFTER the commit the import list names and before the freeze point: its file is
  # read from the freeze commit (and checked against the row below like every other file)
  extra="$work/extra/$file"
  if [ ! -f "$old/crates/$name/$file" ] && [ -n "$freeze" ]; then
    mkdir -p "$work/extra"; git -C "$old" show "$freeze:crates/$name/$file" >"$extra" 2>/dev/null || rm -f "$extra"
  fi
  for cand in "$old/crates/$name/$file" "$scratch/$file" "$extra"; do
    [ -f "$cand" ] || continue
    [ "$(sha256sum -- "$cand" | cut -d' ' -f1)" = "$want" ] || { finish red "checksum differs from the index row: $cand"; exit 1; }
    [ -z "$found" ] || cmp -s -- "$found" "$cand" || { finish red "two files of one name with other bytes: $file"; exit 1; }
    found=$cand; echo "$cand" >>"$used"
  done
  [ -n "$found" ] || { finish red "no crate file for the index row $file"; exit 1; }
  mkdir -p "$site/crates/$name"; cp -- "$found" "$site/crates/$name/$file"; n=$((n+1))
done < <(cd "$site" && find . -type f -regextype posix-extended -regex '\./((1|2)/[^/]+|3/[^/]/[^/]+|[^/]{2}/[^/]{2}/[^/]+)' -print0 | xargs -0 -r awk 1 | jq -c 'select(.name != null)')
left=$(find "$old/crates" "$scratch" -type f -name '*.crate' 2>/dev/null | sort -u | grep -c -v -x -F -f "$used" || true)
finish equal "index_files=${rows:-0} crate_files=$n left_out=$left"
