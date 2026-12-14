#!/usr/bin/env bash
# Pattern: Strategy - the Linux packager for kind module and data: the program RPM made by `fs-blueprint package module|rpm` (INST-4b) plus, when scaffold.toml has `[[frontend]]`, one RPM per frontend (`package frontend`, N1b); no tar.gz/deb/AppImage.
# Sourced by package.sh after lib.sh, with $PLAN, $ARCH, $TRIPLE and `fs-blueprint` on PATH (the workflow installs it from its own commit).
set -euo pipefail

# plain_file FILE -> success only for a regular file that is no link (K7/K8 of the review of INST-4a r2: the path comes from OUR build output, never from the module repo).
plain_file() { [[ -f "$1" && ! -L "$1" ]]; }

# elf_machine_ok FILE ARCH -> the built service is an ELF of the CPU it is packaged for (e_machine 0x3e x86_64, 0xb7 aarch64; little endian).
elf_machine_ok() {
  local want m
  case "$2" in x86_64) want="3e00" ;; aarch64) want="b700" ;; *) return 1 ;; esac
  [[ "$(head -c 4 "$1" | od -An -tx1 | tr -d ' \n')" == "7f454c46" ]] || return 1
  m=$(dd if="$1" bs=1 skip=18 count=2 2>/dev/null | od -An -tx1 | tr -d ' \n')
  [[ "$m" == "$want" ]]
}

# set_packages DIST VERSION -> one noarch RPM per line `KIND|FOLDER|SPDX|LICENCE-FILE[,...]|REQUIRES[,...]` of packaging/sets.list (`fs-blueprint package set`); `#` lines and empty lines are skipped. The list is data of the set repo, nothing about a set is written here.
set_packages() {
  local kind folder license files requires x; local -a args list
  while IFS='|' read -r kind folder license files requires || [[ -n "$kind" ]]; do
    [[ -z "$kind" || "$kind" == \#* ]] && continue
    args=(--pkg-version "$2" --license "$license" --out "$1")
    IFS=, read -ra list <<<"$files"; for x in "${list[@]}"; do args+=(--license-file "$x"); done
    IFS=, read -ra list <<<"$requires"; for x in "${list[@]}"; do args+=(--requires "$x"); done
    fs-blueprint package set "$kind" "$folder" "${args[@]}" </dev/null
  done < packaging/sets.list
}

# stage_set VERSION -> runs the optional packaging/stage.sh of a set repo (it fetches or copies files the repo cannot commit, e.g. flows pinned from another repo) from the checkout root, BEFORE set_packages. The script is data of the set repo; it runs with an empty environment: no secret, only PATH, HOME, RUNNER_TEMP and the tag version (FS_STAGE_VERSION).
stage_set() {
  [[ -e packaging/stage.sh || -L packaging/stage.sh ]] || return 0
  { [[ ! -L packaging ]] && plain_file packaging/stage.sh; } || die "packaging/stage.sh is reached through a link: refused (it must stay inside the checkout)"
  env -i PATH="$PATH" HOME="${HOME:-/tmp}" RUNNER_TEMP="${RUNNER_TEMP:-/tmp}" FS_STAGE_VERSION="$1" bash packaging/stage.sh </dev/null || die "packaging/stage.sh failed: no package is made"
}

# frontend_packages DIST -> one RPM fs-frontend-<program>-<id> per [[frontend]] of the blueprint: `fs-blueprint package frontend` reads the blueprint itself (no TOML parsed here; no frontend = 0 packages). kind data names the blueprint in the plan; kind module has one only when the repo carries a scaffold.toml.
frontend_packages() {
  local bp; bp=$(plan_get blueprint)
  [[ -n "$bp" ]] || bp=scaffold.toml
  [[ -f "$bp" ]] || return 0
  group "package frontend"
  fs-blueprint package frontend "$bp" --out "$1"
  endgroup
}

blueprint_package() {
  local kind name version v bin dist out
  kind=$(plan_get kind); name=$(plan_get name); version=$(plan_get version)
  v=${version/-/\~}   # RPM forbids '-' in versions (same rule as rpm_package)
  dist=$(dist_dir)
  command -v fs-blueprint >/dev/null || die "fs-blueprint is not installed (the workflow builds it from its own commit)"
  case "$kind" in
    data)
      if [[ -f packaging/sets.list ]]; then   # a set repository (themes, icons, sounds): no blueprint, one RPM per listed set
        { [[ ! -L packaging ]] && plain_file packaging/sets.list; } || die "packaging/sets.list is reached through a link: refused (it must stay inside the checkout)"
        [[ ! -f "$(plan_get blueprint)" ]] || die "packaging/sets.list and $(plan_get blueprint): a repo is a set repository or a program, not both"
        group "package set (data, noarch)"
        stage_set "$v"
        set_packages "$dist" "$v"
      else
        group "package rpm (data, noarch)"
        fs-blueprint package rpm "$(plan_get blueprint)" --out "$dist"
      fi
      endgroup ;;
    module)
      local b; b=$(plan_get binaries)
      group "build $TRIPLE"
      group_list; cargo_build "$TRIPLE"; strip "$(bin_path "$TRIPLE" "$b")"
      endgroup
      bin=$(bin_path "$TRIPLE" "$b")
      plain_file "$bin" || die "the built service $bin is not a plain file (link or missing)"
      elf_machine_ok "$bin" "$ARCH" || die "the built service $bin is no ELF for $ARCH"
      group "package module"
      fs-blueprint package module . --name "$name" --pkg-version "$v" --binary "$bin" --arch "$ARCH" --out "$dist"
      endgroup ;;
    *) die "package_blueprint: kind $kind" ;;
  esac
  # the program RPM is made FIRST (a frontend RPM requires `fs-<program> >= version`); then one RPM per [[frontend]] of the blueprint
  frontend_packages "$dist"
  out=$(find "$dist" -maxdepth 1 -name '*.rpm' | wc -l)
  [[ "$out" -ge 1 ]] || die "no RPM in $dist after fs-blueprint"
  # the version of a data RPM is the blueprint's: the tag must name the same one, else a wrong tag would publish an RPM of another version.
  # ALL packages of the repo carry the one tag version: every RPM is checked, not one of them.
  local r
  while IFS= read -r r; do
    [[ "${r##*/}" == *-$v-*.rpm ]] || die "the RPM ${r##*/} is not of version $v (the tag and the version of the blueprint differ)"
  done < <(find "$dist" -maxdepth 1 -name '*.rpm' | sort)
  dist_normalise "$dist"
  ls -l "$dist"
}
