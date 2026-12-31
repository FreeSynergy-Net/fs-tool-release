#!/usr/bin/env bash
# test_land_gate.sh: rows for newest-no.sh on a made-up verdict file.
set -u; if [ -d "${FS_LAND_SCRATCH:-/srv/FreeSynergy/.scratch}" ]; then base=${FS_LAND_TMP:-${FS_LAND_SCRATCH:-/srv/FreeSynergy/.scratch}/tmp-land}; else base=${FS_LAND_TMP:-${TMPDIR:-/tmp}}; fi; mkdir -p "$base"; d=$(mktemp -d "$base/land-gate.XXXXXX"); trap 'rm -rf "$d"' EXIT
sha=0123456789abcdef0123456789abcdef01234567
sha2=89abcdef0123456789abcdef0123456789abcdef
sha3=aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
sha4=bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
cat > $d/v.md <<ROWS
| repo | sha | verdict | read |
|---|---|---|---|
| fs-x | $sha (b) | YES to land ff | [by Advisor1] a |
| fs-x | $sha (b) | NO to land | [by Advisor3] b |
| fs-x | $sha (b) | YES to land ff | [by Advisor4] c |
| fs-y | $sha (b) | NO to land | [by Advisor3] b |
| fs-y | $sha (b) | YES to land ff | [by Advisor3] later |
| fs-z | $sha (b) | YES to land ff | [by Advisor1] a |
| fs-z | $sha (b) | YES carry to land ff on green CI | [by Advisor3] a |
| fs-z | $sha (b) | YES to land ff and TAG v0.1.0 | [by Advisor4] a |
| fs-m1 | $sha (b) | YES for branch CI only; NO to land until M1 | [by Advisor1] a |
| fs-m2 | $sha (b) | CONTENT YES | [by Advisor1] a |
| fs-m3 | $sha (b) | WITHDRAWN | [by Advisor1] a |
| fs-m4 | $sha (b) | YES to land ff, not landable yet | [by Advisor1] a |
| fs-push | $sha (b) | YES to push unreviewed/x for branch CI | [by Advisor1] a |
| fs-two | $sha (b) and $sha2 (c) | NO to land | [by Advisor3] second head |
| fs-two | $sha (b) | YES to land ff | [by Advisor1] a |
| fs-par | $sha (b) | NO to land | [by Advisor3] on P |
| fs-par | $sha3 (merge commit, parents $sha2 and $sha) | YES to land ff | [by Advisor3] on H |
| fs-comma | $sha (a), $sha2 (b) | YES to land ff | [by Advisor1] a |
| fs-comma | $sha2 (b) | NO to land | [by Advisor3] on Q |
| fs-twin | $sha (b) and its CI twin $sha4 (c) | YES to land ff | [by Advisor1] a |
| fs-tagrow | TAG v0.1.0 at $sha | NO to tag | [by Advisor3] a |
| fs-open | $sha (b | YES to land ff | [by Advisor1] a |
| fs-a, fs-b | $sha (b) | NO to land | [by Advisor3] a |
| fs-pipe | $sha (b) | NO to land | a | text with | pipe [by Advisor3] |
| fs-pre | ${sha:0:8} (b) | YES to land ff | [by Advisor1] a |
| fs-nov | $sha (b) |  | [by Advisor1] a |
ROWS
f=0; n=0; t() { n=$((n+1)); got=$(NEWEST_NO_FILE=$d/v.md bash ${NEWEST_NO_SCRIPT:-$(dirname "$0")/newest-no.sh} "$1" "$sha"); if [ "$2" = "" ]; then [ -z "$got" ] || { echo "FAIL $1: got '$got' want nothing"; f=1; }; else [[ "$got" == *"$2"* ]] || { echo "FAIL $1: got '$got' want '$2'"; f=1; }; fi; }
t fs-x "Advisor3"; t fs-y ""; t fs-z ""; t fs-none ""
t fs-m1 "Advisor1"; t fs-m2 "Advisor1"; t fs-m3 "Advisor1"; t fs-m4 "Advisor1"
t fs-push "Advisor1"; V4=${NEWEST_NO_SCRIPT:-$(dirname "$0")/newest-no.sh}; g=$(NEWEST_NO_FILE=$d/v.md bash $V4 fs-twin $sha4); [ -z "$g" ] || { echo "FAIL twin counted as a head: '$g'"; f=1; }; n=$((n+1)); g=$(NEWEST_NO_FILE=$d/v.md bash $V4 fs-tagrow $sha); [ -z "$g" ] || { echo "FAIL a TAG row counted as a land row: '$g'"; f=1; }; n=$((n+1)); g=$(NEWEST_NO_FILE=$d/v.md bash $V4 fs-open $sha); [[ "$g" == *unclosed* ]] || { echo "FAIL unclosed ( not refused: '$g'"; f=1; }; n=$((n+1)); g=$(NEWEST_NO_FILE=$d/v.md bash $V4 fs-b $sha); [[ "$g" == *Advisor3* ]] || { echo "FAIL comma repo cell not read for the second name: '$g'"; f=1; }; n=$((n+1)); got3=$(NEWEST_NO_FILE=$d/v.md bash ${NEWEST_NO_SCRIPT:-$(dirname "$0")/newest-no.sh} fs-par $sha); [[ "$got3" == *Advisor3* ]] || { echo "FAIL fs-par: a mention in parentheses cleared a NO: '$got3'"; f=1; }; n=$((n+1)); got4=$(NEWEST_NO_FILE=$d/v.md bash ${NEWEST_NO_SCRIPT:-$(dirname "$0")/newest-no.sh} fs-comma $sha2); [[ "$got4" == *Advisor3* ]] || { echo "FAIL fs-comma second head: '$got4'"; f=1; }; n=$((n+1)); n=$((n+1)); got2=$(NEWEST_NO_FILE=$d/v.md bash ${NEWEST_NO_SCRIPT:-$(dirname "$0")/newest-no.sh} fs-two $sha2); [[ "$got2" == *Advisor3* ]] || { echo "FAIL fs-two second head: got '$got2'"; f=1; }; t fs-pipe "Advisor3"; t fs-pre "prefix"; t fs-nov "no verdict"
[ $f = 0 ] && echo "test_land_gate: $n rows pass, all ok"; exit $f
