#!/usr/bin/env bash
# Pattern: none. Gate `licence` of scripts/gates.sh: `cargo-deny check licenses bans sources` with the ONE policy configs/deny.toml (no deny.toml per repo is read) and the cargo-deny
# pinned in scripts/cargo-deny.pin (version + sha256 of the release asset). "Not run is never green": no binary / wrong version / no config / no manifest = exit 64 with its own line
# `licence gate NOT RUN: ...`; a finding of cargo-deny keeps its exit code (a bitmask: licenses 4, bans 2, sources 8). Advisories are not part of the gate (moving database; see actions/licence-check).
#   bash scripts/licence-gate.sh <repo root>
# FS_CARGO_DENY=<path>: use that binary (still must report the pinned version). Otherwise the pinned asset is downloaded (linux x86_64, windows x86_64), its sha256 is checked EVERY run and it is unpacked fresh.
set -uo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
notrun() { echo "licence gate NOT RUN: $*" >&2; exit 64; }
[ $# -eq 1 ] && [ -d "$1" ] || notrun "usage: licence-gate.sh <repo root>"
root="$(cd "$1" && pwd)"
config="$here/../configs/deny.toml"
[ -f "$config" ] || notrun "policy $config is missing"
[ -f "$root/Cargo.toml" ] || notrun "no $root/Cargo.toml"
pin() { sed -n "s/^$1=//p" "$here/cargo-deny.pin" 2>/dev/null | head -n 1; }
version="$(pin CARGO_DENY_VERSION)"; sha="$(pin CARGO_DENY_SHA256)"
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ && "$sha" =~ ^[0-9a-f]{64}$ ]] || notrun "scripts/cargo-deny.pin has no exact version and sha256"
bin="${FS_CARGO_DENY:-}"
if [ -z "$bin" ]; then
  # the pinned asset of this platform: Linux x86_64 (musl) and Windows x86_64 (msvc, from Git Bash: MINGW64_NT-*/MSYS_NT-*); any other platform needs FS_CARGO_DENY
  case "$(uname -s)-$(uname -m)" in
    Linux-x86_64) target=x86_64-unknown-linux-musl; want="$sha"; exe=cargo-deny ;;
    MINGW64_NT-*-x86_64|MSYS_NT-*-x86_64) target=x86_64-pc-windows-msvc; want="$(pin CARGO_DENY_WINDOWS_SHA256)"; exe=cargo-deny.exe ;;
    *) notrun "no pinned binary for $(uname -s)-$(uname -m): set FS_CARGO_DENY to a cargo-deny $version" ;;
  esac
  [[ "$want" =~ ^[0-9a-f]{64}$ ]] || notrun "scripts/cargo-deny.pin has no sha256 for $target"
  asset="cargo-deny-$version-$target"
  cache="${FS_TOOLS_DIR:-${RUNNER_TEMP:-${XDG_CACHE_HOME:-$HOME/.cache}}/fs-release-tools}"
  mkdir -p "$cache" || notrun "cannot create $cache"
  if ! echo "$want  $cache/$asset.tar.gz" | sha256sum -c --status - 2>/dev/null; then
    rm -f "$cache/$asset.tar.gz"
    timeout 120 curl -fsSL --retry 3 -o "$cache/$asset.tar.gz" "https://github.com/EmbarkStudios/cargo-deny/releases/download/$version/$asset.tar.gz" || notrun "download of cargo-deny $version failed"
    echo "$want  $cache/$asset.tar.gz" | sha256sum -c --status - || { rm -f "$cache/$asset.tar.gz"; notrun "sha256 of the cargo-deny download differs from scripts/cargo-deny.pin"; }
  fi
  rm -rf "${cache:?}/${asset:?}"; tar -xzf "$cache/$asset.tar.gz" -C "$cache" || notrun "cannot unpack cargo-deny"
  bin="$cache/$asset/$exe"
fi
[ -x "$bin" ] || notrun "$bin is not an executable file"
got="$("$bin" --version 2>&1)" || notrun "$bin --version failed"
[ "$got" = "cargo-deny $version" ] || notrun "found '$got', the pin is cargo-deny $version"
echo "licence gate: $got, policy $config, workspace $root"
# patch mode (FS_CI_PATCH_MODE=1, scripts/ci-patch.sh): nothing to change here, configs/deny.toml already allows git sources of github.com/FreeSynergy-Net (allow-org); a second allow-org key made cargo-deny refuse the config
[ "${FS_CI_PATCH_MODE:-}" = 1 ] && echo "licence gate: PATCH MODE (git sources of github.com/FreeSynergy-Net are allowed by the policy as it is)"
lockflag=(--locked); [ "${FS_GATES_LOCK_MODE:-}" = library ] && lockflag=() # library mode (set by gates.sh only: no committed lock): cargo-deny reads the lock cargo makes
"$bin" --manifest-path "$root/Cargo.toml" --workspace ${lockflag[@]+"${lockflag[@]}"} --config "$config" check licenses bans sources
