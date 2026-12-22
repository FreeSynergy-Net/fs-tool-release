#!/usr/bin/env bash
# Pattern: none (test). Self test of actions/semver-baseline/tag-run.sh: lockstep and per-crate tag runs are tag runs (compared with the PREVIOUS release); branches, pull requests, empty are not.
#   bash scripts/test_semver_tagref.sh
set -uo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
gate="$here/../actions/semver-baseline/tag-run.sh"
fails=0
chk() { local got; got="$(bash "$gate" "$2")"; if [ "$got" = "$1" ]; then echo "ok   $2"; else echo "FAIL $2 (want $1, got $got)"; fails=$((fails + 1)); fi; }
chk true refs/tags/v0.8.6
chk true refs/tags/fs-kernel-interfaces-v0.8.6
chk true refs/tags/vfoo-v1.2.3
chk false refs/heads/main
chk false refs/heads/unreviewed/x-v1.2.3
chk false refs/pull/12/merge
chk false refs/tags/release
chk false ""
if [ "$fails" -eq 0 ]; then echo "test_semver_tagref: all ok"; else echo "test_semver_tagref: $fails FAILED"; exit 1; fi
