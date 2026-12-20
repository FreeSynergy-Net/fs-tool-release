#!/usr/bin/env bash
# Pattern: Strategy - one function per package format; each installs the package the way a person would, starts every
# binary once ($SMOKE_ARGS, default --version, must exit 0 within 30 s) and removes it again (the removal is checked too).
# Contract: env PLAN (plan JSON), FORMAT (deb|zip|msi|exe), DIST (artefact directory of one platform + arch),
# IMAGE (deb only: container image), SMOKE_ARGS. Fails with ::error:: on the first problem.
# deb runs `docker run IMAGE` with this script inside (INSIDE=1): Debian 13 and Ubuntu 24.04 are real images, no emulation of apt.
# CONTAINER_TOOL (default docker) and CONTAINER_ARGS let the same step run locally with podman.
set -euo pipefail
# shellcheck source=../../scripts/lib.sh
source "$(dirname "${BASH_SOURCE[0]}")/../../scripts/lib.sh"

smoke_args=${SMOKE_ARGS---version}
# Real start (optional, zip only): START_ARGS non-empty -> the FIRST binary of the plan is started again with these arguments, from the checkout
# (relative paths such as a description folder resolve there), must exit 0 within START_TIMEOUT seconds; `{picture}` in the arguments is replaced by
# the path of the picture file in START_DIR, which must exist and hold more than START_MIN_BYTES bytes. The data lives in the package's caller (data, not code).
start_args=${START_ARGS-}
start_timeout=${START_TIMEOUT:-120}
start_min_bytes=${START_MIN_BYTES:-1000}
start_dir=${START_DIR:-smoke-start}
start_env=${START_ENV-}   # lines KEY=VALUE for the real start only (data of the caller, e.g. a renderer setting)
start_picture_name=${START_PICTURE:-smoke-start.png}
read -ra bins <<<"$(plan_get binaries | tr ',' ' ')"
[[ ${#bins[@]} -gt 0 || "$(plan_get kind)" == data ]] || die "the plan lists no binaries - nothing to start"

# Who starts the binaries. Empty = the current user. In the container we are root, and a program may (rightly) refuse to
# run as root (fs-packages does), so deb_inside starts them as a plain user, like a person would.
runas=()

# start_one PATH -> the binary starts and exits 0 (stdin closed, so a program waiting for input ends instead of hanging).
start_one() {
  local out rc=0
  # shellcheck disable=SC2086  # the arguments are a word list on purpose; globbing is off so `*` stays a `*`
  set -f
  out=$("${runas[@]}" timeout 30 "$1" $smoke_args </dev/null 2>&1) || rc=$?
  set +f
  [[ $rc -eq 0 ]] || die "$1 $smoke_args exited with $rc: $out"
  printf 'started %s -> %s\n' "$1" "$(head -n1 <<<"$out")"
}

# start_real EXE -> the real start described above; prints the command, fails on exit != 0, a missing or too small picture.
start_real() {
  local picture="$start_dir/$start_picture_name" cmd out rc=0 size line envs=()
  while IFS= read -r line; do
    line=${line%$'\r'}; [[ -z "$line" ]] && continue
    [[ "$line" =~ ^[A-Za-z_][A-Za-z0-9_]*= ]] || die "start-env line is not KEY=VALUE: $line"
    envs+=("$line")
  done <<<"$start_env"
  mkdir -p "$start_dir"; rm -f "$picture"
  cmd=${start_args//\{picture\}/$picture}
  printf 'real start: %s %s (timeout %s s, env: %s)\n' "$1" "$cmd" "$start_timeout" "${envs[*]:-none}"
  # shellcheck disable=SC2086  # the arguments are a word list on purpose; globbing is off
  set -f
  out=$(env "${envs[@]}" timeout "$start_timeout" "$1" $cmd </dev/null 2>&1) || rc=$?
  set +f
  printf '%s\n' "$out" | tail -n 40
  [[ $rc -eq 0 ]] || die "real start of $1 exited with $rc"
  [[ -f "$picture" ]] || die "real start of $1 made no picture at $picture"
  size=$(stat -c %s "$picture"); [[ $size -gt $start_min_bytes ]] || die "picture $picture has $size bytes (need more than $start_min_bytes)"
  echo "real start ok: $picture $size bytes"
}

# --- deb: inside the container -------------------------------------------------------------------------------------
# deb_inside_package -> kind module/data (a package, not a program): the Depends (fs-starter, freesynergy-filesystem, fs-module-*) are not in the Debian or Ubuntu archives, so apt cannot resolve them (cut CUT-deb-and-apt-channel, advisors' answer (a)): look at every .deb, install with `dpkg -i --force-depends`, `dpkg --verify` (the files are as the md5sums say), start a module's service with $SMOKE_ARGS, remove, check the files are gone. The real install from our own testing suite is step D-4.
deb_inside_package() {
  local debs=("$DIST"/*.deb) pkgs=() d b p ver want files f
  [[ -e "${debs[0]}" ]] || die "no .deb in $DIST"
  want=$(plan_get version); want=${want/-/\~}   # the deb version is the tag version, '-' of a pre-release as tilde, then -<release>
  for d in "${debs[@]}"; do
    p=$(dpkg-deb -f "$d" Package); ver=$(dpkg-deb -f "$d" Version)
    [[ "$ver" == "$want"-* ]] || die "${d##*/}: the control file says version $ver, the tag is $want"   # the version comes from the control file, never from the file name
    dpkg-deb -I "$d" >/dev/null || die "dpkg-deb -I $d failed"
    dpkg-deb -c "$d" >/dev/null || die "dpkg-deb -c $d failed"
    pkgs+=("$p")
  done
  dpkg -i --force-depends "${debs[@]}" >/dev/null || die "dpkg -i failed"
  for p in "${pkgs[@]}"; do dpkg --verify "$p" || die "dpkg --verify $p: a file differs from the md5sums"; done
  files=$(for p in "${pkgs[@]}"; do dpkg -L "$p"; done | while IFS= read -r f; do [[ -f "$f" && ! -L "$f" ]] && printf '%s\n' "$f"; done)
  [[ -n "$files" ]] || die "the packages ${pkgs[*]} install no file"
  useradd --create-home smoke
  runas=(runuser -u smoke --)
  for b in "${bins[@]}"; do
    command -v "$b" >/dev/null || die "$b is not on PATH after installing ${pkgs[*]}"
    start_one "$(command -v "$b")"
  done
  dpkg -r "${pkgs[@]}" >/dev/null || die "dpkg -r ${pkgs[*]} failed"
  while IFS= read -r f; do [[ ! -e "$f" ]] || die "$f is still there after removing ${pkgs[*]}"; done <<<"$files"
  echo "deb (package) ok on $(. /etc/os-release && echo "$PRETTY_NAME"): ${pkgs[*]}"
}

deb_inside() {
  case "$(plan_get kind)" in module|data) deb_inside_package; return ;; esac
  local debs=("$DIST"/*.deb) pkgs=() d b
  [[ -e "${debs[0]}" ]] || die "no .deb in $DIST"
  export DEBIAN_FRONTEND=noninteractive
  apt-get update -qq >/dev/null
  apt-get install -y --no-install-recommends "${debs[@]}" >/dev/null   # apt resolves the dependencies, like a person would
  for d in "${debs[@]}"; do pkgs+=("$(dpkg-deb -f "$d" Package)"); done
  useradd --create-home smoke   # passwd is part of every Debian and Ubuntu image
  runas=(runuser -u smoke --)
  for b in "${bins[@]}"; do
    command -v "$b" >/dev/null || die "$b is not on PATH after installing ${pkgs[*]}"
    start_one "$(command -v "$b")"
  done
  apt-get remove -y "${pkgs[@]}" >/dev/null
  for b in "${bins[@]}"; do ! command -v "$b" >/dev/null || die "$b is still there after removing ${pkgs[*]}"; done
  echo "deb ok on $(. /etc/os-release && echo "$PRETTY_NAME"): ${pkgs[*]}"
}

# deb: on the runner -> start the container with the artefacts mounted read-only.
deb_package() {
  [[ -n "$IMAGE" ]] || die "format deb needs an image"
  local here; here=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
  # shellcheck disable=SC2086  # CONTAINER_ARGS is a word list on purpose
  ${CONTAINER_TOOL:-docker} run --rm ${CONTAINER_ARGS:-} -e INSIDE=1 -e FORMAT=deb -e PLAN="$PLAN" -e SMOKE_ARGS="$smoke_args" -e DIST=/dist \
    -v "$DIST:/dist:ro" -v "$here:/fs-release:ro" "$IMAGE" bash -c 'apt-get update -qq >/dev/null && apt-get install -y -qq --no-install-recommends jq >/dev/null && exec bash /fs-release/actions/smoke/smoke.sh'
}

# --- Windows (git-bash on the runner) ------------------------------------------------------------------------------
# find_installed BIN -> path of BIN.exe below Program Files (msi and NSIS install there), empty when absent.
find_installed() { find "/c/Program Files" "/c/Program Files (x86)" -maxdepth 5 -iname "$1.exe" 2>/dev/null | head -n1; }

# ps_run EXE ARG... -> run a program via PowerShell and wait; returns its exit code (no path mangling of /qn style flags).
ps_run() {
  local exe=$1; shift
  local list; list=$(printf "'%s'," "$@"); list=${list%,}
  powershell -NoProfile -Command "\$p = Start-Process -FilePath '$exe' -ArgumentList $list -Wait -PassThru; exit \$p.ExitCode" || { local rc=$?; echo "$exe exited with $rc"; return "$rc"; }
}

zip_package() {
  local z=("$DIST"/*.zip) tmp b exe
  [[ -e "${z[0]}" ]] || die "no .zip in $DIST"
  tmp=$(mktemp -d); 7z x -y "-o$tmp" "${z[0]}" >/dev/null
  for b in "${bins[@]}"; do
    exe=$(find "$tmp" -iname "$b.exe" | head -n1); [[ -n "$exe" ]] || die "$b.exe is not in ${z[0]}"
    start_one "$exe"
    if [[ -n "$start_args" && "$b" == "${bins[0]}" ]]; then start_real "$exe"; fi
  done
  rm -rf "$tmp"; echo "zip ok"
}

# msi_kind_package -> kind module/data: install the MSI, the files lie where the host looks (anchor, ADR 0069 addendum), users can read but not write, uninstall removes them.
# A module service is not started (it needs the host); the start of a real module is the picture test of the workflow picture-acceptance.
msi_kind_package() {
  local m=("$DIST"/*.msi) f want n root="/c/Program Files/FreeSynergy"
  n=$(plan_get name)
  # a set repository (packaging/sets.list; the checkout is there): the place of every set comes from its kind, so the smoke does not know the file, it compares the files below the anchor before and after
  if [[ "$(plan_get kind)" == data && -f "$(plan_get workdir)/packaging/sets.list" ]]; then set_msi_package "${m[@]}"; return; fi
  if [[ "$(plan_get kind)" == module ]]; then want="$root/modules/$n/service.exe"; else want="$root/programs/${n#fs-}/scaffold.toml"; fi
  for f in "${m[@]}"; do ps_run msiexec /i "$(cygpath -w "$f")" /qn /norestart "/l*v" "$(cygpath -w "$RUNNER_TEMP")\\msi-install.log" || die "msiexec /i $f failed (see msi-install.log)"; done
  [[ -f "$want" ]] || die "$want is missing after installing the msi"
  powershell -NoProfile -Command "Get-ChildItem -Recurse -Force '$(cygpath -w "$(dirname "$want")")' | Select-Object FullName,Length | Format-Table -AutoSize -Wrap | Out-String -Width 200; icacls '$(cygpath -w "$want")'"
  powershell -NoProfile -Command "\$bad = (Get-Acl '$(cygpath -w "$want")').Access | Where-Object { \$_.IdentityReference -match 'Users\$|Everyone|Authenticated Users' -and \$_.FileSystemRights -match 'Write|Modify|FullControl|Delete|ChangePermissions|TakeOwnership' }; if (\$bad) { \$bad | Format-List | Out-String; exit 1 }" || die "$want is writable for users"
  for f in "${m[@]}"; do ps_run msiexec /x "$(cygpath -w "$f")" /qn /norestart || die "msiexec /x $f failed"; done
  [[ ! -e "$want" ]] || die "$want is still there after uninstalling the msi"
  echo "msi ok ($(plan_get kind)): $want"
}

# set_msi_package MSI... -> install the MSIs of a set repository: files appear below the anchor, users cannot write them, uninstalling removes exactly those files.
set_msi_package() {
  local root="/c/Program Files/FreeSynergy" f first before after added
  before=$(mktemp); after=$(mktemp); added=$(mktemp)
  { [[ -d "$root" ]] && find "$root" -type f | sort; } > "$before" || true
  for f in "$@"; do ps_run msiexec /i "$(cygpath -w "$f")" /qn /norestart "/l*v" "$(cygpath -w "$RUNNER_TEMP")\\msi-install.log" || die "msiexec /i $f failed (see msi-install.log)"; done
  find "$root" -type f | sort > "$after"
  comm -13 "$before" "$after" > "$added"
  [[ -s "$added" ]] || die "no file appeared below $root after installing the msi"
  first=$(head -n1 "$added")
  powershell -NoProfile -Command "Get-Content '$(cygpath -w "$added")' | Out-String -Width 200; icacls '$(cygpath -w "$first")'"
  powershell -NoProfile -Command "\$bad = (Get-Acl '$(cygpath -w "$first")').Access | Where-Object { \$_.IdentityReference -match 'Users\$|Everyone|Authenticated Users' -and \$_.FileSystemRights -match 'Write|Modify|FullControl|Delete|ChangePermissions|TakeOwnership' }; if (\$bad) { \$bad | Format-List | Out-String; exit 1 }" || die "$first is writable for users"
  for f in "$@"; do ps_run msiexec /x "$(cygpath -w "$f")" /qn /norestart || die "msiexec /x $f failed"; done
  while IFS= read -r f; do [[ ! -e "$f" ]] || die "$f is still there after uninstalling the msi"; done < "$added"
  echo "msi ok (set): $(wc -l < "$added") files below $root"
  rm -f "$before" "$after" "$added"
}

msi_package() {
  local m=("$DIST"/*.msi) f b exe
  [[ -e "${m[0]}" ]] || die "no .msi in $DIST"
  case "$(plan_get kind)" in module|data) msi_kind_package; return ;; esac
  for f in "${m[@]}"; do
    ps_run msiexec /i "$(cygpath -w "$f")" /qn /norestart "/l*v" "$(cygpath -w "$RUNNER_TEMP")\\msi-install.log" || die "msiexec /i $f failed (see msi-install.log)"
  done
  for b in "${bins[@]}"; do
    exe=$(find_installed "$b"); [[ -n "$exe" ]] || die "$b.exe not found below Program Files after installing the msi"
    start_one "$exe"
  done
  for f in "${m[@]}"; do ps_run msiexec /x "$(cygpath -w "$f")" /qn /norestart || die "msiexec /x $f failed"; done
  for b in "${bins[@]}"; do [[ -z "$(find_installed "$b")" ]] || die "$b.exe is still there after uninstalling the msi"; done
  echo "msi ok"
}

exe_package() {
  local s=("$DIST"/*-setup.exe) b exe un
  [[ -e "${s[0]}" ]] || die "no -setup.exe in $DIST"
  ps_run "$(cygpath -w "${s[0]}")" /S || die "setup.exe /S failed"
  for b in "${bins[@]}"; do
    exe=$(find_installed "$b"); [[ -n "$exe" ]] || die "$b.exe not found below Program Files after the setup.exe"
    start_one "$exe"
  done
  # The uninstaller sits next to the binaries (other programs on the runner have an Uninstall.exe too: never search for it).
  # NSIS copies it to a temp file and returns at once unless told where it lives with _?=, so give it and wait for the end.
  un="$(dirname "$exe")/uninstall.exe"; [[ -f "$un" ]] || die "$un not found"
  ps_run "$(cygpath -w "$un")" /S "_?=$(cygpath -w "$(dirname "$un")")" || die "uninstall.exe /S failed"
  for b in "${bins[@]}"; do [[ -z "$(find_installed "$b")" ]] || die "$b.exe is still there after uninstalling"; done
  echo "exe ok"
}

if [[ "${INSIDE:-}" == 1 ]]; then deb_inside; exit 0; fi
case "$FORMAT" in
  deb|zip|msi|exe) "${FORMAT}_package" ;;
  *) die "unknown format '$FORMAT' (deb, zip, msi, exe)" ;;
esac
