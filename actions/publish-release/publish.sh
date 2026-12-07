#!/usr/bin/env bash
# Publish the draft release TAG of REPO as a Pre-release (0.0.N is always a pre-release, ADR 0064).
# Guard: SHA256SUMS.txt exists, every file in it is a release asset, every asset has its detached .asc.
# Idempotent: an already published release is left alone. DRY_RUN=true checks and reports, changes nothing.
set -euo pipefail
: "${TAG:?}" "${REPO:?}" "${GH_TOKEN:?}"
export GH_REPO=$REPO
dry=${DRY_RUN:-false}

die() { printf '::error::%s\n' "$*"; exit 1; }

meta=$(gh release view "$TAG" --json isDraft,isPrerelease,assets) || die "$REPO $TAG: no release found (did the draft step run?)"
if [[ "$(jq -r .isDraft <<<"$meta")" != "true" ]]; then
  echo "$REPO $TAG is already published - nothing to do"
  exit 0
fi

names=$(jq -r '.assets[].name' <<<"$meta")
grep -qxF SHA256SUMS.txt <<<"$names" || die "$REPO $TAG: SHA256SUMS.txt is missing - not publishing"

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
gh release download "$TAG" --pattern SHA256SUMS.txt --dir "$tmp"

problems=0
fail() { printf '::error::%s\n' "$*"; problems=$((problems + 1)); }

# every file of the list is an asset, with a signature
listed=0
while read -r _ file; do
  [[ -n "${file:-}" ]] || continue
  file=${file#\*}
  listed=$((listed + 1))
  grep -qxF -- "$file" <<<"$names" || fail "$file is in SHA256SUMS.txt but not attached to the release"
  grep -qxF -- "$file.asc" <<<"$names" || fail "$file has no detached signature $file.asc"
done <"$tmp/SHA256SUMS.txt"
[[ $listed -gt 0 ]] || fail "SHA256SUMS.txt is empty"

# every other asset is in the list
while IFS= read -r a; do
  [[ "$a" == *.asc || "$a" == SHA256SUMS.txt ]] && continue
  awk -v n="$a" '{ f = $2; sub(/^\*/, "", f); if (f == n) hit = 1 } END { exit !hit }' "$tmp/SHA256SUMS.txt" || fail "$a is attached but missing from SHA256SUMS.txt"
done <<<"$names"
grep -qxF SHA256SUMS.txt.asc <<<"$names" || fail "SHA256SUMS.txt has no detached signature"

[[ $problems -eq 0 ]] || die "$REPO $TAG stays a draft: $problems problem(s) above"

# Verify the content before anything is published: hashes, signatures against the FIXED release fingerprint, build attestations.
# Any failure leaves the release a draft (the job is red). The attestation check names the signing workflow: without --signer-workflow
# the reusable-workflow identity does not match (fs-packages v0.0.18).
here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
FPR="16A4A3EE563AEF51FCF0C55DED7B57C4A1904342"   # 16A4 A3EE 563A EF51 FCF0 C55D ED7B 57C4 A190 4342
assets="$tmp/assets"; mkdir -p "$assets"
gh release download "$TAG" --dir "$assets" || die "$REPO $TAG stays a draft: the download of the assets failed"
# the folder holds exactly the files `gh release view` named (a file attached later, or one that did not download, is a problem)
have=$(cd "$assets" && printf '%s\n' * | sort)
[[ "$have" == "$(sort <<<"$names")" ]] || die "$REPO $TAG stays a draft: the downloaded files differ from the release assets"
"$here/../../scripts/verify_release_assets.sh" "$assets" "$here/../../release-signing-key.asc" "$FPR" || die "$REPO $TAG stays a draft: hash or signature check failed"
if [[ "${ATTEST:-true}" == "true" ]]; then
  # Security boundary: exactly ONE signer identity, the owner of the calling repo (owner of $REPO) with its fs-release, and exactly the tag
  # of this run (never "any owner", never a second name, never a fixed name). Protects against MISTAKES, not against someone who can change
  # the workflow, the toolchain or the scripts.
  signer="${REPO%%/*}/fs-tool-release/.github/workflows/_release-finalize.yml"
  for f in "$assets"/*; do
    gh attestation verify "$f" --repo "$REPO" --signer-workflow "$signer" --source-ref "refs/tags/$TAG" >/dev/null \
      || fail "$(basename "$f"): no valid build attestation of $REPO from $signer at refs/tags/$TAG"
  done
  [[ $problems -eq 0 ]] || die "$REPO $TAG stays a draft: attestation check failed"
fi

if [[ "$dry" == "true" ]]; then
  echo "dry-run: $REPO $TAG passes all checks ($listed files) - would run: gh release edit $TAG --draft=false --prerelease"
  exit 0
fi
gh release edit "$TAG" --draft=false --prerelease --latest=false || die "$REPO $TAG: gh release edit failed, the release stays a draft"
echo "$REPO $TAG published as Pre-release"
