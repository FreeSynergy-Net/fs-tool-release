#!/usr/bin/env bash
# Pattern: none (short caller). Step `index-probe` of workflows/ff-and-tag.yaml: the REAL `fs-crate-index scan` + `apply` of the index run, for a tag that does not exist yet, on throw-away copies. Nothing is pushed.
#   bash /srv/FreeSynergy/.scratch/build-slot.sh bash scripts/index-dryrun.sh <repo checkout> <vX.Y.Z> <commit>
# Why not a plain `cargo package -p ...`: it is GREEN on fs-kernel-interfaces v0.5.5, whose index run 47975937589 was red (two allow-list names of one repo, the second packaged against the staged registry).
# Env (all optional): FS_DRYRUN_DIR (work root; never /tmp), FS_NAMES (allow-list names of this repo; default: asked from GitHub, a renamed repo has two), FS_ALLOW (allow list; default: of the registry; for a new
# crate the file of the PR head), FS_REGISTRY (url or dir of fs-crates), FS_SOURCE (url or dir with the existing tags; default: origin), FS_INDEX_TOOL / FS_SOURCES_GATE (default: built from this checkout).
# Not covered: the CI gate of the target tag (the run does not exist yet; faked green for its commit ONLY, all other tags are asked from GitHub), tags of OTHER repos pending in the same real run, the pinned toolchain and tool commit of fs-crates (local ones are used).
set -euo pipefail
here=$(cd "$(dirname "$0")/.." && pwd); repo=$(cd "${1:?usage: index-dryrun.sh <repo> <vX.Y.Z> <commit>}" && pwd); tag=${2:?tag}; commit=$(git -C "$repo" rev-parse --verify "${3:?commit}^{commit}")
root=${FS_DRYRUN_DIR:-/srv/FreeSynergy/.scratch/index-dryrun}; mkdir -p "$root"; w=$(mktemp -d "$root/run.XXXXXX"); echo "index-dryrun: work dir $w"
origin=${FS_SOURCE:-$(git -C "$repo" remote get-url origin)}
semver=$(command -v cargo-semver-checks) || { echo "index-dryrun RED: cargo-semver-checks is missing (not run is never green)"; exit 1; }
tool=${FS_INDEX_TOOL:-}; gate=${FS_SOURCES_GATE:-}
if [ -z "$tool" ] || [ -z "$gate" ]; then (cd "$here" && cargo build --locked -q -p fs-crate-index -p fs-release --target-dir "$root/tool"); tool=$root/tool/debug/fs-crate-index; gate=$root/tool/debug/fs-release; fi
git clone -q "${FS_REGISTRY:-https://github.com/FreeSynergy-Net/fs-crates}" "$w/registry"
allow=${FS_ALLOW:-$w/registry/allowed-sources.txt}
names=${FS_NAMES:-}
if [ -z "$names" ]; then
  me=$(gh api "repos/$(git -C "$repo" remote get-url origin | sed -E 's#.*github.com[:/]##; s#\.git$##')" --jq .full_name)
  for n in $(awk '/^[^#]/ && NF {print $1}' "$allow" | sort -u); do full=$(gh api "repos/$n" --jq .full_name); [ "$full" = "$me" ] && names="$names $n"; done
fi
[ -n "$names" ] || { echo "index-dryrun RED: no allow-list line for this repo (new crate: FS_ALLOW=<allow list of the PR head>)"; exit 1; }
awk -v n=" $names " '/^[^#]/ && index(n, " " $1 " ")' "$allow" > "$w/allow.txt"
for n in $names; do
  b=$w/src/$n.git; git clone -q --bare "$origin" "$b"; git -C "$b" fetch -q "$repo" "$commit"; git -C "$b" update-ref refs/heads/main "$commit"
  git -C "$b" rev-parse -q --verify "refs/tags/$tag" >/dev/null || GIT_COMMITTER_NAME=FreeSynergy GIT_COMMITTER_EMAIL=support@freesynergy.net git -C "$b" tag -a -m dryrun "$tag" "$commit"
  [ "$(git -C "$b" rev-parse "$tag^{commit}")" = "$commit" ] || { echo "index-dryrun RED: tag $tag exists on another commit"; exit 1; }
done
# the CI gate is faked green ONLY for the commit of the target tag (its run does not exist yet); every other tag asks the real `gh`, as the real index run does (a rerun = dead tag is then skipped there too)
jq -n --arg t "$tag" '{total_count:1,workflow_runs:[{name:"check",head_branch:$t,status:"completed",conclusion:"success",id:1}]}' > "$w/runs.json"
printf '#!/bin/sh\ncase "$*" in *"head_sha=%s&"*) cat "%s" ;; *) exec gh "$@" ;; esac\n' "$commit" "$w/runs.json" > "$w/gh-green"; chmod +x "$w/gh-green"
unset CARGO_TARGET_DIR
"$tool" scan --allow "$w/allow.txt" --registry-dir "$w/registry" --source-base "file://$w/src" --work-dir "$w/work" --out "$w/out" --semver-checks "$semver" --sources-gate "$gate" --ci-gate check --ci-cmd "$w/gh-green" | tee "$w/scan.log"
grep -qE "$(printf '\t')${tag//./\\.}$(printf '\t')" "$w/out/plan.txt" || { echo "index-dryrun RED: the scan planned nothing for $tag (version already in the index, or tag != package version)"; exit 1; }
git -C "$w/registry" config user.name FreeSynergy; git -C "$w/registry" config user.email support@freesynergy.net
"$tool" apply --allow "$w/allow.txt" --dir "$w/out" --registry-dir "$w/registry" --source-base "file://$w/src" --index-url https://github.com/FreeSynergy-Net/fs-crates
echo "index-dryrun GREEN: $tag of ${names# } would enter the index"
