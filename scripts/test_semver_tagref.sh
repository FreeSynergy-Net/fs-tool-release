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
# the version a tag ref releases (tag-version.sh): the version for a release tag, nothing and rc 0 for a ref that is no release tag, a refusal (rc 1, nothing on stdout) for a tag whose version is no semver
ver="$here/../actions/semver-baseline/tag-version.sh"
chkv() { local got rc; got="$(bash "$ver" "$3" 2>/dev/null)"; rc=$?; if [ "$got" = "$1" ] && [ "$rc" = "$2" ]; then echo "ok   version of $3 = '$1' rc $2"; else echo "FAIL version of $3 (want '$1' rc $2, got '$got' rc $rc)"; fails=$((fails + 1)); fi; }
chkv 1.2.3 0 refs/tags/v1.2.3
chkv 0.8.6 0 refs/tags/fs-kernel-interfaces-v0.8.6
chkv 1.2.3 0 refs/tags/vfoo-v1.2.3
chkv 0.1.0-rc1 0 refs/tags/v0.1.0-rc1
chkv "" 1 refs/tags/v1.2
chkv "" 1 refs/tags/v0.8.6.1
chkv "" 1 refs/tags/fs-x-v1
chkv "" 0 refs/heads/main
chkv "" 0 refs/heads/unreviewed/x-v1.2.3
chkv "" 0 refs/pull/12/merge
chkv "" 0 ""
if [ "$fails" -eq 0 ]; then echo "test_semver_tagref: all ok"; else echo "test_semver_tagref: $fails FAILED"; exit 1; fi
