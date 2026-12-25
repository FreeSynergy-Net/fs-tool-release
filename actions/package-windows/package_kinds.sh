#!/usr/bin/env bash
# Pattern: Template method - the Windows packager for kind module and data (data = a program's scaffold.toml or a set repository's packaging/sets.list, a set being a kind of data package): ONE MSI per machine below C:\Program Files\FreeSynergy\ (modules\<name>\service.exe, programs\<name>\).
# The file list is the one of the RPM (`fs-blueprint package msi`); here only the build, the check of the binary and candle + light. Sourced by package.sh after lib.sh.
# shellcheck disable=SC2154  # name, version, core, dist, bins, ARCH and TRIPLE are set by package.sh, which sources this file
set -euo pipefail

# pe_ok FILE -> a plain file that starts with the PE magic "MZ" (never a link: the path is OUR build output).
pe_ok() { [[ -f "$1" && ! -L "$1" && "$(head -c 2 "$1")" == MZ ]]; }

# wix_tool NAME -> path of candle.exe / light.exe (WiX 3 is on the runner images; $WIX points at it).
wix_tool() { if command -v "$1.exe" >/dev/null; then command -v "$1.exe"; else printf '%s/bin/%s.exe\n' "$(cygpath -u "${WIX:?WiX Toolset 3 is not installed}")" "$1"; fi; }

# wix_build SRCDIR OUT.msi -> SRCDIR/main.wxs (+ SRCDIR/stage) becomes the MSI; the version is the tag's core.
wix_build() {
  export MSYS2_ARG_CONV_EXCL="*"  # keep -dName=C:\... literal in git-bash
  local o; o="$(cygpath -w "$1/obj")\\"   # candle wants a folder name that ends with a backslash
  "$(wix_tool candle)" -nologo -arch x64 "-dVersion=$core" "-dStage=$(cygpath -w "$1/stage")" -out "$o" "$(cygpath -w "$1/main.wxs")"
  "$(wix_tool light)" -nologo -out "$(cygpath -w "$2")" "${o}main.wixobj"
}

# set_msis OUT DIST -> a set repository (packaging/sets.list, no blueprint): the optional stage.sh runs first, then ONE MSI per listed set (`fs-blueprint package msi set` writes DIR/<package>/main.wxs + stage; the package name is the folder it made).
set_msis() {
  local w=$1 d=$2 p pkg
  { [[ ! -L packaging ]] && plain_file packaging/sets.list; } || die "packaging/sets.list is reached through a link: refused (it must stay inside the checkout)"
  [[ ! -f "$(plan_get blueprint)" ]] || die "packaging/sets.list and $(plan_get blueprint): a repo is a set repository or a program, not both"
  stage_set "$core"
  set_each "$core" "$w" msi set
  for p in "$w"/*/main.wxs; do
    [[ -f "$p" ]] || die "package msi set made no main.wxs in $w"
    pkg=$(basename "$(dirname "$p")")
    group "package msi ($pkg)"; wix_build "$(dirname "$p")" "$d/$pkg-$version-windows-$ARCH.msi"; endgroup
    [[ -s "$d/$pkg-$version-windows-$ARCH.msi" ]] || die "no MSI for $pkg"
  done
}

msi_kind_package() {
  local kind w out bin e; kind=$(plan_get kind); w="$RUNNER_TEMP/wix-$kind"; rm -rf "$w"; mkdir -p "$w"
  command -v fs-blueprint >/dev/null || die "fs-blueprint is not installed (the workflow builds it from its own commit)"
  case "$kind" in
    module)
      out="$dist/fs-module-$name-$version-windows-$ARCH.msi"
      if [[ "$(plan_get sheet)" == true ]]; then   # module data mode: no binary to build
        fs-blueprint package msi module . --name "$name" --pkg-version "$core" --out "$w"
        group "package msi (module sheet)"; wix_build "$w" "$out"; endgroup
        [[ -s "$out" ]] || die "no MSI at $out"; return 0
      fi
      group "build $TRIPLE"; cargo_build "$TRIPLE"; endgroup
      bin=$(bin_path "$TRIPLE" "${bins[0]}" .exe); pe_ok "$bin" || die "the built service $bin is not a Windows program (link, missing or no PE)"
      for e in $(extra_binaries_csv | tr ',' ' '); do   # extra binaries of module.toml, each built in its OWN cargo call above
        pe_ok "$(bin_path "$TRIPLE" "$e" .exe)" || die "the built extra binary $e is not a Windows program (link, missing or no PE)"
        echo "extra binary $e sha256 $(sha256sum "$(bin_path "$TRIPLE" "$e" .exe)" | cut -d' ' -f1)"
      done
      fs-blueprint package msi module . --name "$name" --pkg-version "$core" --binary "$bin" --arch "$ARCH" --out "$w" ;;
    data)
      if [[ -f packaging/sets.list ]]; then set_msis "$w" "$dist"; return 0; fi   # a set repository: one MSI per set, named by its package
      out="$dist/$name-$version-windows-$ARCH.msi"
      fs-blueprint package msi data "$(plan_get blueprint)" --out "$w" ;;
    *) die "package_kinds: kind $kind" ;;
  esac
  group "package msi ($kind)"; wix_build "$w" "$out"; endgroup
  [[ -s "$out" ]] || die "no MSI at $out"
}
