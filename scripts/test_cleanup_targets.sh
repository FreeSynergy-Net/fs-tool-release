#!/bin/bash
# Test fuer cleanup-targets.sh (workflow cleanup-targets) mit Fake-Ordnern (Ort: .scratch/scratchtest-cleanup, wird am Ende geloescht).
S=$(dirname "$(realpath "$0")")/cleanup-targets.sh; B=/srv/FreeSynergy/.scratch/scratchtest-cleanup
H=/srv/FreeSynergy/.scratch/scratchtest-cleanup-aux; mkdir -p "$H"   # never /tmp (tmpfs = RAM, user rule 15.12.)
fail=0; ok() { echo "OK   $1"; }; bad() { echo "FAIL $1"; fail=1; }
SIG='Signature: 8a477f597d28d172789f06886806bc55'
tag() { mkdir -p "$1/debug"; printf '%s\n# This file is a cache directory tag created by cargo.\n' "$SIG" > "$1/CACHEDIR.TAG"; }
mk() { rm -rf "${B:?}"; mkdir -p "$B/.scratch/target/r1/old" "$B/.scratch/target/r1/new" "$B/.scratch/target/r2/w" "$B/sccache" "$B/nx/x" "$B/sonnet" "$B/other/wt1" "$B/other/src" "$B/home/.cargo/registry" "$B/other/tl/target/debug" "$B/other/srcp/target/debug" "$B/other/srcp/target/src" "$B/other/nolay/target/x" "$B/other/busytl/target/debug" "$B/cache/sccache/debug" "$B/other/gen"
  for t in .scratch/target/r1/old .scratch/target/r1/new .scratch/target/r2/w other/wt1; do tag "$B/$t"; done
  tag "$B/other/src"; echo '[package]' > "$B/other/src/Cargo.toml"; tag "$B/home/.cargo/registry"; tag "$B/cache/sccache"; printf 'Signature: 8a477f597d28d172789f06886806bc55\n# made by someone else\n' > "$B/other/gen/CACHEDIR.TAG"; mkdir -p "$B/other/gen/debug"
  for f in .scratch/target/r1/old .scratch/target/r1/new .scratch/target/r2/w sccache nx/x sonnet other/wt1 other/src home/.cargo/registry other/tl/target other/srcp/target other/nolay/target other/busytl/target cache/sccache other/gen; do echo x > "$B/$f/f"; done
  touch -d '3 hours ago' $(find "$B/.scratch/target/r1/old" "$B/.scratch/target/r2/w" "$B/other" "$B/home" "$B/cache" "$B/sccache" "$B/nx" "$B/sonnet") ; }
run() { env -u HIGH -u LOW -u AGE_MIN CLEANUP_DATA=/nonexistent ROOT=$B TARGET_ROOT=$B/.scratch/target LOG=$B/log "$S" "$@"; }
n() { find "$B" -type f ! -name log ! -name CACHEDIR.TAG | wc -l; }
mk; c=$(n); run --worktree r1/old >/dev/null; [ -d $B/.scratch/target/r1/old ] && [ "$(n)" = "$c" ] && ok "worktree Trockenlauf loescht nichts" || bad "worktree Trockenlauf"
APPLY=1 run --worktree r1/old >/dev/null; rc=$?
[ $rc = 0 ] && [ ! -e $B/.scratch/target/r1/old ] && [ -d $B/.scratch/target/r1/new ] && [ -d $B/.scratch/target/r2/w ] && ok "worktree loescht nur den genannten Ordner" || bad "worktree loescht"
for bad_arg in "../sccache" "r1/../../sccache" "/etc" "r1" "r1/old/x" "$B/sccache"; do
  mk; APPLY=1 run --worktree "$bad_arg" >/dev/null 2>&1; rc=$?
  [ $rc != 0 ] && [ -d $B/sccache ] && [ -d $B/.scratch/target/r1/old ] && ok "Ablehnung '$bad_arg' (rc=$rc)" || bad "Ablehnung '$bad_arg' rc=$rc"; done
mk; ln -s "$B/sccache" "$B/.scratch/target/r1/link"; APPLY=1 run --worktree r1/link >/dev/null 2>&1; rc=$?
[ $rc != 0 ] && [ -d $B/sccache ] && ok "Symlink abgelehnt (rc=$rc)" || bad "Symlink"
mk; mkdir -p $H/cl; cp /bin/sleep $H/cl/cargo; ( cd /; CARGO_TARGET_DIR=$B/.scratch/target/r2/w exec $H/cl/cargo 30 ) & sp=$!; sleep 0.5
mk2=1; ( APPLY=1 run --worktree r2/w >/dev/null 2>&1 ); rc=$?; kill $sp 2>/dev/null; wait $sp 2>/dev/null
[ $rc = 3 ] && [ -d $B/.scratch/target/r2/w ] && ok "laufender cargo (Umgebung) schuetzt (rc=$rc)" || bad "Schutz cargo rc=$rc"
mk; USE_FAKE=69 APPLY=1 run --auto >/dev/null; [ "$(n)" = 16 ] && ok "auto unter 70% fasst nichts an" || bad "auto <70"
mk; USE_FAKE=75 APPLY=1 run --auto >/dev/null; rc=$?
[ $rc = 0 ] && [ ! -e $B/.scratch/target/r1/old ] && [ ! -e $B/.scratch/target/r2/w ] && [ -d $B/.scratch/target/r1/new ] && [ -d $B/sccache ] && [ -d $B/nx/x ] && [ -d $B/sonnet ] \
  && [ ! -e $B/other/wt1 ] && [ ! -e $B/other/tl/target ] && [ -d $B/other/srcp/target ] && [ -d $B/other/nolay/target ] && [ -d $B/other/gen ] && [ -d $B/cache/sccache ] && [ -d $B/other/src ] && [ -d $B/home/.cargo/registry ] \
  && ok "auto loescht alte CACHEDIR.TAG-Ordner in mehreren Wurzeln (target + other), nie neue/Quellen/.cargo/sccache; tagless by name covered, source-named target, no-layout, non-cargo tag skipped/nx/sonnet" || bad "auto 75"
mk; USE_FAKE=75 run --auto >/dev/null; [ "$(n)" = 16 ] && ok "auto Trockenlauf loescht nichts" || bad "auto dry"
# M1: Aufruf wie build-slot (export im Skript, nicht in der exec-Umgebung; Ordner alt) -> eigener Ordner bleibt, fremder alter geht
mk; ( cd /; export CARGO_TARGET_DIR=$B/.scratch/target/r1/old; { mkdir -p "$CARGO_TARGET_DIR" && touch "$CARGO_TARGET_DIR"; } 2>/dev/null || true
  env -u TARGET_ROOT ROOT=$B TARGET_ROOT=$B/.scratch/target LOG=$B/log USE_FAKE=75 APPLY=1 "$S" --auto >/dev/null 2>&1 )
[ -d $B/.scratch/target/r1/old ] && [ ! -e $B/.scratch/target/r2/w ] && ok "M1 eigener Ordner (export im Skript) bleibt, fremder alter wird geloescht" || bad "M1 eigener Ordner"
mk; USE_FAKE=abc APPLY=1 run --auto >/dev/null 2>&1; [ "$(n)" = 16 ] && ok "S3 df-Fehler loescht nichts" || bad "S3"
mk; APPLY=1 ROOT=/usr LOG=$B/log USE_FAKE=75 "$S" --auto >/dev/null 2>&1; rc=$?; [ $rc = 2 ] && [ "$(n)" = 16 ] && ok "S1 ROOT ausserhalb /srv/FreeSynergy abgelehnt (rc=2)" || bad "S1 rc=$rc"
# M1-Rest: wartender build-slot haelt seinen Ordner frisch (Ordner kuenstlich 3 h alt gemacht, nach <= 65 s wieder frisch)
mk; mkdir -p $B/bs; : > $B/bs/build.lock.1; ( flock $B/bs/build.lock.1 sleep 95 ) & hp=$!; sleep 1
( cd /srv/FreeSynergy/.scratch && BUILD_DIR=$B/bs BUILD_SLOTS=1 BUILD_TIMEOUT=80 BUILD_NO_SHARED_TARGET=1 BUILD_NO_AUTO_CLEANUP=1 CARGO_TARGET_DIR=$B/.scratch/target/r1/old ./build-slot.sh true >/dev/null 2>&1 ) & wp=$!
sleep 4; touch -d '3 hours ago' $B/.scratch/target/r1/old; sleep 64
[ -n "$(find $B/.scratch/target/r1/old -maxdepth 0 -mmin -5)" ] && ok "wartender Bau haelt Ordner frisch" || bad "wartender Bau"
kill $wp $hp 2>/dev/null; wait 2>/dev/null
# S10: cargo-Sperre schuetzt; S12: Eltern-Ordner im environ schuetzt
mk; mkdir -p $B/.scratch/target/r2/w/debug; : > $B/.scratch/target/r2/w/debug/.cargo-lock; touch -d '3 hours ago' $B/.scratch/target/r2/w/debug/.cargo-lock $B/.scratch/target/r2/w/debug $B/.scratch/target/r2/w
( flock $B/.scratch/target/r2/w/debug/.cargo-lock sleep 5 ) & sleep 1; USE_FAKE=75 APPLY=1 run --auto >/dev/null 2>&1; wait
[ -d $B/.scratch/target/r2/w ] && [ ! -e $B/.scratch/target/r1/old ] && ok "S10 .cargo-lock schuetzt" || bad "S10"
mk; cp /bin/sleep $H/cl/cargo; ( cd /; CARGO_TARGET_DIR=$B/.scratch/target/r2 exec $H/cl/cargo 8 ) & sp=$!; sleep 0.5
USE_FAKE=75 APPLY=1 run --auto >/dev/null 2>&1; kill $sp 2>/dev/null; wait $sp 2>/dev/null
[ -d $B/.scratch/target/r2/w ] && ok "S12 Elternordner im environ schuetzt" || bad "S12"
# C1 Daten: Schwellen aus der Datei (Profil default und strict), Quelle in der Ausgabe, Rueckfall ohne Datei, Umgebung ueberschreibt
mk; printf '%s\n' '# test' '[profile.default]' 'high = 50   # percent' 'low = 40' 'age_min = 10' '[profile.strict]' 'high = 90' 'low = 80' 'age_min = 10' > $H/ct-data.toml
o=$(env -u HIGH -u LOW -u AGE_MIN CLEANUP_DATA=$H/ct-data.toml ROOT=$B LOG=$B/log USE_FAKE=45 "$S" --auto); echo "$o" | grep -q "high=50 low=40 age_min=10 (source: data)" && echo "$o" | grep -q "nothing to do" && [ "$(n)" = 16 ] && ok "C1 Daten: unter 50% nichts, source: data" || bad "C1 data below"
env -u HIGH -u LOW -u AGE_MIN CLEANUP_DATA=$H/ct-data.toml ROOT=$B LOG=$B/log USE_FAKE=55 APPLY=1 "$S" --auto >/dev/null; [ ! -e $B/other/wt1 ] && [ ! -e $B/.scratch/target/r1/old ] && ok "C1 Daten: ab 50% wird geraeumt" || bad "C1 data above"
mk; o=$(env -u HIGH -u LOW -u AGE_MIN CLEANUP_PROFILE=strict CLEANUP_DATA=$H/ct-data.toml ROOT=$B LOG=$B/log USE_FAKE=75 "$S" --auto); echo "$o" | grep -q "high=90" && [ "$(n)" = 16 ] && ok "C1 Profil strict gelesen" || bad "C1 strict"
mk; o=$(env -u HIGH -u LOW -u AGE_MIN CLEANUP_DATA=/nonexistent ROOT=$B LOG=$B/log USE_FAKE=75 "$S" --auto); echo "$o" | grep -q "high=70 low=60 age_min=60 (source: fallback)" && ok "C1 Rueckfall ohne Datei: source: fallback" || bad "C1 fallback"
mk; o=$(CLEANUP_DATA=$H/ct-data.toml HIGH=95 ROOT=$B LOG=$B/log USE_FAKE=75 "$S" --auto); echo "$o" | grep -q "high=95.*source: env" && [ "$(n)" = 16 ] && ok "C1 Umgebung ueberschreibt Daten" || bad "C1 env"
# C2 Wurzel ausserhalb .scratch/target: laufender cargo mit CARGO_TARGET_DIR schuetzt; ohne cargo wird geraeumt
mk; mkdir -p $H/cl; cp /bin/sleep $H/cl/cargo; ( cd /; CARGO_TARGET_DIR=$B/other/wt1 exec $H/cl/cargo 8 ) & sp=$!; sleep 0.5
USE_FAKE=75 APPLY=1 run --auto >/dev/null 2>&1; kill $sp 2>/dev/null; wait $sp 2>/dev/null
[ -d $B/other/wt1 ] && [ ! -e $B/.scratch/target/r1/old ] && ok "C2 busy per CARGO_TARGET_DIR in anderer Wurzel schuetzt, andere alte gehen" || bad "C2 busy"
# C4 busy tagless target (cargo with CARGO_TARGET_DIR) is skipped, the idle tagless one goes; sccache never
mk; mkdir -p $H/cl; cp /bin/sleep $H/cl/cargo; ( cd /; CARGO_TARGET_DIR=$B/other/busytl/target exec $H/cl/cargo 8 ) & sp=$!; sleep 0.5
USE_FAKE=75 APPLY=1 run --auto >/dev/null 2>&1; kill $sp 2>/dev/null; wait $sp 2>/dev/null
[ -d $B/other/busytl/target ] && [ ! -e $B/other/tl/target ] && [ -d $B/cache/sccache ] && ok "C4 busy tagless skipped, idle tagless deleted, sccache skipped" || bad "C4"
# C5 a recently touched tagless target stays
mk; touch $B/other/tl/target/debug $B/other/tl/target/f; USE_FAKE=75 APPLY=1 run --auto >/dev/null 2>&1; [ -d $B/other/tl/target ] && ok "C5 young tagless target stays" || bad "C5"
# C3 Symlink-Ordner mit Tag wird nie angefasst
mk; ln -s "$B/sccache" "$B/other/linkt"; USE_FAKE=75 APPLY=1 run --auto >/dev/null 2>&1; [ -d $B/sccache ] && [ -f $B/sccache/f ] && ok "C3 Symlink bleibt" || bad "C3"
# T1..T4 --auto-tmp: only /tmp/claude-*/ below the tmp root, profile tmp (fallback 25/15), alarm rc 4
mkt() { mk; T=$B/tmp; mkdir -p $T/claude-1002/s1/scratchpad/g3/target/debug $T/claude-1002/s2/x/src $T/other-user/t/target/debug $T/svc/target/debug
  for f in claude-1002/s1/scratchpad/g3/target other-user/t/target svc/target; do echo x > $T/$f/f; done; touch -d '3 hours ago' $(find $T) ; }
runt() { env -u HIGH -u LOW -u AGE_MIN CLEANUP_DATA=/nonexistent ROOT=$B TMP_ROOT=$B/tmp LOG=$B/log "$S" "$@"; }
mkt; o=$(USE_FAKE=20 APPLY=1 runt --auto-tmp); echo "$o" | grep -q "high=25 low=15 age_min=60 (source: fallback)" && [ -d $T/claude-1002/s1/scratchpad/g3/target ] && ok "T1 tmp: below 25 % nothing, fallback 25/15" || bad "T1"
mkt; USE_FAKE=30 APPLY=1 runt --auto-tmp >/dev/null; rc=$?; [ ! -e $T/claude-1002/s1/scratchpad/g3/target ] && [ -d $T/other-user/t/target ] && [ -d $T/svc/target ] && ok "T2 tmp: target under claude-*/ goes, other users/services stay (rc=$rc)" || bad "T2"
mkt; USE_FAKE=30 runt --auto-tmp >/dev/null; [ -d $T/claude-1002/s1/scratchpad/g3/target ] && ok "T3 tmp dry run deletes nothing" || bad "T3"
mkt; APPLY=1 USE_FAKE=30 ROOT=$B "$S" --auto >/dev/null 2>&1; [ -d $T/claude-1002/s1/scratchpad/g3/target ] && ok "T4 plain --auto never looks into the tmp root" || bad "T4"
mkt; USE_FAKE=30 APPLY=1 runt --auto-tmp >/dev/null 2>&1; rc=$?; [ $rc = 4 ] && grep -q "ALARM" $B/log && ok "T5 alarm rc 4 when the usage stays high" || bad "T5 rc=$rc"
rm -rf "${B:?}" "${H:?}"; echo "Ergebnis: $([ $fail = 0 ] && echo ALLES OK || echo FEHLER)"; exit $fail
