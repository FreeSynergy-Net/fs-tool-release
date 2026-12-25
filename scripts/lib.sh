#!/usr/bin/env bash
# Shared helpers for the fs-release packaging scripts. Source it; do not execute it.
# Expects $PLAN (the JSON produced by actions/plan) in the environment.
set -euo pipefail

warn() { printf '::warning::%s\n' "$*"; }
die() { printf '::error::%s\n' "$*"; exit 1; }
group() { printf '::group::%s\n' "$*"; }
endgroup() { printf '::endgroup::\n'; }

# plan_get KEY -> value of a top-level plan field ("" when null/absent).
plan_get() { jq -r --arg k "$1" '.[$k] // "" | if type == "array" then join(",") else tostring end' <<<"$PLAN"; }

# has_format "a,b,c" b -> success when b is in the comma separated list.
has_format() {
  local list f
  IFS=, read -ra list <<<"$1"
  for f in "${list[@]}"; do [[ "$f" == "$2" ]] && return 0; done
  return 1
}

# cargo_args -> the package / feature selection shared by build and packaging tools.
cargo_pkg_args() { local p; p=$(plan_get cargo_package); [[ -n "$p" ]] && printf -- '-p\n%s\n' "$p"; return 0; }

# extra_binaries_csv -> the names of the plan's `extra_binaries` (module.toml, checked by the plan: each has its OWN cargo package), comma joined, "" when none.
# package_groups adds them behind the service, so each lands in its own group = its own cargo call (the features of one package never reach the other).
extra_binaries_csv() { jq -r '[.extra_binaries[]?.name] | join(",")' <<<"$PLAN"; }

# --- Package planning (pattern: Value object - a "group" is one cargo package plus the binaries it provides) ---
# One group = one cargo package = one deb and one rpm. Contract:
#   package_groups        stdout: one line per cargo package that provides requested binaries,
#                         "<package>TAB<bin,bin,...>", in order of first appearance in the `binaries` plan field.
#                         A binary is owned by the plan's cargo_package when that package provides it, otherwise by the
#                         first workspace package that does. Needs $PLAN and the workspace as cwd.
#                         Fails (non-zero, ::error::) when a requested binary has no owning package.
#   pkg_select PKG        stdout: "-p" and PKG on two lines when the package must be named (cargo_package is set or the plan
#                         has more than one group); nothing for a single-package repo without cargo_package (as before).
package_groups() {
  local out
  out=$(cargo metadata --format-version 1 --no-deps | jq -r --arg bins "$(plan_get binaries)$(extra_binaries_csv | sed 's/^./,&/')" --arg want "$(plan_get cargo_package)" '
    .packages as $p
    | reduce ($bins | split(",") | map(select(length > 0)))[] as $b ([];
        ([$p[] | select(any(.targets[]; .name == $b and (.kind | index("bin"))))] | map(.name)) as $o
        | (if ($o | index($want)) != null then $want else $o[0] end) as $owner
        | if $owner == null then error("no cargo package provides binary " + $b)
          elif any(.[]; .pkg == $owner) then map(if .pkg == $owner then .bins += [$b] else . end)
          else . + [{pkg: $owner, bins: [$b]}] end)
    | .[] | "\(.pkg)\t\(.bins | join(","))"') || die "cannot plan packages for binaries: $(plan_get binaries)"
  printf '%s\n' "$out"
}

pkg_select() {
  if [[ -n "$(plan_get cargo_package)" || $(package_groups | wc -l) -gt 1 ]]; then printf -- '-p\n%s\n' "$1"; fi
  return 0
}

# wix_select PKG -> like pkg_select, and ALSO "-p PKG" when the cargo workspace has more than one member: cargo-wix refuses
# a workspace without a package name ("Workspace detected. Please pass a package name."), even when the plan has one group
# and no cargo_package (fs-capnpc: root package + crates/cligen-fixtures; the msi step of v0.2.1 and v0.2.2 failed on it).
wix_select() {
  local sel; sel=$(pkg_select "$1")
  if [[ -z "$sel" && $(cargo metadata --format-version 1 --no-deps | jq '.workspace_members | length') -gt 1 ]]; then sel=$(printf -- '-p\n%s' "$1"); fi
  [[ -z "$sel" ]] || printf '%s\n' "$sel"
  return 0
}

# group_list -> fills the global array `groups` with the lines of package_groups (bash 3.2 safe, no mapfile).
group_list() { groups=(); while IFS= read -r _l; do groups+=("$_l"); done < <(package_groups); }

# pkg_features PKG -> the plan's `features` (comma/space separated) that PKG declares, comma joined ("" when none).
# Entries containing '/' (cargo's "dep/feature" syntax) are passed through. cargo rejects `-p PKG --features X` when PKG
# lacks X, so every package of a multi-package build gets only its own features; a feature no package declares fails
# in cargo_features_check.
pkg_features() {
  cargo metadata --format-version 1 --no-deps | jq -r --arg p "$1" --arg f "$(plan_get features)" '
    ([.packages[] | select(.name == $p) | .features | keys[]]) as $k
    | [$f | split(",") | map(split(" ")) | add // [] | .[] | select(length > 0) | select(contains("/") or IN($k[]))] | join(",")'
}

# cargo_features_check -> fails early when a requested feature is declared by none of the packages in the plan's groups.
cargo_features_check() {
  local f g p all=""
  local -a groups
  [[ -n "$(plan_get features)" ]] || return 0
  group_list
  for g in "${groups[@]}"; do all+=",$(pkg_features "${g%%$'\t'*}")"; done
  for f in $(plan_get features | tr ',' ' '); do
    [[ "$f" == */* || ",$all," == *",$f,"* ]] || die "feature '$f' is declared by none of the packages being built"
  done
}

# cargo_build TRIPLE -> release build, one cargo invocation per package group (a workspace may keep binaries in several packages).
# Every invocation gets the plan's features that its package declares.
cargo_build() {
  local triple=$1 g p bl b f sel
  local -a args groups
  group_list
  cargo_features_check
  for g in "${groups[@]}"; do
    p=${g%%$'\t'*} bl=${g#*$'\t'}
    args=(build --release --locked --target "$triple")
    sel=(); while IFS= read -r _l; do sel+=("$_l"); done < <(pkg_select "$p")
    args+=(${sel[@]+"${sel[@]}"})
    for b in ${bl//,/ }; do args+=(--bin "$b"); done
    f=$(pkg_features "$p")
    [[ -n "$f" ]] && args+=(--features "$f")
    cargo "${args[@]}"
  done
}

# target_dir -> cargo's target directory (workspace aware).
target_dir() { cargo metadata --format-version 1 --no-deps | jq -r .target_directory; }

# bin_path TRIPLE BIN [EXT] -> built binary path.
bin_path() { printf '%s/%s/release/%s%s\n' "$(target_dir)" "$1" "$2" "${3:-}"; }

# copy_docs DIR -> licences and README next to the binaries.
copy_docs() {
  local f
  for f in LICENSE* COPYING* README*; do [[ -f "$f" ]] && cp "$f" "$1/"; done
  return 0
}

# in_workdir -> cd into the caller-selected working directory.
# plain_file FILE -> success only for a regular file that is no link (K7/K8 of the review of INST-4a r2: the path comes from OUR build output, never from the module repo).
plain_file() { [[ -f "$1" && ! -L "$1" ]]; }

# stage_set VERSION -> runs the optional packaging/stage.sh of a set repo (it fetches or copies files the repo cannot commit, e.g. flows pinned from another repo) from the checkout root, BEFORE the packages are made (Linux and Windows alike). The script is data of the set repo; it runs with an empty environment: no secret, only PATH, HOME, RUNNER_TEMP and the tag version (FS_STAGE_VERSION).
stage_set() {
  [[ -e packaging/stage.sh || -L packaging/stage.sh ]] || return 0
  { [[ ! -L packaging ]] && plain_file packaging/stage.sh; } || die "packaging/stage.sh is reached through a link: refused (it must stay inside the checkout)"
  env -i PATH="$PATH" HOME="${HOME:-/tmp}" RUNNER_TEMP="${RUNNER_TEMP:-/tmp}" FS_STAGE_VERSION="$1" bash packaging/stage.sh </dev/null || die "packaging/stage.sh failed: no package is made"
}

# set_each VERSION OUT WORD... -> `fs-blueprint package WORD... KIND FOLDER ...` for every line `KIND|FOLDER|SPDX|LICENCE-FILE[,...]|REQUIRES[,...]` of packaging/sets.list (`#` lines and empty lines are skipped). The list is data of the set repo, nothing about a set is written here; one place for the Linux RPMs (`set`) and the Windows MSIs (`msi set`).
set_each() {
  local v=$1 out=$2 kind folder license files requires x; local -a args list; shift 2
  while IFS='|' read -r kind folder license files requires || [[ -n "$kind" ]]; do
    [[ -z "$kind" || "$kind" == \#* ]] && continue
    args=(--pkg-version "$v" --license "$license" --out "$out")
    IFS=, read -ra list <<<"$files"; for x in "${list[@]}"; do args+=(--license-file "$x"); done
    IFS=, read -ra list <<<"$requires"; for x in "${list[@]}"; do args+=(--requires "$x"); done
    fs-blueprint package "$@" "$kind" "$folder" "${args[@]}" </dev/null
  done < packaging/sets.list
}

in_workdir() { cd "${GITHUB_WORKSPACE:-.}/$(plan_get workdir)"; }

dist_dir() { mkdir -p "${GITHUB_WORKSPACE:-$PWD}/dist"; printf '%s/dist\n' "${GITHUB_WORKSPACE:-$PWD}"; }

# pkg_dir PKG -> absolute directory of the cargo package PKG (both separators: cargo metadata gives D:\a\x\Cargo.toml on Windows).
pkg_dir() {
  cargo metadata --format-version 1 --no-deps | jq -r --arg p "$1" '[.packages[] | select(.name == $p) | .manifest_path | sub("[/\\\\]Cargo[.]toml$"; "")][0] // empty'
}

# --- Artefact file names (rule: see DESIGN.md "File names") ---
# Every released file name uses only [A-Za-z0-9._-]. GitHub rewrites other characters on upload (rpm '~' becomes '.'), so
# SHA256SUMS.txt would name files that do not exist under that name. We rename first, then hash.
# dist_normalise DIR  renames every file in DIR whose name has a character outside the set, each such character becomes '-'
#                     (rpm "1.0~rc.1" -> "1.0-rc.1"). Fails when two files would collide. Package contents are not touched.
# dist_check DIR      fails (::error::) when a file in DIR still has such a name.
dist_normalise() {
  local f n new
  for f in "$1"/*; do
    [[ -f "$f" ]] || continue
    n=${f##*/}; new=$(printf '%s' "$n" | LC_ALL=C sed 's/[^A-Za-z0-9._-]/-/g')
    [[ "$n" == "$new" ]] && continue
    [[ ! -e "$1/$new" ]] || die "cannot rename $n to $new: target exists"
    mv "$f" "$1/$new"
  done
}
dist_check() {
  local f bad=0
  for f in "$1"/*; do
    [[ -f "$f" ]] || continue
    if printf '%s' "${f##*/}" | LC_ALL=C grep -q '[^A-Za-z0-9._-]'; then printf '::error::unsafe file name: %s\n' "${f##*/}"; bad=1; fi
  done
  return "$bad"
}
