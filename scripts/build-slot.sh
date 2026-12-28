#!/usr/bin/env bash
# build-slot.sh - run a heavy command (cargo build/test) in one of N shared build slots.
#
#   scripts/build-slot.sh <command> [args...]
#   scripts/build-slot.sh cargo test -p fs-foo
#
# Takes a flock on the first free slot file BUILD_DIR/build.lock.1 .. build.lock.N
# (non-blocking flock -n loop, short sleep, timeout 7200 s), then runs the command
# via limited.sh with a memory limit (default 20G). The slot is held until the command ends.
# If the command is `cargo`, -j8 is added unless a -j/--jobs argument is present
# (inserted before a literal `--`, so test-binary arguments stay untouched).
#
# Environment:
#   BUILD_SLOTS    number of slots. UNSET: 4 slots (user order 28.12.2026: more makes the machine lose power), no guard; BUILD_SLOTS_AUTO=1 = the old guarded mode 2..BUILD_SLOTS_MAX (4).
#                  Explicitly set: fixed number, no guard.
#   BUILD_SLOTS_MAX      auto mode: upper limit (default 4)
#   BUILD_SLOTS_DISK4_GB / _DISK3_GB  /srv free > 300 GB: up to 4 slots; 150..300 GB: 3; < 150 GB: 2 (+ warning line
#                        in cleaning/platz-warnung.txt, at most every 10 min). BUILD_SLOTS_DISK_FAKE_GB: test override
#   BUILD_SLOTS_RAM_GB   auto mode: MemAvailable must be > this many GB (default 60)
#   BUILD_SLOTS_LOAD15   auto mode: load-15 must be < this (default 20)
#   BUILD_SLOTS_LLAMA_CMD auto mode: command that succeeds while llama runs (default "pgrep -x llama-server")
#   Guard (auto): >2 slots only if no llama-server AND RAM > 60 GB AND load-15 < 20 (then by disk, see above), else 2. It is checked while
#                  waiting and when taking a slot, never later: a running build is never taken away.
#   BUILD_DIR      lock directory (default /srv/FreeSynergy/.scratch)
#   BUILD_TIMEOUT  seconds to wait for a slot (default 7200)
#   BUILD_MEM      memory limit for limited.sh (default 20G; 3 slots x 20G = 60G)
#                  Läuft llama-server (GTT > 50 GB): BUILD_SLOTS=2.
#   BUILD_LOAD_MAX load guard: no command starts while the 1-minute load average is at or above this (default 0 = off; set a number to turn it on). The call waits (the
#                  queue and BUILD_TIMEOUT still apply) and says so every minute; a running build is never touched. BUILD_SLOTS_LOADAVG = test file.
#   BUILD_START_GAP  start stagger under pressure (default 0 = off; set seconds to turn it on): while the 1-minute load is at or above BUILD_GAP_LOAD (default 20), a new build starts
#                  only if the last start (file BUILD_DIR/build.last-start) is at least this many seconds ago; the check and the slot are taken under one
#                  lock (BUILD_DIR/build.start.lock), so waiters that wake together cannot all start at once when the load dips under BUILD_LOAD_MAX.
#   BUILD_JOBS     cargo jobs (default 8)
#   BUILD_PRIORITY 0..9, 0 = highest (default 5). A waiting call only competes for a free slot if no
#                  waiting call with a LOWER number exists; equal numbers: earlier waiter first (FIFO).
#                  Waiters register as BUILD_DIR/build.wait/<prio>-<epochns>-<pid>; files of dead
#                  processes are ignored and removed one by one. Running commands are never preempted.
#   BUILD_AGING_S  anti-starvation: every BUILD_AGING_S seconds of waiting (default 1200 = 20 min; 0 = off) a waiter with
#                  nominal prio > BUILD_AGING_FLOOR (default 3) gains one step: eff = max(floor, nominal - floor(wait/aging)).
#                  Prio <= floor is never aged (chain 1..2 stays in front); ties FIFO. `build-slot.sh --status` lists waiters.
#                  Example: BUILD_PRIORITY=0 scripts/build-slot.sh cargo test -p fs-types
#   BUILD_STALL_S  liveness: a free slot seen for > this many seconds (default 120; 0 = off) while waiters are blocked is taken by the
#                  OLDEST waiter running this logic (priority ignored); warning "Stillstand aufgeloest" on stderr + $BUILD_DIR/build.stall.log.
#   BUILD_NO_SHARED_TARGET  set: keep CARGO_TARGET_DIR as given (default: one target per WORKTREE under .scratch/target/<repo>/<worktree-name>)
#   BUILD_NO_SCCACHE  set: no sccache (only for debugging; everything as before). Default: ALL calls (cargo or any script that
#                  starts cargo, e.g. gates.sh) get RUSTC_WRAPPER=sccache, CARGO_INCREMENTAL=0, SCCACHE_DIR=/srv/FreeSynergy/.scratch/sccache
#                  (mode 0700), SCCACHE_CACHE_SIZE=40G (FIXED, not overridable), SCCACHE_IDLE_TIMEOUT=600, server on 127.0.0.1:4231,
#                  SCCACHE_CONF=/dev/null (no ~/.config/sccache/config). LOCAL disk cache only: all network backend variables
#                  (S3/Redis/Memcached/GCS/GHA/Azure/WebDAV/OSS/COS/dist) are unset. Worktree targets stay separate.
#   BUILD_NO_LLD   set: no `-C link-arg=-fuse-ld=lld` (default on Linux when ld.lld exists and RUSTFLAGS is not set by the caller; changing RUSTFLAGS rebuilds a target ONCE)
#   LIMITED_SH     path to limited.sh (default: next to this script, else the strategy worktree)
#
# The old single lock build.lock is not used here and stays untouched.
set -euo pipefail

# BEGIN-AGING (also extracted by the tests; keep self-contained)
# Anti-starvation aging: every BUILD_AGING_S seconds of waiting (default 1200 = 20 min) a waiter gains ONE priority
# step, but never beyond BUILD_AGING_FLOOR (default 3 = the chain 1..2 has ABSOLUTE precedence; aged runs reach at best eff 3, FIFO with nominal 3):
#   eff = nominal                                   for nominal <= floor
#   eff = max(floor, nominal - floor(wait/aging))   for nominal  > floor (floor 3)
# Ties on eff: the earlier registration (smaller epochns) wins (FIFO). BUILD_AGING_S=0 = aging off.
# BUILD_NOW_NS / BUILD_START_NS override the clock / own registration time ONLY together with BUILD_TEST=1 (tests).
waitdir="${BUILD_DIR:-/srv/FreeSynergy/.scratch}/build.wait"
aging="${BUILD_AGING_S:-1200}"
aging_floor="${BUILD_AGING_FLOOR:-3}"
now_ns() { if [ -n "${BUILD_TEST:-}" ] && [ -n "${BUILD_NOW_NS:-}" ]; then echo "$BUILD_NOW_NS"; else date +%s%N; fi; }
eff_prio() {   # $1 = nominal prio, $2 = start epochns [, $3 = now epochns]
  local e="$1" w now="${3:-}"
  [ -n "$now" ] || now="$(now_ns)"
  if [ "$aging" -gt 0 ] && [ "$1" -gt "$aging_floor" ]; then
    w=$(( (now - $2) / 1000000000 / aging ))
    [ "$w" -lt 0 ] && w=0
    e=$(( $1 - w )); [ "$e" -lt "$aging_floor" ] && e="$aging_floor"
  fi
  echo "$e"
}

# true if a live waiter with a better position (lower effective prio, or equal and earlier) exists
blocked_by_other() {
  local f n p pr st ep myeff now
  now="$(now_ns)"
  myeff="$(eff_prio "$prio" "$mystart" "$now")"
  for f in "$waitdir"/*; do
    [ -e "$f" ] || continue
    n="${f##*/}"
    [ "$n" = "$myname" ] && continue
    p="${n##*-}"
    if ! kill -0 "$p" 2>/dev/null; then rm -f -- "$f"; continue; fi
    pr="${n%%-*}"; st="${n#*-}"; st="${st%-*}"
    ep="$(eff_prio "$pr" "$st" "$now")"
    if [ "$ep" -lt "$myeff" ]; then return 0; fi
    if [ "$ep" -eq "$myeff" ] && [ "$st" -lt "$mystart" ]; then return 0; fi
  done
  return 1
}

# END-AGING

[ "$#" -ge 1 ] || { echo "usage: $0 <command> [args...]" >&2; exit 2; }
# Pause (user, 28.12.2026): while the file BUILD_DIR/build.pause exists a NEW call is refused (exit 3) with the text of that file; running builds are not touched.
# BUILD_PAUSE_OVERRIDE=1 is for the user only. Lift the pause: delete the file.
_pausefile="${BUILD_DIR:-/srv/FreeSynergy/.scratch}/build.pause"
if [ -e "$_pausefile" ] && [ "${BUILD_PAUSE_OVERRIDE:-0}" != 1 ]; then
  echo "build-slot: local builds are paused by the user, use CI (push the head as unreviewed/<name> and read the result with gh). $(head -c 300 "$_pausefile" 2>/dev/null)" >&2
  exit 3
fi
# Check only (user rule 28.12.2026, build pause lifted): a local call is `cargo check -p <one crate>` and nothing else (no test, clippy, doc, build, workspace run, no script that starts cargo); CI is the gate.
# BUILD_ANY_OVERRIDE=1 is for the user only (and for the self test of this script).
if [ "${BUILD_ANY_OVERRIDE:-0}" != 1 ] && [ "${1:-}" != --status ]; then
  _a=("$@"); _sub="${_a[1]:-}"; case "$_sub" in +*) _sub="${_a[2]:-}" ;; esac
  _npkg=0; _wide=0
  for _x in "${_a[@]}"; do
    [ "$_x" = "--" ] && break
    case "$_x" in -p|--package|-p=*|--package=*) _npkg=$((_npkg + 1)) ;; --workspace|--all|--exclude|--exclude=*) _wide=1 ;; esac
  done
  if [ "${_a[0]:-}" != cargo ] || { [ "$_sub" != check ] && [ "$_sub" != c ]; } || [ "$_npkg" -ne 1 ] || [ "$_wide" -ne 0 ]; then
    echo "build-slot: refused: locally only \`cargo check -p <one crate>\` runs (no test, clippy, doc, build, workspace run or script); push the head as unreviewed/<name> and read the CI result with gh. Got: $*" >&2
    exit 3
  fi
fi

slots_fixed="${BUILD_SLOTS:-}"
slots_max="${BUILD_SLOTS_MAX:-4}"
slots_reason=""
warnfile="${BUILD_SLOTS_WARN_FILE:-/srv/FreeSynergy/.scratch/cleaning/platz-warnung.txt}"
# auto mode: sets slots (2..slots_max) and slots_reason
auto_slots() {
  local kb gb ld free d4 d3 now
  slots=2
  d4="${BUILD_SLOTS_DISK4_GB:-300}"; d3="${BUILD_SLOTS_DISK3_GB:-150}"
  free="${BUILD_SLOTS_DISK_FAKE_GB:-$(df -B1G --output=avail /srv 2>/dev/null | awk 'NR==2 {gsub(/[^0-9]/,"",$1); print $1}')}"
  free="${free:-0}"
  if [ "$free" -lt "$d3" ] && [ -n "$warnfile" ]; then   # warning line at most every 10 min (file mtime)
    now="$(date +%s)"
    if [ ! -e "$warnfile" ] || [ $((now - $(stat -c %Y "$warnfile" 2>/dev/null || echo 0))) -ge 600 ]; then
      { mkdir -p "$(dirname "$warnfile")" && echo "$(date -u '+%Y-%m-%d %H:%M:%S') UTC: /srv free ${free} GB (< ${d3} GB), build slots limited to 2" >> "$warnfile"; } 2>/dev/null || true
    fi
  fi
  # shellcheck disable=SC2086
  if ${BUILD_SLOTS_LLAMA_CMD:-pgrep -x llama-server} >/dev/null 2>&1; then slots_reason="llama-server running"; return 0; fi
  kb="$(awk '/^MemAvailable:/ {print $2}' "${BUILD_SLOTS_MEMINFO:-/proc/meminfo}" 2>/dev/null || true)"
  gb=$(( ${kb:-0} / 1048576 ))
  if [ "$gb" -le "${BUILD_SLOTS_RAM_GB:-60}" ]; then slots_reason="available RAM ${gb} GB <= ${BUILD_SLOTS_RAM_GB:-60} GB"; return 0; fi
  ld="$(awk '{print $3}' "${BUILD_SLOTS_LOADAVG:-/proc/loadavg}" 2>/dev/null || true)"
  if ! awk -v l="${ld:-999}" -v t="${BUILD_SLOTS_LOAD15:-20}" 'BEGIN{exit !(l<t)}'; then
    slots_reason="load-15 ${ld:-?} >= ${BUILD_SLOTS_LOAD15:-20}"; return 0
  fi
  if [ "$free" -gt "$d4" ]; then slots=4
  elif [ "$free" -ge "$d3" ]; then slots=3
  else slots_reason="/srv free ${free} GB < ${d3} GB"; return 0; fi
  if [ "$slots" -gt "$slots_max" ]; then slots="$slots_max"; slots_reason="BUILD_SLOTS_MAX=$slots_max (disk ${free} GB, RAM ${gb} GB, load-15 ${ld}, no llama)"; return 0; fi
  slots_reason="guard satisfied: no llama, RAM ${gb} GB, load-15 ${ld}, /srv free ${free} GB"
}
# Default (28.12.2026, user): FOUR fixed slots, no load, disk or llama guard (the memory cap per build, BUILD_MEM, stays).
# BUILD_SLOTS=<n> sets the number explicitly; BUILD_SLOTS_AUTO=1 brings back the old guarded 2..BUILD_SLOTS_MAX (default 4) mode.
if [ -z "$slots_fixed" ] && [ "${BUILD_SLOTS_AUTO:-0}" != 1 ]; then
  slots_fixed="${BUILD_SLOTS_DEFAULT:-4}"
fi
if [ -n "$slots_fixed" ]; then slots="$slots_fixed"; slots_reason="BUILD_SLOTS=$slots_fixed set explicitly (no guard; the default is 4)"; else auto_slots; fi
# BEGIN-STALL (liveness rule; also extracted by the tests)
# A free slot never stays unused while someone waits: if a waiter is blocked by the priority calculation, sees a FREE slot
# for longer than BUILD_STALL_S (default 120 s; 0 = rule off) without anyone taking it, the OLDEST waiter that runs this
# logic (wait file content "v2") takes it regardless of priority and logs "Stillstand aufgeloest" (stderr + $dir/build.stall.log).
# Observation marker $dir/build.stall = "<since_ns> <last_seen_ns>"; a marker not refreshed for > 10 s starts a new stall.
dir="${BUILD_DIR:-/srv/FreeSynergy/.scratch}"
waitdir="$dir/build.wait"
stall_s="${BUILD_STALL_S:-120}"
stallfile="$dir/build.stall"
slot_free() {   # 0 if some slot 1..$slots is free (probe twice before calling it busy; never creates lock files)
  local i k
  for ((i = 1; i <= slots; i++)); do
    [ -e "$dir/build.lock.$i" ] || return 0
    for k in 1 2; do
      if { exec 8>>"$dir/build.lock.$i"; } 2>/dev/null && flock -n 8; then exec 8>&-; return 0; fi
      exec 8>&-
      [ "$k" -eq 1 ] && sleep 0.05
    done
  done
  return 1
}
stall_read() {   # sets stall_since stall_last from the marker; returns 1 if none/invalid
  stall_since=""; stall_last=""
  [ -s "$stallfile" ] && read -r stall_since stall_last < "$stallfile" 2>/dev/null || return 1
  [ -n "$stall_since" ] && [ -n "$stall_last" ]
}
stall_due() {   # called by a BLOCKED waiter; 0 = this waiter must take the free slot now
  local now f n p st c oldest="" ost=0 op=0
  [ "$stall_s" -gt 0 ] || return 1
  now="$(now_ns)"
  if ! slot_free; then rm -f -- "$stallfile"; return 1; fi
  if ! stall_read || [ $(( (now - stall_last) / 1000000000 )) -gt 10 ]; then
    echo "$now $now" > "$stallfile.$$" && mv -f -- "$stallfile.$$" "$stallfile"; return 1
  fi
  echo "$stall_since $now" > "$stallfile.$$" && mv -f -- "$stallfile.$$" "$stallfile"
  [ $(( (now - stall_since) / 1000000000 )) -gt "$stall_s" ] || return 1
  for f in "$waitdir"/*; do
    [ -e "$f" ] || continue
    n="${f##*/}"; p="${n##*-}"
    kill -0 "$p" 2>/dev/null || continue
    c=""; read -r c < "$f" 2>/dev/null || true
    [ "$c" = "v2" ] || continue
    st="${n#*-}"; st="${st%-*}"
    if [ -z "$oldest" ] || [ "$st" -lt "$ost" ] || { [ "$st" -eq "$ost" ] && [ "$p" -lt "$op" ]; }; then oldest="$n"; ost="$st"; op="$p"; fi
  done
  [ "$oldest" = "$myname" ]
}
# END-STALL
# --status: read-only table of the waiters (nominal prio, waited, effective prio, PID); order = who gets the next free slot
if [ "${1:-}" = "--status" ]; then
  now="$(now_ns)"; rows=""; nwait=0
  for f in "$waitdir"/*; do
    [ -e "$f" ] || continue
    n="${f##*/}"; case "$n" in [0-9]-[0-9]*-[0-9]*) ;; *) continue ;; esac
    p="${n##*-}"; pr="${n%%-*}"; st="${n#*-}"; st="${st%-*}"
    if kill -0 "$p" 2>/dev/null; then alive=live; else alive=dead; fi
    ep="$(eff_prio "$pr" "$st" "$now")"; w=$(( (now - st) / 1000000000 )); [ "$w" -lt 0 ] && w=0
    rows+="$ep $st $pr $w $p $alive"$'\n'; nwait=$((nwait + 1))
  done
  echo "build-slot --status: aging ${aging}s per step, floor ${aging_floor} (BUILD_AGING_S/BUILD_AGING_FLOOR)"
  printf '%-3s %-8s %-10s %-5s %-9s %s\n' "#" "nominal" "waited" "eff" "PID" "state"
  i=0
  while read -r ep st pr w p alive; do
    [ -n "${ep:-}" ] || continue
    i=$((i + 1))
    printf '%-3s %-8s %-10s %-5s %-9s %s\n' "$i" "$pr" "$((w / 60))m$((w % 60))s" "$ep" "$p" "$alive"
  done < <(printf '%s' "$rows" | sort -k1,1n -k2,2n)
  [ "$i" -gt 0 ] || echo "(no waiters)"
  if [ "$nwait" -gt 0 ] && slot_free; then
    if stall_read && [ $(( (now - stall_last) / 1000000000 )) -le 10 ]; then
      w=$(( (now - stall_since) / 1000000000 ))
      echo "Stillstand seit $((w / 60))m$((w % 60))s: Slot frei, $nwait Wartende (Aufloesung nach > ${stall_s}s durch den aeltesten Wartenden mit Lebendigkeitsregel)"
    else
      echo "Slot frei, $nwait Wartende (Stillstand-Beobachtung beginnt)"
    fi
  fi
  exit 0
fi
echo "build-slot: slot limit $slots: $slots_reason" >&2
dir="${BUILD_DIR:-/srv/FreeSynergy/.scratch}"
timeout_s="${BUILD_TIMEOUT:-7200}"
mem="${BUILD_MEM:-20G}"
jobs="${BUILD_JOBS:-8}"
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
limited="${LIMITED_SH:-}"
if [ -z "$limited" ]; then
  if [ -x "$here/limited.sh" ]; then limited="$here/limited.sh"
  else limited=/srv/FreeSynergy/.wt-doc-strategy/scripts/limited.sh; fi
fi

# CARGO_TARGET_DIR je WORKTREE unter EINER Wurzel (Nutzer-/Strategieregel 16.11.: Richtigkeit vor Platz:
# ein gruener Lauf ist immer der richtige Stand; nach Merge/Verwerfen kommt der Ordner auf abgearbeitet.txt).
# Pfad: /srv/FreeSynergy/.scratch/target/<repo>/<worktree-name>; ueberschreibt auch einen gesetzten
# CARGO_TARGET_DIR unter .scratch/api-runner/target-* bzw. .scratch/target/*; andere Pfade (z. B. /tmp/...) bleiben.
if [ -z "${BUILD_NO_SHARED_TARGET:-}" ]; then
  gc="$(git rev-parse --git-common-dir 2>/dev/null || true)"
  top="$(git rev-parse --show-toplevel 2>/dev/null || true)"
  if [ -n "$gc" ] && [ -n "$top" ]; then
    gc="$(cd "$gc" 2>/dev/null && pwd)" || gc=""
    if [ -n "$gc" ]; then
      repo="$(basename "$(dirname "$gc")")"
      wt="$(basename "$top")"
      case "${CARGO_TARGET_DIR:-}" in
        ""|/srv/FreeSynergy/.scratch/api-runner/target-*|/srv/FreeSynergy/.scratch/target/*)
          export CARGO_TARGET_DIR="/srv/FreeSynergy/.scratch/target/${repo#.}/${wt#.}" ;;
      esac
    fi
  fi
fi

# Automatic cleaning of the build cache (threshold from data, default 70 %): hoechstens alle 10 min, nie blockierend, nur .scratch/target.
# CARGO_TARGET_DIR steht NICHT in /proc/<pid>/environ dieses Skripts (Export erst hier): darum wird der eigene Ordner
# durch Anlegen + touch (Alter < 60 min) geschuetzt, hier und noch einmal nach dem Slot-Warten.
touch_own_target() { { [ -z "${CARGO_TARGET_DIR:-}" ] || { mkdir -p "$CARGO_TARGET_DIR" && touch "$CARGO_TARGET_DIR"; }; } 2>/dev/null || true; }
touch_own_target
# Schwellen einstellbar: BUILD_CLEANUP_HIGH (trigger, %; default: data file profile), BUILD_CLEANUP_LOW (target, %), BUILD_CLEANUP_AGE_MIN (minimum age, min); BUILD_NO_AUTO_CLEANUP=1 schaltet ab.
stamp="$dir/cleaning/auto.stamp"
if [ -z "${BUILD_NO_AUTO_CLEANUP:-}" ] && [ -x "$here/cleanup-targets.sh" ] \
   && [ -z "$(find "$stamp" -mmin -10 2>/dev/null || true)" ]; then
  { mkdir -p "$dir/cleaning" && touch "$stamp"; } 2>/dev/null || true
  ( exec 8>"$dir/cleaning/auto.lock" 2>/dev/null && flock -n 8 && \
    env -u ROOT -u TARGET_ROOT -u USE_FAKE -u HIGH -u LOW -u AGE_MIN -u LOG -u MIN APPLY=1 ${BUILD_CLEANUP_HIGH:+HIGH=$BUILD_CLEANUP_HIGH} ${BUILD_CLEANUP_LOW:+LOW=$BUILD_CLEANUP_LOW} ${BUILD_CLEANUP_AGE_MIN:+AGE_MIN=$BUILD_CLEANUP_AGE_MIN} \
      timeout 300 "$here/cleanup-targets.sh" --auto >/dev/null 2>&1
    # /tmp is RAM (user rule 15.12.): its own pass, own thresholds (profile tmp), never the BUILD_CLEANUP_* values of the disk pass
    env -u ROOT -u TARGET_ROOT -u USE_FAKE -u HIGH -u LOW -u AGE_MIN -u LOG -u MIN -u TMP_ROOT APPLY=1 \
      timeout 300 "$here/cleanup-targets.sh" --auto-tmp >/dev/null 2>&1
    # rc 4 = /tmp (RAM) still too full after cleaning: one line on stderr of the build, not only in auto.log (review 3d K1)
    [ $? = 4 ] && echo "ALARM: /tmp (tmpfs, RAM) is still at or above the alarm line after cleaning, see $dir/cleaning/auto.log" >&2 ) || true
fi
# Weniger Debug-Info (Zeilentabellen reichen fuer Backtraces); nur wenn der Aufrufer nichts gesetzt hat.
export CARGO_PROFILE_DEV_DEBUG="${CARGO_PROFILE_DEV_DEBUG:-line-tables-only}"
export CARGO_PROFILE_TEST_DEBUG="${CARGO_PROFILE_TEST_DEBUG:-line-tables-only}"

args=("$@")
# No core dumps from builds, tests or mutant runs (decision 23.11.: no crash windows on the user's desktop).
ulimit -c 0 2>/dev/null || true
if [ "${args[0]}" = "cargo" ]; then
  has_j=0
  for a in "${args[@]}"; do
    [ "$a" = "--" ] && break
    case "$a" in -j|-j[0-9]*|--jobs|--jobs=*) has_j=1 ;; esac
  done
  sub="${args[1]:-}"; case "$sub" in +*) sub="${args[2]:-}" ;; esac
  want_j=0; case "$sub" in build|b|check|c|clippy|test|t|run|r|bench|doc|d|rustc) want_j=1 ;; nextest) [ "${args[2]:-}" = "run" ] && want_j=1 ;; esac
  if [ "$has_j" -eq 0 ] && [ "$want_j" -eq 1 ]; then
    new=()
    done_ins=0
    for a in "${args[@]}"; do
      if [ "$a" = "--" ] && [ "$done_ins" -eq 0 ]; then new+=("-j$jobs"); done_ins=1; fi
      new+=("$a")
    done
    [ "$done_ins" -eq 1 ] || new+=("-j$jobs")
    args=("${new[@]}")
  fi
fi

prio="${BUILD_PRIORITY:-5}"
case "$prio" in [0-9]) ;; *) echo "build-slot: BUILD_PRIORITY must be 0..9" >&2; exit 2 ;; esac
waitdir="$dir/build.wait"
mkdir -p "$waitdir"
myname="$prio-$( if [ -n "${BUILD_TEST:-}" ] && [ -n "${BUILD_START_NS:-}" ]; then echo "$BUILD_START_NS"; else now_ns; fi )-$$"
mywait="$waitdir/$myname"
echo v2 > "$mywait"   # content "v2" = this waiter runs the liveness rule (old scripts leave it empty)
mystart="${myname#*-}"; mystart="${mystart%-*}"
trap 'rm -f -- "$mywait"' EXIT
trap 'exit 143' TERM
trap 'exit 130' INT

# Load guard (a load of 196 on 32 cores jammed the machine on 27.12.2026): the 1-minute load average must be below BUILD_LOAD_MAX before a slot is taken.
load_high() {
  local max="${BUILD_LOAD_MAX:-0}" l
  case "$max" in ''|*[!0-9]*) max=0 ;; esac
  [ "$max" -gt 0 ] || return 1
  l="$(awk '{print $1}' "${BUILD_SLOTS_LOADAVG:-/proc/loadavg}" 2>/dev/null || true)"
  awk -v l="${l:-0}" -v t="$max" 'BEGIN{exit !(l>=t)}' && { load_now="${l:-0}"; return 0; }
  return 1
}
load_now=0; load_said=-60; gap_held=0
# Start stagger: rc 0 = this call may NOT start now. On rc 1 under pressure the start lock (fd 7) is held until the slot is taken or given up.
gap_blocked() {
  local gap="${BUILD_START_GAP:-0}" thr="${BUILD_GAP_LOAD:-20}" l now last
  case "$gap" in ''|*[!0-9]*) gap=0 ;; esac
  case "$thr" in ''|*[!0-9]*) thr=20 ;; esac
  [ "$gap" -gt 0 ] || return 1
  l="$(awk '{print $1}' "${BUILD_SLOTS_LOADAVG:-/proc/loadavg}" 2>/dev/null || true)"
  awk -v l="${l:-0}" -v t="$thr" 'BEGIN{exit !(l>=t)}' || return 1
  exec 7>>"$dir/build.start.lock"
  if ! flock -n 7; then exec 7>&-; return 0; fi
  now="$(date +%s)"; last="$(cat "$dir/build.last-start" 2>/dev/null || echo 0)"
  case "$last" in ''|*[!0-9]*) last=0 ;; esac
  if [ $((now - last)) -lt "$gap" ]; then exec 7>&-; return 0; fi
  gap_held=1; return 1
}

deadline=$((SECONDS + timeout_s))
while :; do
  [ -n "$slots_fixed" ] || auto_slots
  go=0; stalled=0
  if ! blocked_by_other; then go=1; elif stall_due; then go=1; stalled=1; fi
  if [ "$go" -eq 1 ] && load_high; then
    go=0; stalled=0
    if [ $((SECONDS - load_said)) -ge 60 ]; then echo "build-slot: load ${load_now} >= ${BUILD_LOAD_MAX:-0}: waiting (BUILD_LOAD_MAX=0 switches the guard off)" >&2; load_said=$SECONDS; fi
  fi
  if [ "$go" -eq 1 ] && gap_blocked; then go=0; stalled=0; fi
  if [ "$go" -eq 1 ]; then
  for ((i = 1; i <= slots; i++)); do
    exec 9>>"$dir/build.lock.$i"
    if flock -n 9; then
      rm -f -- "$mywait"
      echo "build-slot: slot $i of $slots acquired (priority $prio)" >&2
      if [ "$gap_held" -eq 1 ]; then date +%s > "$dir/build.last-start" 2>/dev/null || true; exec 7>&-; gap_held=0; fi
      if [ "$stalled" -eq 1 ]; then
        w=$(( ($(now_ns) - stall_since) / 1000000000 ))
        msg="$(date -u '+%Y-%m-%d %H:%M:%S') UTC build-slot: Stillstand aufgeloest: Slot frei seit ${w}s, aeltester Wartender PID $$ (Prio $prio) nimmt Slot $i"
        echo "$msg" >&2; echo "$msg" >> "$dir/build.stall.log" 2>/dev/null || true
      fi
      rc=0
      if [ -z "${BUILD_NO_SCCACHE:-}" ] && command -v sccache >/dev/null 2>&1; then
        # purely local disk cache; no network backend, no config file
        unset SCCACHE_BUCKET SCCACHE_ENDPOINT SCCACHE_REGION SCCACHE_S3_KEY_PREFIX SCCACHE_S3_USE_SSL SCCACHE_S3_SERVER_SIDE_ENCRYPTION \
          SCCACHE_REDIS SCCACHE_REDIS_ENDPOINT SCCACHE_REDIS_CLUSTER_ENDPOINTS SCCACHE_REDIS_USERNAME SCCACHE_REDIS_PASSWORD SCCACHE_REDIS_DB SCCACHE_REDIS_EXPIRATION SCCACHE_REDIS_KEY_PREFIX \
          SCCACHE_MEMCACHED SCCACHE_MEMCACHED_ENDPOINT SCCACHE_MEMCACHED_USERNAME SCCACHE_MEMCACHED_PASSWORD SCCACHE_MEMCACHED_EXPIRATION SCCACHE_MEMCACHED_KEY_PREFIX \
          SCCACHE_GCS_BUCKET SCCACHE_GCS_KEY_PATH SCCACHE_GCS_RW_MODE SCCACHE_GCS_KEY_PREFIX SCCACHE_GCS_OAUTH_URL SCCACHE_GCS_CREDENTIALS_URL \
          SCCACHE_GHA_ENABLED SCCACHE_GHA_CACHE_URL SCCACHE_GHA_VERSION ACTIONS_CACHE_URL ACTIONS_RUNTIME_TOKEN \
          SCCACHE_AZURE_CONNECTION_STRING SCCACHE_AZURE_BLOB_CONTAINER SCCACHE_AZURE_KEY_PREFIX \
          SCCACHE_WEBDAV_ENDPOINT SCCACHE_WEBDAV_USERNAME SCCACHE_WEBDAV_PASSWORD SCCACHE_WEBDAV_TOKEN SCCACHE_WEBDAV_KEY_PREFIX \
          SCCACHE_OSS_BUCKET SCCACHE_OSS_ENDPOINT SCCACHE_OSS_KEY_PREFIX SCCACHE_COS_BUCKET SCCACHE_COS_ENDPOINT SCCACHE_COS_KEY_PREFIX \
          SCCACHE_DIST_AUTH SCCACHE_DIST_SCHEDULER_URL SCCACHE_ERROR_LOG SCCACHE_LOG SCCACHE_SERVER_UDS
        mkdir -p /srv/FreeSynergy/.scratch/sccache && chmod 0700 /srv/FreeSynergy/.scratch/sccache
        export RUSTC_WRAPPER=sccache CARGO_INCREMENTAL=0 SCCACHE_DIR=/srv/FreeSynergy/.scratch/sccache SCCACHE_CACHE_SIZE=40G \
          SCCACHE_IDLE_TIMEOUT=600 SCCACHE_SERVER_PORT=4231 SCCACHE_CONF=/dev/null
        # The server outlives the call and would inherit a TMPDIR (gates-run.*) that is deleted afterwards -> start it with a stable one.
        mkdir -p /srv/FreeSynergy/.scratch/sccache-tmp
        TMPDIR=/srv/FreeSynergy/.scratch/sccache-tmp sccache --start-server >/dev/null 2>&1 || true
      fi
      # lld as the linker (Linux, local builds only; 6e 2026-11-19: incremental link 27-76 % faster, MESSUNG-linker-2026-11-19.md).
      # Fallback: no flag when ld.lld is missing, when RUSTFLAGS is already set by the caller, or with BUILD_NO_LLD set.
      if [ -z "${BUILD_NO_LLD:-}" ] && [ -z "${RUSTFLAGS:-}" ] && [ "$(uname -s)" = Linux ] && command -v ld.lld >/dev/null 2>&1; then
        export RUSTFLAGS="-C link-arg=-fuse-ld=lld"
      fi
      touch_own_target
      "$limited" -m "$mem" "${args[@]}" 9>&- || rc=$?   # fd 9 (the slot lock) is NOT inherited: an orphan child can never hold a slot
      exit "$rc"
    fi
    exec 9>&-
  done
  if [ "$gap_held" -eq 1 ]; then exec 7>&-; gap_held=0; fi
  fi
  if [ "$SECONDS" -ge "$deadline" ]; then
    echo "build-slot: timeout after ${timeout_s}s waiting for a slot" >&2
    exit 124
  fi
  # Wartender Bau: Ordner frisch halten, sonst loescht das --auto eines anderen Baus ihn nach 60 min (hoechstens alle ~60 s)
  if [ "$SECONDS" -ge "${touch_next:-0}" ]; then touch_own_target; touch_next=$((SECONDS + 60)); fi
  sleep 2
done
