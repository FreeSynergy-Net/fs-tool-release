#!/usr/bin/env bash
# Pattern: none (test).
# Self test of the DOCS-ONLY mode of scripts/gates.sh (order of the strategy, 23.12.2026): a repo with only text (README, CHECKLIST, licences; NO Cargo.toml, NO scaffold.toml, NO commands.toml, no .rs anywhere)
# is green, says "docs-only: cargo gates skipped" (log, Beleg, run summary), runs identity, rust-rules, lock and files, and never calls cargo. A repo with code but no root Cargo.toml is RED, a Cargo.toml or Cargo.lock
# hidden below the root is RED, and a repo that gains a Cargo.toml gets every Cargo gate (no docs-only step). Mutants of gates.sh must each turn a case red.
#   bash scripts/test_gates_docs_only.sh
set -uo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
mkdir -p "$here/../.test-tmp"; tmp="$(TMPDIR="${TEST_TMPDIR:-$here/../.test-tmp}" mktemp -d)"  # never /tmp (RAM, rule [PLATTE])
trap '[ -n "${KEEP:-}" ] || { rm -rf "$tmp"; rmdir "$here/../.test-tmp" 2>/dev/null; }' EXIT
fails=0
ok() { echo "ok   $1"; }
bad() { echo "FAIL $1"; fails=$((fails + 1)); }
chk() { local name="$1"; shift; if "$@"; then ok "$name"; else bad "$name"; fi; }
export GIT_AUTHOR_NAME=t GIT_AUTHOR_EMAIL=t@t GIT_COMMITTER_NAME=t GIT_COMMITTER_EMAIL=t@t
export BLINC_TODAY=2026-11-12  # a fixed test day: the Blinc approvals and the old URL have real expiry days, the fixture repos must not turn red with the calendar
unset CI CARGO_TERM_COLOR FS_GATES_SKIP_TEST
export TMPDIR_GATES="$tmp" PYTHONDONTWRITEBYTECODE=1
mkdir -p "$tmp/bin"
printf '#!/usr/bin/env bash\necho "cargo $*" >>"$STUBLOG"\n[ "$1" = nextest ] && [ "$2" = --version ] && echo "cargo-nextest 0.9.151 (stub)"\nexit 0\n' >"$tmp/bin/cargo"
printf '#!/usr/bin/env bash\necho rustc-stub\n' >"$tmp/bin/rustc"; chmod +x "$tmp/bin/cargo" "$tmp/bin/rustc"
export STUBLOG="$tmp/cargo.log"
# mkrepo <dir> <gates.sh to copy or empty>: a repo with its own copy of the scripts (no fs-release tag is pinned), identity base = HEAD
mkrepo() {
  rm -rf "$1"; mkdir -p "$1/configs"; cp -r "$here" "$1/scripts"; cp "$here/../configs/nextest.toml" "$1/configs/"; rm -rf "$1/scripts/__pycache__" "$1/scripts/typing-test"; : # the helper crate of fs-release is not part of a data repo
  printf '#!/usr/bin/env bash\nexit 0\n' >"$1/scripts/licence-gate.sh"; cp "$1/scripts/licence-gate.sh" "$1/scripts/doors-gate.sh"; cp "$1/scripts/licence-gate.sh" "$1/scripts/bin-build-gate.sh"; cp "$1/scripts/licence-gate.sh" "$1/scripts/test-cfg-gate.sh"; printf '#!/usr/bin/env bash\necho "commands-gate called" >>"$STUBLOG"\nexit 0\n' >"$1/scripts/commands-gate.sh"; echo 1.0.0 >"$1/RUST_VERSION"
  [ -z "${2:-}" ] || cp "$2" "$1/scripts/gates.sh"
  git init -q -b main "$1"; echo "__pycache__/" >"$1/.gitignore"
}
commit() { git -C "$1" add -A; git -C "$1" commit -qm one; git -C "$1" config --local freesynergy.identity-test-base HEAD; }
datarepo() { mkrepo "$1" "${2:-}"; printf 'schema = 2\n\n[program]\nname = "leer"\nversion = "0.0.1"\n' >"$1/scaffold.toml"; commit "$1"; }
run() { : >"$STUBLOG"; env LC_ALL=C.UTF-8 PATH="$tmp/bin:$PATH" CI=true FS_GATES_FEHLERLISTE_DIR="$tmp/lists" bash "$1/scripts/gates.sh" "$1" >"$tmp/o.txt" 2>&1; }
docsrepo() { mkrepo "$1" "${2:-}"; printf 'a\n' >"$1/LICENSE-APACHE"; printf 'm\n' >"$1/LICENSE-MIT"; printf '# x\n' >"$1/README.md"; printf '# card\n' >"$1/CHECKLIST.md"; commit "$1"; }

# 1. a docs-only repo: green, says so, cargo never called
d="$tmp/docs"; docsrepo "$d"; export GITHUB_STEP_SUMMARY="$tmp/summary.md"; : >"$GITHUB_STEP_SUMMARY"; run "$d"; rc=$?
chk "docs-only repo: gates rc 0" [ "$rc" -eq 0 ]
chk "docs-only repo: says 'docs-only: cargo gates skipped'" grep -q 'docs-only: cargo gates skipped' "$tmp/o.txt"
chk "docs-only repo: the run summary says it" grep -q '^docs-only: cargo gates skipped$' "$GITHUB_STEP_SUMMARY"
chk "docs-only repo: identity, docs-only, rust-rules, lock, files ran with rc=0" bash -c "for g in identity docs-only rust-rules lock files; do grep -q \"^gate \$g: rc=0\" '$tmp/o.txt' || exit 1; done"
chk "docs-only repo: no Cargo gate has an rc line" bash -c "! grep -qE '^gate (fmt|clippy|test|doctest|licence|doors|bin-build): ' '$tmp/o.txt'"
chk "docs-only repo: the Beleg lists fmt, clippy, test, licence as NICHT gelaufen" bash -c "for g in fmt clippy test licence; do grep -q \"NICHT gelaufen: \$g (Cargo gate, docs-only\" '$tmp/o.txt' || exit 1; done"
chk "docs-only repo: cargo was never called" bash -c "[ ! -s '$STUBLOG' ]"
unset GITHUB_STEP_SUMMARY

# 1b. no licence file: RED (the licence gate cannot run without a manifest, so the files are required)
for lic in LICENSE-APACHE LICENSE-MIT; do
  n="$tmp/nolic"; docsrepo "$n"; git -C "$n" rm -q "$lic"; git -C "$n" commit -qm nolic; git -C "$n" config --local freesynergy.identity-test-base HEAD; run "$n"; rc=$?
  chk "docs-only without $lic: gates rc 1, named" bash -c "[ $rc -eq 1 ] && grep -q 'without a tracked $lic' '$tmp/o.txt'"
done

# 2. code without a root Cargo.toml is RED (the manifest cannot be lost to switch the gates off)
c="$tmp/code"; docsrepo "$c"; printf 'pub fn x() {}\n' >"$c/lib.rs"; commit "$c"; run "$c"; rc=$?
chk "code but no Cargo.toml: gates rc 1" [ "$rc" -eq 1 ]
chk "code but no Cargo.toml: not docs-only (no skip line)" bash -c "! grep -q 'docs-only: cargo gates skipped' '$tmp/o.txt'"
h="$tmp/hidden"; docsrepo "$h"; mkdir -p "$h/sub"; printf '[package]\nname = "x"\nversion = "0.1.0"\n' >"$h/sub/Cargo.toml"; commit "$h"; run "$h"; rc=$?
chk "Cargo.toml below the root: gates rc 1" [ "$rc" -eq 1 ]
k="$tmp/lock"; docsrepo "$k"; printf '# lock\n' >"$k/Cargo.lock"; commit "$k"; run "$k"; rc=$?
chk "Cargo.lock only: gates rc 1" [ "$rc" -eq 1 ]

# 3. a repo that gains a Cargo.toml gets every Cargo gate, no docs-only step
g="$tmp/gain"; docsrepo "$g"; printf '[package]\nname = "x"\nversion = "0.1.0"\n' >"$g/Cargo.toml"; commit "$g"; run "$g"; rc=$?
chk "gained Cargo.toml: gates rc 0" [ "$rc" -eq 0 ]
chk "gained Cargo.toml: fmt, clippy, test, doctest, licence ran" bash -c "for x in fmt clippy test doctest licence doors; do grep -q \"^gate \$x: rc=0\" '$tmp/o.txt' || exit 1; done"
chk "gained Cargo.toml: no docs-only step, no skip line" bash -c "! grep -qE 'docs-only' '$tmp/o.txt'"

# 4. broken git listing is never docs-only
f="$tmp/gitfail"; docsrepo "$f"; printf 'garbage' >"$f/.git/index"; run "$f"; rc=$?
chk "git ls-files fails: rc 1 and no skip line" bash -c "[ $rc -ne 0 ] && ! grep -q 'docs-only: cargo gates skipped' '$tmp/o.txt'"

# mutants of gates.sh: each must turn a case red
mutant() { # <name> <sed -E expression>
  sed -E "$2" "$here/gates.sh" >"$tmp/m.sh"
  if cmp -s "$tmp/m.sh" "$here/gates.sh"; then bad "mutant '$1' changed nothing (NOT APPLIED)"; return; fi
  local m="$tmp/mut"; docsrepo "$m" "$tmp/m.sh"; run "$m"; rc=$?
  { [ "$rc" -ne 0 ] || grep -q "^gate fmt: " "$tmp/o.txt" || ! grep -q 'docs-only: cargo gates skipped' "$tmp/o.txt" || [ -s "$STUBLOG" ]; } && ok "mutant '$1' is red" || bad "mutant '$1' SURVIVES"
}
mutant "docs-only never entered" 's/then data_mode=1; fi$/then true; fi/'
mutant "no announcement step" 's/^    step docs-only error gates_docs_only_check "\$root"$/    true/'
mutant "docs-only branch removed" 's/^  elif \[ ! -f Cargo.toml \]; then$/  elif false; then/'
# the code case must also be red under a mutant that skips the check
mutant_code() {
  sed -E 's/^    step docs-only error gates_docs_only_check "\$root"$/    true/; s/found_rs="\$\(gates_rust_files "\$root"\)" \&\& \[ -z "\$found_rs" \]; then data_mode=1$/true; then data_mode=1/' "$here/gates.sh" >"$tmp/mc.sh"
  local m="$tmp/mutc"; docsrepo "$m" "$tmp/mc.sh"; printf 'pub fn x() {}\n' >"$m/lib.rs"; commit "$m"; run "$m"; rc=$?
  if [ "$rc" -eq 0 ]; then ok "mutant 'no code check' lets code through (the real case above is red)"; else bad "mutant 'no code check' SURVIVES (still red)"; fi
}
mutant_code
echo
if [ "$fails" = 0 ]; then echo "test_gates_docs_only: all ok"; else echo "test_gates_docs_only: $fails failures"; exit 1; fi
