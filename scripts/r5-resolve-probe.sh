#!/usr/bin/env bash
# R5 resolve probe: for each repo name given, clone it shallow, point its `.cargo/config.toml` at the sparse Repository index, drop Cargo.lock,
# run `cargo generate-lockfile`, and print one line `r5-resolve: <repo> RESOLVES` or `r5-resolve: <repo> FAIL <first error line>`.
# A repo is a failure also when the new lock still names the old index fs-crates. Writes nothing to any repo; works in a scratch directory.
# Usage: r5-resolve-probe.sh <workdir> <FreeSynergy-Net/fs-name>...    Exit code: 0 always when the probe itself ran (the lines are the result).
set -uo pipefail
work="$1"; shift
sparse='sparse+https://raw.githubusercontent.com/FreeSynergy-Net/Repository/main/crates/'
mkdir -p "$work"
for repo in "$@"; do
  name="${repo#FreeSynergy-Net/}"
  dir="$work/$name"
  if ! GIT_TERMINAL_PROMPT=0 git clone -q --depth 1 "https://github.com/$repo.git" "$dir" 2>/dev/null; then
    echo "r5-resolve: $repo FAIL clone"; continue
  fi
  cfg="$dir/.cargo/config.toml"
  if [ -f "$cfg" ]; then
    sed -i -E "s#^(index = )\"[^\"]*fs-crates[^\"]*\"#\1\"$sparse\"#" "$cfg"
  fi
  rm -f "$dir/Cargo.lock"
  if [ ! -f "$dir/Cargo.toml" ]; then echo "r5-resolve: $repo FAIL no-Cargo.toml"; continue; fi
  if out="$(cd "$dir" && timeout 240 cargo generate-lockfile 2>&1)"; then
    if grep -q 'FreeSynergy-Net/fs-crates' "$dir/Cargo.lock" "$cfg" 2>/dev/null; then
      echo "r5-resolve: $repo FAIL old-index-still-named"
    else
      echo "r5-resolve: $repo RESOLVES"
    fi
  else
    echo "r5-resolve: $repo FAIL $(printf '%s\n' "$out" | grep -E '^(error|warning: spurious)|failed to|no matching|not found' | head -1 | cut -c1-200)"
  fi
  rm -rf "$dir"
done
