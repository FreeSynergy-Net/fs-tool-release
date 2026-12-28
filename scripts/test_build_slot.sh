#!/usr/bin/env bash
# Self test of scripts/build-slot.sh (stub command, fake clock, fake /proc files; no cargo, no real limits):
# slot lock taken and released, exit code passthrough, usage errors, priority and aging order of waiters, the auto-slot guard.
#   bash scripts/test_build_slot.sh
set -uo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
tool="$here/build-slot.sh"
base="${BUILD_SLOT_TEST_TMP:-$here/../tmp}"   # never /tmp (tmpfs); the folder is removed at the end
mkdir -p "$base"
tmp="$(mktemp -d -p "$base" bs.XXXXXX)"
trap 'jobs -p | xargs -r kill 2>/dev/null; rm -rf "$tmp"' EXIT
fails=0
ok() { echo "ok   $1"; }
bad() { echo "FAIL $1"; fails=$((fails + 1)); }
check() { if [ "$2" = "$3" ]; then ok "$1"; else bad "$1 (got '$2', want '$3')"; fi; }

# stub for limited.sh: drops "-m <mem>" and runs the command
printf '#!/usr/bin/env bash\nshift 2\nexec "$@"\n' >"$tmp/limited.sh"; chmod +x "$tmp/limited.sh"
export LIMITED_SH="$tmp/limited.sh" BUILD_NO_SHARED_TARGET=1 BUILD_NO_SCCACHE=1 BUILD_NO_LLD=1 BUILD_NO_AUTO_CLEANUP=1 BUILD_STALL_S=0
export BUILD_SLOTS_WARN_FILE="$tmp/warn.txt"
export BUILD_ANY_OVERRIDE=1   # the older rows run arbitrary commands; the check-only rule is tested on its own at the end
export BUILD_SLOTS_AUTO=1 BUILD_LOAD_MAX=0 BUILD_START_GAP=0   # the load guard is tested on its own below; the real load of the machine must not decide the other tests
unset BUILD_SLOTS BUILD_TEST BUILD_NOW_NS BUILD_START_NS BUILD_PRIORITY BUILD_AGING_S BUILD_SLOTS_MAX
newdir() { rm -rf "$tmp/d"; mkdir -p "$tmp/d/build.wait"; export BUILD_DIR="$tmp/d"; }

# 1. lock file is taken while the command runs and free afterwards
newdir
out="$(BUILD_SLOTS=1 bash "$tool" bash -c 'exec 7>>"$BUILD_DIR/build.lock.1"; if flock -n 7; then echo FREE; else echo HELD; fi' 2>"$tmp/err")"
check "slot lock is held while the command runs" "$out" "HELD"
grep -q "slot 1 of 1 acquired" "$tmp/err" && ok "slot acquired message" || bad "slot acquired message"
[ -e "$BUILD_DIR/build.lock.1" ] && ok "lock file created" || bad "lock file created"
if ( exec 7>>"$BUILD_DIR/build.lock.1"; flock -n 7 ); then ok "slot released after the command"; else bad "slot released after the command"; fi
check "wait file removed" "$(ls "$BUILD_DIR/build.wait" | wc -l)" "0"

# 2. exit code passthrough and usage errors
newdir
BUILD_SLOTS=1 bash "$tool" bash -c 'exit 7' 2>/dev/null; check "exit code 7 passes through" "$?" "7"
BUILD_SLOTS=1 bash "$tool" true 2>/dev/null; check "exit code 0 passes through" "$?" "0"
bash "$tool" 2>/dev/null; check "no command is usage error 2" "$?" "2"
BUILD_SLOTS=1 BUILD_PRIORITY=10 bash "$tool" true 2>/dev/null; check "bad priority is 2" "$?" "2"

# 3. cargo gets -j before a literal --, not for other commands
newdir
printf '#!/usr/bin/env bash\necho "$@"\n' >"$tmp/bin-cargo"; mkdir -p "$tmp/bin"; mv "$tmp/bin-cargo" "$tmp/bin/cargo"; chmod +x "$tmp/bin/cargo"
out="$(PATH="$tmp/bin:$PATH" BUILD_SLOTS=1 BUILD_JOBS=3 bash "$tool" cargo test -p x -- --nocapture 2>/dev/null)"
check "cargo test: -j inserted before --" "$out" "test -p x -j3 -- --nocapture"
out="$(PATH="$tmp/bin:$PATH" BUILD_SLOTS=1 bash "$tool" cargo test -j2 2>/dev/null)"
check "cargo test: own -j kept" "$out" "test -j2"

# 4. waiters: order of the next runs while the only slot is held
# order_case <label> <expected order> <now_ns> then triples "name prio start_ns"
order_case() {
  local label="$1" want="$2" now="$3" spec n p s i
  shift 3
  newdir; : >"$tmp/order"
  ( exec 6>>"$BUILD_DIR/build.lock.1"; flock 6; sleep 600 ) &   # the holder of slot 1
  holder=$!; sleep 0.3
  i=0
  for spec in "$@"; do
    read -r n p s <<<"$spec"
    BUILD_TEST=1 BUILD_NOW_NS="$now" BUILD_START_NS="$s" BUILD_PRIORITY="$p" BUILD_SLOTS=1 bash "$tool" bash -c "echo $n >>'$tmp/order'" >/dev/null 2>&1 &
    i=$((i + 1))
    for _ in $(seq 50); do [ "$(ls "$BUILD_DIR/build.wait" | wc -l)" -ge "$i" ] && break; sleep 0.1; done
  done
  kill "$holder" 2>/dev/null; wait "$holder" 2>/dev/null
  for _ in $(seq 100); do [ "$(wc -l <"$tmp/order")" -ge "$#" ] && break; sleep 0.2; done
  check "$label" "$(tr '\n' ' ' <"$tmp/order")" "$want"
  wait
}
s=1000000000000   # 1000 s
order_case "lower priority number runs first, although registered later" "B A " "$s" "A 5 $s" "B 2 $((s + 1))"
order_case "equal priority: FIFO" "A B " "$s" "A 5 $s" "B 5 $((s + 1000000000))"
# aging 1200 s per step: A prio 9 waited 3000 s = 2 steps -> eff 7 beats fresh B prio 8
now=$((s + 3000 * 1000000000))
order_case "aged waiter overtakes a fresh one" "A B " "$now" "A 9 $s" "B 8 $now"
# floor 3: A prio 9 waited very long -> eff 3, never in front of prio 2
now=$((s + 100000 * 1000000000))
order_case "aging stops at the floor: prio 2 stays in front" "B A " "$now" "A 9 $s" "B 2 $now"

# 5. auto-slot guard (forced values; the guard is read before the first slot is taken)
printf 'MemAvailable: %s kB\n' $((100 * 1048576)) >"$tmp/mem_ok"
printf 'MemAvailable: %s kB\n' $((10 * 1048576)) >"$tmp/mem_low"
echo "0.1 0.1 0.5 1/100 1" >"$tmp/load_ok"; echo "30 30 30 1/100 1" >"$tmp/load_high"
guard() { # <disk gb> <mem file> <load file> <llama cmd>
  newdir; rm -f "$tmp/warn.txt"
  BUILD_SLOTS_DISK_FAKE_GB="$1" BUILD_SLOTS_MEMINFO="$tmp/$2" BUILD_SLOTS_LOADAVG="$tmp/$3" BUILD_SLOTS_LLAMA_CMD="$4" \
    bash "$tool" true 2>&1 >/dev/null | grep -m1 "slot limit" || true
}
guard 1000 mem_ok load_ok false | grep -q "slot limit 4: guard satisfied" && ok "guard satisfied: 4 slots" || bad "guard satisfied: 4 slots"
guard 200 mem_ok load_ok false | grep -q "slot limit 3:" && ok "disk 200 GB: 3 slots" || bad "disk 200 GB: 3 slots"
guard 1000 mem_low load_ok false | grep -q "slot limit 2: available RAM 10 GB" && ok "low RAM forces 2 slots" || bad "low RAM forces 2 slots"
guard 1000 mem_ok load_high false | grep -q "slot limit 2: load-15" && ok "high load forces 2 slots" || bad "high load forces 2 slots"
guard 1000 mem_ok load_ok true | grep -q "slot limit 2: llama-server running" && ok "llama forces 2 slots" || bad "llama forces 2 slots"
guard 100 mem_ok load_ok false | grep -q "slot limit 2: /srv free 100 GB" && ok "low disk forces 2 slots" || bad "low disk forces 2 slots"
[ -s "$tmp/warn.txt" ] && ok "low disk writes the warning line" || bad "low disk writes the warning line"
BUILD_SLOTS_MAX=3 guard 1000 mem_ok load_ok false | grep -q "slot limit 3: BUILD_SLOTS_MAX" && ok "BUILD_SLOTS_MAX caps the slots" || bad "BUILD_SLOTS_MAX caps the slots"
newdir
o="$(BUILD_SLOTS=5 BUILD_SLOTS_DISK_FAKE_GB=1 bash "$tool" true 2>&1)"
grep -q "slot limit 5: BUILD_SLOTS=5 set explicitly" <<<"$o" && ok "explicit BUILD_SLOTS skips the guard" || bad "explicit BUILD_SLOTS skips the guard"

# 6. --status is read-only and lists a live waiter
newdir; echo v2 >"$BUILD_DIR/build.wait/5-1000000000000-$$"
o="$(BUILD_TEST=1 BUILD_NOW_NS=1000000000000 bash "$tool" --status 2>&1)"
grep -q " live" <<<"$o" && ok "--status lists a live waiter" || bad "--status lists a live waiter"

# load guard: high load = no start (waits, then the timeout), low load = start, 0 = off
newdir
printf '99.00 80.00 50.00 1/100 1\n' >"$tmp/load-high"; printf '1.00 1.00 1.00 1/100 1\n' >"$tmp/load-low"
out="$(BUILD_SLOTS=1 BUILD_LOAD_MAX=40 BUILD_SLOTS_LOADAVG="$tmp/load-high" BUILD_TIMEOUT=3 bash "$tool" echo started 2>"$tmp/err")"; rc=$?
check "load guard: load 99 >= 40 does not start the command" "$out" ""
[ "$rc" -ne 0 ] && ok "load guard: the wait ends in the timeout" || bad "load guard: the wait ends in the timeout"
grep -q "load 99.00 >= 40: waiting" "$tmp/err" && ok "load guard: says why it waits" || bad "load guard: says why it waits"
out="$(BUILD_SLOTS=1 BUILD_LOAD_MAX=40 BUILD_SLOTS_LOADAVG="$tmp/load-low" bash "$tool" echo started 2>/dev/null)"
check "load guard: load 1 starts" "$out" "started"
out="$(BUILD_SLOTS=1 BUILD_LOAD_MAX=0 BUILD_SLOTS_LOADAVG="$tmp/load-high" bash "$tool" echo started 2>/dev/null)"
check "load guard: BUILD_LOAD_MAX=0 is off" "$out" "started"

# start stagger: under pressure (load >= 20) a start only 60 s after the last one; below 20 or with 0 no stagger
newdir
printf '30.00 30.00 30.00 1/100 1\n' >"$tmp/load-mid"
date +%s >"$BUILD_DIR/build.last-start"
out="$(BUILD_SLOTS=1 BUILD_START_GAP=60 BUILD_SLOTS_LOADAVG="$tmp/load-mid" BUILD_TIMEOUT=3 bash "$tool" echo started 2>/dev/null)"; rc=$?
check "stagger: a start right after the last one waits (load 30)" "$out" ""
[ "$rc" -ne 0 ] && ok "stagger: the wait ends in the timeout" || bad "stagger: the wait ends in the timeout"
echo 1 >"$BUILD_DIR/build.last-start"
out="$(BUILD_SLOTS=1 BUILD_START_GAP=60 BUILD_SLOTS_LOADAVG="$tmp/load-mid" bash "$tool" echo started 2>/dev/null)"
check "stagger: an old last start lets the build go" "$out" "started"
now_stamp="$(cat "$BUILD_DIR/build.last-start")"; [ "$now_stamp" -gt 1000000 ] && ok "stagger: the start is stamped" || bad "stagger: the start is stamped"
date +%s >"$BUILD_DIR/build.last-start"
out="$(BUILD_SLOTS=1 BUILD_START_GAP=60 BUILD_SLOTS_LOADAVG="$tmp/load-low" bash "$tool" echo started 2>/dev/null)"
check "stagger: below load 20 there is no stagger" "$out" "started"
out="$(BUILD_SLOTS=1 BUILD_START_GAP=0 BUILD_SLOTS_LOADAVG="$tmp/load-mid" bash "$tool" echo started 2>/dev/null)"
check "stagger: BUILD_START_GAP=0 is off" "$out" "started"
if ( exec 7>>"$BUILD_DIR/build.start.lock"; flock -n 7 ); then ok "stagger: the start lock is free after the build"; else bad "stagger: the start lock is free after the build"; fi

# the herd: three waiters wake together under load 30 with an old last start and three free slots: exactly ONE starts in the first minute
newdir
echo 1 >"$BUILD_DIR/build.last-start"
for n in 1 2 3; do BUILD_SLOTS=3 BUILD_START_GAP=60 BUILD_SLOTS_LOADAVG="$tmp/load-mid" BUILD_TIMEOUT=5 bash "$tool" echo "started-$n" >"$tmp/herd-$n" 2>/dev/null & done
wait
started="$(cat "$tmp"/herd-* | grep -c '^started-')"
check "stagger: of three waiters under load exactly one starts" "$started" "1"

# default slots: four; the pause file refuses a new call; BUILD_SLOTS wins; the memory cap is unchanged
newdir
out="$(env -u BUILD_SLOTS_AUTO BUILD_SLOTS_LLAMA_CMD=false bash "$tool" echo x 2>&1 >/dev/null | grep -o 'slot 1 of [0-9]*')"
check "default: four slots" "$out" "slot 1 of 4"
out="$(env -u BUILD_SLOTS_AUTO BUILD_SLOTS=3 BUILD_SLOTS_LLAMA_CMD=false bash "$tool" echo x 2>&1 >/dev/null | grep -o 'slot 1 of [0-9]*')"
check "BUILD_SLOTS=3 wins" "$out" "slot 1 of 3"

# pause: with build.pause a new call is refused (rc 3, message), the override and --status still work, no file = normal
newdir
echo "reason test" >"$BUILD_DIR/build.pause"
out="$(BUILD_SLOTS=1 bash "$tool" echo started 2>"$tmp/err")"; rc=$?
check "pause: the command does not run" "$out" ""
check "pause: exit code 3" "$rc" "3"
grep -q "local builds are paused by the user, use CI" "$tmp/err" && ok "pause: says why" || bad "pause: says why"
out="$(BUILD_PAUSE_OVERRIDE=1 BUILD_SLOTS=1 bash "$tool" echo started 2>/dev/null)"
check "pause: BUILD_PAUSE_OVERRIDE=1 runs it" "$out" "started"
rm -f "$BUILD_DIR/build.pause"
out="$(BUILD_SLOTS=1 bash "$tool" echo started 2>/dev/null)"
check "pause: no file, no pause" "$out" "started"

# check only: locally `cargo check -p <one crate>` runs, nothing else (rc 3 with the reason), the override runs anything
newdir
printf '#!/usr/bin/env bash\necho "ran: $*"\n' >"$tmp/bin/cargo"; chmod +x "$tmp/bin/cargo"
run_co() { env -u BUILD_ANY_OVERRIDE PATH="$tmp/bin:$PATH" BUILD_SLOTS=1 BUILD_JOBS=3 bash "$tool" "$@" 2>"$tmp/err"; }
out="$(run_co cargo check -p x)"; rc=$?; check "check only: cargo check -p x runs" "$out" "ran: check -p x -j3"; check "check only: rc 0" "$rc" "0"
out="$(run_co cargo +stable check -p x)"; check "check only: a +toolchain is allowed" "$out" "ran: +stable check -p x -j3"
for bad_call in "cargo test -p x" "cargo clippy -p x" "cargo build -p x" "cargo check" "cargo check --workspace" "cargo check -p a -p b" "cargo check -p x --workspace" "cargo doc -p x" "bash scripts/gates.sh ." "true"; do
  # shellcheck disable=SC2086
  out="$(run_co $bad_call)"; rc=$?
  if [ "$rc" = 3 ] && [ -z "$out" ] && grep -q "refused: locally only" "$tmp/err"; then ok "check only: refused: $bad_call"; else bad "check only: '$bad_call' (rc $rc, out '$out')"; fi
done
out="$(BUILD_ANY_OVERRIDE=1 PATH="$tmp/bin:$PATH" BUILD_SLOTS=1 bash "$tool" cargo test -p x 2>/dev/null)"; check "check only: the override runs cargo test" "$out" "ran: test -p x -j8"
out="$(env -u BUILD_ANY_OVERRIDE BUILD_SLOTS=1 bash "$tool" --status 2>/dev/null | head -1)"; [ -n "$out" ] && ok "check only: --status is not refused" || bad "check only: --status refused"

if [ "$fails" = 0 ]; then echo "test_build_slot: all ok"; else echo "test_build_slot: $fails failures"; exit 1; fi
