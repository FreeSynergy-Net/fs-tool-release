#!/usr/bin/env bash
# Pattern: none. Self test of scripts/test-cfg-gate.sh (per-repo test cfg) with a STUB cargo: a listed repo gets `--cfg <name>` appended to RUSTFLAGS (after a RUSTFLAGS it already carries), its own
# target dir and FS_TEST_CFG in the test and in the clippy leg; an unlisted repo and a tag run are skipped with a `gates-skipped:` line; a bad data file, CARGO_ENCODED_RUSTFLAGS and an unknown option are refused.
#   bash scripts/test_test_cfg_gate.sh
set -uo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
t="$(mktemp -d "${RUNNER_TEMP:-${FS_TEST_CFG_DIR:-/srv/FreeSynergy/.scratch}}/test-cfg.XXXXXX")"; trap 'rm -rf "$t"' EXIT
mkdir -p "$t/bin" "$t/repo"
cat > "$t/bin/cargo" <<'STUB'
#!/usr/bin/env bash
if [ "$1" = nextest ] && [ "$2" = --version ]; then echo "cargo-nextest 0.9.151 (stub)"; exit 0; fi
echo "STUB-CARGO RUSTFLAGS=[${RUSTFLAGS:-}] TARGET=[${CARGO_TARGET_DIR:-}] CFG=[${FS_TEST_CFG:-}] $*"
STUB
chmod +x "$t/bin/cargo"
cat > "$t/data.toml" <<'T'
[[cfg]]
name = "fs_os_fake"
repos = ["FreeSynergy-Net/fs-core-os", "FreeSynergy-Net/fs-os-linux"]
T
fails=0
ok() { echo "ok   $1"; }
bad() { echo "FAIL $1"; fails=$((fails + 1)); }
# run <env assignments...> -- <gate args>: sets out and rc
run() { local e=(); while [ "$1" != -- ]; do e+=("$1"); shift; done; shift; out="$(cd "$t/repo" && env -u GITHUB_REF -u GITHUB_REPOSITORY -u RUSTFLAGS -u CARGO_ENCODED_RUSTFLAGS PATH="$t/bin:$PATH" RUNNER_TEMP="$t/run" "${e[@]}" bash "$here/test-cfg-gate.sh" "$@" 2>&1)"; rc=$?; }

run -- test "$t/repo" --repo FreeSynergy-Net/fs-core-os --data "$t/data.toml" -- --workspace --all-features --locked
if [ "$rc" -eq 0 ] && grep -q 'STUB-CARGO RUSTFLAGS=\[--cfg fs_os_fake\] TARGET=\['"$t"'/run/target-cfg-fs_os_fake\] CFG=\[fs_os_fake\] nextest run' <<<"$out"; then ok "test leg: cfg appended, own target dir, FS_TEST_CFG set"; else bad "test leg (rc $rc): $out"; fi
run -- test "$t/repo" --repo FreeSynergy-Net/fs-os-linux --data "$t/data.toml" -- --workspace
if [ "$rc" -eq 0 ] && grep -q 'CFG=\[fs_os_fake\]' <<<"$out"; then ok "a second listed repo is switched on"; else bad "second repo (rc $rc): $out"; fi
run -- clippy "$t/repo" --repo FreeSynergy-Net/fs-core-os --data "$t/data.toml" -- --workspace --all-targets -- -D warnings
if [ "$rc" -eq 0 ] && grep -q 'STUB-CARGO RUSTFLAGS=\[--cfg fs_os_fake\].*clippy --workspace --all-targets -- -D warnings' <<<"$out"; then ok "clippy leg: same cfg"; else bad "clippy leg (rc $rc): $out"; fi
run RUSTFLAGS="-C debuginfo=0" -- test "$t/repo" --repo FreeSynergy-Net/fs-core-os --data "$t/data.toml" -- --workspace
if grep -q 'RUSTFLAGS=\[-C debuginfo=0 --cfg fs_os_fake\]' <<<"$out"; then ok "a RUSTFLAGS the caller carries stays, the cfg comes after it"; else bad "existing RUSTFLAGS (rc $rc): $out"; fi
run -- test "$t/repo" --repo FreeSynergy-Net/fs-other --data "$t/data.toml" -- --workspace
if [ "$rc" -eq 0 ] && grep -q 'test-cfg gate: nothing to run, test-cfg (repo FreeSynergy-Net/fs-other is not listed' <<<"$out" && ! grep -q 'STUB-CARGO' <<<"$out"; then ok "unlisted repo: skipped, nothing runs"; else bad "unlisted repo (rc $rc): $out"; fi
run GITHUB_REF=refs/tags/v0.1.0 -- test "$t/repo" --repo FreeSynergy-Net/fs-core-os --data "$t/data.toml" -- --workspace
if [ "$rc" -eq 0 ] && grep -q 'test-cfg gate: nothing to run, test-cfg (tag run' <<<"$out" && ! grep -q 'STUB-CARGO' <<<"$out"; then ok "tag run: skipped, the cfg is never on in a release leg"; else bad "tag run (rc $rc): $out"; fi
run GITHUB_REPOSITORY=FreeSynergy-Net/fs-core-os -- test "$t/repo" --data "$t/data.toml" -- --workspace
if [ "$rc" -eq 0 ] && grep -q 'CFG=\[fs_os_fake\]' <<<"$out"; then ok "the repo is read from GITHUB_REPOSITORY"; else bad "GITHUB_REPOSITORY (rc $rc): $out"; fi
run CARGO_ENCODED_RUSTFLAGS="-Cdebuginfo=0" -- test "$t/repo" --repo FreeSynergy-Net/fs-core-os --data "$t/data.toml" -- --workspace
if [ "$rc" -eq 2 ] && ! grep -q 'STUB-CARGO' <<<"$out"; then ok "CARGO_ENCODED_RUSTFLAGS is refused"; else bad "encoded flags (rc $rc): $out"; fi
for evil in 'Fs_os_fake' 'fs os' 'fs_os_fake --cap-lints allow' '-C linker=x' '1abc'; do
  printf '[[cfg]]\nname = "%s"\nrepos = ["FreeSynergy-Net/fs-core-os"]\n' "$evil" > "$t/bad.toml"
  run -- test "$t/repo" --repo FreeSynergy-Net/fs-core-os --data "$t/bad.toml" -- --workspace
  if [ "$rc" -eq 2 ] && ! grep -q 'STUB-CARGO' <<<"$out"; then ok "refused name: '$evil'"; else bad "name '$evil' not refused (rc $rc): $out"; fi
done
printf '[[cfg]]\nname = "fs_os_fake"\nrepos = []\n[[cfg]]\nname = "fs_os_fake"\nrepos = []\n' > "$t/dup.toml"
run -- test "$t/repo" --repo FreeSynergy-Net/fs-core-os --data "$t/dup.toml" -- --workspace
if [ "$rc" -eq 2 ]; then ok "a repeated name is refused"; else bad "repeated name (rc $rc): $out"; fi
run -- test "$t/repo" --repo FreeSynergy-Net/fs-core-os --data "$t/missing.toml" -- --workspace
if [ "$rc" -eq 2 ]; then ok "a missing data file is refused"; else bad "missing data (rc $rc): $out"; fi
run -- test "$t/repo" --evil x -- --workspace
if [ "$rc" -eq 2 ]; then ok "an unknown option is refused"; else bad "unknown option (rc $rc): $out"; fi
run -- bogus "$t/repo" -- --workspace
if [ "$rc" -eq 2 ]; then ok "an unknown mode is refused"; else bad "unknown mode (rc $rc): $out"; fi
run -- test "$t/repo" --repo FreeSynergy-Net/fs-core-os --data "$t/data.toml" -- --workspace
printf '%s\n' "$out" | grep -q 'NOT RUN' && bad "RUNNER_TEMP given must run" || ok "RUNNER_TEMP given: runs"
out="$(cd "$t/repo" && env -u RUNNER_TEMP -u FS_TEST_CFG_DIR PATH="$t/bin:$PATH" bash "$here/test-cfg-gate.sh" test "$t/repo" --repo FreeSynergy-Net/fs-core-os --data "$t/data.toml" -- --workspace 2>&1)"; rc=$?
if [ "$rc" -eq 64 ]; then ok "no folder for the own target dir: NOT RUN (64), never /tmp"; else bad "no folder (rc $rc): $out"; fi
# the shipped data parses and names the three repos
out="$(cd "$t/repo" && env -u GITHUB_REF -u RUSTFLAGS PATH="$t/bin:$PATH" RUNNER_TEMP="$t/run" bash "$here/test-cfg-gate.sh" test "$t/repo" --repo FreeSynergy-Net/fs-os-unix -- --workspace 2>&1)"; rc=$?
if [ "$rc" -eq 0 ] && grep -q 'CFG=\[fs_os_fake\]' <<<"$out"; then ok "shipped data/test-cfg.toml lists fs-os-unix"; else bad "shipped data (rc $rc): $out"; fi
if [ "$fails" -eq 0 ]; then echo "test_test_cfg_gate: all ok"; else echo "test_test_cfg_gate: $fails FAILED"; exit 1; fi
