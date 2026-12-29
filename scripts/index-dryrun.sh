#!/usr/bin/env bash
# Pattern: none (short caller). Step `index-probe` of workflows/ff-and-tag.toml: the REAL `fs-crate-index scan` + `apply` of the index run, for a tag that does not exist yet, on throw-away copies. Nothing is pushed.
#   bash /srv/FreeSynergy/.scratch/build-slot.sh bash scripts/index-dryrun.sh <repo checkout> <vX.Y.Z> <commit>
# Why not a plain `cargo package -p ...`: it is GREEN on fs-kernel-interfaces v0.5.5, whose index run 47975937589 was red (two allow-list names of one repo, the second packaged against the staged registry).
# Env (all optional): FS_DRYRUN_DIR (work root; never /tmp), FS_NAMES (allow-list names of this repo; default: asked from GitHub, a renamed repo has two), FS_ALLOW (allow list; default: of the registry; for a new
# crate the file of the PR head), FS_REGISTRY (url or dir of fs-crates), FS_SOURCE (url or dir with the existing tags; default: origin), FS_INDEX_TOOL / FS_SOURCES_GATE (default: built from this checkout).
# FS_ALSO_NAMES (optional): allow-list names of OTHER repos whose pending tags are in the same real run; their lines and real tags are scanned too, so a unit that needs the staged registry (and a sibling of its own tag, person 0.6.2) is exercised as in the real run. Their CI is asked from the real `gh`.
# Not covered: the CI gate of the target tag (the run does not exist yet; faked green for its commit ONLY, all other tags are asked from GitHub), tags of OTHER repos pending in the same real run (unless FS_ALSO_NAMES lists them), the pinned toolchain and tool commit of fs-crates (local ones are used).
set -euo pipefail
here=$(cd "$(dirname "$0")/.." && pwd); repo=$(cd "${1:?usage: index-dryrun.sh <repo> <vX.Y.Z> <commit>}" && pwd); tag=${2:?tag}; commit=$(git -C "$repo" rev-parse --verify "${3:?commit}^{commit}")
root=${FS_DRYRUN_DIR:-/srv/FreeSynergy/.scratch/index-dryrun}; mkdir -p "$root"; w=$(mktemp -d "$root/run.XXXXXX"); echo "index-dryrun: work dir $w"
origin=${FS_SOURCE:-$(git -C "$repo" remote get-url origin)}
semver=$(command -v cargo-semver-checks) || { echo "index-dryrun RED: cargo-semver-checks is missing (not run is never green)"; exit 1; }
tool=${FS_INDEX_TOOL:-}; gate=${FS_SOURCES_GATE:-}
if [ -z "$tool" ] || [ -z "$gate" ]; then (cd "$here" && cargo build --locked -q -p fs-crate-index -p fs-tool-ci --target-dir "$root/tool"); tool=$root/tool/debug/fs-crate-index; gate=$root/tool/debug/fs-ci; fi
# FS_REGISTRY_MODE: `old` (default) plans against the frozen fs-crates (allowed-sources.txt); `new` plans against the NEW registry: the allow list is made from
# data/crate-sources.toml of the Repository (one line per crate of THIS repo, the tag's version), and the registry folder is the `crates/` folder of the Repository
# (config.json, index files and crates/<name>/ below it) copied into a throw-away git repository, so scan and apply see the same layout as in the old registry.
mode=${FS_REGISTRY_MODE:-old}
index_url=https://github.com/FreeSynergy-Net/fs-crates
if [ "$mode" = new ]; then
  git clone -q --depth 1 "${FS_REGISTRY:-https://github.com/FreeSynergy-Net/Repository}" "$w/repository"
  [ -f "$w/repository/crates/config.json" ] || { echo "index-dryrun RED: the new registry has no crates/config.json (a wrong folder reads as no versions)"; exit 1; }
  mkdir -p "$w/registry"; cp -R "$w/repository/crates/." "$w/registry/"
  git -C "$w/registry" init -q -b main; git -C "$w/registry" add -A; git -C "$w/registry" -c user.name=FreeSynergy -c user.email=support@freesynergy.net commit -q -m "dry run copy of the new registry"
  index_url=sparse+https://raw.githubusercontent.com/FreeSynergy-Net/Repository/main/crates/
  self_repo=$(git -C "$repo" remote get-url origin | sed -E 's#.*github.com[:/]##; s#\.git$##')
  rc=0; python3 -I "$here/scripts/index_allow_from_sources.py" "$w/repository/data/crate-sources.toml" "$self_repo" "${tag#v}" > "$w/allow.gen" || rc=$?
  echo "index-dryrun: allow list of $self_repo from crate-sources.toml: rc=$rc, $(wc -l < "$w/allow.gen") line(s)"
  [ "$rc" -le 1 ] || { echo "index-dryrun RED: the allow list could not be made (rc $rc: unusable crate-sources.toml or arguments)"; exit 1; }
  allow=${FS_ALLOW:-$w/allow.gen}
else
  git clone -q "${FS_REGISTRY:-https://github.com/FreeSynergy-Net/fs-crates}" "$w/registry"
  allow=${FS_ALLOW:-$w/registry/allowed-sources.txt}
fi
names=${FS_NAMES:-}
if [ -z "$names" ]; then
  me=$(gh api "repos/$(git -C "$repo" remote get-url origin | sed -E 's#.*github.com[:/]##; s#\.git$##')" --jq .full_name)
  for n in $(awk '/^[^#]/ && NF && $1!="semver-skip" && $1!="semver-skip-package" {print $1}' "$allow" | sort -u); do full=$(gh api "repos/$n" --jq .full_name); [ "$full" = "$me" ] && names="$names $n"; done
fi
[ -n "$names" ] || { echo "index-dryrun RED: no allow-list line for this repo (old mode: a line in the frozen allowed-sources.txt or FS_ALLOW; new mode: a line for the repo in the Repository data/crate-sources.toml)"; exit 1; }
# source lines of this repo's names, plus the `semver-skip` and `semver-skip-package` lines whose checked-in= job lives in THIS repo (a skip line names the CI job that checks the feature; others belong to other repos)
self=$(git -C "$repo" remote get-url origin | sed -E 's#.*github.com[:/]##; s#\.git$##')
also=${FS_ALSO_NAMES:-}
awk -v n=" $names $also " -v self="$self/" '/^[^#]/ && (index(n, " " $1 " ") || (($1=="semver-skip" || $1=="semver-skip-package") && index($0, "checked-in=" self)))' "$allow" > "$w/allow.txt"
for n in $names; do
  b=$w/src/$n.git; git clone -q --bare "$origin" "$b"; git -C "$b" fetch -q "$repo" "$commit"; git -C "$b" update-ref refs/heads/main "$commit"
  git -C "$b" rev-parse -q --verify "refs/tags/$tag" >/dev/null || GIT_COMMITTER_NAME=FreeSynergy GIT_COMMITTER_EMAIL=support@freesynergy.net git -C "$b" tag -a -m dryrun "$tag" "$commit"
  [ "$(git -C "$b" rev-parse "$tag^{commit}")" = "$commit" ] || { echo "index-dryrun RED: tag $tag exists on another commit"; exit 1; }
done
for n in $also; do b=$w/src/$n.git; mkdir -p "$(dirname "$b")"; git clone -q --bare "https://github.com/$n" "$b"; done
# the CI answers are faked green ONLY for the commit of the target tag (its run does not exist yet); every other call asks the real `gh`, as the real index run does (a rerun = dead tag is then skipped there too).
# Fake: the run `check` of the tag, plus one run per workflow that a `semver-skip ... checked-in=<owner/repo>/<workflow>/<job>` line of this repo names, each with its job (K3 of the skip rule is faked green here and said so below).
echo "index-dryrun: CI answers are FAKED green for tag $tag at commit $commit only (the real run reads the real CI; K3 jobs of semver-skip lines are faked, not proven here)"
fakes=$w/fake; mkdir -p "$fakes"; n=1; : > "$fakes/ids"   # the ids file must exist: `sed` on a missing file is rc 2 and pipefail ended the run when a skip line names a workflow other than `check`
jq -n --arg t "$tag" --arg c "$commit" '{name:"check",head_branch:$t,head_sha:$c,status:"completed",conclusion:"success",id:1}' > "$fakes/run-1.json"
for cj in $(awk '$1=="semver-skip" || $1=="semver-skip-package"{for(i=1;i<=NF;i++) if($i ~ /^checked-in=/){sub(/^checked-in=/,"",$i); print $i}}' "$w/allow.txt" | sort -u); do
  wf=$(cut -d/ -f3 <<<"$cj"); job=$(cut -d/ -f4 <<<"$cj")
  if [ "$wf" = check ]; then id=1; else   # the workflow `check` IS the run 1 above (one run per workflow name, else the real gh would be asked for the other one)
    id=$(sed -n "s/^$wf //p" "$fakes/ids" 2>/dev/null | head -1)
    if [ -z "$id" ]; then n=$((n+1)); id=$n; echo "$wf $id" >> "$fakes/ids"
      jq -n --arg t "$tag" --arg c "$commit" --arg w "$wf" --argjson id "$id" '{name:$w,head_branch:$t,head_sha:$c,status:"completed",conclusion:"success",id:$id}' > "$fakes/run-$id.json"; fi
  fi
  [ -f "$fakes/jobs-$id.json" ] || echo '{"jobs":[]}' > "$fakes/jobs-$id.json"
  jq --arg j "$job" '.jobs += [{name:$j,status:"completed",conclusion:"success"}] | .total_count = (.jobs|length)' "$fakes/jobs-$id.json" > "$fakes/j.tmp" && mv "$fakes/j.tmp" "$fakes/jobs-$id.json"
done
jq -s '{total_count:length,workflow_runs:.}' "$fakes"/run-*.json > "$w/runs.json"
printf '#!/bin/sh\ncase "$*" in\n *"head_sha=%s&"*) cat "%s" ;;\n *"/actions/runs/"*"/jobs?"*) f="%s/jobs-$(echo "$*" | sed -E "s#.*/actions/runs/([0-9]+)/jobs.*#\\1#").json"; if [ -f "$f" ]; then cat "$f"; else exec gh "$@"; fi ;;\n *) exec gh "$@" ;;\nesac\n' "$commit" "$w/runs.json" "$fakes" > "$w/gh-green"; chmod +x "$w/gh-green"
unset CARGO_TARGET_DIR
"$tool" scan --allow "$w/allow.txt" --registry-dir "$w/registry" --source-base "file://$w/src" --work-dir "$w/work" --out "$w/out" --semver-checks "$semver" --sources-gate "$gate" --ci-gate check --tool-data "$here/data" --ci-cmd "$w/gh-green" | tee "$w/scan.log"
grep -qE "$(printf '\t')${tag//./\\.}$(printf '\t')" "$w/out/plan.txt" || { echo "index-dryrun RED: the scan planned nothing for $tag (version already in the index, or tag != package version)"; exit 1; }
git -C "$w/registry" config user.name FreeSynergy; git -C "$w/registry" config user.email support@freesynergy.net
"$tool" apply --allow "$w/allow.txt" --dir "$w/out" --registry-dir "$w/registry" --source-base "file://$w/src" --index-url "$index_url"
echo "index-dryrun GREEN: $tag of ${names# } would enter the index"
