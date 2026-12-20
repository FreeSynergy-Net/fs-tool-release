#!/usr/bin/env bash
# Pattern: Strategy - the Linux packager for kind module and data: the program package made by `fs-blueprint package module|rpm|set` (INST-4b) plus, when scaffold.toml has `[[frontend]]`, one package per frontend (`package frontend`, N1b), once per container the plan names (`rpm`; `deb` = the same command with `--deb`, cut CUT-deb-and-apt-channel D-2); no tar.gz/AppImage.
# Sourced by package.sh after lib.sh, with $PLAN, $ARCH, $TRIPLE and `fs-blueprint` on PATH (the workflow installs it from its own commit).
set -euo pipefail

# elf_machine_ok FILE ARCH -> the built service is an ELF of the CPU it is packaged for (e_machine 0x3e x86_64, 0xb7 aarch64; little endian).
elf_machine_ok() {
  local want m
  case "$2" in x86_64) want="3e00" ;; aarch64) want="b700" ;; *) return 1 ;; esac
  [[ "$(head -c 4 "$1" | od -An -tx1 | tr -d ' \n')" == "7f454c46" ]] || return 1
  m=$(dd if="$1" bs=1 skip=18 count=2 2>/dev/null | od -An -tx1 | tr -d ' \n')
  [[ "$m" == "$want" ]]
}

# frontend_packages DIST [FORMAT-FLAG...] -> one RPM fs-frontend-<program>-<id> per [[frontend]] of the blueprint: `fs-blueprint package frontend` reads the blueprint itself (no TOML parsed here; no frontend = 0 packages). kind data names the blueprint in the plan; kind module has one only when the repo carries a scaffold.toml.
frontend_packages() {
  local bp; bp=$(plan_get blueprint)
  [[ -n "$bp" ]] || bp=scaffold.toml
  [[ -f "$bp" ]] || return 0
  group "package frontend"
  fs-blueprint package frontend "$bp" --out "$1" "${@:2}"
  endgroup
}

# blueprint_format FLAG... -> the packages of ONE container: no flag = RPM, `--deb` = deb (the PackageFormat of fs-blueprint; one description, the container is the only difference). The program package is made FIRST (a frontend package requires `fs-<program> >= version`), then one per [[frontend]].
blueprint_format() {
  local kind name version v bin dist
  kind=$(plan_get kind); name=$(plan_get name); version=$(plan_get version)
  v=${version/-/\~}   # RPM forbids '-' in versions (same rule as rpm_package); a deb writes the tilde the same way (pre-release sorts before the release)
  dist=$(dist_dir)
  case "$kind" in
    data)
      if [[ -f packaging/sets.list ]]; then   # a set repository (themes, icons, sounds): no blueprint, one package per listed set
        group "package set (data, noarch) $*"
        set_each "$v" "$dist" set -- "$@"
      else
        group "package rpm (data, noarch) $*"
        fs-blueprint package rpm "$(plan_get blueprint)" --out "$dist" "$@"
      fi
      endgroup ;;
    module)
      bin=$(bin_path "$TRIPLE" "$(plan_get binaries)")
      group "package module $*"
      fs-blueprint package module . --name "$name" --pkg-version "$v" --binary "$bin" --arch "$ARCH" --out "$dist" "$@"
      endgroup ;;
  esac
  frontend_packages "$dist" "$@"
}

blueprint_package() {
  local kind v b bin dist out r fmt
  kind=$(plan_get kind); v=$(plan_get version); v=${v/-/\~}
  dist=$(dist_dir)
  command -v fs-blueprint >/dev/null || die "fs-blueprint is not installed (the workflow builds it from its own commit)"
  case "$kind" in
    data) ;;
    module)
      b=$(plan_get binaries)
      group "build $TRIPLE"
      group_list; cargo_build "$TRIPLE"; strip "$(bin_path "$TRIPLE" "$b")"
      endgroup
      bin=$(bin_path "$TRIPLE" "$b")
      plain_file "$bin" || die "the built service $bin is not a plain file (link or missing)"
      elf_machine_ok "$bin" "$ARCH" || die "the built service $bin is no ELF for $ARCH" ;;
    *) die "package_blueprint: kind $kind" ;;
  esac
  # one pass per container the plan names: rpm (no flag) and deb (`--deb`); the sets list, the staging and the frontends are the same for both
  if [[ "$kind" == data && -f packaging/sets.list ]]; then   # the checks and the staging of a set repository run ONCE, before the first container
    { [[ ! -L packaging ]] && plain_file packaging/sets.list; } || die "packaging/sets.list is reached through a link: refused (it must stay inside the checkout)"
    [[ ! -f "$(plan_get blueprint)" ]] || die "packaging/sets.list and $(plan_get blueprint): a repo is a set repository or a program, not both"
    stage_set "$v"
  fi
  if has_format "$(plan_get linux_formats)" rpm; then blueprint_format; fi
  if has_format "$(plan_get linux_formats)" deb; then blueprint_format --deb; fi
  # every package of the repo carries the one tag version: every file is checked, not one of them (the RPM name has -<version>-<release>, the deb name _<version>-<release>_; before dist_normalise the tilde is still there)
  out=0
  while IFS= read -r r; do
    out=$((out + 1))
    case "${r##*/}" in
      *.rpm) [[ "${r##*/}" == *-$v-*.rpm ]] || die "the RPM ${r##*/} is not of version $v (the tag and the version of the blueprint differ)" ;;
      *.deb) [[ "${r##*/}" == *_$v-*_*.deb ]] || die "the deb ${r##*/} is not of version $v (the tag and the version of the blueprint differ)" ;;
    esac
  done < <(find "$dist" -maxdepth 1 \( -name '*.rpm' -o -name '*.deb' \) | sort)
  [[ "$out" -ge 1 ]] || die "no package in $dist after fs-blueprint"
  for fmt in rpm deb; do   # a container the plan names must have made at least one package
    ! has_format "$(plan_get linux_formats)" "$fmt" || [[ -n "$(find "$dist" -maxdepth 1 -name "*.$fmt" -print -quit)" ]] || die "no $fmt in $dist after fs-blueprint"
  done
  dist_normalise "$dist"
  ls -l "$dist"
}
