#!/usr/bin/env bash
# Pattern: none (test). INST-4b: release kinds `module` (Linux RPM fs-module-<name> by `fs-blueprint package module`) and `data` (noarch RPM by `package rpm`).
# plan.py and package-linux/package.sh run for real; cargo and fs-blueprint are recording stubs (the real command is tested in crates/fs-blueprint).
TK="$T/kinds"; X=x86_64-unknown-linux-gnu
make_pkg "$TK/mod" fs-modules-planning 0.1.1 planning-service
: > "$TK/mod/LICENSE-MIT"
cat > "$T/bin/fs-blueprint" <<'STUB'
#!/usr/bin/env bash
echo "fs-blueprint $*" >> "$STUB_LOG"
out=""; ver=""; arch=noarch; name=""; bin=""; deb=0
a=("$@")
for ((i = 0; i < ${#a[@]}; i++)); do
  case "${a[i]}" in --out) out=${a[i+1]} ;; --pkg-version) ver=${a[i+1]} ;; --arch) arch=${a[i+1]} ;; --name) name=${a[i+1]} ;; --binary) bin=${a[i+1]} ;; --deb) deb=1 ;; esac
done
darch=all; [[ "$arch" == x86_64 ]] && darch=amd64; [[ "$arch" == aarch64 ]] && darch=arm64
if [[ $deb == 1 ]]; then   # the deb name is <name>_<version>-<release>_<arch>.deb
  if [[ "$2" == module ]]; then : > "$out/fs-module-${name}_${ver}-1_$darch.deb"
  elif [[ "$2" == frontend ]]; then { grep -q '^\[\[frontend\]\]' "$3" && : > "$out/fs-frontend-tasks-board_${STUB_FVER:-${STUB_BPVER:-0.0.4}}-1_all.deb"; } || echo "fs-blueprint: 0 frontend packages"
  elif [[ "$2" == set ]]; then : > "$out/fs-$3-${4##*/}_$ver-1_all.deb"
  else : > "$out/fs-tasks_${STUB_BPVER:-0.0.4}-1_all.deb"; fi
elif [[ "$2" == module ]]; then : > "$out/fs-module-$name-${ver/\~/-}-1.$arch.rpm"
elif [[ "$2" == frontend ]]; then { grep -q '^\[\[frontend\]\]' "$3" && : > "$out/fs-frontend-tasks-board-${STUB_FVER:-${STUB_BPVER:-0.0.4}}-1.noarch.rpm"; } || echo "fs-blueprint: 0 frontend packages"
elif [[ "$2" == set ]]; then : > "$out/fs-$3-${4##*/}-$ver-1.noarch.rpm"
else : > "$out/fs-tasks-${STUB_BPVER:-0.0.4}-1.noarch.rpm"; fi
STUB
chmod +x "$T/bin/fs-blueprint"

# --- plan.py
plan=$(make_plan "$TK/mod" BINARIES=planning-service KIND=module NAME=planning)
check_in "kinds: module plan has the kind" "$(jq -c .kind <<<"$plan")" '"module"'
check_in "kinds: module builds the Linux RPM and one Windows MSI, nothing else" "$(jq -c '[.linux_formats,.windows_formats,.has_windows,.has_macos,.has_arch]' <<<"$plan")" '["rpm","msi",true,false,false]'
check_in "kinds: module keeps both Linux CPUs" "$(jq -c '[.linux_matrix[].arch]' <<<"$plan")" '["x86_64","aarch64"]'
for bad in "KIND=module BINARIES=planning-service NAME=fs-planning" "KIND=module BINARIES=planning-service" "KIND=module BINARIES=a,b NAME=planning" "KIND=module NAME=planning" "KIND=module BINARIES=planning-service NAME=Pla/ning"; do
  # shellcheck disable=SC2086
  if make_plan "$TK/mod" $bad >/dev/null 2>&1; then fail "kinds: plan must fail for $bad"; else pass "kinds: plan fails for $bad"; fi
done
mkdir -p "$T/none"; dplan=$(make_plan "$T/none" KIND=data NAME=fs-tasks)
check_in "kinds: data plan is noarch (one Linux job), rpm and deb" "$(jq -c '[(.linux_matrix|length), .has_windows, .has_macos, .has_arch, .linux_formats]' <<<"$dplan")" '[1,true,false,false,"rpm,deb"]'
if make_plan "$T/none" KIND=data NAME=fs-tasks BINARIES=x >/dev/null 2>&1; then fail "kinds: data with binaries must fail"; else pass "kinds: data with binaries fails"; fi
if make_plan "$T/none" KIND=bogus NAME=x BINARIES=x >/dev/null 2>&1; then fail "kinds: unknown kind must fail"; else pass "kinds: unknown kind fails"; fi

# --- package.sh
run_kind() { # run_kind DIR PLAN ARCH -> log + dist listing (rc in $T/krc: it runs in a $(...) subshell)
  local d=$1 plan=$2 arch=${3:-x86_64} triple=${4:-x86_64-unknown-linux-gnu}
  rm -rf "$d/dist" "$d/target" "${T:?}/cargo-target"; mkdir -p "$T/stage"; : > "$T/log"; KRC=0
  (cd "$d" && PATH="$T/bin:$PATH" PLAN="$plan" ARCH=$arch TRIPLE=$triple RUNNER_TEMP="$T" GITHUB_WORKSPACE="$d" STUB_LOG="$T/log" \
    bash "$ROOT/actions/package-linux/package.sh" >/dev/null 2>"$T/err") || KRC=$?
  echo "$KRC" > "$T/krc"
  { sed "s#$d#@R@#g; s#$T/cargo-target#@R@/target#g" "$T/log"; echo "--- dist"; ls "$d/dist" 2>/dev/null || true; }
}
out=$(STUB_ELF=3e run_kind "$TK/mod" "$plan"); KRC=$(cat "$T/krc")
[[ $KRC -eq 0 ]] && pass "kinds: module packaging succeeds" || fail "kinds: module packaging rc=$KRC"
check_has "kinds: module builds the service" "$out" "cargo build --release --locked --target $X --bin planning-service"
check_has "kinds: module RPM from the build output (target/<triple>/release), not from the repo" "$out" "fs-blueprint package module . --name planning --pkg-version 0.1.1 --binary @R@/target/$X/release/planning-service --arch x86_64 --out @R@/dist"
check_has "kinds: module RPM is the only artefact" "$out" "fs-module-planning-0.1.1-1.x86_64.rpm"
out=$(STUB_ELF=3e run_kind "$TK/mod" "$(jq -c '.linux_formats = "rpm,deb"' <<<"$plan")"); KRC=$(cat "$T/krc")
[[ $KRC -eq 0 ]] && pass "kinds: module with deb in the formats (D-3 path) packages" || fail "kinds: module rpm,deb rc=$KRC"
check_has "kinds: module deb per arch: name_version-release_arch" "$out" "fs-module-planning_0.1.1-1_amd64.deb"
check_has "kinds: module deb is the same command with --deb" "$out" "fs-blueprint package module . --name planning --pkg-version 0.1.1 --binary @R@/target/$X/release/planning-service --arch x86_64 --out @R@/dist --deb"
out=$(STUB_ELF=3e run_kind "$TK/mod" "$plan"); KRC=$(cat "$T/krc")
check_lacks "kinds: module makes no tar.gz" "$out" ".tar.gz"
check_lacks "kinds: module makes no deb" "$out" "cargo deb"
# the built service is checked: wrong CPU, no ELF and a link are refused BEFORE fs-blueprint runs
out=$(STUB_ELF=b7 run_kind "$TK/mod" "$plan"); KRC=$(cat "$T/krc"); [[ $KRC -ne 0 ]] && ! grep -q "^fs-blueprint" <<<"$out" && pass "kinds: ELF of another CPU is refused" || fail "kinds: wrong e_machine must fail (rc=$KRC)"
out=$(run_kind "$TK/mod" "$plan"); KRC=$(cat "$T/krc"); [[ $KRC -ne 0 ]] && ! grep -q "^fs-blueprint" <<<"$out" && pass "kinds: a non-ELF service is refused" || fail "kinds: non-ELF must fail (rc=$KRC)"
out=$(STUB_ELF=b7 run_kind "$TK/mod" "$(make_plan "$TK/mod" BINARIES=planning-service KIND=module NAME=planning)" aarch64 aarch64-unknown-linux-gnu); KRC=$(cat "$T/krc")
[[ $KRC -eq 0 ]] && check_has "kinds: aarch64 module RPM" "$out" "fs-module-planning-0.1.1-1.aarch64.rpm" || fail "kinds: aarch64 module rc=$KRC"
# a link as service (K7): cargo stub leaves a link where the build output should be
mkdir -p "$TK/link-bin"; { printf '\x7fELF'; head -c 14 /dev/zero; printf '\x3e\0'; } > "$TK/real-elf"  # a VALID ELF behind the link: only the link check can refuse it
printf '#!/usr/bin/env bash\nif [[ "$1" == metadata ]]; then exec %s "$@"; fi\nif [[ "$1" == build ]]; then while [[ $# -gt 0 ]]; do case "$1" in --bin) b=$2 ;; esac; shift; done; mkdir -p "target/x86_64-unknown-linux-gnu/release"; ln -s %s "target/x86_64-unknown-linux-gnu/release/$b"; fi\n' "$REAL_CARGO" "$TK/real-elf" > "$TK/link-bin/cargo"
chmod +x "$TK/link-bin/cargo"
rm -rf "$TK/mod/dist" "$TK/mod/target"; : > "$T/log"; rc=0
(cd "$TK/mod" && unset CARGO_TARGET_DIR && PATH="$TK/link-bin:$T/bin:$PATH" PLAN="$plan" ARCH=x86_64 TRIPLE=$X RUNNER_TEMP="$T" GITHUB_WORKSPACE="$TK/mod" STUB_LOG="$T/log" \
  bash "$ROOT/actions/package-linux/package.sh" >/dev/null 2>"$T/err") || rc=$?
[[ $rc -ne 0 ]] && ! grep -q "^fs-blueprint" "$T/log" && pass "kinds: a link as built service is refused" || fail "kinds: link must be refused (rc=$rc)"

# data: one RPM, no cargo at all
mkdir -p "$T/none"; : > "$T/none/scaffold.toml"
out=$(STUB_BPVER=0.1.1 run_kind "$T/none" "$dplan"); KRC=$(cat "$T/krc")
[[ $KRC -eq 0 ]] && pass "kinds: data packaging succeeds" || fail "kinds: data packaging rc=$KRC"
check_has "kinds: data uses package rpm" "$out" "fs-blueprint package rpm scaffold.toml --out @R@/dist"
check_lacks "kinds: data never calls cargo" "$out" "cargo "
check_has "kinds: data RPM in dist" "$out" "fs-tasks-0.1.1-1.noarch.rpm"
check_has "kinds: data deb in dist (D-2: the second call, same command with --deb)" "$out" "fs-tasks_0.1.1-1_all.deb"
check_has "kinds: data deb is made by package rpm --deb" "$out" "fs-blueprint package rpm scaffold.toml --out @R@/dist --deb"
check_lacks "kinds: data never starts cargo-deb (the cargo-deb kinds only)" "$out" "cargo deb"
# a plan without deb in linux_formats makes no deb; a plan with deb only makes no RPM
out=$(STUB_BPVER=0.1.1 run_kind "$T/none" "$(jq -c '.linux_formats = "rpm"' <<<"$dplan")"); check_lacks "kinds: formats rpm = no deb call" "$out" "--deb"
out=$(STUB_BPVER=0.1.1 run_kind "$T/none" "$(jq -c '.linux_formats = "deb"' <<<"$dplan")"); check_lacks "kinds: formats deb = no rpm file" "$out" ".rpm"; check_has "kinds: formats deb = the deb" "$out" "fs-tasks_0.1.1-1_all.deb"
# a deb of another version than the tag fails (rpm of the right version, deb of another: the stub makes both of STUB_BPVER, so make the tag differ)
out=$(STUB_BPVER=9.9.9 run_kind "$T/none" "$dplan"); KRC=$(cat "$T/krc"); [[ $KRC -ne 0 ]] && pass "kinds: data RPM of another version than the tag fails" || fail "kinds: version mismatch must fail"
out=$(STUB_BPVER=9.9.9 run_kind "$T/none" "$(jq -c '.linux_formats = "deb"' <<<"$dplan")"); KRC=$(cat "$T/krc"); [[ $KRC -ne 0 ]] && pass "kinds: data deb of another version than the tag fails" || fail "kinds: deb version mismatch must fail"

# a set repository: packaging/sets.list instead of scaffold.toml -> one `package set` per line, comments skipped, a last line without newline counts
mkdir -p "$T/set/packaging"; printf '# c\n\nicons|sets/a|MIT OR Apache-2.0|L1,L2|\nicons|sets/b|MIT|L1|fs-icons-a' > "$T/set/packaging/sets.list"
out=$(run_kind "$T/set" "$dplan"); KRC=$(cat "$T/krc")
[[ $KRC -eq 0 ]] && pass "kinds: set repo packaging succeeds" || fail "kinds: set repo rc=$KRC"
check_has "kinds: set with two licence files and no requires" "$out" "fs-blueprint package set icons sets/a --pkg-version 0.1.1 --license MIT OR Apache-2.0 --out @R@/dist --license-file L1 --license-file L2"
check_has "kinds: set with requires (last line without newline)" "$out" "fs-blueprint package set icons sets/b --pkg-version 0.1.1 --license MIT --out @R@/dist --license-file L1 --requires fs-icons-a"
check_lacks "kinds: set repo calls no package rpm" "$out" "package rpm"
check_has "kinds: set repo: the deb of a set is made by the same line with --deb" "$out" "fs-blueprint package set icons sets/a --pkg-version 0.1.1 --license MIT OR Apache-2.0 --out @R@/dist --license-file L1 --license-file L2 --deb"
check_has "kinds: set repo: the deb of a set is in dist" "$out" "fs-icons-a_0.1.1-1_all.deb"
: > "$T/set/scaffold.toml"; run_kind "$T/set" "$dplan" >/dev/null; [[ $(cat "$T/krc") -ne 0 ]] && pass "kinds: sets.list beside scaffold.toml is refused" || fail "kinds: sets.list with scaffold.toml must fail"
# the list itself must not lead outside the checkout: a linked sets.list or a linked packaging folder is refused before it is read
mkdir -p "$T/outlist" "$T/lfile/packaging" "$T/ldir"; printf 'icons|sets/a|MIT|L1|\n' > "$T/outlist/sets.list"
ln -s "$T/outlist/sets.list" "$T/lfile/packaging/sets.list"; ln -s "$T/outlist" "$T/ldir/packaging"
for d in lfile ldir; do
  out=$(run_kind "$T/$d" "$dplan"); KRC=$(cat "$T/krc")
  [[ $KRC -ne 0 ]] && pass "kinds: $d: a linked set list is refused" || fail "kinds: $d: a linked set list must fail"
  check_lacks "kinds: $d: nothing of a linked list is packaged" "$out" "package set"
done

# packaging/stage.sh of a set repo: runs from the checkout root BEFORE the packages, with an empty environment; a failing or linked stage.sh stops the packaging
mkdir -p "$T/stg/packaging" "$T/stglink/packaging" "$T/stgfail/packaging" "$T/stgdir" "$T/stgoutside"
for d in stg stglink stgfail; do printf 'icons|sets/a|MIT|L1|\n' > "$T/$d/packaging/sets.list"; done
printf '#!/bin/bash\n{ pwd; echo "v=$FS_STAGE_VERSION secret=${SECRET_PROBE:-none}"; } > staged.txt\nmkdir -p sets/a\n' > "$T/stg/packaging/stage.sh"
out=$(SECRET_PROBE=leak run_kind "$T/stg" "$dplan"); KRC=$(cat "$T/krc")
[[ $KRC -eq 0 ]] && pass "kinds: set repo with stage.sh succeeds" || fail "kinds: set repo with stage.sh rc=$KRC"
check_in "kinds: stage.sh ran in the checkout root with the tag version and no secret" "$(tr '\n' ' ' < "$T/stg/staged.txt")" "$T/stg v=0.1.1 secret=none"
check_has "kinds: the set is packaged after stage.sh" "$out" "fs-blueprint package set icons sets/a --pkg-version 0.1.1 --license MIT --out @R@/dist --license-file L1"
printf '#!/bin/bash\nexit 3\n' > "$T/stgfail/packaging/stage.sh"
out=$(run_kind "$T/stgfail" "$dplan"); KRC=$(cat "$T/krc")
[[ $KRC -ne 0 ]] && pass "kinds: a failing stage.sh fails the packaging" || fail "kinds: failing stage.sh must fail"
check_lacks "kinds: nothing is packaged after a failing stage.sh" "$out" "package set"
printf '#!/bin/bash\n: > "$PWD/ran"\n' > "$T/stgoutside/stage.sh"; ln -s "$T/stgoutside/stage.sh" "$T/stglink/packaging/stage.sh"
out=$(run_kind "$T/stglink" "$dplan"); KRC=$(cat "$T/krc")
[[ $KRC -ne 0 && ! -e "$T/stglink/ran" ]] && pass "kinds: stage.sh through a link is refused" || fail "kinds: linked stage.sh must be refused"
check_lacks "kinds: nothing is packaged after a linked stage.sh" "$out" "package set"

# N1b: more than one package per repo. scaffold.toml with [[frontend]] -> `package frontend` runs AFTER `package rpm`, both RPMs stay in dist, ALL of the tag version
mkdir -p "$T/fe"; printf '[[frontend]]\nstandard = "board"\n' > "$T/fe/scaffold.toml"
out=$(STUB_BPVER=0.1.1 run_kind "$T/fe" "$dplan"); KRC=$(cat "$T/krc")
[[ $KRC -eq 0 ]] && pass "kinds: data with [[frontend]] packaging succeeds" || fail "kinds: data with frontend rc=$KRC"
check_has "kinds: frontend RPM from the same blueprint" "$out" "fs-blueprint package frontend scaffold.toml --out @R@/dist"
check_has "kinds: the program RPM and the frontend RPM both in dist" "$out" "fs-frontend-tasks-board-0.1.1-1.noarch.rpm"
check_has "kinds: ... the program RPM is still there" "$out" "fs-tasks-0.1.1-1.noarch.rpm"
check_in "kinds: the program RPM is made BEFORE the frontend RPM, then the same for the deb" "$(grep -n '^fs-blueprint package' "$T/log" | sed 's/^[0-9]*://;s/ scaffold.*//' | paste -sd,)" "fs-blueprint package rpm,fs-blueprint package frontend,fs-blueprint package rpm,fs-blueprint package frontend"
check_has "kinds: the deb of the program and of the frontend are in dist too" "$out" "fs-frontend-tasks-board_0.1.1-1_all.deb"
check_has "kinds: ... the deb call is the same command with --deb" "$out" "fs-blueprint package frontend scaffold.toml --out @R@/dist --deb"
out=$(STUB_BPVER=0.1.1 STUB_FVER=0.2.0 run_kind "$T/fe" "$dplan"); KRC=$(cat "$T/krc"); [[ $KRC -ne 0 ]] && pass "kinds: a frontend RPM of another version than the tag fails" || fail "kinds: frontend version mismatch must fail"
out=$(STUB_BPVER=0.1.1 run_kind "$T/none" "$dplan"); check_has "kinds: a blueprint without [[frontend]] is asked too and answers 0 packages (no TOML parsed in the script)" "$out" "fs-blueprint package frontend scaffold.toml --out @R@/dist"; check_lacks "kinds: ... and no frontend RPM comes of it" "$out" "fs-frontend-"
# mutants of package_blueprint.sh: call removed (frontend RPM missing), version check back to "one RPM of the version" (a frontend of another version passes)
mkdir -p "$T/mut/actions/package-linux" "$T/mut/scripts"; cp -r "$ROOT/scripts/." "$T/mut/scripts/"; cp "$ROOT"/actions/package-linux/*.sh "$ROOT"/actions/package-linux/*.py "$T/mut/actions/package-linux/"
run_mut() { rm -rf "$T/fe/dist"; : > "$T/log"; local rc=0; (cd "$T/fe" && PATH="$T/bin:$PATH" PLAN="$dplan" ARCH=x86_64 TRIPLE=$X RUNNER_TEMP="$T" GITHUB_WORKSPACE="$T/fe" STUB_LOG="$T/log" env "$@" \
  bash "$T/mut/actions/package-linux/package.sh" >/dev/null 2>&1) || rc=$?; echo $rc; }
sed 's/^  frontend_packages "\$dist" "\$@"$/  true/' "$ROOT/actions/package-linux/package_blueprint.sh" > "$T/mut/actions/package-linux/package_blueprint.sh"; cmp -s "$T/mut/actions/package-linux/package_blueprint.sh" "$ROOT/actions/package-linux/package_blueprint.sh" && fail "kinds: mutant N1b-1 changed nothing"
run_mut STUB_BPVER=0.1.1 >/dev/null; check_lacks "kinds: mutant (frontend call removed) loses the frontend RPM = the real check (frontend RPM in dist) would be red on it" "$(ls "$T/fe/dist")" "fs-frontend-tasks-board"
sed 's/^      \*\.rpm) .*$/      *.rpm) : ;;/;s/^      \*\.deb) .*$/      *.deb) : ;;/' "$ROOT/actions/package-linux/package_blueprint.sh" > "$T/mut/actions/package-linux/package_blueprint.sh"
rc=$(run_mut STUB_BPVER=0.1.1 STUB_FVER=0.2.0); [[ $rc -eq 0 ]] && pass "kinds: mutant (only one RPM checked for the version) lets the frontend of another version pass = the test sees it" || fail "kinds: mutant N1b-2 stays red (rc=$rc)"
# mutant 3: the order swapped (frontend before the program RPM): the order check above must see it
sed '/^  frontend_packages "\$dist" "\$@"$/s//  true/;/^blueprint_format() {$/a\
  frontend_packages "$(dist_dir)" "$@"' "$ROOT/actions/package-linux/package_blueprint.sh" > "$T/mut/actions/package-linux/package_blueprint.sh"
rc=$(run_mut STUB_BPVER=0.1.1); order=$(grep -n '^fs-blueprint package' "$T/log" | sed 's/^[0-9]*://;s/ scaffold.*//' | paste -sd,)
[[ "$order" != "fs-blueprint package rpm,fs-blueprint package frontend,fs-blueprint package rpm,fs-blueprint package frontend" ]] && pass "kinds: mutant (frontend first) changes the order = the test sees it" || fail "kinds: mutant N1b-3 kept the order"

# K-T1: the ELF magic is checked on its own: a file that is NOT an ELF but has the e_machine bytes 3e 00 at byte 18 must be refused
out=$(STUB_MAGIC=XYZ STUB_ELF=3e run_kind "$TK/mod" "$plan"); KRC=$(cat "$T/krc")
[[ $KRC -ne 0 ]] && ! grep -q "^fs-blueprint" <<<"$out" && pass "kinds: non-ELF with the x86_64 e_machine bytes is refused (ELF magic)" || fail "kinds: non-ELF with 3e00 must fail (rc=$KRC)"

# K-W1 / MUSS-1: what the plan says out loud (decided in the plan job, before the signing approval)
plan_out() { (cd "$1" && shift && env TAG=v0.1.1 LINUX_TARGETS=x86_64 WINDOWS_TARGETS=x86_64 MACOS=true "$@" GITHUB_OUTPUT="$T/out" python3 -I "$ROOT/actions/plan/plan.py" 2>&1); }
check_lacks "kinds: module no longer says that Windows is missing (WIN-b done)" "$(plan_out "$TK/mod" BINARIES=planning-service KIND=module NAME=planning)" "no Windows package yet"
check_in "kinds: data says it has no SBOM, before the approval" "$(plan_out "$T/none" KIND=data NAME=fs-tasks)" "::notice::kind data: no SBOM"
# the finalize job: the SBOM step is skipped for data, and a release without *.spdx.json says so in its notes
# the exact condition (a text search for a part of it would survive `|| true`)
check_has "kinds: finalize skips the SBOM action for data and module (exact line)" "$(grep -B1 'actions/sbom@' "$ROOT/.github/workflows/_release-finalize.yml" | head -1 | sed 's/^ *//')" "- if: fromJSON(inputs.plan).kind != 'data' && fromJSON(inputs.plan).kind != 'module'"
check_has "kinds: finalize says the skip in the log (exact line)" "$(grep -B1 'no SBOM for now, on purpose' "$ROOT/.github/workflows/_release-finalize.yml" | head -1 | sed 's/^ *//')" "if: fromJSON(inputs.plan).kind == 'data' || fromJSON(inputs.plan).kind == 'module'"
check_in "kinds: module says it has no SBOM, before the approval" "$(plan_out "$TK/mod" BINARIES=planning-service KIND=module NAME=planning)" "::notice::kind module: no SBOM"
check_in "kinds: finalize hands the kind to draft-release" "$(grep -A8 'actions/draft-release@' "$ROOT/.github/workflows/_release-finalize.yml")" "kind: \${{ fromJSON(inputs.plan).kind }}"
# K-T2: draft.sh really runs (stub gh keeps the notes file): empty DIST and one with an spdx file, per kind; the footer line must be replaced or kept
draft_notes() { # <draft.sh dir> <kind> <with spdx 0|1> -> notes text; rc in $T/drc
  local d="$T/draft"; rm -rf "$d"; mkdir -p "$d/dist" "$d/bin" "$d/tmp"; echo f > "$d/dist/a.txt"; [[ $3 -eq 1 ]] && : > "$d/dist/x.spdx.json"
  cat > "$d/bin/gh" <<'GHSTUB'
#!/usr/bin/env bash
[[ "$2" == view ]] && exit 1
if [[ "$2" == create ]]; then while [[ $# -gt 0 ]]; do [[ "$1" == --notes-file ]] && cp "$2" "$STUB_NOTES"; shift; done; fi
exit 0
GHSTUB
  chmod +x "$d/bin/gh"; local rc=0
  PATH="$d/bin:$PATH" TMPDIR="$d/tmp" STUB_NOTES="$d/notes" TAG=v1 REPO=o/r DIST="$d/dist" GH_TOKEN=x KIND=$2 bash "$1/actions/draft-release/draft.sh" >"$d/out" 2>&1 || rc=$?
  echo "$rc" > "$T/drc"; cat "$d/notes" 2>/dev/null || true
}
for k in data module; do
  n=$(draft_notes "$ROOT" $k 0); check_in "kinds: draft.sh notes for $k say SBOM none (empty DIST)" "$n" "- SBOM: none for this release (kind $k: no exact package-level SBOM yet)"
  check_lacks "kinds: draft.sh notes for $k have no SBOM claim of *.spdx.json" "$n" "*.spdx.json"
done
n=$(draft_notes "$ROOT" cli 1); check_in "kinds: draft.sh notes keep the SBOM line for cli with an spdx file" "$n" "- SBOM: \`*.spdx.json\`"
n=$(draft_notes "$ROOT" cli 0); check_in "kinds: draft.sh notes say none for cli without an spdx file" "$n" "- SBOM: none for this release (kind cli:"
# the footer without the SBOM line: draft.sh must fail loudly, not publish notes that say nothing
mkdir -p "$T/dmut/actions/draft-release"; cp "$ROOT"/actions/draft-release/{draft.sh,footer.md} "$T/dmut/actions/draft-release/"
sed -i 's/^- SBOM: /- Bill of materials: /' "$T/dmut/actions/draft-release/footer.md"
draft_notes "$T/dmut" module 0 >/dev/null
[[ $(cat "$T/drc") -ne 0 ]] && pass "kinds: draft.sh fails when the footer has no SBOM line to replace" || fail "kinds: draft.sh must fail on a footer without the SBOM line"
