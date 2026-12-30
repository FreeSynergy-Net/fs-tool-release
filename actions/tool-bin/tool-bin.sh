#!/usr/bin/env bash
# Pattern: Chain of Responsibility (the prebuilt asset first, the source build only when the revision has none) + Guard (an asset that fails its checks stops the job, it never falls back).
# Step of actions/tool-bin: the binaries of the tool at one revision into $ROOT/bin.
#   env: JOB (toJSON(job), may be empty) INPUT_REV (full sha, may be empty) CRATE ROOT GH_TOKEN
#        TOOL_BIN_REPO (test only: the repo the assets come from, default FreeSynergy-Net/fs-tool-release)
# The asset `fs-tool-bin-<rev>-<os>.tar.gz` and its `.sha256` are made by .github/workflows/tool-bin.yml on every push to main (release `tool-bin`) and carry a build
# attestation of that workflow at that commit. rc 0 done; 1 an asset failed a check (never falls back); 2 the revision or an input is wrong.
set -euo pipefail
repo="${TOOL_BIN_REPO:-FreeSynergy-Net/fs-tool-release}"
# an explicit revision (the input `rev`) wins; else the revision of the workflow file of the tool that runs this job
rev="${INPUT_REV:-}"
if [ -z "$rev" ] && [ -n "${JOB:-}" ]; then
  rev="$(printf '%s' "$JOB" | jq -r --arg r "$repo" 'select(.workflow_repository == $r) | .workflow_sha // empty')"
fi
[[ "$rev" =~ ^[0-9a-f]{40}$ ]] || { echo "::error::tool-bin: the revision is not a full commit SHA (a workflow of the tool, or the input rev, must name it)"; exit 2; }
[[ "${CRATE:-}" =~ ^fs-[a-z0-9-]+$ ]] || { echo "::error::tool-bin: the crate is not a crate name"; exit 2; }
[ -n "${ROOT:-}" ] || { echo "::error::tool-bin: no root folder"; exit 2; }
# the assets are built for x86_64 only (tool-bin.yml): every other pair of OS and architecture (an arm runner, an unknown one) builds from source, never takes an x86_64 binary
case "${RUNNER_OS:-Linux}-${RUNNER_ARCH:-}" in
  Linux-X64) os=linux-x86_64 ;;
  Windows-X64) os=windows-x86_64 ;;
  *) os="" ;;
esac
source_build() {
  echo "::warning::tool-bin: no prebuilt asset for $rev (${os:-${RUNNER_OS:-?}-${RUNNER_ARCH:-?}}), building $CRATE from source"
  # a restored cargo cache may hold an OLD copy of the freesynergy index: drop it, cargo fetches it fresh
  rm -rf "${CARGO_HOME:-$HOME/.cargo}"/registry/index "${CARGO_HOME:-$HOME/.cargo}"/registry/cache
  CARGO_HOME="${FS_CI_ORIG_CARGO_HOME:-${CARGO_HOME:-$HOME/.cargo}}" CARGO_REGISTRIES_FREESYNERGY_INDEX="${FS_REGISTRY_INDEX:-sparse+https://raw.githubusercontent.com/FreeSynergy-Net/Repository/main/crates/}" \
    ${FS_NET_RETRY:+bash "$FS_NET_RETRY" --} cargo install --git "https://github.com/$repo" --rev "$rev" --locked --root "$ROOT" "$CRATE"
}
[ -n "$os" ] || { source_build; exit 0; }
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
name="fs-tool-bin-$rev-$os.tar.gz"
base="https://github.com/$repo/releases/download/tool-bin"
code="$(curl --proto '=https' --tlsv1.2 --retry 3 --silent --show-error --location --output "$tmp/$name" --write-out '%{http_code}' "$base/$name" || true)"
if [ "$code" = 404 ]; then source_build; exit 0; fi
[ "$code" = 200 ] || { echo "::error::tool-bin: the asset could not be read (http $code), not building from source on a network error"; exit 1; }
curl --proto '=https' --tlsv1.2 --retry 3 --silent --show-error --fail --location --output "$tmp/$name.sha256" "$base/$name.sha256" \
  || { echo "::error::tool-bin: the asset has no .sha256 file"; exit 1; }
(cd "$tmp" && sha256sum --check --strict "$name.sha256") || { echo "::error::tool-bin: the sha256 of the asset does not match"; exit 1; }
gh attestation verify "$tmp/$name" --repo "$repo" --signer-workflow "$repo/.github/workflows/tool-bin.yml" --source-digest "$rev" --source-ref refs/heads/main >/dev/null \
  || { echo "::error::tool-bin: the build attestation of the asset does not verify (repo $repo, workflow tool-bin.yml, commit $rev)"; exit 1; }
mkdir -p "$ROOT"
tar -xzf "$tmp/$name" -C "$ROOT"
[ -d "$ROOT/bin" ] || { echo "::error::tool-bin: the asset holds no bin folder"; exit 1; }
echo "tool-bin: $rev ($os) from the attested asset: $(cd "$ROOT/bin" && echo *)"
