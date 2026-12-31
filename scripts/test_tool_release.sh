#!/usr/bin/env bash
# Pattern: none (self test of .github/workflows/tool-release.yml and scripts/tool-bin-pack.sh: the rules that must not be lost, read from the files; no network, no build).
# Rows: 1 the workflow runs on a pushed version tag only; 2 verify refuses a tag whose commit is not on main; 3 the publish job holds the environment release-signing (the environment the release secrets live in; no reviewer by the user's decision)
# and no job but publish can write; 4 an asset of a tag is never replaced (no --clobber); 5 the build is the one script; 6 the script refuses a wrong system and a wrong prefix with rc 2 before any build.
# shellcheck disable=SC2016 # the patterns are searched as text, they must not expand
set -uo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
wf="$here/../.github/workflows/tool-release.yml"
pack="$here/tool-bin-pack.sh"
fails=0
row() { if "${@:2}" >/dev/null 2>&1; then echo "ok   $1"; else echo "FAIL $1"; fails=$((fails + 1)); fi; }
row "1 tag trigger only" bash -c "grep -q 'tags: \[\"v\[0-9\]+.\[0-9\]+.\[0-9\]+\"\]' '$wf' && ! grep -qE '^\s+branches:|workflow_dispatch|pull_request' '$wf'"
row "2 verify: ancestor of main" grep -q 'git merge-base --is-ancestor "\$GITHUB_SHA" origin/main' "$wf"
row "3a publish holds release-signing" bash -c "awk '/^  publish:/{f=1} f' '$wf' | grep -q 'environment: release-signing'"
row "3b only publish writes" bash -c "[ \"\$(grep -c 'contents: write' '$wf')\" = 1 ] && [ \"\$(grep -c 'id-token: write' '$wf')\" = 1 ]"
row "4 never replaces an asset" bash -c "! grep -q -- '--clobber' '$wf' && grep -q 'an asset of a tag is never replaced' '$wf'"
row "5 one build script" bash -c "grep -q 'bash scripts/tool-bin-pack.sh' '$wf' && ! grep -q 'cargo build' '$wf'"
row "6a wrong system is rc 2" bash -c "OS=mac RUNNER_TEMP=\$(mktemp -d) bash '$pack' fs-tool-v0.0.0; [ \$? = 2 ]"
row "6b wrong prefix is rc 2" bash -c "OS=linux-x86_64 RUNNER_TEMP=\$(mktemp -d) bash '$pack' 'bad prefix'; [ \$? = 2 ]"
if [ "$fails" = 0 ]; then echo "test_tool_release: all ok"; else echo "test_tool_release: $fails failed"; exit 1; fi
