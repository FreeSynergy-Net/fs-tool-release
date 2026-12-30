#!/usr/bin/env bash
# Self test of the step `Blueprint check` of .github/workflows/check.yml (S5): the run block is taken out of the workflow and run with a STUB
# fs-blueprint in the place the action tool-bin puts it (no network, no build; the install, the revision and the fallback are rows of scripts/test_tool_bin.sh). The good block passes every case; every mutant of the block fails at least one case; a mutant that changes nothing is a failure.
#   bash scripts/test_blueprint_check_step.sh
set -uo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
repo="$(cd "$here/.." && pwd)"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
fails=0
ok() { echo "ok   $1"; }
bad() { echo "FAIL $1"; fails=$((fails + 1)); }

# the run block of the step, as the runner would run it (python reads the workflow; the step is found by its name)
python3 -I - "$repo/.github/workflows/check.yml" >"$tmp/step.sh" <<'PY'
import sys, yaml
doc = yaml.safe_load(open(sys.argv[1]))
steps = doc["jobs"]["check"]["steps"]
hit = [s for s in steps if s.get("name", "").startswith("Blueprint check")]
assert len(hit) == 1, "the step must be there exactly once"
sys.stdout.write(hit[0]["run"])
PY
[ -s "$tmp/step.sh" ] || { echo "FAIL no run block"; exit 1; }
# the default of `blueprint-rev` is EMPTY (= the commit of the called workflow file): no fixed SHA that can fall back to an old commit; the install step before the check is the action tool-bin with that input
python3 -I - "$repo/.github/workflows/check.yml" <<'PY' || { echo "FAIL the default of blueprint-rev is not empty or the install is not tool-bin"; exit 1; }
import sys, yaml
doc = yaml.safe_load(open(sys.argv[1]))
trigger = doc.get("on", doc.get(True))
assert trigger["workflow_call"]["inputs"]["blueprint-rev"]["default"] == ""
assert trigger["workflow_call"]["inputs"]["blueprint"]["default"] == "off"
steps = doc["jobs"]["check"]["steps"]
at = next(i for i, s in enumerate(steps) if s.get("name", "").startswith("Blueprint check"))
inst = steps[at - 1]
assert inst["uses"].startswith("FreeSynergy-Net/fs-tool-release/actions/tool-bin@"), inst
assert inst["with"]["rev"] == "${{ inputs.blueprint-rev }}" and inst["with"]["crate"] == "fs-blueprint" and inst["with"]["root"] == "${{ runner.temp }}/fsbp", inst
PY
ok "the default of blueprint-rev is empty and of blueprint off, the install before the check is tool-bin with that input"

# the stub fs-blueprint logs its words and ends with $STUB_RC
mkdir -p "$tmp/stub"
cat >"$tmp/stub/fs-blueprint" <<'FB'
#!/usr/bin/env bash
echo "fs-blueprint $*" >>"$STUB_LOG"
exit "${STUB_RC:-0}"
FB
chmod +x "$tmp/stub/fs-blueprint"

# case <script> <name> <mode> <stub rc> <wanted rc> <log must contain (grep -E, "" = nothing)> <log must NOT contain> <output must contain>
cases_fail=0
case_run() {
  local script=$1 name=$2 mode=$3 srun=$4 want=$5 has=$6 hasnot=$7 outhas=$8
  local w="$tmp/w.$RANDOM"
  mkdir -p "$w/repo" "$w/rt/fsbp/bin"
  cp "$tmp/stub/fs-blueprint" "$w/rt/fsbp/bin/fs-blueprint"
  : >"$w/log"
  local rc
  (cd "$w/repo" && STUB_LOG="$w/log" STUB_RC="$srun" RUNNER_TEMP="$w/rt" MODE="$mode" DOCS="$w/docs" \
    bash -eo pipefail "$script" >"$w/out" 2>&1 </dev/null; echo $? >"$w/rc") || true
  rc=$(cat "$w/rc")
  local why=""
  [ "$rc" = "$want" ] || why="rc $rc, wanted $want"
  [ -z "$has" ] || grep -Eq -- "$has" "$w/log" || why="$why; log lacks '$has'"
  [ -z "$hasnot" ] || ! grep -Eq -- "$hasnot" "$w/log" || why="$why; log has '$hasnot'"
  [ -z "$outhas" ] || grep -Fq -- "$outhas" "$w/out" || why="$why; output lacks '$outhas'"
  [ ! -e "$w/repo/pwned" ] || why="$why; an injected command ran"
  if [ -n "$why" ]; then cases_fail=$((cases_fail + 1)); [ -z "${VERBOSE:-}" ] || echo "     $name: $why"; fi
}
all_cases() { # <script>: runs every case against it; counts failures in cases_fail
  local s=$1
  cases_fail=0
  case_run "$s" "the check words" warn 0 0 "fs-blueprint check --repo .+ --talks .+/docs --drift" "" ""
  case_run "$s" "warn, errors" warn 1 0 "" "" "::warning::"
  case_run "$s" "warn, usage error" warn 2 0 "" "" "::warning::"
  case_run "$s" "block, clean" block 0 0 "" "" ""
  case_run "$s" "block, errors" block 1 1 "" "" ""
  case_run "$s" "block, usage error" block 2 2 "" "" ""
  for m in off "" bogus "warn;touch pwned" 'warn$(touch pwned)' "Warn" "block "; do
    case_run "$s" "bad mode '$m'" "$m" 0 2 "" "fs-blueprint" "::error::"
  done
}

all_cases "$tmp/step.sh"
if [ "$cases_fail" = 0 ]; then ok "the step: every case passes"; else bad "the step: $cases_fail cases fail (VERBOSE=1 shows them)"; VERBOSE=1 all_cases "$tmp/step.sh" >/dev/null; fi

# mutants of the block: each one must fail a case
mutant() { # <name> <sed -E expression>
  sed -E "$2" "$tmp/step.sh" >"$tmp/m.sh"
  if cmp -s "$tmp/m.sh" "$tmp/step.sh"; then bad "mutant '$1' changed nothing (NOT APPLIED)"; return; fi
  all_cases "$tmp/m.sh"
  if [ "$cases_fail" -gt 0 ]; then ok "mutant '$1' is red ($cases_fail cases)"; else bad "mutant '$1' SURVIVES"; fi
}
mutant "mode check off" 's/^case "\$MODE" in warn\|block\) ;; \*\) .*esac$/true/'
mutant "mode check lets everything pass" 's/warn\|block\) ;; \*\)/*) ;; *)/'
mutant "no --drift" 's/ --drift//'
mutant "no --talks" 's/ --talks "\$DOCS"//'
mutant "no --repo" 's/ --repo "\$PWD"//'
mutant "error of the command lost" 's/ \|\| rc=\$\?//'
mutant "block does not fail" 's/if \[ "\$MODE" = block \]; then exit "\$rc"; fi//'
mutant "block always fails with 1" 's/exit "\$rc"; fi/exit 1; fi/'
mutant "warn without the warning" 's/echo "::warning::[^"]*"/true/'
mutant "warn fails" 's/echo "::warning::fs-blueprint check found errors \(mode warn: the job stays green\)"/exit 1/'
mutant "result ignored" 's/if \[ "\$rc" != 0 \]; then/if false; then/'

echo
if [ "$fails" = 0 ]; then echo "test_blueprint_check_step: all ok"; else echo "test_blueprint_check_step: $fails failures"; exit 1; fi
