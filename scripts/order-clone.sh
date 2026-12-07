#!/usr/bin/env bash
# order-clone.sh <repo> <dir>: fresh clone for an order. order-clone.sh --guard <dir>: an existing clone or worktree.
# Both set push.default=nothing: a bare `git push` fails, every push names its target (HEAD:refs/heads/unreviewed/<name>).
# It does NOT stop a push that names main; only the floater writes a main. A worktree shares this setting with its clone.
set -u
if [ "${1:-}" = --guard ]; then dir=${2:?dir}
else repo=${1:?repo}; dir=${2:?dir}; git clone -q "${FS_CLONE_BASE:-https://github.com/FreeSynergy-Net}/$repo.git" "$dir" || exit 1; fi
git -C "$dir" config push.default nothing
