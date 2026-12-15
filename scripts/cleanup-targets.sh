#!/bin/bash
# Cleans up cargo target folders. Default = dry run; APPLY=1 deletes.
#   cleanup-targets.sh                    old mode: topmost CACHEDIR.TAG folders untouched for more than MIN minutes (1440)
#   cleanup-targets.sh --worktree R/N     ONLY $TARGET_ROOT/R/N (after landing a branch)
#   cleanup-targets.sh --auto-tmp         like --auto for /tmp (tmpfs = RAM, user rule 15.12.): ONLY cargo target folders under /tmp/claude-*/, profile `tmp`
#                                          (fallback 25/15/60), ALARM line + rc 4 when /tmp is still at or above HIGH % after cleaning
#   cleanup-targets.sh --auto             at usage >= HIGH %: ALL cargo target folders under $ROOT (find -xdev): the topmost folder with a
#                                          CACHEDIR.TAG "created by cargo", or a folder named by a name pattern (data) with a cargo-like layout;
#                                          oldest first until < LOW %; minimum age AGE_MIN minutes (newest file to depth 3)
# HIGH/LOW/AGE_MIN and the name patterns: data, profile CLEANUP_PROFILE (default) in data/cleanup-targets.toml of this repo (CLEANUP_DATA);
# the environment HIGH/LOW/AGE_MIN overrides (tests); no data file: fallback 70/60/60 ("source: fallback"). Interim in bash (workflow cleanup-targets = specification).
# Protection: a running cargo/rustc/build-slot (cwd AND command line/CARGO_TARGET_DIR in the folder), .cargo-lock, symlinks, .cargo/.rustup/sccache homes,
# folders with .git, Cargo.toml or src, folders without a cargo-like layout; only under $ROOT (must be under /srv/FreeSynergy). --worktree/old mode: only $TARGET_ROOT.
set -u
ROOT=${ROOT:-/srv/FreeSynergy}; TARGET_ROOT=${TARGET_ROOT:-$ROOT/.scratch/target}
LOG=${LOG:-$ROOT/.scratch/cleaning/auto.log}; APPLY=${APPLY:-0}
use() { [ -n "${USE_FAKE:-}" ] && { echo "$USE_FAKE"; return; }; df --output=pcent "$ROOT" | tail -1 | tr -dc 0-9; }
log() { echo "$*"; mkdir -p "$(dirname "$LOG")" 2>/dev/null; echo "$(date '+%F %T') $*" >> "$LOG" 2>/dev/null; return 0; }
# 0 = a process works in or with folder $1
busy() {
  local d=$1 p v
  for p in $(pgrep -x 'cargo|rustc|build-slot.sh|rustdoc|bash' 2>/dev/null); do
    case "$(readlink "/proc/$p/cwd" 2>/dev/null)/" in "$d/"*) return 0;; esac
    # cargo runs in the worktree, the target is only in the environment (CARGO_TARGET_DIR)
    v=$({ tr '\0' '\n' < "/proc/$p/environ" | grep -m1 '^CARGO_TARGET_DIR='; } 2>/dev/null); v=${v#CARGO_TARGET_DIR=}
    # also a hit when the process target is a parent or child of $d (old layout <repo>/debug)
    if [ -n "$v" ]; then case "$d/" in "${v%/}/"*) return 0;; esac; case "${v%/}/" in "$d/"*) return 0;; esac; fi
  done
  pgrep -af -- "$d/" 2>/dev/null | grep -v -e "cleanup-targets.sh" -e "pgrep" >/dev/null && return 0
  return 1
}
# 0 = cargo holds the build lock (.cargo-lock) somewhere in $1
locked() { local f; for f in "$1"/*/.cargo-lock "$1"/*/*/.cargo-lock; do [ -e "$f" ] || continue; ( exec 7<"$f" && ! flock -n 7 ) 2>/dev/null && return 0; done; return 1; }
# del <folder> [min age minutes]: right before the rename re-check age, busy and build lock; mv -T (atomic), then du/rm
del() {
  local d=$1 age=${2:-0} t mb
  if [ "$age" -gt 0 ] && [ -n "$(find "$d" -maxdepth 3 -mmin -"$age" -print -quit 2>/dev/null)" ]; then log "skipped (touched recently): $d"; return 0; fi
  if busy "$d" || locked "$d"; then log "busy: $d"; return 0; fi
  if [ "$APPLY" = 1 ]; then
    t="$d.del.$$"
    if mv -T -- "$d" "$t" 2>/dev/null; then mb=$(du -sm "$t" 2>/dev/null | cut -f1); log "DELETE $d (${mb} MB)"; rm -rf -- "$t"; fi
  else log "(dry run) $d ($(du -sm "$d" 2>/dev/null | cut -f1) MB)"; fi
}
# data_get <key> <fallback>: Wert aus dem Profil in der Datendatei (nur sed/grep); setzt VAL und SRC=data|fallback (kein Subshell-Aufruf)
HERE=$(dirname "$(realpath "$0")")
# CLEANUP_DATA set (even to a missing file) is the ONLY data file (tests); otherwise the file next to this script, then the live checkout
if [ -n "${CLEANUP_DATA+x}" ]; then DATA_FILES=("$CLEANUP_DATA"); else DATA_FILES=("$HERE/../data/cleanup-targets.toml" "$ROOT/fs-tool-release/data/cleanup-targets.toml"); fi
data_get() {
  local k=$1 fb=$2 f v
  for f in "${DATA_FILES[@]}"; do
    [ -n "$f" ] && [ -r "$f" ] || continue
    v=$(sed -n "/^\[profile\.${CLEANUP_PROFILE:-default}\]/,/^\[/p" "$f" | grep -m1 -E "^$k[[:space:]]*=" | sed -E 's/^[^=]*=[[:space:]]*//; s/[[:space:]]*(#.*)?$//')
    case "$v" in ''|*[!0-9]*) ;; *) SRC=data; VAL=$v; return;; esac
  done
  SRC=fallback; VAL=$fb
}
# eligible <folder>: 0 when it is a cargo target folder we may touch (checked BEFORE the topmost choice, so a non-target folder named target never hides its children)
eligible() {
  local d=$1
  [ -L "$d" ] && return 1
  [ "$(realpath -e "$d" 2>/dev/null)" = "$d" ] || { log "skipped (path not canonical): $d"; return 1; }
  case "$d" in "$rroot"/?*) ;; *) return 1;; esac
  # /tmp mode: ONLY below /tmp/claude-*/ (never another user's or a service's folder in the tmpfs)
  if [ "${TMPMODE:-0}" = 1 ]; then case "$d" in "$rroot"/claude-*/*) ;; *) return 1;; esac; fi
  # a tag file must say "created by cargo" (the signature line alone is the generic cachedir one); no tag file = found by name pattern
  if [ -e "$d/CACHEDIR.TAG" ]; then head -c 200 "$d/CACHEDIR.TAG" 2>/dev/null | grep -q 'created by cargo' || { log "skipped (tag not made by cargo): $d"; return 1; }; fi
  # cargo home caches (.cargo/registry, .cargo/git) carry the same tag but are no target; sccache and rustup homes: never touch
  case "$d/" in */.cargo/*|*/.rustup/*|*/sccache/*) log "skipped (cargo home/sccache): $d"; return 1;; esac
  if [ -e "$d/.git" ] || [ -e "$d/Cargo.toml" ] || [ -d "$d/src" ]; then log "skipped (sources/git in folder): $d"; return 1; fi
  # cargo-like layout: .rustc_info.json or debug/release (also one level deeper, target triples)
  { [ -e "$d/.rustc_info.json" ] || [ -d "$d/debug" ] || [ -d "$d/release" ] || [ -d "$d"/*/debug ] || [ -d "$d"/*/release ]; } 2>/dev/null || { log "skipped (no cargo layout): $d"; return 1; }
  return 0
}
# data_str <key> <fallback>: like data_get for a quoted string value
data_str() {
  local k=$1 fb=$2 f v
  for f in "${DATA_FILES[@]}"; do
    [ -n "$f" ] && [ -r "$f" ] || continue
    v=$(sed -n "/^\[profile\.${CLEANUP_PROFILE:-default}\]/,/^\[/p" "$f" | grep -m1 -E "^$k[[:space:]]*=" | sed -E 's/^[^=]*=[[:space:]]*"([^"]*)".*$/\1/')
    [ -n "$v" ] && { VAL=$v; return; }
  done
  VAL=$fb
}
case "${1:-}" in
--worktree)
  w=${2:-}
  case "$w" in ""|/*|*..*|*//*|*[!A-Za-z0-9._/-]*) echo "REFUSED: invalid name '$w'" >&2; exit 2;; esac
  [ "$(printf %s "$w" | tr -cd / | wc -c)" = 1 ] || { echo "REFUSED: expected <repo>/<name>" >&2; exit 2; }
  d="$TARGET_ROOT/$w"
  [ -e "$d" ] || { echo "nothing to do: $d"; exit 0; }
  [ -L "$d" ] || [ -L "$TARGET_ROOT/${w%%/*}" ] && { echo "REFUSED: symlink" >&2; exit 2; }
  [ "$(realpath -e "$d")" = "$(realpath -e "$TARGET_ROOT")/$w" ] || { echo "REFUSED: path outside" >&2; exit 2; }
  if busy "$d" || locked "$d"; then echo "busy (running): $d" >&2; exit 3; fi
  del "$d" 0; exit 0;;
--auto|--auto-tmp)
  cd / || exit 1
  TMPMODE=0; fh=70; fl=60
  if [ "$1" = --auto-tmp ]; then TMPMODE=1; ROOT=${TMP_ROOT:-/tmp}; CLEANUP_PROFILE=tmp; fh=25; fl=15; fi
  data_get high $fh; dh=$VAL; s1=$SRC; data_get low $fl; dl=$VAL; s2=$SRC; data_get age_min 60; da=$VAL; s3=$SRC
  case "$s1$s2$s3" in *fallback*) src=fallback;; *) src=data;; esac
  for v in ${HIGH:-} ${LOW:-} ${AGE_MIN:-}; do src=env; done
  HIGH=${HIGH:-$dh}; LOW=${LOW:-$dl}; AGE_MIN=${AGE_MIN:-$da}; u=$(use)
  echo "thresholds: high=$HIGH low=$LOW age_min=$AGE_MIN (source: $src)"
  [ "$u" -ge "$HIGH" ] || { echo "usage ${u}% < ${HIGH}%: nothing to do"; exit 0; }
  rroot=$(realpath -e "$ROOT") || exit 1
  case "$rroot/" in /srv/FreeSynergy/*) ;; /tmp/) [ "$TMPMODE" = 1 ] || { echo "REFUSED: ROOT /tmp only with --auto-tmp" >&2; exit 2; };; *) echo "REFUSED: ROOT is not under /srv/FreeSynergy" >&2; exit 2;; esac
  log "auto: usage ${u}% >= ${HIGH}%, target < ${LOW}% (APPLY=$APPLY)"
  # all tagged or name-matched folders (no .git), topmost per branch only, sorted by newest file (depth 3), oldest first
  declare -A tagdir=(); cand=()
  while IFS= read -r -d '' f; do eligible "${f%/CACHEDIR.TAG}" && tagdir["${f%/CACHEDIR.TAG}"]=1; done < <(find "$rroot" -xdev -maxdepth 9 -name .git -prune -o -name CACHEDIR.TAG -type f -print0 2>/dev/null)
  # name patterns (data): tagless target folders; the layout check below decides, a folder of sources named target is never touched
  data_str target_names "target target-* target[0-9]*"; nargs=()
  for pat in $VAL; do nargs+=(-o -name "$pat"); done
  if [ "${#nargs[@]}" -gt 0 ]; then
    while IFS= read -r -d '' f; do eligible "$f" && tagdir["$f"]=1; done < <(find "$rroot" -xdev -maxdepth 9 -name .git -prune -o -type d \( -false "${nargs[@]}" \) -print0 2>/dev/null)
  fi
  for d in "${!tagdir[@]}"; do
    p=${d%/*}; top=1
    while [ -n "$p" ] && [ "$p" != / ]; do [ -n "${tagdir[$p]:-}" ] && { top=0; break; }; p=${p%/*}; done
    [ "$top" = 1 ] && cand+=("$d")
  done
  while IFS= read -r -d '' line; do
    d=${line#* }
    cur=$(use); case "$cur" in ''|*[!0-9]*) log "df error, abort"; break;; esac
    [ "$cur" -lt "$LOW" ] && break
    if [ -n "$(find "$d" -maxdepth 3 -mmin -"$AGE_MIN" -print -quit 2>/dev/null)" ]; then log "too new (< ${AGE_MIN} min): $d"; continue; fi
    del "$d" "$AGE_MIN"
    [ "$APPLY" = 1 ] || { echo "(dry run: usage does not change, continuing)"; }
  done < <(for d in "${cand[@]}"; do printf '%s %s\0' "$(find "$d" -maxdepth 3 -printf '%T@\n' 2>/dev/null | sort -rn | head -1)" "$d"; done | sort -z -n)
  if [ "$TMPMODE" = 1 ] && [ "$APPLY" = 1 ]; then
    cur=$(use); case "$cur" in ''|*[!0-9]*) ;; *) [ "$cur" -ge "$HIGH" ] && { log "ALARM: $rroot (tmpfs, RAM) still at ${cur}% >= ${HIGH}% after cleaning: something else fills it"; exit 4; };; esac
  fi
  exit 0;;
esac
MIN=${MIN:-1440}
u=$(use); echo "usage: ${u}% (warning from 85)"; [ "$u" -ge 85 ] && echo "WARNING: disk >= 85 %"
mapfile -t dirs < <(find "$ROOT" -xdev -maxdepth 8 -name CACHEDIR.TAG -type f 2>/dev/null | xargs -r -n1 dirname | sort)
top=(); last=""
for d in "${dirs[@]}"; do if [ -n "$last" ]; then case "$d/" in "$last"*) continue;; esac; fi; top+=("$d"); last="$d/"; done
busy_dirs=""; for p in $(pgrep -x 'cargo|rustc|build-slot.sh' 2>/dev/null); do busy_dirs+="$(readlink /proc/$p/cwd 2>/dev/null) "; done
total=0
for d in "${top[@]}"; do
  if [ -n "$(find "$d" -maxdepth 3 -mmin -"$MIN" -print -quit 2>/dev/null)" ]; then continue; fi
  par=$(dirname "$d"); skip=0
  for b in $busy_dirs; do case "$b/" in "$par/"*|"$d/"*) skip=1;; esac; done
  [ "$skip" = 1 ] && { echo "busy: $d"; continue; }
  sz=$(du -sm "$d" 2>/dev/null | cut -f1); total=$((total+sz))
  if [ "$APPLY" = 1 ]; then echo "DELETE $d (${sz} MB)"; rm -rf -- "$d"; else echo "$d (${sz} MB)"; fi
done
echo "total: ${total} MB"
