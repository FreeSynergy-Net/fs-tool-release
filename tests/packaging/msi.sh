#!/usr/bin/env bash
# Pattern: none (test). package-windows: one msi per cargo package, names that cannot clash.
X=x86_64-pc-windows-msvc
printf '#!/usr/bin/env bash\nexit 0\n' > "$T/bin/7z"; chmod +x "$T/bin/7z"
# stubs of the WiX path: fs-blueprint (recording), candle and light (recording; light makes the file of -out), cygpath (git-bash only: the last word as it is)
mkdir -p "$T/wixbin" "$T/wix/bin"
# `package msi set KIND FOLDER ... --out DIR` makes DIR/fs-KIND-FOLDER/main.wxs (as the tool does: one folder per package)
printf '#!/usr/bin/env bash\necho "fs-blueprint $*" >> "$STUB_LOG"\nif [[ "$*" == "package msi set "* ]]; then a=("$@"); for ((i=0; i<${#a[@]}; i++)); do [[ ${a[i]} == --out ]] && o=${a[i+1]}; done; mkdir -p "$o/fs-$4-$5"; : > "$o/fs-$4-$5/main.wxs"; fi\n' > "$T/wixbin/fs-blueprint"
printf '#!/usr/bin/env bash\necho "${@: -1}"\n' > "$T/wixbin/cygpath"
printf '#!/usr/bin/env bash\necho "candle $*" >> "$STUB_LOG"\n' > "$T/wix/bin/candle.exe"
printf '#!/usr/bin/env bash\necho "light $*" >> "$STUB_LOG"\nwhile [[ $# -gt 0 ]]; do case "$1" in -out) echo msi > "$2" ;; esac; shift; done\n' > "$T/wix/bin/light.exe"
chmod +x "$T/wixbin/"* "$T/wix/bin/"*
# run_win DIR PLAN -> run package-windows/package.sh (msi only) with stubs; prints normalised cargo log and dist listing.
run_win() {
  local d=$1 plan; plan=$(jq -c '.windows_formats = "msi"' <<<"$2")
  rm -rf "$d/dist" "$d/target" "$T/stage"; mkdir -p "$T/stage"; : > "$T/log"
  (cd "$d" && PATH="$T/wixbin:$T/bin:$PATH" PLAN="$plan" ARCH=x86_64 TRIPLE=$X RUNNER_TEMP="$T" WIX=x GITHUB_WORKSPACE="$d" \
    STUB_LOG="$T/log" STUB_EMIT=1 bash "$ROOT/actions/package-windows/package.sh" >/dev/null)
  while IFS= read -r l; do echo "$l"; done < "$T/log"
  echo "--- dist"; (cd "$d/dist" && LC_ALL=C ls)
}
TM="$T/msi2"
make_pkg "$TM/app" wapp 0.1.1 wapp-bin
make_pkg "$TM/server" wserver 0.1.1 wserver-bin
printf '[workspace]\nmembers = ["app", "server"]\nresolver = "2"\n' > "$TM/Cargo.toml"
plan=$(make_plan "$TM" BINARIES=wapp-bin,wserver-bin KIND=app NAME=wx)
out=$(run_win "$TM" "$plan" | sed "s#$TM#@R@#g")
# kind app: OUR template (anchor C:\Program Files\FreeSynergy\), not `cargo wix init`
check_has "msi: app template for app" "$out" "fs-blueprint package msi app --name wapp --bin wapp-bin --assets @R@/app/Cargo.toml --out @R@/app/wix"
check_has "msi: app template for server" "$out" "fs-blueprint package msi app --name wserver --bin wserver-bin --assets @R@/server/Cargo.toml --out @R@/server/wix"
check_lacks "msi: kind app never runs cargo wix init" "$out" "cargo wix init"
check_has "msi: app msi" "$out" "cargo wix --no-build --nocapture --target $X -p wapp --install-version 0.1.1 --output @R@/dist/wapp-0.1.1-windows-x86_64.msi"
check_has "msi: server msi" "$out" "cargo wix --no-build --nocapture --target $X -p wserver --install-version 0.1.1 --output @R@/dist/wserver-0.1.1-windows-x86_64.msi"
check_has "msi: two distinct files in dist" "$out" "wapp-0.1.1-windows-x86_64.msi"
check_has "msi: two distinct files in dist (server)" "$out" "wserver-0.1.1-windows-x86_64.msi"
# an existing wix/main.wxs of a package is kept (no init for it)
mkdir -p "$TM/app/wix"; : > "$TM/app/wix/main.wxs"
out=$(run_win "$TM" "$plan")
check_lacks "msi: existing main.wxs -> no init" "$out" "cargo wix init -p wapp"
check_lacks "msi: existing main.wxs -> no template" "$out" "fs-blueprint package msi app --name wapp"
# single package keeps the old name
TS="$T/msi1"; make_pkg "$TS" wsolo 0.1.1 wsolo
out=$(run_win "$TS" "$(make_plan "$TS" BINARIES=wsolo NAME=wsolo)" | sed "s#$TS#@R@#g")
check_has "msi: single package keeps <name>-<version>-windows-<arch>.msi" "$out" "wsolo-0.1.1-windows-x86_64.msi"
check_has "msi: single package build unchanged (no -p)" "$out" "cargo wix --no-build --nocapture --target $X --install-version 0.1.1 --output @R@/dist/wsolo-0.1.1-windows-x86_64.msi"
# fs-capnpc case (release v0.2.1/v0.2.2 red): root package + [workspace] with a second member, ONE group, no cargo-package.
# cargo-wix says "Workspace detected. Please pass a package name." without -p: init and msi must both carry -p wroot.
TW="$T/msiws"; make_pkg "$TW" wroot 0.1.1
make_pkg "$TW/crates/whelper" whelper 0.1.1
printf '\n[workspace]\nmembers = [".", "crates/whelper"]\nresolver = "2"\n' >> "$TW/Cargo.toml"
out=$(run_win "$TW" "$(make_plan "$TW" BINARIES=wroot NAME=wroot 'IGNORE_BINARIES=*')" | sed "s#$TW#@R@#g")
check_has "msi: workspace with one group -> wix init -p" "$out" "cargo wix init -p wroot"
check_has "msi: workspace with one group -> msi -p (the v0.2.2 failure)" "$out" "cargo wix --no-build --nocapture --target $X -p wroot --install-version 0.1.1 --output @R@/dist/wroot-0.1.1-windows-x86_64.msi"
check_has "msi: workspace with one group keeps the plain file name" "$out" "wroot-0.1.1-windows-x86_64.msi"

# --- kind module / data (WIN-b, W3): ONE MSI per machine: fs-blueprint package msi -> candle -> light; WiX is on the runner image ($WIX)
run_wkind() { # run_wkind DIR PLAN -> normalised log and dist listing (rc in $T/wrc)
  local d=$1 rc=0
  rm -rf "$d/dist" "$d/target" "$T/wix-module" "$T/wix-data"; : > "$T/log"
  (cd "$d" && PATH="$T/wixbin:$T/bin:$PATH" PLAN="$2" ARCH=x86_64 TRIPLE=$X RUNNER_TEMP="$T" WIX="$T/wix" GITHUB_WORKSPACE="$d" STUB_LOG="$T/log" \
    bash "$ROOT/actions/package-windows/package.sh" >/dev/null 2>"$T/err") || rc=$?
  echo "$rc" > "$T/wrc"
  sed "s#$d#@R@#g; s#$T#@T@#g" "$T/log"; echo "--- dist"; ls "$d/dist" 2>/dev/null || true
}
TWM="$T/wmod"; make_pkg "$TWM" fs-modules-planning 0.1.1 planning-service
wplan=$(make_plan "$TWM" BINARIES=planning-service KIND=module NAME=planning)
check_in "msi kinds: module plan has the Windows MSI job" "$(jq -c '[.windows_formats,.has_windows,[.windows_matrix[].arch]]' <<<"$wplan")" '["msi",true,["x86_64"]]'
out=$(STUB_PE=1 run_wkind "$TWM" "$wplan"); [[ $(cat "$T/wrc") -eq 0 ]] && pass "msi kinds: module packaging succeeds" || fail "msi kinds: module rc=$(cat "$T/wrc")"
check_has "msi kinds: module builds the service" "$out" "cargo build --release --locked --target $X --bin planning-service"
check_has "msi kinds: module source from the built .exe" "$out" "fs-blueprint package msi module . --name planning --pkg-version 0.1.1 --binary @R@/target/$X/release/planning-service.exe --arch x86_64 --out @T@/wix-module"
check_has "msi kinds: candle (x64, version = tag core, stage)" "$out" "candle -nologo -arch x64 -dVersion=0.1.1 -dStage=@T@/wix-module/stage -out @T@/wix-module/obj\\ @T@/wix-module/main.wxs"
check_has "msi kinds: light makes fs-module-<name>-<version>-windows-<arch>.msi" "$out" "light -nologo -out @R@/dist/fs-module-planning-0.1.1-windows-x86_64.msi @T@/wix-module/obj\\main.wixobj"
check_in "msi kinds: module MSI is the only file in dist" "$out" "fs-module-planning-0.1.1-windows-x86_64.msi"
check_lacks "msi kinds: module makes no zip and no cargo wix" "$out" "cargo wix"
out=$(run_wkind "$TWM" "$wplan"); [[ $(cat "$T/wrc") -ne 0 ]] && ! grep -q "^fs-blueprint" <<<"$out" && pass "msi kinds: a service that is no PE file is refused before fs-blueprint" || fail "msi kinds: no PE must fail"
mkdir -p "$T/wnone"; : > "$T/wnone/scaffold.toml"
wdplan=$(make_plan "$T/wnone" KIND=data NAME=fs-tasks)
check_in "msi kinds: data plan has the Windows MSI job" "$(jq -c '[.windows_formats,.has_windows,[.windows_matrix[].arch]]' <<<"$wdplan")" '["msi",true,["x86_64"]]'
out=$(run_wkind "$T/wnone" "$wdplan"); [[ $(cat "$T/wrc") -eq 0 ]] && pass "msi kinds: data packaging succeeds" || fail "msi kinds: data rc=$(cat "$T/wrc")"
check_has "msi kinds: data source from scaffold.toml" "$out" "fs-blueprint package msi data scaffold.toml --out @T@/wix-data"
check_has "msi kinds: data MSI name" "$out" "light -nologo -out @R@/dist/fs-tasks-0.1.1-windows-x86_64.msi @T@/wix-data/obj\\main.wixobj"
check_lacks "msi kinds: data never calls cargo" "$out" "cargo "
# a set repository (packaging/sets.list, no scaffold.toml): stage.sh first, then one MSI per listed set, named by the package the tool made (kind data, one place for the line reader: scripts/lib.sh)
TWS="$T/wset"; rm -rf "$TWS"; mkdir -p "$TWS/packaging"
printf '#!/usr/bin/env bash\ntouch staged.marker\n' > "$TWS/packaging/stage.sh"
printf '# a comment\nworkflows|workflows|MIT OR Apache-2.0|LICENSE-MIT,LICENSE-APACHE|fs-module-workflow\n\nicons|fs-demo|MIT|LICENSE-MIT|\n' > "$TWS/packaging/sets.list"
wsplan=$(make_plan "$TWS" KIND=data NAME=fs-workflow-flows)
out=$(run_wkind "$TWS" "$wsplan"); [[ $(cat "$T/wrc") -eq 0 ]] && pass "msi kinds: set repository packaging succeeds" || fail "msi kinds: set repository rc=$(cat "$T/wrc"): $(cat "$T/err")"
[[ -f "$TWS/staged.marker" ]] && pass "msi kinds: set repository runs packaging/stage.sh first" || fail "msi kinds: stage.sh did not run"
check_has "msi kinds: set line one goes to package msi set" "$out" "fs-blueprint package msi set workflows workflows --pkg-version 0.1.1 --license MIT OR Apache-2.0 --out @T@/wix-data --license-file LICENSE-MIT --license-file LICENSE-APACHE --requires fs-module-workflow"
check_has "msi kinds: set line two goes to package msi set" "$out" "fs-blueprint package msi set icons fs-demo --pkg-version 0.1.1 --license MIT --out @T@/wix-data --license-file LICENSE-MIT"
check_has "msi kinds: one MSI per set, named by its package (workflows)" "$out" "light -nologo -out @R@/dist/fs-workflows-workflows-0.1.1-windows-x86_64.msi @T@/wix-data/fs-workflows-workflows/obj\\main.wixobj"
check_has "msi kinds: one MSI per set, named by its package (icons)" "$out" "light -nologo -out @R@/dist/fs-icons-fs-demo-0.1.1-windows-x86_64.msi @T@/wix-data/fs-icons-fs-demo/obj\\main.wixobj"
check_lacks "msi kinds: a set repository never runs package msi data" "$out" "package msi data"
# a repo that is both a set repository and a program is refused
: > "$TWS/scaffold.toml"; out=$(run_wkind "$TWS" "$(make_plan "$TWS" KIND=data NAME=fs-workflow-flows)")
[[ $(cat "$T/wrc") -ne 0 ]] && pass "msi kinds: sets.list together with scaffold.toml is refused" || fail "msi kinds: set and program together must fail"
# no Windows jobs without a target, and aarch64 is dropped out loud (WiX 3 has no arm64)
check_in "msi kinds: no windows-targets -> no Windows job" "$(make_plan "$TWM" BINARIES=planning-service KIND=module NAME=planning WINDOWS_TARGETS= | jq -c '[.has_windows,.windows_matrix]')" '[false,[]]'
check_in "msi kinds: aarch64 is dropped (x86_64 stays)" "$(make_plan "$TWM" BINARIES=planning-service KIND=module NAME=planning WINDOWS_TARGETS=x86_64,aarch64 | jq -c '[.windows_matrix[].arch]')" '["x86_64"]'
check_in "msi kinds: the plan says out loud that aarch64 is ignored" "$(cd "$TWM" && env TAG=v0.1.1 LINUX_TARGETS=x86_64 WINDOWS_TARGETS=x86_64,aarch64 BINARIES=planning-service KIND=module NAME=planning GITHUB_OUTPUT="$T/out2" python3 -I "$ROOT/actions/plan/plan.py" 2>&1)" "::warning::kind module/data: the Windows MSI is built for x86_64 only"
