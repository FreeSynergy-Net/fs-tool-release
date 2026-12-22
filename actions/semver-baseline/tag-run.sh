#!/usr/bin/env bash
# Pattern: none (small caller). `tag-run.sh <GITHUB_REF>` prints `true` when the ref is a release tag, lockstep `refs/tags/vX.Y.Z` or per-crate `refs/tags/<crate>-vX.Y.Z`, else `false`.
case "${1:-}" in refs/tags/v[0-9]* | refs/tags/*-v[0-9]*) echo true ;; *) echo false ;; esac
