#!/usr/bin/env bash
# ONE place for the pinned cargo-semver-checks (version and sha256 of the x86_64-unknown-linux-musl release as published by the GitHub release); used by the
# actions semver-baseline and pointer-probe. Usage: install-semver-checks.sh <target dir>; prints the path of the binary.
set -euo pipefail
dir="${1:?usage: install-semver-checks.sh <target dir>}"
version="0.51.0"
sha256="396c8508d973c83de52660943a057e971b586f7511c3ba695762373452b43d5b"
f=cargo-semver-checks-x86_64-unknown-linux-musl.tar.gz
tmp="$(mktemp -d)"
curl -fsSL --retry 3 -o "$tmp/$f" "https://github.com/obi1kenobi/cargo-semver-checks/releases/download/v${version}/$f"
echo "$sha256  $tmp/$f" | sha256sum -c - >&2
mkdir -p "$dir" && tar -xzf "$tmp/$f" -C "$dir"
rm -rf "$tmp"
echo "$dir/cargo-semver-checks"
