#!/usr/bin/env bash
# Pattern: none (test).
# Self test of scripts/gates-complete (workflow pin-cascade) with a FAKE build slot and a fake gates.sh (no cargo): the scripts come from the highest fs-release tag the repo's CI pins
# (not main), the three runs (local, CI=true, flat clone without tags) go one after the other through the build slot with CARGO_BUILD_JOBS/BUILD_PRIORITY, a red run stops the rest
# and is red with its rc, the NAMED EXCEPTION (fs-release, flat run, one test) is applied only there and always visible, the rc lines and error lines are listed whole, a fmt that changes files is red. Mutants: the rc ignored, the oldest tag taken.
#   bash scripts/test_cascade_gates.sh
set -uo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
mkdir -p "$here/../.test-tmp"; tmp="$(TMPDIR="${TEST_TMPDIR:-$here/../.test-tmp}" mktemp -d)"  # never /tmp (RAM, rule [PLATTE])
trap 'rm -rf "$tmp"; rmdir "$here/../.test-tmp" 2>/dev/null' EXIT
fails=0
: >"$tmp/.fails"  # every failure is ALSO written to this file: a failure in a subshell, pipe or background job cannot be lost (Opus N4)
ok() { echo "ok   $1"; }
bad() { echo "FAIL $1"; fails=$((fails + 1)); echo "$1" >>"$tmp/.fails"; }
chk() { local name="$1"; shift; if "$@"; then ok "$name"; else bad "$name"; fi; }
export GIT_AUTHOR_NAME=t GIT_AUTHOR_EMAIL=t@t GIT_COMMITTER_NAME=t GIT_COMMITTER_EMAIL=t@t
q() { python3 -I -c 'import json,sys; d=json.load(open(sys.argv[1])); print(eval(sys.argv[2]))' "$1" "$2"; }

# fs-release stand-in: v0.0.9 has a gates.sh that FAILS, v0.0.10 one that works (the CI of `app` pins both, the highest counts)
rel="$tmp/fs-release"; git init -q -b main "$rel"; mkdir -p "$rel/scripts"; echo 1.90.0 >"$rel/RUST_VERSION"
printf '#!/usr/bin/env bash\necho "gate fmt: rc=0"; exit 1\n' >"$rel/scripts/gates.sh"; git -C "$rel" add -A; git -C "$rel" commit -qm old; git -C "$rel" tag v0.0.9
cat >"$rel/scripts/gates.sh" <<'G'
#!/usr/bin/env bash
# fake: records the mode in $FAKE_OUT, fails in the mode named by $FAKE_FAIL (local | ci)
mode=local; [ "${CI:-}" = true ] && mode=ci
printf '%s prio=%s jobs=%s tags=%s root=%s target=%s skip=%s\n' "$mode" "$BUILD_PRIORITY" "$CARGO_BUILD_JOBS" "$(git -C "$1" tag | wc -l)" "$1" "${CARGO_TARGET_DIR:-}" "${FS_GATES_SKIP_TEST:-}" >>"$FAKE_OUT"
echo "gate fmt: rc=0"
if [ "${FAKE_FAIL:-}" = "$mode" ]; then echo "error: boom in $mode"; echo "gates FAILED: line 3: rc=1" >&2; exit 1; fi
echo "gate test: rc=0"; echo "gates ok"
G
git -C "$rel" add -A; git -C "$rel" commit -qm new; git -C "$rel" tag v0.0.10
printf '#!/usr/bin/env bash\nexec "$@"\n' >"$tmp/slot.sh"; chmod +x "$tmp/slot.sh"
app="$tmp/app"; git init -q -b main "$app"; mkdir -p "$app/.github/workflows"
printf 'jobs:\n  a:\n    uses: FreeSynergy-Net/fs-release/.github/workflows/check.yml@v0.0.9\n  b:\n    uses: FreeSynergy-Net/fs-release/.github/workflows/check.yml@v0.0.10\n' >"$app/.github/workflows/check.yml"
echo x >"$app/a.txt"; git -C "$app" add -A; git -C "$app" commit -qm one; git -C "$app" tag v0.0.1
export FS_RELEASE_REPO="$rel" FS_GATES_BUILD_SLOT="$tmp/slot.sh" FS_GATES_FMT=true FS_GATES_SCRATCH="$tmp/scratch" FAKE_OUT="$tmp/out.txt"
# the remote base for the deadline check (ls-remote of fs-release): a local bare repo without the tag v0.0.12 (never the network)
base="$tmp/base"; git init -q --bare -b main "$base/fs-release"; export FS_CASCADE_BASE="file://$base"
export CI=true CARGO_TERM_COLOR=always  # a caller in CI mode must not leak into the local run
unset CARGO_TARGET_DIR  # the real run (build slot) has it set; the cases below look at the target of the tool only
export FS_GATES_SKIP_TEST=leaked  # nor a skip of the caller (the real flat run of fs-release has it set): only the named exception may set it
run() { python3 -I "$here/gates-complete" --repo-dir "$app" --log-dir "$tmp/logs" "$@"; }

: >"$FAKE_OUT"; run >"$tmp/o.json"; rc=$?
chk "gates: all three runs green (rc 0), scripts of the highest pinned tag v0.0.10" [ "$rc" -eq 0 ] && chk "gates: all three runs green (rc 0), scripts of the highest pinned tag v0.0.10 [part 2]" [ "$(q "$tmp/o.json" '(d["scripts"]["tag"], [l["name"] for l in d["runs"]])')" = "('v0.0.10', ['local', 'ci', 'flat-without-tags'])" ]
chk "gates: CARGO_BUILD_JOBS=4 and BUILD_PRIORITY=0 reach every run" [ "$(grep -c 'prio=0 jobs=4' "$FAKE_OUT")" = 3 ]
chk "gates: run 1 local, runs 2 and 3 with CI=true" [ "$(cut -d' ' -f1 "$FAKE_OUT" | paste -sd, -)" = "local,ci,ci" ]
chk "gates: the flat clone has NO tags, the checkout has one" [ "$(grep -o 'tags=[0-9]*' "$FAKE_OUT" | paste -sd, -)" = "tags=1,tags=1,tags=0" ]
chk "gates: the rc lines of every gate are listed whole" [ "$(q "$tmp/o.json" 'all("gate test: rc=0" in l["gates"] for l in d["runs"])')" = True ]
: >"$FAKE_OUT"; FAKE_FAIL=ci run --jobs 2 --prioritaet 3 >"$tmp/o.json"; rc=$?
chk "gates: a red CI run is red with its rc (rc 1)" [ "$rc" -eq 1 ] && chk "gates: a red CI run is red with its rc (rc 1) [part 2]" [ "$(q "$tmp/o.json" '(d["runs"][1]["rc"], d["red"])')" = "(1, True)" ]
chk "gates: the error lines are listed, never cut" [ "$(q "$tmp/o.json" '"error: boom in ci" in d["runs"][1]["error"] and any("FAILED" in x for x in d["runs"][1]["error"])')" = True ]
chk "gates: after a red run the rest still runs ([GATES-SAMMELLISTE]: no stop at the first red; the flat run is red too, rc 1)" [ "$(q "$tmp/o.json" 'd["runs"][2]["rc"]')" = 1 ] && chk "gates: after a red run the rest still runs [part 2]" [ "$(wc -l <"$FAKE_OUT")" = 3 ]
chk "gates: jobs and priority are passed on" grep -q 'prio=3 jobs=2' "$FAKE_OUT"
run --without-flat-check >"$tmp/o.json"
chk "gates: --without-flat-check runs two" [ "$(q "$tmp/o.json" 'len(d["runs"])')" = 2 ]
FS_GATES_FMT="sh -c 'echo y >>a.txt'" run >"$tmp/o.json"; rc=$?
git -C "$app" checkout -q a.txt
chk "gates: a fmt that changes files is red (commit the formatted tree first) and the gates still run to collect everything" [ "$rc" -eq 1 ] && chk "gates: a fmt that changes files is red [part 2]" [ "$(q "$tmp/o.json" '(d["fmt"]["changed"], d["runs"][0]["rc"])')" = "(True, 0)" ]
run --jobs 0 >"$tmp/o.json"; rc=$?
chk "gates: bad jobs is bad input (rc 2)" [ "$rc" -eq 2 ]
run --scripts-tag v9.9.9 >"$tmp/o.json"; rc=$?
chk "gates: a tag that fs-release does not have is bad input (rc 2), never main" [ "$rc" -eq 2 ]
# mutants
mkdir -p "$tmp/mut"; cp -r "$here/cascade_lib" "$tmp/mut/"
python3 -I - "$here/gates-complete" "$tmp/mut/gates-complete" <<'PY'
import sys
t = open(sys.argv[1], encoding="utf-8").read()
old = 'if runs[-1]["rc"] != 0:'
assert old in t
open(sys.argv[2], "w", encoding="utf-8").write(t.replace(old, "if False:", 1))
PY
FAKE_FAIL=ci python3 -I "$tmp/mut/gates-complete" --repo-dir "$app" --log-dir "$tmp/logs" >"$tmp/o.json"; rc=$?
chk "mutant gates (rc of a run ignored) is caught by the red-run case" [ "$rc" -ne 1 ]
python3 -I - "$here/gates-complete" "$tmp/mut/gates-complete" <<'PY'
import sys
t = open(sys.argv[1], encoding="utf-8").read()
old = "max(refs, key="
assert old in t
open(sys.argv[2], "w", encoding="utf-8").write(t.replace(old, "min(refs, key=", 1))
PY
python3 -I "$tmp/mut/gates-complete" --repo-dir "$app" --log-dir "$tmp/logs" >"$tmp/o.json"; rc=$?
chk "mutant gates (oldest pinned tag taken) is caught by the highest-tag case" [ "$rc" -ne 0 ]
# mutate <script> <old> <new> <out>: a copy with ONE exact text replaced; fails when the text is not found (a mutation that changes nothing is a test error)
mutate() {
  python3 -I - "$@" <<'PY'
import sys
src, old, new, out = sys.argv[1:5]
t = open(src, encoding="utf-8").read()
if old not in t:
    sys.exit(f"mutation text not found in {src}: {old!r}")
open(out, "w", encoding="utf-8").write(t.replace(old, new, 1))
PY
}
# SHA pins (ENTSCHEID-ref): the scripts come from `git archive <sha>`; any other ref (@main) or a SHA among other refs is RED (rc 2), never silent own scripts
sha9="$(git -C "$rel" rev-parse v0.0.9)"; sha10="$(git -C "$rel" rev-parse v0.0.10)"
sapp() { rm -rf "$tmp/sapp"; git init -q -b main "$tmp/sapp"; mkdir -p "$tmp/sapp/.github/workflows"; printf 'jobs:\n  a:\n    uses: FreeSynergy-Net/fs-release/.github/workflows/check.yml@%s\n' "$@" >"$tmp/sapp/.github/workflows/check.yml"; echo x >"$tmp/sapp/a.txt"; git -C "$tmp/sapp" add -A; git -C "$tmp/sapp" commit -qm one; }
srun() { python3 -I "${GK:-$here/gates-complete}" --repo-dir "$tmp/sapp" --log-dir "$tmp/logs" "$@"; }
sapp "$sha10"; : >"$FAKE_OUT"; srun >"$tmp/o.json"; rc=$?
chk "sha pin: green with the scripts of that SHA (rc 0, scripts.tag is the SHA)" [ "$rc" -eq 0 ] && chk "sha pin: scripts of the SHA [part 2]" [ "$(q "$tmp/o.json" 'd["scripts"]["tag"]')" = "$sha10" ]
sapp "$sha9"; srun >"$tmp/o.json"; rc=$?
chk "sha pin: the failing gates.sh of the older SHA is taken (rc 1), not the own scripts" [ "$rc" -eq 1 ]
sapp main; srun >"$tmp/o.json"; rc=$?
chk "sha pin: @main is RED (rc 2), not silent" [ "$rc" -eq 2 ]
sapp "${sha10:0:12}"; srun >"$tmp/o.json"; rc=$?
chk "sha pin: a short SHA is RED (rc 2)" [ "$rc" -eq 2 ]
sapp "$sha10"; printf '  b:\n    uses: FreeSynergy-Net/fs-release/.github/workflows/check.yml@v0.0.9\n' >>"$tmp/sapp/.github/workflows/check.yml"; git -C "$tmp/sapp" commit -qam two; srun >"$tmp/o.json"; rc=$?
chk "sha pin: a SHA next to a tag is RED (rc 2)" [ "$rc" -eq 2 ]
sapp "$sha10"; srun --scripts-tag "$sha10" >"$tmp/o.json"; rc=$?
chk "sha pin: --scripts-tag takes a SHA (rc 0)" [ "$rc" -eq 0 ]
mkdir -p "$tmp/mut"; mutate "$here/gates-complete" '|[0-9a-f]{40})(?![0-9A-Za-z])")' ')(?![0-9A-Za-z])")' "$tmp/mut/gates-complete" || bad "mutant sha not applied"
cp -r "$here/cascade_lib" "$tmp/mut/" 2>/dev/null; sapp "$sha10"; GK="$tmp/mut/gates-complete" srun >"$tmp/o.json"; rc=$?
chk "mutant gates (SHA not recognised as a pin) is caught by the SHA case" [ "$rc" -ne 0 ]
# the list of named exceptions is EMPTY since v0.0.12 (the flat run of fs-release fetches its tags); the MECHANISM is tested with a sample entry in an own copy ($mech)
mech="$tmp/mech"; mkdir -p "$mech"; cp -r "$here/cascade_lib" "$mech/"
python3 -I - "$here/gates-complete" "$mech/gates-complete" <<'PY'
import sys
t = open(sys.argv[1], encoding="utf-8").read()
old = "EXCEPTIONS = []\n"
assert t.count(old) == 1
new = 'EXCEPTIONS = [{"name": "flach-changelog-tags", "repo": "fs-release", "run": "flat-without-tags", "until": "v0.0.12", "test": "released_changelog_sections_equal_their_tags", "reason": "sample entry of the self test"}]\n'
open(sys.argv[2], "w", encoding="utf-8").write(t.replace(old, new, 1))
PY
# ---- the named exception (c0): only repo fs-release, only the flat run, only the one test; visible, never green for that test ----
exrun() { python3 -I "$mech/gates-complete" --repo-dir "$1" --log-dir "$tmp/logs" 2>"$tmp/err.txt"; }
T=released_changelog_sections_equal_their_tags
: >"$FAKE_OUT"; exrun "$app" >"$tmp/o.json"
chk "exception: a repo that is not fs-release (origin-less, folder app) gets no skip in any run" [ "$(grep -c 'skip=$' "$FAKE_OUT")" = 3 ] && chk "exception: a repo that is not fs-release (origin-less, folder app) gets no skip in any run [part 2]" [ "$(q "$tmp/o.json" 'd["exceptions"]')" = "[]" ]
for r in fs-release fs-tasks; do
  git clone -q "$app" "$tmp/wt-$r"; git -C "$tmp/wt-$r" remote set-url origin "https://github.com/FreeSynergy-Net/$r.git"
done
: >"$FAKE_OUT"; exrun "$tmp/wt-fs-tasks" >"$tmp/o.json"
chk "exception: the repo name comes from origin (fs-tasks in a folder wt-fs-tasks): no skip" [ "$(grep -c 'skip=$' "$FAKE_OUT")" = 3 ]
: >"$FAKE_OUT"; exrun "$tmp/wt-fs-release" >"$tmp/o.json"; rc=$?
chk "exception: fs-release (origin name, folder wt-fs-release): local and CI run without skip" [ "$(grep -c '^local .*skip=$\|^ci .*tags=1.*skip=$' "$FAKE_OUT")" = 2 ]
chk "exception: fs-release flat run (the third) gets exactly the one test as skip" [ "$(tail -n 1 "$FAKE_OUT" | grep -c "tags=1.*skip=$T\$")" = 1 ] && chk "exception: fs-release flat run (the third) gets exactly the one test as skip [part 2]" [ "$(grep -c "skip=$T\$" "$FAKE_OUT")" = 1 ]
chk "exception: rc 0, and the result lists it as applied and NOT green for the test" [ "$rc" -eq 0 ] && chk "exception: rc 0, and the result lists it as applied and NOT green for the test [part 2]" [ "$(q "$tmp/o.json" '[(x["test"], x["applied"], x["green_for_test"]) for x in d["exceptions"]]')" = "[('$T', True, False)]" ]
chk "exception: it is printed visibly on every run (stderr names test, exception and reason)" grep -q "SKIPPED test $T by named exception flach-changelog-tags, reason:" "$tmp/err.txt"
chk "exception: the flat target is named after the repo (flach under target/fs-release), not the folder" [ "$(q "$tmp/o.json" '[l["log"] for l in d["runs"] if l["name"]=="flat-without-tags"][0]')" = "$tmp/logs/fs-release-gates-flat-without-tags.log" ]
# the REAL list (empty): the flat run of fs-release has the tags (own fetch step) and no skip; the flat run of every other repo stays without tags
rexrun() { python3 -I "$here/gates-complete" --repo-dir "$1" --log-dir "$tmp/logs" 2>"$tmp/err4.txt"; }
: >"$FAKE_OUT"; rc=0; rexrun "$tmp/wt-fs-release" >"$tmp/o4.json" || rc=$?
chk "real list: the EXCEPTIONS list is empty and nothing is skipped" [ "$(q "$tmp/o4.json" '(d["exceptions_list"], d["exceptions"])')" = "([], [])" ] && chk "real list: no SKIPPED line on stderr" [ "$(grep -c 'SKIPPED' "$tmp/err4.txt")" = 0 ]
chk "real list: the flat run of fs-release has the tags (own fetch step), no skip, rc 0" [ "$rc" -eq 0 ] && chk "real list: the flat run of fs-release has the tags (own fetch step), no skip, rc 0 [part 2]" [ "$(tail -n 1 "$FAKE_OUT" | grep -c 'tags=1.*skip=$')" = 1 ]
: >"$FAKE_OUT"; rexrun "$tmp/wt-fs-tasks" >/dev/null
chk "real list: the flat run of another repo stays WITHOUT tags" [ "$(tail -n 1 "$FAKE_OUT" | grep -c 'tags=0.*skip=$')" = 1 ]
mutate "$here/gates-complete" 'if repo in ("fs-release", "fs-tool-release"):  #' 'if False:  #' "$tmp/mut/gates-complete" || bad "mutant no-fetch not applied"
: >"$FAKE_OUT"; python3 -I "$tmp/mut/gates-complete" --repo-dir "$tmp/wt-fs-release" --log-dir "$tmp/logs" >/dev/null 2>&1
chk "mutant real list (no tag fetch in the flat run of fs-release) is caught by the tags case" [ "$(tail -n 1 "$FAKE_OUT" | grep -c 'tags=1')" = 0 ]
# mutants: widen the exception to every repo / every run, make it silent, count it green
mx() { # <old> <new> <label> <check expression over the 3 case outputs>
  mutate "$mech/gates-complete" "$1" "$2" "$tmp/mut/gates-complete" || bad "mutant $3 not applied"
}
mx 'x["repo"] == repo and x["run"] == run_name' 'x["run"] == run_name' "exception-all-repos"
: >"$FAKE_OUT"; python3 -I "$tmp/mut/gates-complete" --repo-dir "$app" --log-dir "$tmp/logs" >/dev/null 2>&1
chk "mutant exception (widened to every repo) is caught by the repo case" [ "$(grep -c 'skip=$' "$FAKE_OUT")" != 3 ]
mx 'x["repo"] == repo and x["run"] == run_name' 'x["repo"] == repo' "exception-all-runs"
: >"$FAKE_OUT"; python3 -I "$tmp/mut/gates-complete" --repo-dir "$tmp/wt-fs-release" --log-dir "$tmp/logs" >/dev/null 2>&1
chk "mutant exception (widened to every run) is caught by the local/CI-run case" [ "$(grep -c '^local .*skip=$\|^ci .*tags=1.*skip=$' "$FAKE_OUT")" != 2 ]
mx 'print(f"gates-complete: run' 'pass  # print(f"gates-complete: run' "exception-silent"
python3 -I "$tmp/mut/gates-complete" --repo-dir "$tmp/wt-fs-release" --log-dir "$tmp/logs" >/dev/null 2>"$tmp/err2.txt"
chk "mutant exception (not printed) is caught by the visibility case" [ "$(grep -c "SKIPPED test" "$tmp/err2.txt")" = 0 ]
mx '"green_for_test": False' '"green_for_test": True' "exception-green"
python3 -I "$tmp/mut/gates-complete" --repo-dir "$tmp/wt-fs-release" --log-dir "$tmp/logs" >"$tmp/o2.json" 2>/dev/null
chk "mutant exception (counted green for the test) is caught by the not-green case" [ "$(q "$tmp/o2.json" '[x["green_for_test"] for x in d["exceptions"]]')" != "[False]" ]
# MX3: the exception is REPORTED as applied for a foreign repo
mutate "$mech/gates-complete" '            ex = exception_for(repo, name)
' '            ex = exception_for(repo, name)
            if not ex:
                exceptions.append({**EXCEPTIONS[0], "applied": True, "green_for_test": False})
' "$tmp/mut/gates-complete" || bad "mutant MX3 not applied"
python3 -I "$tmp/mut/gates-complete" --repo-dir "$app" --log-dir "$tmp/logs" >"$tmp/o2.json" 2>/dev/null
chk "mutant exception (reported as applied for a foreign repo, MX3) is caught by the empty-exceptions case" [ "$(q "$tmp/o2.json" 'd["exceptions"]')" != "[]" ]
mutate "$mech/gates-complete" ', "FS_GATES_SKIP_TEST")}' ')}' "$tmp/mut/gates-complete" || bad "mutant skip-leak not applied"
: >"$FAKE_OUT"; python3 -I "$tmp/mut/gates-complete" --repo-dir "$app" --log-dir "$tmp/logs" >/dev/null 2>&1
chk "mutant exception (a skip of the caller leaks into the runs) is caught by the no-skip case" [ "$(grep -c 'skip=$' "$FAKE_OUT")" != 3 ]
# ---- the deadline `until` of the named exception (c0/user: not for ever) ----
: >"$FAKE_OUT"; exrun "$tmp/wt-fs-release" >"$tmp/o.json"
chk "deadline: every run says until when the exception holds (stderr and result field until)" grep -q 'valid until fs-release v0.0.12' "$tmp/err.txt" && chk "deadline: the result carries until" [ "$(q "$tmp/o.json" '(d["exceptions"][0]["until"], d["exceptions_list"][0]["until"])')" = "('v0.0.12', 'v0.0.12')" ]
: >"$FAKE_OUT"; exrun "$app" >"$tmp/o.json"
chk "deadline: also a run of another repo prints it" grep -q 'valid until fs-release v0.0.12' "$tmp/err.txt"
# fs-release v0.0.12 tagged: the list is not empty -> RED, no gate runs
git clone -q "$base/fs-release" "$tmp/frw" 2>/dev/null; git -C "$tmp/frw" commit -q --allow-empty -m x; git -C "$tmp/frw" tag v0.0.12; git -C "$tmp/frw" push -q origin main v0.0.12 2>/dev/null
: >"$FAKE_OUT"; rc=0; exrun "$app" >"$tmp/o.json" || rc=$?
chk "deadline: fs-release v0.0.12 is tagged and the list is not empty: RED (rc 1)" [ "$rc" -eq 1 ] && chk "deadline: fs-release v0.0.12 is tagged and the list is not empty: RED (rc 1) [part 2]" [ "$(q "$tmp/o.json" '"EXPIRED" in d["findings"][0]')" = True ] && chk "deadline: fs-release v0.0.12 is tagged and the list is not empty: RED (rc 1) [part 3]" [ "$(wc -l <"$FAKE_OUT")" = 3 ]
mutate "$mech/gates-complete" 'if until in tags:' 'if False:' "$tmp/mut/gates-complete" || bad "mutant deadline-ignored not applied"
rc=0; python3 -I "$tmp/mut/gates-complete" --repo-dir "$app" --log-dir "$tmp/logs" >/dev/null 2>&1 || rc=$?
chk "mutant deadline (tag check always false) is caught by the expired case" [ "$rc" -ne 1 ]
mutate "$mech/gates-complete" 'out.append(f"named exception {x['"'"'name'"'"']} has EXPIRED' 'pass; (f"named exception {x['"'"'name'"'"']} has EXPIRED' "$tmp/mut/gates-complete" || bad "mutant deadline-ignored 2 not applied"
rc=0; python3 -I "$tmp/mut/gates-complete" --repo-dir "$app" --log-dir "$tmp/logs" >/dev/null 2>&1 || rc=$?
chk "mutant deadline (the deadline is ignored) is caught by the expired case" [ "$rc" -ne 1 ]
# MX1: the deadline is checked only AFTER the runs (the gates run although the exception has expired)
python3 -I - "$mech/gates-complete" "$tmp/mut/gates-complete" <<'PY'
import sys
t = open(sys.argv[1], encoding="utf-8").read()
old = "        findings.extend(fristen())\n"
assert t.count(old) == 1 and t.count("    kio.emit({") == 1
t = t.replace(old, "").replace("    kio.emit({", "    findings.extend(fristen())\n    kio.emit({", 1)
open(sys.argv[2], "w", encoding="utf-8").write(t)
PY
: >"$FAKE_OUT"; rc=0; python3 -I "$tmp/mut/gates-complete" --repo-dir "$app" --log-dir "$tmp/logs" >/dev/null 2>&1 || rc=$?
chk "mutant deadline (checked only after the runs, MX1) is caught: a gate ran although the exception expired" [ "$(wc -l <"$FAKE_OUT")" != 0 ]
# the unreadable remote is red, never a guess
rc=0; FS_CASCADE_BASE="file://$tmp/nowhere" exrun "$app" >"$tmp/o.json" || rc=$?
chk "deadline: a remote that cannot be read is RED (never a guess)" [ "$rc" -eq 1 ] && chk "deadline: a remote that cannot be read is RED (never a guess) [part 2]" [ "$(q "$tmp/o.json" '"cannot check" in d["findings"][0]')" = True ]
mutate "$mech/gates-complete" 'out.append(f"cannot check whether' 'pass; (f"cannot check whether' "$tmp/mut/gates-complete" || bad "mutant unreadable not applied"
rc=0; FS_CASCADE_BASE="file://$tmp/nowhere" python3 -I "$tmp/mut/gates-complete" --repo-dir "$app" --log-dir "$tmp/logs" >/dev/null 2>&1 || rc=$?
chk "mutant deadline (unreadable remote swallowed) is caught by the unreadable case" [ "$rc" -ne 1 ]
# a list entry without `until` is red; the mutant removes that check too
mutate "$mech/gates-complete" '"until": "v0.0.12", ' '' "$tmp/mut/gates-complete" || bad "mutant no-until not applied"
rc=0; python3 -I "$tmp/mut/gates-complete" --repo-dir "$app" --log-dir "$tmp/logs" >"$tmp/o.json" 2>/dev/null || rc=$?
chk "deadline: an entry without until is RED" [ "$rc" -eq 1 ] && chk "deadline: an entry without until is RED [part 2]" [ "$(q "$tmp/o.json" '"no valid" in d["findings"][0]')" = True ]
python3 -I - "$tmp/mut/gates-complete" <<'PY'
import sys
p = sys.argv[1]
t = open(p, encoding="utf-8").read()
old = "if not isinstance(until, str) or not kio.TAG.match(until):"
assert old in t
open(p, "w", encoding="utf-8").write(t.replace(old, "if False:", 1))
PY
rc=0; python3 -I "$tmp/mut/gates-complete" --repo-dir "$app" --log-dir "$tmp/logs" >/dev/null 2>&1 || rc=$?
chk "mutant deadline (a missing until is accepted) is caught by the no-until case" [ "$rc" -ne 1 ]
mutate "$mech/gates-complete" 'print(f"gates-complete: named exception {x['"'"'name'"'"']} ({x['"'"'repo'"'"']}, run' 'pass  # print(f"gates-complete: named exception {x['"'"'name'"'"']} ({x['"'"'repo'"'"']}, run' "$tmp/mut/gates-complete" || bad "mutant no-output not applied"
rc=0; python3 -I "$tmp/mut/gates-complete" --repo-dir "$app" --log-dir "$tmp/logs" >/dev/null 2>"$tmp/err3.txt" || rc=$?
chk "mutant deadline (the until-output is missing) is caught by the output case" [ "$(grep -c 'valid until' "$tmp/err3.txt")" = 0 ]
git -C "$tmp/frw" push -q origin :refs/tags/v0.0.12 2>/dev/null  # the tag is gone again for the cases below
# per-clone flat target: two clones of the same repo never share it ([EIGENES-TARGET])
git clone -q "$app" "$tmp/wt2-fs-release"; git -C "$tmp/wt2-fs-release" remote set-url origin "https://github.com/FreeSynergy-Net/fs-release.git"
: >"$FAKE_OUT"; exrun "$tmp/wt-fs-release" >/dev/null; flat1="$(tail -n 1 "$FAKE_OUT" | grep -o 'target=[^ ]*')"
: >"$FAKE_OUT"; exrun "$tmp/wt2-fs-release" >/dev/null; flat2="$(tail -n 1 "$FAKE_OUT" | grep -o 'target=[^ ]*')"
chk "flat target: named after repo and clone folder (target/fs-release/wt-fs-release-flach)" [ "$flat1" = "target=$tmp/scratch/target/fs-release/wt-fs-release-flach" ]
chk "flat target: a second clone of the same repo has ITS OWN" [ "$flat2" = "target=$tmp/scratch/target/fs-release/wt2-fs-release-flach" ]
chk "flat target: the local and CI runs set no target of the tool" [ "$(grep -c '^local .*target= \|^ci .*target= ' "$FAKE_OUT")" = 2 ]
# K2 / MF: gates-complete ignores a fmt that changes files (the result must still say changed=True and run NO gate)
mutate "$here/gates-complete" '"changed": dirty != before[1]' '"changed": False' "$tmp/mut/gates-complete" || bad "mutant MF not applied"
FS_GATES_FMT="sh -c 'echo y >>a.txt'" python3 -I "$tmp/mut/gates-complete" --repo-dir "$app" --log-dir "$tmp/logs" >"$tmp/o2.json" 2>/dev/null; git -C "$app" checkout -q a.txt
chk "mutant MF (fmt change ignored) is caught by the fmt-changes-files case (both parts checked)" [ "$(q "$tmp/o2.json" '(d["fmt"]["changed"], d["runs"][0]["rc"])')" != "(True, None)" ]
# the failure counter of THIS script, tested in every form and with six mutants (shared test scripts/test_cascade_counter.sh)
# shellcheck source=scripts/test_cascade_counter.sh
source "$here/test_cascade_counter.sh"; counter_selftest "${BASH_SOURCE[0]}"
wait; nfail="$(wc -l <"$tmp/.fails")"; if [ "$nfail" -eq 0 ] && [ "$fails" -eq 0 ]; then echo "all ok"; else echo "$nfail failed (counter file), $fails in the main shell"; exit 1; fi
