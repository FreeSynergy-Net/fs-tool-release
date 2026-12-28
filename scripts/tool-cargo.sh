#!/usr/bin/env bash
# Pattern: none (script). cargo for a build of THIS tool (scripts/*-gate.sh, actions/library-plan, semver-baseline, pointer-probe): in a run with `.fs/ci-patch.toml` the job's CARGO_HOME carries the
# caller's [patch] entries (scripts/ci-patch.sh), which must never touch the tool's own lock (`cannot update the lock file ... because --locked`); this wrapper goes back to the CARGO_HOME the job had
# before the patch (FS_CI_ORIG_CARGO_HOME, set by ci-patch.sh). Without the variable nothing changes.
#   scripts/tool-cargo.sh <cargo arguments...>
set -euo pipefail
if [ -n "${FS_CI_ORIG_CARGO_HOME:-}" ]; then export CARGO_HOME="$FS_CI_ORIG_CARGO_HOME"; fi
exec cargo "$@"
