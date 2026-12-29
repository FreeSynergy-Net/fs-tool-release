#!/usr/bin/env bash
# Pattern: none (short caller). The per-repo test cfg of scripts/gates.sh: the list, the decision and the checks are `fs-ci test-cfg` (crates/fs-tool-ci/src/test_cfg, rows in tests/test_cfg.rs), built from THIS checkout with --locked.
#   bash scripts/test-cfg-gate.sh run <repo root> -- <command>    runs the command once per cfg data/test-cfg.toml names for this repo (--cfg appended to RUSTFLAGS, own target dir, FS_TEST_CFG set)
#   bash scripts/test-cfg-gate.sh clean <repo root>               a listed cfg that the repo sets itself is red
# rc as `fs-ci test-cfg`: 0 green or skipped, 1 finding or failed command, 2 bad input or data, 64 not run.
set -uo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
mode="${1:?usage: test-cfg-gate.sh <run|clean> <repo root> [-- command]}"; root="$(cd "${2:?repo root}" && pwd)"; shift 2
cd "$here/.." && exec bash "$here/tool-cargo.sh" run --locked --quiet -p fs-tool-ci -- test-cfg "$mode" --dir "$root" "$@"
