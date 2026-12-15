#!/usr/bin/env bash
# Pattern: Strategy-by-presence - every signing step runs only when GPG_PRIVATE_KEY is set.
# 1. sign .deb (dpkg-sig) and .rpm (rpmsign), 2. export the public key,
# 3. write SHA256SUMS.txt (by the caller step), 4. detached ASCII-armoured .asc for every file.
# Key ring and passphrase live in a private temp dir/file that a trap removes at the end of THIS call (the action calls
# it once per mode, each call imports the key again). Test: tests/packaging/sign.sh.
# Usage: sign.sh packages|detached DIR PURPOSE   or   sign.sh check   (only proves that the key is set; the early job signing-check)
# PURPOSE (SK-3, domain separation) is REQUIRED for packages and detached: what the caller signs, a name listed in data/signing-purposes.toml
# (a new purpose = a new entry there, no code change). Every detached signature carries it as a HASHED, NON-critical OpenPGP notation
# (so dnf/rpm/apt still verify the same .asc); the embedded kinds (dpkg-sig, rpmsign) mean `package` implicitly, so packages accepts only `package`.
# Missing key: an ERROR in a tag run (GITHUB_REF_TYPE=tag) and in mode check, because a release without a signature must not be built or drafted
# (publish would stay red anyway); only a non-tag run (probe, branch) warns and goes on unsigned.
set -euo pipefail
mode=${1:-} dir=${2:-} purpose=${3:-}

# Notation name of the purpose. `freesynergy.net` is the project's own domain (RFC 9580 section 5.2.3.24 wants a name in a domain the
# author controls). NEVER prefix the value with `!`: that makes the notation critical and rpm/dnf/apt would start refusing the .asc.
notation_name="purpose@freesynergy.net"
purposes_file="$(dirname "${BASH_SOURCE[0]}")/../../data/signing-purposes.toml"

if [[ "$mode" == packages || "$mode" == detached ]]; then
  [[ "$purpose" =~ ^[a-z0-9]+(-[a-z0-9]+)*$ ]] || { echo "::error::sign-files: input purpose is required (a lower-case word, letters/digits/-; see data/signing-purposes.toml); got '$purpose'" >&2; exit 2; }
  [[ -f "$purposes_file" ]] && grep -qxF "[purpose.$purpose]" "$purposes_file" || { echo "::error::sign-files: purpose '$purpose' is not listed in data/signing-purposes.toml" >&2; exit 2; }
  [[ "$mode" == detached || "$purpose" == package ]] || { echo "::error::sign-files: mode packages signs embedded kinds (deb, rpm), their purpose is always 'package', not '$purpose'" >&2; exit 2; }
fi

if [[ -z "${GPG_PRIVATE_KEY:-}" ]]; then
  if [[ "$mode" == check || "${GITHUB_REF_TYPE:-}" == tag ]]; then
    echo "::error::release refused: no signing key in the environment release-signing (GPG_PRIVATE_KEY is empty; set it and GPG_PASSPHRASE there, docs/signing.md). Only kind library is released unsigned."
    exit 1
  fi
  echo "::warning::GPG_PRIVATE_KEY is not set - artefacts are NOT signed (see docs/signing.md; a tag run would fail here)"
  exit 0
fi
[[ "$mode" == check ]] && { echo "signing-check: GPG_PRIVATE_KEY is set (value not shown, not checked further)"; exit 0; }
[[ -n "$dir" ]] || { echo "usage: sign.sh packages|detached DIR PURPOSE | check" >&2; exit 2; }

# Own, private files only (0700 dir, 0600 passphrase file), removed on EVERY exit (also on error): later steps of the
# job must not find the key ring or the passphrase in RUNNER_TEMP. Only these two paths are touched, no globs.
umask 077
tmp_base="${RUNNER_TEMP:-/tmp}"
GNUPGHOME="$(mktemp -d "$tmp_base/fs-release-gnupg.XXXXXX")"
export GNUPGHOME
pass_file="$(mktemp "$tmp_base/fs-release-pass.XXXXXX")"
cleanup() {
  gpgconf --kill gpg-agent >/dev/null 2>&1 || true
  [[ -n "${pass_file:-}" && -f "$pass_file" ]] && { shred -u "$pass_file" 2>/dev/null || rm -f "$pass_file"; }
  [[ -n "${GNUPGHOME:-}" && -d "$GNUPGHOME" ]] && rm -rf "$GNUPGHOME"
  return 0
}
trap cleanup EXIT
chmod 700 "$GNUPGHOME"; chmod 600 "$pass_file"
printf '%s' "${GPG_PASSPHRASE:-}" > "$pass_file"
printf '%s' "$GPG_PRIVATE_KEY" | gpg --batch --import
fpr=$(gpg --batch --list-secret-keys --with-colons | awk -F: '/^fpr:/ {print $10; exit}')
[[ -n "$fpr" ]] || { echo "::error::no secret key found in GPG_PRIVATE_KEY"; exit 1; }
gpg_opts=(--batch --yes --pinentry-mode loopback --passphrase-file "$pass_file" --local-user "$fpr")
echo "Signing key fingerprint: $fpr"

case "$mode" in
  packages)
    shopt -s nullglob
    debs=("$dir"/*.deb) rpms=("$dir"/*.rpm)
    if ((${#debs[@]})); then
      sudo apt-get install -y --no-install-recommends dpkg-sig >/dev/null || echo "::warning::dpkg-sig unavailable - .deb stays unsigned (detached .asc still written)"
      if command -v dpkg-sig >/dev/null; then
        dpkg-sig -g "--batch --pinentry-mode loopback --passphrase-file $pass_file" -k "$fpr" --sign builder "${debs[@]}"
      fi
    fi
    if ((${#rpms[@]})); then
      sudo apt-get install -y --no-install-recommends rpm >/dev/null
      for r in "${rpms[@]}"; do
        rpmsign --define "_gpg_name $fpr" \
          --define "_gpg_sign_cmd_extra_args --pinentry-mode loopback --passphrase-file $pass_file" \
          --addsign "$r"
      done
    fi
    gpg --batch --armor --export "$fpr" > "$dir/FreeSynergy-release-key.pgp"
    ;;
  detached)
    find "$dir" -maxdepth 1 -type f ! -name '*.asc' -print0 | while IFS= read -r -d '' f; do
      gpg "${gpg_opts[@]}" --sig-notation "$notation_name=$purpose" --armor --detach-sign --output "$f.asc" "$f"
    done
    ;;
  *) echo "usage: sign.sh packages|detached DIR PURPOSE" >&2; exit 2 ;;
esac
