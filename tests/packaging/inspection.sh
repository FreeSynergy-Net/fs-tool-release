#!/usr/bin/env bash
# Pattern: none (test). Self test of `scripts/gates.sh --inspection` ([INSPECTION-DURCHGAENGIG]) with a STUB cargo (no real build): all stages run without a stop, the profiles quick security picture platform time are
# steps `test-<profile>` on the whole workspace, ONE block `inspection-defects:` names every defect (stage, place, rc, art), a profile that is not defined is `not-run` (never green), rc 1 on any entry.
# Two mutants (stop at the first red, a missing profile counted as green) must each turn a case red.
TU="$T/inspection"; mkdir -p "$TU/scripts" "$TU/root/.config" "$TU/bin" "$TU/sysroot/lib/rustlib/x86_64-pc-windows-msvc" "$TU/configs"
cp "$ROOT/scripts/gates.sh" "$ROOT/scripts/lock-mode.sh" "$ROOT/scripts/lib_gates_guard.sh" "$ROOT/scripts/lib_gates_list.sh" "$ROOT/scripts/identity-check" "$ROOT/scripts/test-gate.sh" "$ROOT/scripts/test-cfg-gate.sh" "$ROOT/scripts/nextest.pin" "$TU/scripts/"; mkdir -p "$TU/data"; cp "$ROOT/data/test-cfg.toml" "$TU/data/"
printf '#!/usr/bin/env bash\nexit 0\n' > "$TU/scripts/gates-lock.sh"; cp "$TU/scripts/gates-lock.sh" "$TU/scripts/gates-files.sh"; cp "$TU/scripts/gates-lock.sh" "$TU/scripts/licence-gate.sh"; cp "$TU/scripts/gates-lock.sh" "$TU/scripts/doors-gate.sh"; cp "$TU/scripts/gates-lock.sh" "$TU/scripts/bin-build-gate.sh"
mkdir -p "$TU/root/src"; printf "#[cfg(windows)]\nfn w() {}\n" > "$TU/root/src/lib.rs"
printf '[package]\nname = "demo"\nversion = "0.1.0"\nedition = "2021"\n' > "$TU/root/Cargo.toml"; printf 'version = 4\n\n[[package]]\nname = "demo"\nversion = "0.1.0"\n' > "$TU/root/Cargo.lock"  # a Rust repo has its manifest (docs-only mode refuses Rust files without one)
: > "$TU/scripts/check_rust_rules.py"; echo 1.0.0 > "$TU/RUST_VERSION"; cp "$ROOT/configs/nextest.toml" "$TU/configs/"
printf '#!/usr/bin/env bash\n[ "$1" = nextest ] && [ "$2" = --version ] && { echo "cargo-nextest 0.9.151 (stub)"; exit 0; }\necho "cargo $*" >> "%s/cargo.log"\n[ -n "${RED_PROFILE:-}" ] && [[ "$*" == *"--profile ${RED_PROFILE} "* ]] && { echo " --> crates/fs-demo/tests/t.rs:7:1"; exit 100; }\n[ -n "${RED_FMT:-}" ] && [ "$1" = fmt ] && { echo "Diff in src/lib.rs:1:"; exit 1; }\n[ -n "${RED_CLIPPY:-}" ] && [ "$1" = clippy ] && { echo "error: a lint"; echo " --> crates/fs-demo/src/lib.rs:3:1"; exit 101; }\nexit 0\n' "$TU" > "$TU/bin/cargo"
printf '#!/usr/bin/env bash\n[ "$1" = --print ] && { echo "%s"; exit 0; }\necho "rustc 1.0.0 (stub)"\n' "${TU_SYSROOT:-$TU/sysroot}" > "$TU/bin/rustc"
printf '#!/usr/bin/env bash\nexit 0\n' > "$TU/bin/shellcheck"; chmod +x "$TU/bin/"*
printf '[profile.quick]\n[profile.security]\n[profile.picture]\n[profile.platform]\n[profile.time]\n' > "$TU/root/.config/nextest.toml"
git init -q "$TU/root"; git -C "$TU/root" add -A; git -C "$TU/root" -c user.name=t -c user.email=t@t commit -q -m x; git -C "$TU/root" config --local freesynergy.identity-test-base HEAD
inspection_run() { # <gates.sh> [env...]: output in $TU/out, cargo calls in $TU/cargo.log; the rc is printed
  local g="$1" rc=0; shift
  : > "$TU/cargo.log"
  env "$@" PATH="$TU/bin:$PATH" CI=true GITHUB_ACTIONS= FS_GATES_DEFECT_LIST_DIR="$TU/list" GIT_AUTHOR_NAME=t GIT_AUTHOR_EMAIL=t@t GIT_COMMITTER_NAME=t GIT_COMMITTER_EMAIL=t@t bash "$g" --inspection "$TU/root" > "$TU/out" 2>&1 || rc=$?
  echo "$rc"
}
G="$TU/scripts/gates.sh"
# 1. green case: all five profiles defined, windows target installed, shellcheck there
rc=$(inspection_run "$G")
if [ "$rc" = 0 ] && grep -q '^inspection-defects: none$' "$TU/out" && [ "$(grep -c '^gate test-[a-z]*: rc=0' "$TU/out")" = 5 ] && grep -q '^gate clippy-windows: rc=0' "$TU/out"; then pass "inspection: green case: five test-<profile> steps rc=0, clippy-windows ran, block says keine, rc 0"; else fail "inspection: green case (rc $rc)"; head -n 12 "$TU/out" | sed "s/^/    out: /"; fi
if [ "$(grep -c 'cargo nextest run .*--profile' "$TU/cargo.log")" = 5 ] && ! grep 'cargo nextest run' "$TU/cargo.log" | grep -q -- '-p '; then pass "inspection: the profile steps run on the whole workspace (no -p)"; else fail "inspection: the profile steps must run on the whole workspace"; fi
# 2. a red step shows in the list and the later steps still run
rc=$(inspection_run "$G" RED_FMT=1)
if [ "$rc" = 1 ] && grep -q '^inspection-defects:$' "$TU/out" && grep -q '^  - stage=fmt place=src/lib.rs:1 rc=1 kind=red$' "$TU/out"; then pass "inspection: red fmt is in the block with place, rc and art, exit code 1"; else fail "inspection: red fmt in the block (rc $rc)"; fi
if grep -q '^gate test-time: rc=0' "$TU/out" && grep -q '^gate rust-rules: rc=0' "$TU/out" && grep -q '^gate clippy-windows: rc=0' "$TU/out"; then pass "inspection: the steps after the red one still ran"; else fail "inspection: steps after the red one did not run"; fi
rc=$(inspection_run "$G" RED_CLIPPY=1)
if [ "$rc" = 1 ] && grep -q '^  - stage=clippy place=crates/fs-demo/src/lib.rs:3 rc=101 kind=red$' "$TU/out"; then pass "inspection: clippy place file:line is read from the output"; else fail "inspection: clippy place (rc $rc)"; fi
# 2b. a RED profile step (MUSS-1): own rc, place, kind=red in the block, the other profiles go on, exit code 1
red_profile_ok() { # <gates.sh>
  local rc; rc=$(inspection_run "$1" RED_PROFILE=security)
  [ "$rc" = 1 ] && grep -q '^gate test-security: rc=100$' "$TU/out" && grep -q '^  - stage=test-security place=crates/fs-demo/tests/t.rs:7 rc=100 kind=red$' "$TU/out" && grep -q '^gate test-platform: rc=0' "$TU/out"
}
if red_profile_ok "$G"; then pass "inspection: a red test-security step has its own rc, place and kind=red in the block, the next profiles still ran, exit code 1"; else fail "inspection: red profile step"; fi
# 2c. a run that was SKIPPED (also-profile the repo does not define) = not-run in the block with stufe + reason (MUSS-2)
skipped_ok() { # <gates.sh>
  local rc; rc=$(inspection_run "$1" FS_GATES_ALSO_PROFILE=xyz)
  [ "$rc" = 1 ] && grep -q '^  - stage=test place=- rc=- kind=not-run reason=second run with profile xyz (not defined in .config/nextest.toml)$' "$TU/out"
}
if skipped_ok "$G"; then pass "inspection: a gates-skipped line (also-profile not defined) is not-run with stage= and reason=, exit code 1"; else fail "inspection: gates-skipped to not-run"; fi
# 2d. structure: the profile steps are never narrowed; ONE pattern for "profile defined" (test-gate.sh), check.yml has the one copy: the same text
if grep -q -- '--only-profile "\$p" --workspace --all-features --locked' "$TU/scripts/lib_gates_list.sh" && ! grep -q 'testsel' <(sed -n '/^gates_inspection_steps/,/^}/p' "$TU/scripts/lib_gates_list.sh"); then pass "inspection: the profile steps run --workspace, never the narrowed selection"; else fail "inspection: profile steps must be --workspace"; fi
frag='(\.[A-Za-z0-9_-]+)?\][[:space:]]*(#.*)?\$'
if grep -qF -- "$frag" "$ROOT/scripts/test-gate.sh" && grep -qF -- "$frag" "$ROOT/.github/workflows/check.yml" && [ "$(grep -cF -- "$frag" "$ROOT/scripts/test-gate.sh" "$ROOT/scripts/lib_gates_list.sh" | grep -c ':[1-9]')" = 1 ]; then pass "inspection: the profile-defined pattern is in test-gate.sh once (and the check.yml copy has the same text), not in lib_gates_list.sh"; else fail "inspection: profile-defined pattern drifted"; fi
# 2e. --only-profile with an undefined profile says gates-skipped (never a silent green)
if (cd "$TU/root" && PATH="$TU/bin:$PATH" bash "$TU/scripts/test-gate.sh" --only-profile nope --workspace 2>&1 | grep -q '^gates-skipped: test-nope '); then pass "inspection: test-gate.sh --only-profile <undefined> writes a gates-skipped line"; else fail "inspection: --only-profile skip must say gates-skipped"; fi
# 3. a profile the repo does not define: not-run, never a step, never green
sed -i '/^\[profile.time\]$/d' "$TU/root/.config/nextest.toml"; git -C "$TU/root" -c user.name=t -c user.email=t@t commit -qam nop
rc=$(inspection_run "$G")
if [ "$rc" = 1 ] && grep -q '^  - stage=test-time place=.config/nextest.toml rc=- kind=not-run$' "$TU/out" && ! grep -q '^gate test-time: rc=' "$TU/out" && grep -q '^gate test-picture: rc=0' "$TU/out"; then pass "inspection: an undefined profile is not-run in the block, no rc line, exit code 1, the others ran"; else fail "inspection: undefined profile (rc $rc)"; fi
# 4. no windows target installed: not-run, listed
mkdir -p "$TU/sysroot-none"; sed "s|$TU/sysroot|$TU/sysroot-none|" "$TU/bin/rustc" > "$TU/bin/rustc.new"; mv "$TU/bin/rustc.new" "$TU/bin/rustc"; chmod +x "$TU/bin/rustc"
rc=$(inspection_run "$G")
if grep -q '^  - stage=clippy-windows place=- rc=- kind=not-run$' "$TU/out" && grep -q '^inspection-hint: CI-Job windows' "$TU/out"; then pass "inspection: no windows target = not-run, plus the CI hint line"; else fail "inspection: windows target missing (rc $rc)"; fi
# 5. mutants
sed 's|^    finding_names+=("\$name")$|&; exit 1|' "$G" > "$TU/scripts/gates-mut1.sh"
rc=$(inspection_run "$TU/scripts/gates-mut1.sh" RED_FMT=1)
if grep -q '^gate test-time: rc=0' "$TU/out"; then fail "inspection: MUTANT (stop at the first red) SURVIVED"; else pass "inspection: mutant (stop at the first red) turns the follow-up case red"; fi
grep -q 'exit 1' "$TU/scripts/gates-mut1.sh" || fail "inspection: mutant 1 did not change the file"
sed "s|$TU/sysroot-none|$TU/sysroot|" "$TU/bin/rustc" > "$TU/bin/rustc.new"; mv "$TU/bin/rustc.new" "$TU/bin/rustc"; chmod +x "$TU/bin/rustc"; sed -i "/profile.time/d" "$TU/root/.config/nextest.toml"
cp "$TU/scripts/lib_gates_list.sh" "$TU/scripts/lib.orig"; sed -i '/inspection_notrun+=("test-\$p|/d' "$TU/scripts/lib_gates_list.sh"
rc=$(inspection_run "$G")
if [ "$rc" = 0 ] && ! grep -q 'stage=test-time' "$TU/out"; then pass "inspection: mutant (undefined profile not listed) is green, so the undefined-profile case would turn red"; else fail "inspection: mutant 2 had no effect (rc $rc)"; fi
mv "$TU/scripts/lib.orig" "$TU/scripts/lib_gates_list.sh"
# mutants of the new cases: the rc of a profile step swallowed (M1), the gates-skipped lines left out of the block (M6)
cp "$TU/scripts/lib_gates_list.sh" "$TU/scripts/lib.orig"
sed -i 's|step "test-\$p" error bash "\$here/test-gate.sh"|step "test-$p" error bash -c '"'"'"$@"; true'"'"' _ bash "$here/test-gate.sh"|' "$TU/scripts/lib_gates_list.sh"
cmp -s "$TU/scripts/lib.orig" "$TU/scripts/lib_gates_list.sh" && fail "inspection: mutant M1 not applied"
if red_profile_ok "$G"; then fail "inspection: MUTANT (rc of a profile step swallowed) SURVIVED"; else pass "inspection: mutant (rc of a profile step swallowed) turns the red-profile case red"; fi
cp "$TU/scripts/lib.orig" "$TU/scripts/lib_gates_list.sh"
sed -i "/^gates_inspection_block/,/^}/s|'\\^gates-skipped: '|'^gates-skippedX: '|" "$TU/scripts/lib_gates_list.sh"
cmp -s "$TU/scripts/lib.orig" "$TU/scripts/lib_gates_list.sh" && fail "inspection: mutant M6 not applied"
if skipped_ok "$G"; then fail "inspection: MUTANT (gates-skipped not in the block) SURVIVED"; else pass "inspection: mutant (gates-skipped not in the block) turns the skipped case red"; fi
mv "$TU/scripts/lib.orig" "$TU/scripts/lib_gates_list.sh"
# library mode (no tracked Cargo.lock, no binary target): the profile steps run WITHOUT --locked (test-gate.sh drops it, FS_GATES_LOCK_MODE), the locked mode keeps it
inspection_run "$G" >/dev/null
if grep 'cargo nextest run .*--profile' "$TU/cargo.log" | grep -q -- '--locked' && ! grep -q 'LIBRARY MODE' "$TU/out"; then pass "inspection: locked mode: the profile steps keep --locked"; else fail "inspection: locked mode must keep --locked on the profile steps"; fi
# (RUSTUP_TOOLCHAIN of the fixture names a toolchain that does not exist: the real cargo must not see it) a REAL library crate with an integration test (tests/*.rs is a target with crate_types bin; the bug of b84ef681 called such a repo a program): `cargo metadata` goes to the real cargo, the rest stays the stub
sed -i "2i [ \"\$1\" = metadata ] \&\& exec env -u RUSTUP_TOOLCHAIN $REAL_CARGO \"\$@\"" "$TU/bin/cargo"
mkdir -p "$TU/root/tests"; printf '#[test]\nfn t() {}\n' > "$TU/root/tests/t.rs"
rm -f "$TU/root/Cargo.lock"; printf '[package]\nname = "demo"\nversion = "0.1.0"\nedition = "2021"\n' > "$TU/root/Cargo.toml"; git -C "$TU/root" add -A; git -C "$TU/root" -c user.name=t -c user.email=t@t commit -qm lib
inspection_run "$G" >/dev/null
if grep -q 'LIBRARY MODE' "$TU/out" && [ "$(grep -c 'cargo nextest run .*--profile' "$TU/cargo.log")" -ge 4 ] && ! grep 'cargo nextest run' "$TU/cargo.log" | grep -q -- '--locked'; then pass "inspection: library with tests/*.rs and no lock = library mode, the test-<profile> steps run without --locked"; else fail "inspection: library mode must run the profile steps without --locked"; fi
