#!/usr/bin/env bash
# Pattern: none (small caller). `tag-version.sh <GITHUB_REF>` prints the version a TAG ref releases: `refs/tags/vX.Y.Z` (lockstep) or `refs/tags/<crate>-vX.Y.Z` (per crate) gives `X.Y.Z` (an optional pre-release `-rc1` stays). Every ref that is no release tag prints nothing and exits 0. A tag ref whose version is no semver is REFUSED: a message on stderr and exit 1 (an empty version is never handed on). Tested by scripts/test_semver_tagref.sh.
ref="${1:-}"
case "$ref" in refs/tags/v[0-9]* | refs/tags/*-v[0-9]*) ;; *) exit 0 ;; esac
v="${ref#refs/tags/}"
case "$v" in v[0-9]*) v="${v#v}" ;; *) v="${v##*-v}" ;; esac
if [[ $v =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$ ]]; then echo "$v"; exit 0; fi
echo "tag-version: the tag $ref names no semver version ('$v'): refused" >&2
exit 1
