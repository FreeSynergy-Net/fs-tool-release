#!/usr/bin/env bash
# Self test of scripts/index-nightly.sh with a fake fs-release and a file:// old index: equal (site holds the .crate files after the list), different,
# red, could-not-ask (rc 3, no site). The work folder is under TEST_TMPDIR/TMPDIR, never a bare /tmp outside CI.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
base=${TEST_TMPDIR:-${TMPDIR:-}}
[ -n "$base" ] || { [ -n "${CI:-}" ] && base=/tmp; } || { echo "set TEST_TMPDIR (not /tmp)"; exit 1; }
w=$(mktemp -d "$base/index-nightly-test.XXXXXX"); trap 'rm -rf "$w"' EXIT
git init -q "$w/tool"; git -C "$w/tool" -c user.name=t -c user.email=t@t commit -q --allow-empty -m t
git init -q "$w/old"; mkdir -p "$w/old/crates/fs-a"; echo old >"$w/old/crates/fs-a/fs-a-0.1.0.crate"
git -C "$w/old" add -A; git -C "$w/old" -c user.name=t -c user.email=t@t commit -q -m old
c1=$(git -C "$w/old" rev-parse HEAD)
mkdir -p "$w/tool/data"; printf '# source: fs-crates commit %s\n' "$c1" >"$w/tool/data/crate-import.toml"
# an old-index extra: a crate the old index took after the import commit and before the freeze point
mkdir -p "$w/old/crates/fs-e"; echo extra >"$w/old/crates/fs-e/fs-e-0.3.0.crate"
git -C "$w/old" add -A; git -C "$w/old" -c user.name=t -c user.email=t@t commit -q -m extra
c2=$(git -C "$w/old" rev-parse HEAD)
printf '# source: fs-crates commit %s\n# freeze: fs-crates commit %s\n\n' "$c1" "$c2" >"$w/tool/data/expected-additions.toml"
# the old index moves on after the commit the import list names: the night must compare against the named commit, not the newest
mkdir -p "$w/old/crates/fs-z"; echo newer >"$w/old/crates/fs-z/fs-z-9.9.9.crate"
git -C "$w/old" add -A; git -C "$w/old" -c user.name=t -c user.email=t@t commit -q -m newer
cat >"$w/fake" <<'FAKE'
#!/usr/bin/env bash
# fake fs-release: MODE picks the outcome
echo "$*" >>"$ARGS_LOG"
case "$2" in
  fetch-locks) [ "$MODE" = asklocks ] && exit 3; [ "$MODE" = redlocks ] && exit 1
               while [ $# -gt 0 ]; do [ "$1" = --out ] && lo=$2; shift; done; mkdir -p "$lo"; echo 'version = 3' >"$lo/fs-x.lock"; echo "result=fetched fetched=1 no_lock=0" ;;
  generate) [ "$MODE" = ask ] && { echo "result=could-not-ask"; exit 3; }
            [ "$MODE" = red ] && { echo "result=red"; exit 1; }
            while [ $# -gt 0 ]; do [ "$1" = --out ] && out=$2; [ "$1" = --scratch ] && s=$2; [ "$1" = --import-triples ] && tr=$2; [ "$1" = --dropped-out ] && dr=$2; shift; done
            : >"$tr"; : >"$dr"
            mkdir -p "$out"; printf 'fs-a\t0.1.0\timported\t00\timport:00\n' >"$out/crates-class.tsv"
            mkdir -p "$out"; echo '{}' >"$out/config.json"; echo "x  config.json" >"$out/MANIFEST.sha256"; echo new >"$s/fs-b-0.2.0-beta.crate"
            a=$(sha256sum "$OLDDIR/crates/fs-a/fs-a-0.1.0.crate" | cut -d' ' -f1)
            b=$(sha256sum "$s/fs-b-0.2.0-beta.crate" | cut -d' ' -f1)
            mkdir -p "$out/fs/-a" "$out/fs/-b"; printf '{"name":"fs-a","vers":"0.1.0","cksum":"%s"}\n' "$a" >"$out/fs/-a/fs-a"; printf '{"name":"fs-b","vers":"0.2.0-beta","cksum":"%s"}' "$b" >"$out/fs/-b/fs-b"
            [ "$MODE" = extra ] && { e=$(sha256sum "$OLDDIR/crates/fs-e/fs-e-0.3.0.crate" | cut -d' ' -f1); mkdir -p "$out/fs/-e"; printf '{"name":"fs-e","vers":"0.3.0","cksum":"%s"}\n' "$e" >"$out/fs/-e/fs-e"; }
            [ "$MODE" = leftover ] && echo refused >"$s/fs-c-9.9.9.crate"
            [ "$MODE" = dup ] && echo other >"$s/fs-a-0.1.0.crate"
            echo "result=written files=2" ;;
  compare)  [ "$MODE" = diff ] && { echo "result=different rows=1"; exit 1; }; echo "result=equal rows=1"; if [ "$MODE" = eqbadrc ]; then exit 1; fi ;;
esac
FAKE
chmod +x "$w/fake"
run() { MODE=$1 ARGS_LOG="$w/args-$1.log" OLDDIR="$w/old" OLD_INDEX_URL="file://$w/old" GITHUB_STEP_SUMMARY="$w/sum" bash "$here/index-nightly.sh" "$w/fake" "$w/tool" "$w/work-$1" "$w/site-$1" | tail -1; }
declare -A RC OUT
for m in equal diff red ask leftover dup eqbadrc extra asklocks redlocks; do set +e; out=$(run $m); rc=$?; set -e; echo "$m rc=$rc $out"; RC[$m]=$rc; OUT[$m]=$out; done
[ "${RC[leftover]}" = 0 ] && [ ! -e "$w/site-leftover/crates/fs-c" ] || { echo "FAIL: a refused download left in scratch was published"; exit 1; }
grep -q 'left_out=1' <<<"${OUT[leftover]}" || { echo "FAIL: the left-out file is not counted in the summary"; exit 1; }
[ "${RC[extra]}" = 0 ] && [ -f "$w/site-extra/crates/fs-e/fs-e-0.3.0.crate" ] || { echo "FAIL: an old-index extra (taken after the import commit) must reach the site from the freeze commit"; exit 1; }
[ "${RC[asklocks]}" = 3 ] && [ ! -e "$w/site-asklocks" ] || { echo "FAIL: a fetch-locks that could not ask must be rc 3 and leave no site"; exit 1; }
[ "${RC[redlocks]}" = 1 ] && [ ! -e "$w/site-redlocks" ] || { echo "FAIL: a failed fetch-locks must be red and leave no site"; exit 1; }
g=$(grep ' generate ' "$w/args-equal.log"); c=$(grep ' compare ' "$w/args-equal.log")
for flag in --locks --served --dropped-in --import-triples --dropped-out; do grep -q -- "$flag" <<<"$g" || { echo "FAIL: generate got no $flag"; exit 1; }; done
grep -q -- "--dropped" <<<"$c" || { echo "FAIL: compare got no --dropped"; exit 1; }
[ -d "$w/work-equal/no-served" ] && [ -f "$w/work-equal/no-dropped" ] && [ ! -s "$w/work-equal/no-dropped" ] || { echo "FAIL: the first deploy must pass an empty folder and an empty file"; exit 1; }
[ -f "$w/work-equal/meta/import-triples.toml" ] && [ -f "$w/work-equal/meta/dropped.tsv" ] || { echo "FAIL: the meta folder lacks the triples or the dropped file"; exit 1; }
[ "${RC[eqbadrc]}" = 1 ] || { echo "FAIL: result=equal with a failing compare exit code must be red"; exit 1; }
[ "${RC[dup]}" = 1 ] || { echo "FAIL: a same-name file with other bytes must be red"; exit 1; }
[ "${RC[equal]}" = 0 ] && [ "${RC[diff]}" = 1 ] && [ "${RC[red]}" = 1 ] && [ "${RC[ask]}" = 3 ] || { echo "FAIL: exit codes"; exit 1; }
[ -f "$w/site-equal/crates/fs-a/fs-a-0.1.0.crate" ] && [ -f "$w/site-equal/crates/fs-b/fs-b-0.2.0-beta.crate" ] || { echo "FAIL: crate files not in the site"; exit 1; }
! grep -q '\.crate' "$w/site-equal/MANIFEST.sha256" || { echo "FAIL: list names a .crate"; exit 1; }
[ ! -e "$w/site-ask" ] && [ ! -e "$w/site-red" ] || { echo "FAIL: a site exists after a failed night"; exit 1; }
grep -q "old_index_commit=$c1" <<<"${OUT[equal]}" || { echo "FAIL: the night did not compare against the commit the import list names"; exit 1; }
if [ -e "$w/site-equal/crates/fs-z" ] || ! grep -q 'left_out=0' <<<"${OUT[equal]}"; then echo "FAIL: a version newer than the import commit reached the site"; exit 1; fi
mv "$w/tool/data/expected-additions.toml" "$w/additions.keep"; set +e; noadd=$(run noadditions); arc=$?; set -e; mv "$w/additions.keep" "$w/tool/data/expected-additions.toml"
if [ "$arc" != 1 ] || ! grep -q "result=red" <<<"$noadd" || ! grep -q "expected-additions.toml is missing" <<<"$noadd"; then echo "FAIL: a missing additions list must be red with a plain message (rc=$arc out=$noadd)"; exit 1; fi
rm "$w/tool/data/crate-import.toml"; set +e; none=$(run noimport); nrc=$?; set -e
if [ "$nrc" != 1 ] || ! grep -q "result=red" <<<"$none"; then echo "FAIL: a missing import list must be red (rc=$nrc out=$none)"; exit 1; fi
echo "index-nightly selftest OK"
