#!/usr/bin/env bash
# Pattern: none (test).
# Self test of scripts/cascade-state, cascade-plan, cascade-link and cascade-link-done (workflow pin-cascade) on local bare repos (scripts/cascade_fixture.sh), no network:
# lage proves trigger and fs-release tag and the Windows caller per Glied, plan derives the order from the REAL pins (input order wrong on purpose), finds rev pins, wrong
# sources, known foreign sources and a cycle, link takes the libs, link-fertig needs the tag on the remote. One mutant per script must turn a case red.
#   bash scripts/test_cascade_plan.sh
set -uo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
mkdir -p "$here/../.test-tmp"; tmp="$(TMPDIR="${TEST_TMPDIR:-$here/../.test-tmp}" mktemp -d)"  # never /tmp (RAM, rule [PLATTE])
srv=""
trap '[ -z "$srv" ] || kill "$srv" 2>/dev/null; rm -rf "$tmp"; rmdir "$here/../.test-tmp" 2>/dev/null' EXIT
fails=0
: >"$tmp/.fails"  # every failure is ALSO written to this file: a failure in a subshell, pipe or background job cannot be lost (Opus N4)
ok() { echo "ok   $1"; }
bad() { echo "FAIL $1"; fails=$((fails + 1)); echo "$1" >>"$tmp/.fails"; }
chk() { local name="$1"; shift; if "$@"; then ok "$name"; else bad "$name"; fi; }
# shellcheck source=scripts/cascade_fixture.sh
source "$here/cascade_fixture.sh"
py() { python3 -I "$@"; }
glieder_json >"$tmp/links.json"

# ---- cascade-state ----
py "$here/cascade-state" --trigger v0.0.3 --links "$tmp/links.json" --without-ci >"$tmp/lage.json"; rc=$?
chk "lage: rc 0" [ "$rc" -eq 0 ]
chk "lage: trigger tag proven by ls-remote" [ "$(q "$tmp/lage.json" 'len(d["trigger"]["evidence"])')" = 40 ]
chk "lage: fs-release v0.0.11 proven" [ "$(q "$tmp/lage.json" 'len(d["fs_release"]["evidence"])')" = 40 ]
chk "lage: the Glied input is kept (art, allow, special) for the plan" [ "$(q "$tmp/lage.json" '[g for g in d["links"] if g["repo"]=="fs-interfaces"][0]["special"]')" = capnp ]
chk "lage: the head of main is the ls-remote head" [ "$(q "$tmp/lage.json" '[g for g in d["links"] if g["repo"]=="fs-interfaces"][0]["head"]')" = "$ifc_head" ]
chk "lage: Windows caller found at a tag >= v0.0.11" [ "$(q "$tmp/lage.json" '[w for w in d["windows"] if w["repo"]=="fs-interfaces"][0]["pin_ok"]')" = True ]
chk "lage: a Glied without caller is listed, not red" [ "$(q "$tmp/lage.json" 'sorted(d["without_caller"])')" = "['fs-objects', 'fs-people', 'fs-tasks']" ]
py "$here/cascade-state" --trigger v9.9.9 --links "$tmp/links.json" --without-ci >"$tmp/o.json"; rc=$?
chk "lage: a missing trigger tag is red (rc 1)" [ "$rc" -eq 1 ]
py "$here/cascade-state" --trigger v0.0.3 --links "$tmp/links.json" --without-ci --fs-release-tag v0.0.12 >"$tmp/o.json"; rc=$?
chk "lage: a missing fs-release tag is red (the cascade starts only after it)" [ "$rc" -eq 1 ]
py "$here/cascade-state" --trigger v0.0.3 --links "$tmp/links.json" --ab nope --without-ci >"$tmp/o.json"; rc=$?
chk "lage: --ab that is no Glied is bad input (rc 2)" [ "$rc" -eq 2 ]
py "$here/cascade-state" --trigger v0.0.3 --links '[{"repo":"fs-x"}]' --without-ci >"$tmp/o.json"; rc=$?
chk "lage: a Glied without tag/art/allow is bad input (rc 2)" [ "$rc" -eq 2 ]
# resume: the Glieder before --ab are done ONLY with their tag on the remote
printf '[{"repo":"fs-interfaces","art":"library","tag":"v0.0.2","allow":"x"},{"repo":"fs-objects","art":"library","tag":"v0.0.2","allow":"x"},{"repo":"fs-people","art":"program","tag":"v0.0.2","allow":"x"}]' >"$tmp/ab.json"
py "$here/cascade-state" --trigger v0.0.3 --links "$tmp/ab.json" --ab fs-people --without-ci >"$tmp/o.json"; rc=$?
chk "lage: with --ab a done-looking Glied without remote tag is red (fs-objects has no v0.0.2)" [ "$rc" -eq 1 ]
tag_push fs-objects v0.0.2
py "$here/cascade-state" --trigger v0.0.3 --links "$tmp/ab.json" --ab fs-people --without-ci >"$tmp/lage-ab.json"; rc=$?
chk "lage: with --ab and both tags on the remote: rc 0, two done with proof" [ "$rc" -eq 0 ] && chk "lage: with --ab and both tags on the remote: rc 0, two done with proof [part 2]" [ "$(q "$tmp/lage-ab.json" '[e["repo"] for e in d["done"]]')" = "['fs-interfaces', 'fs-objects']" ]
# the CI state of exactly this head, from a local stand-in of the public REST API (GET only)
mkdir -p "$tmp/api/repos/FreeSynergy-Net/fs-interfaces/actions"
printf '{"workflow_runs":[{"name":"windows","head_sha":"%s","status":"completed","conclusion":"success"},{"name":"windows","head_sha":"0000","status":"completed","conclusion":"failure"}]}' "$ifc_head" >"$tmp/api/repos/FreeSynergy-Net/fs-interfaces/actions/runs"
port="$(python3 -I -c 'import socket;s=socket.socket();s.bind(("127.0.0.1",0));print(s.getsockname()[1])')"
python3 -I -m http.server "$port" --bind 127.0.0.1 -d "$tmp/api" >/dev/null 2>&1 & srv=$!
for _ in 1 2 3 4 5 6 7 8 9 10; do python3 -I -c "import urllib.request,sys; urllib.request.urlopen('http://127.0.0.1:$port/')" 2>/dev/null && break; sleep 0.3; done
FS_CASCADE_API="http://127.0.0.1:$port" py "$here/cascade-state" --trigger v0.0.3 --links "$tmp/links.json" >"$tmp/o.json"
chk "lage: Windows CI green for exactly this head (an older red run does not count)" [ "$(q "$tmp/o.json" '[w for w in d["windows"] if w["repo"]=="fs-interfaces"][0]["windows_ci"]')" = green ]
chk "lage: no run known is reported, never green" [ "$(q "$tmp/o.json" '[w for w in d["windows"] if w["repo"]=="fs-objects"][0]["windows_ci"].startswith("unbekannt")')" = True ]

# ---- cascade-plan ----
py "$here/cascade-plan" --lage "$tmp/lage.json" >"$tmp/plan.json"; rc=$?
chk "plan: rc 0" [ "$rc" -eq 0 ]
chk "plan: order from the real pins (input: fs-people stands before its dependency fs-interfaces), ties in input order" [ "$(q "$tmp/plan.json" '[g["repo"] for g in d["open"]]')" = "['fs-interfaces', 'fs-people', 'fs-tasks', 'fs-objects']" ]
chk "plan: fs-tasks depends on fs-people (rev pin edge) and fs-interfaces (fs-types comes through fs-interfaces: no edge to fs-types)" [ "$(q "$tmp/plan.json" 'd["edge_map"]["fs-tasks"]')" = "['fs-people', 'fs-interfaces']" ]
chk "plan: rev pin of fs-people-directory listed" [ "$(q "$tmp/plan.json" '[(p["crate"], p["repo"]) for p in [g for g in d["open"] if g["repo"]=="fs-tasks"][0]["rev_pins"]]')" = "[('fs-people-directory', 'fs-people')]" ]
chk "plan: fs-types from the repo fs-interfaces is a movable wrong source, not a finding" [ "$(q "$tmp/plan.json" '[(w["crate"], w["verschiebbar"]) for w in [g for g in d["open"] if g["repo"]=="fs-tasks"][0]["wrong_sources"]]')" = "[('fs-types', True)]" ]
chk "plan: the foreign source blinc-app-fix is an exception, not a finding" [ "$(q "$tmp/plan.json" '[g for g in d["open"] if g["repo"]=="fs-tasks"][0]["foreign_sources"]')" = "['FreeSynergy/blinc-app-fix']" ]
chk "plan: art, tag and allow are carried" [ "$(q "$tmp/plan.json" '[g["art"] for g in d["open"]][:2]')" = "['library', 'program']" ]
chk "plan: with --ab the done Glieder are not planned again" [ "$(py "$here/cascade-plan" --lage "$tmp/lage-ab.json" | python3 -I -c 'import json,sys; print([g["repo"] for g in json.load(sys.stdin)["open"]])')" = "['fs-people']" ]
# a dependency on a repo that is no Glied
printf '[{"repo":"fs-tasks","art":"program","tag":"v0.0.2","allow":"x"},{"repo":"fs-interfaces","art":"library","tag":"v0.0.2","allow":"x"}]' >"$tmp/g2.json"
py "$here/cascade-state" --trigger v0.0.3 --links "$tmp/g2.json" --without-ci >"$tmp/lage2.json"
py "$here/cascade-plan" --lage "$tmp/lage2.json" >"$tmp/o.json"; rc=$?
chk "plan: a dependency on a repo that is not a Glied (fs-people) is a finding (rc 1)" [ "$rc" -eq 1 ]
# a cycle
for r in cyc-a cyc-b; do
  o=cyc-b; [ "$r" = cyc-b ] && o=cyc-a
  newrepo "$r"; printf '[dependencies]\nx = { git = "%s/%s", tag = "v0.0.1" }\n' "$GH" "$o" >"$tmp/work/$r/Cargo.toml"; commit_push "$r" one; tag_push "$r" v0.0.1
done
printf '[{"repo":"cyc-a","art":"library","tag":"v0.0.1","allow":"x"},{"repo":"cyc-b","art":"library","tag":"v0.0.1","allow":"x"}]' >"$tmp/g3.json"
py "$here/cascade-state" --trigger v0.0.3 --links "$tmp/g3.json" --without-ci >"$tmp/lage3.json"
py "$here/cascade-plan" --lage "$tmp/lage3.json" >"$tmp/o.json"; rc=$?
chk "plan: a cycle is a finding (rc 1)" [ "$rc" -eq 1 ] && chk "plan: a cycle is a finding (rc 1) [part 2]" [ "$(q "$tmp/o.json" '"cycle" in d["findings"][0]')" = True ]

# known foreign sources by TAG (K1: the real Glieder pin FreeSynergy/Blinc and FreeSynergy/fs-capnpc by tag): no finding, listed; without the list they are findings
newrepo ext-a; printf '[dependencies]\nblinc_app = { git = "%s/Blinc", tag = "fs-blinc-3.1" }\ncapnp-compiler = { git = "%s/fs-capnpc", tag = "v0.0.1" }\n' "$GH" "$GH" >"$tmp/work/ext-a/Cargo.toml"
commit_push ext-a one; tag_push ext-a v0.0.1
printf '[{"repo":"ext-a","art":"library","tag":"v0.0.1","allow":"x"}]' >"$tmp/g4.json"
py "$here/cascade-state" --trigger v0.0.3 --links "$tmp/g4.json" --without-ci >"$tmp/lage4.json"
py "$here/cascade-plan" --lage "$tmp/lage4.json" >"$tmp/o.json"; rc=$?
chk "plan: Blinc and fs-capnpc pinned by tag are known foreign sources, not findings (rc 0)" [ "$rc" -eq 0 ] && chk "plan: Blinc and fs-capnpc pinned by tag are known foreign sources, not findings (rc 0) [part 2]" [ "$(q "$tmp/o.json" 'd["open"][0]["foreign_sources"]')" = "['FreeSynergy/Blinc', 'FreeSynergy/fs-capnpc']" ]
printf '' >"$tmp/leer0.txt"; py "$here/cascade-plan" --lage "$tmp/lage4.json" --foreign-sources "$tmp/leer0.txt" >"$tmp/o.json"; rc=$?
chk "plan: without the foreign-source list the same pins are findings (rc 1)" [ "$rc" -eq 1 ] && chk "plan: without the foreign-source list the same pins are findings (rc 1) [part 2]" [ "$(q "$tmp/o.json" 'len(d["findings"])')" = 2 ]
chk "the shipped foreign-source list names fs-capnpc and Blinc" grep -q '^FreeSynergy/fs-capnpc' "$here/../workflows/cascade-foreign-sources.txt" && chk "the shipped foreign-source list names Blinc" grep -q '^FreeSynergy/Blinc' "$here/../workflows/cascade-foreign-sources.txt"
# K3: a Windows caller that is too old (@v0.0.10 < v0.0.11) or floats (@main) is no caller in order (rule B4: a tag >= the fs-release tag)
for w in win-old:v0.0.10 win-main:main win-new:v0.0.12 win-eq:v0.0.11; do
  newrepo "${w%%:*}"; mkdir -p "$tmp/work/${w%%:*}/.github/workflows"
  printf 'name: windows\njobs:\n  windows:\n    uses: FreeSynergy-Net/fs-release/.github/workflows/_windows-check.yml@%s\n' "${w##*:}" >"$tmp/work/${w%%:*}/.github/workflows/windows.yml"
  printf '[package]\nname = "x"\n' >"$tmp/work/${w%%:*}/Cargo.toml"; commit_push "${w%%:*}" one; tag_push "${w%%:*}" v0.0.1
done
printf '[{"repo":"win-old","art":"library","tag":"v0.0.1","allow":"x"},{"repo":"win-main","art":"library","tag":"v0.0.1","allow":"x"},{"repo":"win-new","art":"library","tag":"v0.0.1","allow":"x"},{"repo":"win-eq","art":"library","tag":"v0.0.1","allow":"x"}]' >"$tmp/g5.json"
py "$here/cascade-state" --trigger v0.0.3 --links "$tmp/g5.json" --without-ci >"$tmp/lage5.json"
chk "lage: a Windows caller at v0.0.10 (< v0.0.11) and at @main are pin_ok false and in without_caller" [ "$(q "$tmp/lage5.json" 'sorted(d["without_caller"])')" = "['win-main', 'win-old']" ] && chk "lage: a Windows caller at v0.0.10 (< v0.0.11) and at @main are pin_ok false and in without_caller [part 2]" [ "$(q "$tmp/lage5.json" '[(w["repo"], w["caller"], w["pin_ok"]) for w in d["windows"]]')" = "[('win-old', True, False), ('win-main', True, False), ('win-new', True, True), ('win-eq', True, True)]" ]

# ---- cascade-link ----
py "$here/cascade-link" --plan "$tmp/plan.json" --trigger v0.0.3 >"$tmp/o.json"; rc=$?
chk "link: takes offen[0] (fs-interfaces) with the trigger as lib" [ "$rc" -eq 0 ] && chk "link: takes offen[0] (fs-interfaces) with the trigger as lib [part 2]" [ "$(q "$tmp/o.json" '(d["repo"], d["libs"], d["prioritaet"])')" = "('fs-interfaces', ['fs-types=v0.0.3'], 0)" ]
printf '{"open":[{"repo":"fs-tasks","art":"program","tag":"v0.0.2","allow":"x","dependent":["fs-types","fs-interfaces","fs-people"]}],"done":[{"repo":"fs-interfaces","tag":"v0.0.2","evidence":"b"},{"repo":"fs-people","tag":"v0.0.5","evidence":"b"}]}' >"$tmp/p3.json"
py "$here/cascade-link" --plan "$tmp/p3.json" --trigger v0.0.3 >"$tmp/o.json"
chk "link: libs = trigger + tags of the done Glieder the lift knows; fs-people only in tags" [ "$(q "$tmp/o.json" '(d["libs"], d["tags"]["fs-people"])')" = "(['fs-interfaces=v0.0.2', 'fs-types=v0.0.3'], 'v0.0.5')" ]
printf '{"open":[{"repo":"fs-tasks","art":"program","tag":"v0.0.2","allow":"x","dependent":["fs-types","fs-people"]}],"done":[]}' >"$tmp/p4.json"
py "$here/cascade-link" --plan "$tmp/p4.json" --trigger v0.0.3 >"$tmp/o.json"; rc=$?
chk "link: a dependency that is not done is red (rc 1)" [ "$rc" -eq 1 ]
# the tool file .fs-lock-sources.toml of the Glied worktree: created, raised from strict = false (reported), kept
mkdir -p "$tmp/wt1" "$tmp/wt2" "$tmp/wt3"
py "$here/cascade-link" --plan "$tmp/plan.json" --trigger v0.0.3 --dir "$tmp/wt1" >"$tmp/o.json"
chk "link --dir: a missing .fs-lock-sources.toml is created strict" [ "$(q "$tmp/o.json" 'd["lock_file"]')" = angelegt ] && chk "link --dir: a missing .fs-lock-sources.toml is created strict [part 2]" grep -q '^strict = true' "$tmp/wt1/.fs-lock-sources.toml" && chk "link --dir: a missing .fs-lock-sources.toml is created strict [part 3]" grep -q '^only_from_enabled = true' "$tmp/wt1/.fs-lock-sources.toml"
printf 'strict = false\nonly_from_enabled = true\n' >"$tmp/wt2/.fs-lock-sources.toml"
py "$here/cascade-link" --plan "$tmp/plan.json" --trigger v0.0.3 --dir "$tmp/wt2" >"$tmp/o.json"
chk "link --dir: strict = false is raised to true and reported" [ "$(q "$tmp/o.json" '(d["lock_file"], len(d["hints"]))')" = "('gehoben', 1)" ] && chk "link --dir: strict = false is raised to true and reported [part 2]" grep -q '^strict = true' "$tmp/wt2/.fs-lock-sources.toml"
printf 'strict = true\nonly_from_enabled = true\n' >"$tmp/wt3/.fs-lock-sources.toml"
py "$here/cascade-link" --plan "$tmp/plan.json" --trigger v0.0.3 --dir "$tmp/wt3" >"$tmp/o.json"
chk "link --dir: a strict file stays (exists)" [ "$(q "$tmp/o.json" 'd["lock_file"]')" = exists ]
py "$here/cascade-link" --plan '{"open":[],"done":[]}' --trigger v0.0.3 >"$tmp/o.json"; rc=$?
chk "link: an empty offen is bad input (rc 2)" [ "$rc" -eq 2 ]

# ---- cascade-link-done ----
py "$here/cascade-link-done" --plan "$tmp/plan.json" --link '{"repo":"fs-interfaces","tag":"v0.0.2"}' --evidence "ff proof" >"$tmp/o.json"; rc=$?
chk "link-fertig: rc 0, offen shorter by one" [ "$rc" -eq 0 ] && chk "link-fertig: rc 0, offen shorter by one [part 2]" [ "$(q "$tmp/o.json" 'len(d["open"])')" = 3 ]
chk "link-fertig: open_before is the OLD length (loop guard)" [ "$(q "$tmp/o.json" 'd["open_before"]')" = 4 ]
chk "link-fertig: done carries tag and the ls-remote proof" [ "$(q "$tmp/o.json" '(d["done"][-1]["tag"], "refs/tags/v0.0.2 = " + "%s" in d["done"][-1]["evidence"] or "refs/tags/v0.0.2" in d["done"][-1]["evidence"])')" = "('v0.0.2', True)" ]
chk "link-fertig: a board note text is returned" [ "$(q "$tmp/o.json" '"fs-interfaces v0.0.2 done" in d["card_note"]')" = True ]
python3 -I -c 'import json,sys; d=json.load(open(sys.argv[1])); d["open"]=d["open"][:1]; json.dump(d,open(sys.argv[2],"w"))' "$tmp/plan.json" "$tmp/p5.json"
py "$here/cascade-link-done" --plan "$tmp/p5.json" --link '{"repo":"fs-interfaces","tag":"v0.0.2"}' >"$tmp/o.json"
chk "link-fertig: the plan with open_before is fed back and the next call shortens again" [ "$(q "$tmp/o.json" '(len(d["open"]), d["open_before"])')" = "(0, 1)" ]
py "$here/cascade-link-done" --plan "$tmp/plan.json" --link '{"repo":"fs-tasks","tag":"v0.0.2"}' >"$tmp/o.json"; rc=$?
chk "link-fertig: only offen[0] can be closed (rc 2)" [ "$rc" -eq 2 ]
python3 -I -c 'import json,sys; d=json.load(open(sys.argv[1])); d["open"]=d["open"][1:]; json.dump(d,open(sys.argv[2],"w"))' "$tmp/plan.json" "$tmp/p6.json"
py "$here/cascade-link-done" --plan "$tmp/p6.json" --link '{"repo":"fs-people","tag":"v0.0.77"}' >"$tmp/o.json"; rc=$?
chk "link-fertig: a tag that is not on the remote is red, the plan stays" [ "$rc" -eq 1 ] && chk "link-fertig: a tag that is not on the remote is red, the plan stays [part 2]" [ "$(q "$tmp/o.json" 'len(d["open"])')" = 3 ]

# ---- mutants: one per script, each must turn one of the cases above red ----
cp "$here"/cascade-state "$here"/cascade-plan "$here"/cascade-link "$here"/cascade-link-done "$tmp/mut/"
mutate "$here/cascade-state" 'if not trigger:' 'if False:' "$tmp/mut/cascade-state" || bad "mutant lage not applied"
py "$tmp/mut/cascade-state" --trigger v9.9.9 --links "$tmp/links.json" --without-ci >/dev/null; rc=$?
chk "mutant lage (trigger check removed) is caught by the missing-trigger case" [ "$rc" -ne 1 ]
mutate "$here/cascade-plan" 'all(d in have or d not in offen for d in edge_map[g])' 'True' "$tmp/mut/cascade-plan" || bad "mutant plan not applied"
py "$tmp/mut/cascade-plan" --lage "$tmp/lage.json" >"$tmp/o.json"
chk "mutant plan (dependencies ignored) is caught by the order case" [ "$(q "$tmp/o.json" '[g["repo"] for g in d["open"]]')" != "['fs-interfaces', 'fs-people', 'fs-tasks', 'fs-objects']" ]
mutate "$here/cascade-link" 'findings.append(f"{g['"'"'repo'"'"']} depends on' 'pass  # ' "$tmp/mut/cascade-link" || bad "mutant link not applied"
py "$tmp/mut/cascade-link" --plan "$tmp/p4.json" --trigger v0.0.3 >/dev/null; rc=$?
chk "mutant link (broken order accepted) is caught by the not-done case" [ "$rc" -ne 1 ]
mutate "$here/cascade-link" 'if have.get(k) is True:' 'if True:' "$tmp/mut/cascade-link" || bad "mutant link 2 not applied"
mkdir -p "$tmp/wt4"; printf 'strict = false\n' >"$tmp/wt4/.fs-lock-sources.toml"
py "$tmp/mut/cascade-link" --plan "$tmp/plan.json" --trigger v0.0.3 --dir "$tmp/wt4" >/dev/null
chk "mutant link (a false switch is kept) is caught by the strict = false case" grep -q '^strict = false' "$tmp/wt4/.fs-lock-sources.toml"
mutate "$here/cascade-link-done" 'new["open_before"] = len(offen)' 'new["open_before"] = 0' "$tmp/mut/cascade-link-done" || bad "mutant fertig not applied"
py "$tmp/mut/cascade-link-done" --plan "$tmp/plan.json" --link '{"repo":"fs-interfaces","tag":"v0.0.2"}' >"$tmp/o.json"
chk "mutant link-fertig (loop guard value lost) is caught by the open_before case" [ "$(q "$tmp/o.json" 'd["open_before"]')" != 4 ]
# K1/K3 mutants: the foreign-source test removed (Blinc/fs-capnpc become findings), the Windows pin check removed (every caller is fine)
cp "$here"/cascade-state "$here"/cascade-plan "$tmp/mut/"; cp "$here"/cascade_lib/kcargo.py "$here"/cascade_lib/kwindows.py "$tmp/mut/cascade_lib/"  # clean copies again
mutate "$here/cascade_lib/kcargo.py" 'return f"{dep['"'"'owner'"'"']}/{dep['"'"'repo'"'"']}".lower() in fremd' 'return False' "$tmp/mut/cascade_lib/kcargo.py" || bad "mutant kcargo not applied"
py "$tmp/mut/cascade-plan" --lage "$tmp/lage4.json" >"$tmp/o.json"; rc=$?
chk "mutant plan (foreign sources never recognised) is caught by the Blinc/fs-capnpc case" [ "$rc" -ne 0 ]
cp "$here"/cascade_lib/kcargo.py "$tmp/mut/cascade_lib/"
mutate "$here/cascade_lib/kwindows.py" 'return True, ref, bool(k and lo and k >= lo)' 'return True, ref, True' "$tmp/mut/cascade_lib/kwindows.py" || bad "mutant kwindows not applied"
py "$tmp/mut/cascade-state" --trigger v0.0.3 --links "$tmp/g5.json" --without-ci >"$tmp/o.json"
chk "mutant lage (every Windows pin accepted, MD) is caught by the too-old and @main case" [ "$(q "$tmp/o.json" 'sorted(d["without_caller"])')" != "['win-main', 'win-old']" ]
cp "$here"/cascade_lib/kwindows.py "$tmp/mut/cascade_lib/"
# ---- shape gate against a relapse of K2 (Opus N1/N3): in `chk "name" cmd` only cmd is checked, so nothing unchecked may be chained to a chk (&&, ||, ;, indented, continued line) ----
shape="$here/check_chk_shape.py"; mkdir -p "$tmp/shape"
cat >"$tmp/shape/bad1" <<'EOF'
chk "x" [ 1 -eq 1 ] && [ 1 -eq 2 ]
EOF
cat >"$tmp/shape/bad2" <<'EOF'
for r in a b; do
  chk "x $r" [ 1 -eq 1 ] && [ 1 -eq 2 ]
done
EOF
cat >"$tmp/shape/bad3" <<'EOF'
chk "x" [ 1 -eq 1 ]; [ 1 -eq 2 ]
EOF
cat >"$tmp/shape/bad4" <<'EOF'
chk "x" [ 1 -eq 1 ] \
  && [ 1 -eq 2 ]
EOF
cat >"$tmp/shape/bad5" <<'EOF'
chk "x" [ 1 -eq 1 ] || [ 1 -eq 2 ]
EOF
cat >"$tmp/shape/bad6" <<'EOF'
chk "x" [ 1 -eq 1 ] && chk "y" [ 1 -eq 1 ] && [ 1 -eq 2 ]
EOF
cat >"$tmp/shape/bad7" <<'EOF'
chk "x" [ 1 -eq 1 ] &&
  [ 1 -eq 2 ]
EOF
cat >"$tmp/shape/bad8" <<'EOF'
eval 'chk "x" [ 1 -eq 1 ] && [ 1 -eq 2 ]'
EOF
cat >"$tmp/shape/bad9" <<'EOF'
x=$(cat <<< "a")
chk "x" [ 1 -eq 1 ] && [ 1 -eq 2 ]
EOF
cat >"$tmp/shape/bad10" <<'EOF'
echo "cat <<END"
chk "x" [ 1 -eq 1 ] && [ 1 -eq 2 ]
EOF
cat >"$tmp/shape/bad11" <<'EOF'
cat <<END
text without its end marker
EOF
cat >"$tmp/shape/bad12" <<'EOF'
chk "x" [ 1 -eq 1 ] ||
  [ 1 -eq 2 ]
EOF
cat >"$tmp/shape/bad13" <<'EOF'
cat <<EOT
data
EOT
chk "x" [ 1 -eq 1 ] && [ 1 -eq 2 ]
EOF
cat >"$tmp/shape/good7" <<'EOF'
y=$(( 1 << 3 ))
chk "x" [ "$y" -eq 8 ]
EOF
cat >"$tmp/shape/good1" <<'EOF'
chk "x" [ 1 -eq 1 ] && chk "x [part 2]" [ 2 -eq 2 ]
EOF
cat >"$tmp/shape/good2" <<'EOF'
chk "x" grep -q 'a && b; c || d' file
EOF
cat >"$tmp/shape/good3" <<'EOF'
for r in a b; do chk "$r" [ 1 -eq 1 ]; done
EOF
cat >"$tmp/shape/good4" <<'EOF'
chk "x" [ "$(echo 'a;b')" = 'a;b' ]  # a && b in a comment
EOF
cat >"$tmp/shape/good6" <<'EOF'
cat >"$tmp/x" <<'IN'
chk "x" [ 1 -eq 1 ] && [ 1 -eq 2 ]
IN
chk "y" [ 1 -eq 1 ]
EOF
cat >"$tmp/shape/good5" <<'EOF'
chk() { local name="$1"; shift; if "$@"; then ok "$name"; else bad "$name"; fi; }
EOF
# shape_ok <checker>: every bad sample is found (rc 1), every good sample is not (rc 0)
shape_ok() {
  local f rc
  for f in "$tmp"/shape/bad*; do rc=0; python3 -I "$1" "$f" >/dev/null 2>&1 || rc=$?; [ "$rc" -eq 1 ] || return 1; done
  for f in "$tmp"/shape/good*; do rc=0; python3 -I "$1" "$f" >/dev/null 2>&1 || rc=$?; [ "$rc" -eq 0 ] || return 1; done
}
chk "shape gate: finds && , indented, ; , continuation line, || and a mixed chain, and passes the good forms" shape_ok "$shape"
chk "shape gate: no chk line of the test scripts has an unchecked part (relapse of K2)" python3 -I "$shape" "$here"/test_cascade_plan.sh "$here"/test_cascade_pins.sh "$here"/test_cascade_gates.sh "$here"/test_cascade_counter.sh
# the five forbidden forms put INTO a copy of a real test script (G1 &&, G3 indented, G4 ;, G5 continuation, ||) turn the gate red
inj() { # <label> <text>
  cp "$here/test_cascade_gates.sh" "$tmp/inj.sh"; printf '%s\n' "$2" >>"$tmp/inj.sh"
  chk "shape gate: the form '$1' put into a copy of test_cascade_gates.sh is found (rc 1)" [ "$(python3 -I "$shape" "$tmp/inj.sh" >/dev/null; echo $?)" = 1 ]
}
inj "&&" 'chk "x" [ 1 -eq 1 ] && [ 1 -eq 2 ]'
inj "indented" '  chk "x" [ 1 -eq 1 ] && [ 1 -eq 2 ]'
inj ";" 'chk "x" [ 1 -eq 1 ]; [ 1 -eq 2 ]'
inj "continuation" 'chk "x" [ 1 -eq 1 ] \
  && [ 1 -eq 2 ]'
inj "||" 'chk "x" [ 1 -eq 1 ] || [ 1 -eq 2 ]'
# mutants of the gate: each blind spot (G1 &&, G3 indent, G4 ;, G5 continuation, || , quotes) must turn the sample case red
shape_mut() { # <old> <new> <label>
  mutate "$shape" "$1" "$2" "$tmp/mut/check_chk_shape.py" || bad "shape mutant $3 not applied"
  chk "mutant shape gate ($3) is caught by the sample case" [ "$(shape_ok "$tmp/mut/check_chk_shape.py" && echo green || echo red)" = red ]
}
shape_mut 's.startswith("&&", i) or' 'False and' "&& ignored"
shape_mut 'parts = [p.strip() for p in split_top(line)]' 'parts = list(split_top(line))' "indent ignored (G3)"
shape_mut 'body, out = strip_heredocs(text)' 'body, out = text, []' "heredoc bodies not skipped"
shape_mut 'if raw.strip() == end[0]:' 'if False:' "heredoc end never found (swallows the rest)"
shape_mut 'if any(x.strip() == m for x in lines[n:]):' 'if True:' "unterminated heredoc swallowed"
shape_mut '(^|[\s;&|(])eval\s' '(^|[\s;&|(])evalX\s' "eval not a finding"
shape_mut 'if re.search(r"(&&|\|\||\|)\s*$", raw)' 'if False' "trailing connector not joined"
shape_mut 'elif top is None and c == ";":' 'elif top is None and c == "\x00":' "; ignored (G4)"
shape_mut 'if raw.endswith("\\"):' 'if raw.endswith("\x00"):' "continuation ignored (G5)"
shape_mut 'or s.startswith("||", i)' 'or s.startswith("\x00\x00", i)' "|| ignored"
shape_mut 'elif c == "'"'"'":
                st.append("s")' 'elif c == "\x00":
                st.append("s")' "quotes ignored"
# the failure counter of THIS script, tested in every form and with six mutants (shared test scripts/test_cascade_counter.sh)
# shellcheck source=scripts/test_cascade_counter.sh
source "$here/test_cascade_counter.sh"; counter_selftest "${BASH_SOURCE[0]}"
[ -z "$srv" ] || kill "$srv" 2>/dev/null  # the stand-in API server is a child of this shell: stop it before `wait`
wait; nfail="$(wc -l <"$tmp/.fails")"; if [ "$nfail" -eq 0 ] && [ "$fails" -eq 0 ]; then echo "all ok"; else echo "$nfail failed (counter file), $fails in the main shell"; exit 1; fi
