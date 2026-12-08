#!/usr/bin/env bash
# Self test of actions/tag-check/wait.sh with a fake `gh` (it runs the real jq filter on fixture answers; no network) and of its place in release.yml.
#   bash scripts/test_tag_check.sh
set -uo pipefail
repo="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"; tmp="$(mktemp -d)"; trap 'rm -rf "$tmp"' EXIT; fails=0
printf '%s\n' '#!/usr/bin/env bash' 'case "$*" in *matching-refs*) f=$FIX/refs ;; *) f=$FIX/runs ;; esac' '[ -f "$f" ] || exit 1' 'while [ "$1" != --jq ]; do shift; done' 'jq -r "$2" "$f"' >"$tmp/gh"; chmod +x "$tmp/gh"
# run <number> <status> <conclusion> [head_branch] [event] [head_sha]
run() { printf '{"run_number":%s,"status":"%s","conclusion":%s,"head_branch":"%s","event":"%s","head_sha":"%s"}' "$1" "$2" "$3" "${4:-v1.0.0}" "${5:-push}" "${6:-abc}"; }
# t <label> <want rc> <text> <refs json or -> <runs, comma separated, or -> [env...]
t() { local label="$1" want="$2" text="$3" rc; rm -rf "$tmp/fix"; mkdir "$tmp/fix"; [ "$4" = - ] || echo "$4" >"$tmp/fix/refs"; [ "$5" = - ] || echo "{\"workflow_runs\":[$5]}" >"$tmp/fix/runs"; shift 5
  env PATH="$tmp:$PATH" FIX="$tmp/fix" GITHUB_REPOSITORY=O/r GITHUB_SHA=abc GITHUB_REF_TYPE=tag GITHUB_REF_NAME=v1.0.0 TAG=v1.0.0 WAIT_SECONDS=1 PAUSE_SECONDS=1 "$@" bash "$repo/actions/tag-check/wait.sh" >"$tmp/out" 2>&1; rc=$?
  if [ "$rc" = "$want" ] && grep -Fq -- "$text" "$tmp/out"; then echo "ok   $label"; else echo "FAIL $label (rc $rc): $(cat "$tmp/out")"; fails=$((fails + 1)); fi; }
t "green passes" 0 "is green" '[]' "$(run 1 completed '"success"')"
t "missing waits, then fails" 1 "missing, waiting" '[]' ''
t "running waits, then fails" 1 "open, waiting" '[]' "$(run 1 in_progress null)"
for c in failure cancelled timed_out skipped neutral; do t "$c fails at once" 1 "ended with '$c'" '[]' "$(run 1 completed "\"$c\"")"; done
t "newest run wins: red after green" 1 "ended with 'failure'" '[]' "$(run 2 completed '"failure"'),$(run 1 completed '"success"')"
t "newest run wins: green after red" 0 "is green" '[]' "$(run 1 completed '"failure"'),$(run 2 completed '"success"')"
t "re-run still running (latest attempt)" 1 "open, waiting" '[]' "$(run 1 queued null)"
t "only a branch / main / other commit / dispatch run" 1 "missing, waiting" '[]' "$(run 1 completed '"success"' main),$(run 2 completed '"success"' v1.0.0 push def),$(run 3 completed '"success"' v1.0.0 workflow_dispatch)"
t "a branch named like the tag fails" 1 "a branch named v1.0.0 exists" '[{"ref":"refs/heads/v1.0.0"}]' "$(run 1 completed '"success"')"
t "a longer branch name is not that branch" 0 "is green" '[{"ref":"refs/heads/v1.0.0-fix"}]' "$(run 1 completed '"success"')"
t "API error on the runs waits, then fails" 1 "api-error, waiting" '[]' -
t "API error on the branches never passes" 1 "api-error, waiting" - "$(run 1 completed '"success"')"
t "branch run, publishing: refused" 1 "not a tag run" '[]' - GITHUB_REF_TYPE=branch
t "branch run, dry-run: nothing to wait for" 0 "nothing is published" '[]' - GITHUB_REF_TYPE=branch DRY_RUN=true
t "another tag than the run's is refused" 1 "is released from the run of" '[]' "$(run 1 completed '"success"')" TAG=v0.9.0
python3 -I - "$repo/.github/workflows/release.yml" <<'PY' && echo "ok   release.yml: the wait is in plan, before every other job" || { echo "FAIL release.yml structure"; fails=$((fails + 1)); }
import sys, yaml
jobs = yaml.safe_load(open(sys.argv[1]))["jobs"]
plan = jobs.pop("plan")
assert plan["permissions"] == {"contents": "read", "actions": "read"} and plan["timeout-minutes"] > 60
assert "/actions/tag-check@" in plan["steps"][-1]["uses"] and "if" not in plan["steps"][-1] and "continue-on-error" not in plan["steps"][-1]
for name, job in jobs.items():
    cond = str(job.get("if", ""))
    assert "plan" in job["needs"], name
    # a status function switches the implicit success() off: then the result of plan must be asked for
    assert not any(f in cond for f in ("cancelled()", "always()", "failure()")) or "needs.plan.result == 'success'" in cond, name
PY
[ "$fails" -eq 0 ] && echo "all ok" || { echo "$fails failed"; exit 1; }
