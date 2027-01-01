#!/usr/bin/env bash
# Pattern: none (test).
# Self test of the library mode of scripts/gates.sh (workflow workflow-maintenance + bibliothek-fassung): a repo WITHOUT a tracked Cargo.lock and without a binary target is a library: every cargo call runs without
# --locked, the lock gate checks no file, and the step `sources` (fs-ci check-sources --kind library --mode block) is mandatory. Everything else keeps --locked: a committed lock, a program without its lock.
# A STUB cargo logs every call. Cases: (a) lock committed -> --locked, no step sources; (b) no lock -> no --locked anywhere, step sources ran; (c) a library with a git source on an own repo -> red (the REAL
# fs-release binary); (d) a program without its lock -> --locked, red lock gate as before; the untracked lock case; --library; mutants of gates.sh and of the detection.
#   bash scripts/test_gates_library_mode.sh        (builds target/debug/fs-ci when FS_CI_REAL is not set)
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
unset CI GITHUB_ACTIONS FS_CI_BIN CARGO_TERM_COLOR FS_GATES_SKIP_TEST FS_GATES_LIBRARY FS_GATES_LOCK_MODE FS_GATES_ALLOW_SOURCES
export TMPDIR_GATES="$tmp" PYTHONDONTWRITEBYTECODE=1
real="${FS_CI_REAL:-$here/../target/debug/fs-ci}"
[ -x "$real" ] || { (cd "$here/.." && cargo build --locked --quiet -p fs-tool-ci) || true; }
[ -x "$real" ] || { echo "FAIL the real fs-ci binary is missing ($real): build it first (cargo build -p fs-tool-ci)"; exit 1; }
realcargo="$(command -v cargo)"
mkdir -p "$tmp/bin"
{ printf '#!/usr/bin/env bash\nif [ "$1" = metadata ]; then exec env -u RUSTUP_TOOLCHAIN %s "$@"; fi\n' "$realcargo"
  printf 'echo "cargo $*" >>"$STUBLOG"\n[ "$1" = nextest ] && [ "$2" = --version ] && echo "cargo-nextest 0.9.151 (stub)"\n[ "$1" = package ] && exit "${STUB_PACKAGE_RC:-0}"\n[ "$1" = clippy ] && [ ! -e Cargo.lock ] && echo "version = 4" >Cargo.lock\n[ "$1" = generate-lockfile ] && [ ! -e Cargo.lock ] && echo "version = 4" >Cargo.lock\nexit 0\n'; } >"$tmp/bin/cargo"
printf '#!/usr/bin/env bash\necho rustc-stub\n' >"$tmp/bin/rustc"
printf '#!/usr/bin/env bash\necho "fs-ci $*" >>"$STUBLOG"\nexit "${STUB_SOURCES_RC:-0}"\n' >"$tmp/bin/fs-release-stub"
chmod +x "$tmp/bin/cargo" "$tmp/bin/rustc" "$tmp/bin/fs-release-stub"
export STUBLOG="$tmp/cargo.log"
mkrepo() { # <dir> <gates.sh to copy or empty> <lib_gates_list.sh to copy or empty> <lock-mode.sh to copy or empty>
  rm -rf "$1"; mkdir -p "$1/configs"; cp -r "$here" "$1/scripts"; cp "$here/../configs/nextest.toml" "$1/configs/"; rm -rf "$1/scripts/__pycache__" "$1/scripts/typing-test"
  printf '#!/usr/bin/env bash\nexit 0\n' >"$1/scripts/licence-gate.sh"; cp "$1/scripts/licence-gate.sh" "$1/scripts/doors-gate.sh"; cp "$1/scripts/licence-gate.sh" "$1/scripts/bin-build-gate.sh"; cp "$1/scripts/licence-gate.sh" "$1/scripts/test-cfg-gate.sh"; echo 1.0.0 >"$1/RUST_VERSION"
  [ -z "${2:-}" ] || cp "$2" "$1/scripts/gates.sh"
  [ -z "${3:-}" ] || cp "$3" "$1/scripts/lib_gates_list.sh"
  [ -z "${4:-}" ] || cp "$4" "$1/scripts/lock-mode.sh"
  git init -q -b main "$1"; echo "__pycache__/" >"$1/.gitignore"
}
commit() { git -C "$1" add -A; git -C "$1" commit -qm one; git -C "$1" config --local freesynergy.identity-test-base HEAD; }
libsrc() { mkdir -p "$1/src"; printf '[workspace]\n[package]\nname = "x"\nversion = "0.1.0"\nedition = "2021"\npublish = ["freesynergy"]\n' >"$1/Cargo.toml"; printf '//! Pattern: none (test).\n' >"$1/src/lib.rs"; }
run() { : >"$STUBLOG"; env LC_ALL=C.UTF-8 PATH="$tmp/bin:$PATH" CI=true FS_CI_BIN="${BIN-$tmp/bin/fs-release-stub}" FS_GATES_FEHLERLISTE_DIR="$tmp/lists" bash "$1/scripts/gates.sh" "$1" "${@:2}" >"$tmp/o.txt" 2>&1; }
cargo_lines() { grep -E '^cargo (clippy|nextest run|test|metadata|check)' "$STUBLOG"; }
no_locked() { ! cargo_lines | grep -q -- '--locked'; }
all_locked() { cargo_lines | grep -E "^cargo (clippy|nextest run|test)" | grep -q -- "--locked" && ! { cargo_lines | grep -E "^cargo (clippy|nextest run|test)" | grep -vq -- "--locked"; }; }

# (a) library WITH a committed lock: everything stays --locked, no library mode, no step sources
a="$tmp/a"; mkrepo "$a"; libsrc "$a"; printf 'version = 4\n' >"$a/Cargo.lock"; commit "$a"; run "$a"; rc=$?
chk "(a) lock committed: gates rc 0" [ "$rc" -eq 0 ]
chk "(a) lock committed: clippy, nextest, doc tests ran WITH --locked, none without" all_locked
chk "(a) lock committed: no library mode line, no step sources" bash -c "! grep -qE 'LIBRARY MODE|^gate sources:|^gate package-line:' '$tmp/o.txt'"
chk "(a) lock committed: fs-ci check-sources was not called" bash -c "! grep -q '^fs-ci' '$STUBLOG'"

# (b) library WITHOUT a lock: no --locked on any cargo call, lock gate skipped, step sources ran with --kind library --mode block
b="$tmp/b"; mkrepo "$b"; libsrc "$b"; commit "$b"; run "$b"; rc=$?
chk "(b) no lock: gates rc 0" [ "$rc" -eq 0 ]
chk "(b) no lock: the output says LIBRARY MODE" grep -q 'LIBRARY MODE' "$tmp/o.txt"
chk "(b) no lock: cargo clippy, nextest run, test --doc were called and none carries --locked" bash -c "$(declare -f cargo_lines no_locked); STUBLOG='$STUBLOG'; grep -q '^cargo clippy' '$STUBLOG' && grep -q '^cargo nextest run' '$STUBLOG' && grep -q '^cargo test --doc' '$STUBLOG' && no_locked"
chk "(b) no lock: the lock gate checked no file" grep -q 'lock check skipped (library mode' "$tmp/o.txt"
chk "(b) no lock: step sources ran green and called check-sources --kind library --mode block" bash -c "grep -q '^gate sources: rc=0' '$tmp/o.txt' && grep -q '^fs-ci check-sources .* --kind library --mode block' '$STUBLOG'"
chk "(b) no lock: step package-line ran green and called cargo package --no-verify -p x --allow-dirty (one call, the publish.rs form)" bash -c "grep -q '^gate package-line: rc=0' '$tmp/o.txt' && grep -qE '^cargo package --no-verify -p x --allow-dirty --target-dir ' '$STUBLOG' && [ \$(grep -c '^cargo package' '$STUBLOG') -eq 1 ]"
chk "(b) no lock: the tree is unchanged (no Cargo.lock left behind)" bash -c "[ -z \"\$(git -C '$b' status --porcelain --untracked-files=all)\" ]"
STUB_SOURCES_RC=1 run "$b"; rc=$?
chk "(b) check-sources red: gates red, step sources rc=1 (a missing or red step is red)" bash -c "[ $rc -eq 1 ] && grep -q '^gate sources: rc=1' '$tmp/o.txt'"
chk "(b) the nachpruefung list of a red step carries no --locked either" bash -c "! grep -h 'recheck' '$tmp'/lists/* 2>/dev/null | grep -q -- '--locked'"
BIN="$tmp/bin/does-not-exist" run "$b"; rc=$?
chk "(b) check-sources binary missing: red, never skipped" bash -c "[ $rc -eq 1 ] && grep -q '^gate sources: rc=' '$tmp/o.txt' && ! grep -q '^gate sources: rc=0' '$tmp/o.txt'"

# (c) a library whose Cargo.toml takes an own crate by git: the REAL fs-ci says red
c="$tmp/c"; mkrepo "$c"; libsrc "$c"; printf '\n[dependencies]\nfs-types = { git = "https://github.com/FreeSynergy-Net/fs-types", rev = "ddd9e136" }\n' >>"$c/Cargo.toml"; commit "$c"; BIN="$real" run "$c"; rc=$?
chk "(c) git source on an own repo: gates rc 1" [ "$rc" -eq 1 ]
chk "(c) git source on an own repo: step sources is red and names the finding" bash -c "grep -q '^gate sources: rc=1' '$tmp/o.txt' && grep -q 'fs-types' '$tmp/o.txt'"
c2="$tmp/c2"; mkrepo "$c2"; libsrc "$c2"; commit "$c2"; BIN="$real" run "$c2"; rc=$?
chk "(c) the same library without that dependency: step sources green with the real binary" bash -c "[ $rc -eq 0 ] && grep -q '^gate sources: rc=0' '$tmp/o.txt'"

# (c2) package-line: no publishable package = skipped with a line (never "ran"); publish = false is left out; a package without the field is still LISTED (the call must show the overlay error before the tag)
c3="$tmp/c3"; mkrepo "$c3"; libsrc "$c3"; sed -i 's/publish = \["freesynergy"\]/publish = false/' "$c3/Cargo.toml"; commit "$c3"; run "$c3"; rc=$?
chk "(c2) publish = false only: package-line skipped with a gates-skipped line, no cargo package, gates rc 0" bash -c "[ $rc -eq 0 ] && grep -q '^gates-skipped: package-line' '$tmp/o.txt' && ! grep -q '^cargo package' '$STUBLOG'"
c4="$tmp/c4"; mkrepo "$c4"; libsrc "$c4"; sed -i '/^publish = /d' "$c4/Cargo.toml"; commit "$c4"; run "$c4"
chk "(c2) no publish field: package x is still in the cargo package call" grep -q '^cargo package --no-verify -p x ' "$STUBLOG"
STUB_PACKAGE_RC=1 run "$b"; rc=$?
chk "(c2) cargo package fails (no matching package): step package-line red, gates red" bash -c "[ $rc -eq 1 ] && grep -q '^gate package-line: rc=1' '$tmp/o.txt'"

# (d) a PROGRAM without its lock: stays locked and red (the risk of the mode: a program that forgot its lock must not become loose)
for kind in src-main src-bin bin-table; do
  d="$tmp/d-$kind"; mkrepo "$d"; libsrc "$d"
  case "$kind" in
    src-main) printf 'fn main() {}\n' >"$d/src/main.rs" ;;
    src-bin) mkdir -p "$d/src/bin"; printf 'fn main() {}\n' >"$d/src/bin/t.rs" ;;
    bin-table) printf '\n[[bin]]\nname = "t"\npath = "t.rs"\n' >>"$d/Cargo.toml" ;;
  esac
  commit "$d"; run "$d"; rc=$?
  chk "(d $kind) program without a lock: cargo keeps --locked, no library mode, no step sources" bash -c "$(declare -f cargo_lines all_locked); STUBLOG='$STUBLOG'; all_locked && ! grep -qE 'LIBRARY MODE|^gate sources:|^gate package-line:' '$tmp/o.txt'"
done
# the real lock gate of a program without a lock stays red in CI because cargo --locked refuses: shown by the mode line the helper prints
chk "(d) gates_lock_mode says program-without-lock" bash -c "source '$here/lib_gates_list.sh'; [ \"\$(gates_lock_mode '$tmp/d-src-main')\" = 'locked program-without-lock' ]"

# (e) an UNTRACKED lock file (it exists, is not committed): still library mode (the mode comes from git ls-files, not from the file); and the file stays as it was
e="$tmp/e"; mkrepo "$e"; libsrc "$e"; commit "$e"; printf 'version = 4\n' >"$e/Cargo.lock"; echo "Cargo.lock" >>"$e/.gitignore"; git -C "$e" add .gitignore; git -C "$e" commit -qm ign; git -C "$e" config --local freesynergy.identity-test-base HEAD; run "$e"; rc=$?
chk "(e) untracked lock: LIBRARY MODE, no --locked" bash -c "$(declare -f cargo_lines no_locked); STUBLOG='$STUBLOG'; grep -q 'LIBRARY MODE' '$tmp/o.txt' && no_locked"
chk "(e) untracked lock: the file the caller had is not deleted" test -f "$e/Cargo.lock"
# no manifest in the root: never library mode
chk "no Cargo.toml in the root: locked" bash -c "source '$here/lib_gates_list.sh'; [ \"\$(gates_lock_mode '$tmp/e/src')\" = 'locked no-manifest' ]"

# --library (and FS_GATES_LIBRARY=1) DEMAND the mode: red for a repo with a lock or a program, green for a library without a lock
run "$a" --library; rc=$?
chk "--library on a repo with a committed lock: red, says so" bash -c "[ $rc -eq 1 ] && grep -q -- '--library was asked for' '$tmp/o.txt'"
run "$tmp/d-src-main" --library; rc=$?
chk "--library on a program: red" [ "$rc" -eq 1 ]
run "$b" --library; rc=$?
chk "--library on a library without a lock: green, library mode" bash -c "[ $rc -eq 0 ] && grep -q 'LIBRARY MODE' '$tmp/o.txt'"
FS_GATES_LIBRARY=1 run "$a"; rc=$?
chk "FS_GATES_LIBRARY=1 on a repo with a committed lock: red" [ "$rc" -eq 1 ]
# a value of FS_GATES_LOCK_MODE from outside never loosens a repo with a lock
FS_GATES_LOCK_MODE=library run "$a"; rc=$?
chk "FS_GATES_LOCK_MODE=library from outside + committed lock: still --locked" bash -c "$(declare -f cargo_lines all_locked); STUBLOG='$STUBLOG'; all_locked"

# the helper scripts on their own
chk "gates-lock.sh: library mode skips, otherwise it runs the checker" bash -c "FS_GATES_LOCK_MODE=library bash '$here/gates-lock.sh' '$b' | grep -q skipped && ! bash '$here/gates-lock.sh' '$b' | grep -q skipped"

# review M5/S1: binary targets in a workspace member, a [[bin]] in a member manifest, other spellings: all stay locked (cargo metadata, no text regex); mutants below
wsrepo() { mkrepo "$1"; mkdir -p "$1/crates/lib/src" "$1/crates/app/src"; printf '[workspace]\nresolver = "2"\nmembers = ["crates/lib", "crates/app"]\n' >"$1/Cargo.toml"
  printf '[package]\nname = "wlib"\nversion = "0.1.0"\nedition = "2021"\n' >"$1/crates/lib/Cargo.toml"; printf '//! Pattern: none (test).\n' >"$1/crates/lib/src/lib.rs"
  printf '[package]\nname = "wapp"\nversion = "0.1.0"\nedition = "2021"\n' >"$1/crates/app/Cargo.toml"; printf '//! Pattern: none (test).\n' >"$1/crates/app/src/lib.rs"; }
w="$tmp/w-lib"; wsrepo "$w"; commit "$w"; run "$w"
chk "workspace of two libraries without a lock: library mode" grep -q 'LIBRARY MODE' "$tmp/o.txt"
w="$tmp/w-main"; wsrepo "$w"; printf 'fn main() {}\n' >"$w/crates/app/src/main.rs"; commit "$w"; run "$w"
chk "workspace member crates/app/src/main.rs, no lock: stays --locked, no library mode" bash -c "$(declare -f cargo_lines all_locked); STUBLOG='$STUBLOG'; all_locked && ! grep -q 'LIBRARY MODE' '$tmp/o.txt'"
w="$tmp/w-bin"; wsrepo "$w"; printf '\n[[bin]]\nname = "t"\npath = "t.rs"\n' >>"$w/crates/app/Cargo.toml"; printf 'fn main() {}\n' >"$w/crates/app/t.rs"; commit "$w"; run "$w"
chk "[[bin]] in crates/app/Cargo.toml, no lock: stays --locked" bash -c "$(declare -f cargo_lines all_locked); STUBLOG='$STUBLOG'; all_locked && ! grep -q 'LIBRARY MODE' '$tmp/o.txt'"
w="$tmp/w-spell"; wsrepo "$w"; printf '\n[[ bin ]]\nname = "t"\npath = "t.rs"\n' >>"$w/crates/app/Cargo.toml"; printf 'fn main() {}\n' >"$w/crates/app/t.rs"; commit "$w"; run "$w"
chk "[[ bin ]] (other spelling) in a member, no lock: stays --locked" bash -c "$(declare -f cargo_lines all_locked); STUBLOG='$STUBLOG'; all_locked && ! grep -q 'LIBRARY MODE' '$tmp/o.txt'"
# fix1 (bug of release b84ef681): a library with tests/*.rs, examples/ and benches/ is a LIBRARY (cargo lists crate_types ["bin"] for those targets, but their kind is test/example/bench)
lt="$tmp/lt"; mkrepo "$lt"; libsrc "$lt"; mkdir -p "$lt/tests" "$lt/examples" "$lt/benches"
printf '//! Pattern: none (test).\n#[test]\nfn t() {}\n' >"$lt/tests/a.rs"; printf '//! Pattern: none (test).\nfn main() {}\n' >"$lt/examples/e.rs"; printf '//! Pattern: none (test).\nfn main() {}\n' >"$lt/benches/b.rs"; commit "$lt"; run "$lt"
chk "(a) library with tests/*.rs + examples/ + benches/, no lock: library mode, no --locked" bash -c "$(declare -f cargo_lines no_locked); STUBLOG='$STUBLOG'; grep -q 'LIBRARY MODE' '$tmp/o.txt' && no_locked"
chk "(a) lock-mode.sh says library for it (real cargo metadata)" bash -c "[ \"\$(bash '$here/lock-mode.sh' '$lt')\" = library ]"
# (d) a workspace of a library and a binary member (publish = false, like fs-types: crates/regenerate): has a binary target, so no lock = locked/red, a TRACKED lock = --locked
w="$tmp/w-pub"; wsrepo "$w"; sed -i 's/^\[package\]$/[package]\npublish = false/' "$w/crates/app/Cargo.toml"; printf 'fn main() {}\n' >"$w/crates/app/src/main.rs"; commit "$w"; run "$w"
chk "(d) workspace lib + publish=false binary member, no lock: stays --locked, no library mode" bash -c "$(declare -f cargo_lines all_locked); STUBLOG='$STUBLOG'; all_locked && ! grep -q 'LIBRARY MODE' '$tmp/o.txt'"
printf 'version = 4\n' >"$w/Cargo.lock"; commit "$w"; run "$w"
chk "(d) the same workspace WITH a tracked lock: --locked on every call" bash -c "$(declare -f cargo_lines all_locked); STUBLOG='$STUBLOG'; all_locked && ! grep -q 'LIBRARY MODE' '$tmp/o.txt'"
# the lock rule is ONE source: the copies in the reusable workflows are the same lines
body() { sed -n '/# lock-mode-begin/,/# lock-mode-end/p' "$1" | sed 's/^[[:space:]]*//'; }
for wf in _windows-check.yml ci.yml; do
  chk "$wf carries the same fs_lock_mode lines as scripts/lock-mode.sh" bash -c "$(declare -f body); [ -n \"\$(body '$here/lock-mode.sh')\" ] && [ \"\$(body '$here/lock-mode.sh')\" = \"\$(body '$here/../.github/workflows/$wf')\" ]"
done
# git failing is rc 2, never library (S11)
printf '#!/usr/bin/env bash\nexit 1\n' >"$tmp/bin/git-fail"; mkdir -p "$tmp/gitfail"; printf '#!/usr/bin/env bash\nexit 1\n' >"$tmp/gitfail/git"; chmod +x "$tmp/gitfail/git"
chk "git failing: lock-mode.sh rc 2, never library" bash -c "out=\"\$(PATH='$tmp/gitfail':\$PATH bash '$here/lock-mode.sh' '$b')\"; rc=\$?; [ \$rc -eq 2 ] && [ \"\$out\" != library ]"
# M2: without FS_CI_BIN (the CI way) fs-ci is built from the action checkout WITH --locked, after a lock for gate 1 was made
BIN="" run "$b"; rc=$?
chk "no FS_CI_BIN: cargo run --locked -p fs-tool-ci check-sources (stub) ran, gate green" bash -c "[ $rc -eq 0 ] && grep -q '^cargo run --locked --quiet -p fs-tool-ci -- check-sources .* --kind library --mode block' '$STUBLOG'"
rm -f "$b/Cargo.lock"; : >"$STUBLOG"; env PATH="$tmp/bin:$PATH" FS_CI_BIN= bash "$here/sources-gate.sh" "$b" >/dev/null 2>&1
chk "gate 1 reads a lock: sources-gate.sh itself runs cargo generate-lockfile before check-sources (not by luck of clippy)" bash -c "grep -n -E '^cargo (generate-lockfile|run)' '$STUBLOG' | head -2 | tr '\n' ' ' | grep -q 'generate-lockfile.*run'"
chk "sources-gate.sh run on its own leaves no Cargo.lock behind (D-S2)" test ! -e "$b/Cargo.lock"
# D-M1: the flag the workflows derive is TESTED: the copied block runs (real cargo) and gives no flag for a library, --locked for a program / a committed lock; every cargo check|clippy|test call carries $LOCK_FLAG
wf_ok() { # <workflow file>: 0 = the copy is the same lines, behaves right and every cargo call that was --locked before carries the flag (ci.yml: only the msrv `cargo check`, its other jobs never had --locked)
  local f="$1" blk pat='cargo (check|clippy|test)'; case "$f" in *ci.yml) pat='cargo check' ;; esac
  [ "$(body "$here/lock-mode.sh")" = "$(body "$f")" ] || return 1
  blk="$tmp/blk.sh"; { echo 'set -uo pipefail'; sed -n '/# lock-mode-begin/,/# lock-mode-end/p' "$f" | sed 's/^[[:space:]]*//'; } >"$blk"
  run_flag() { env -u RUSTUP_TOOLCHAIN bash -c 'source "$1"; fs_lock_flag "$2"' _ "$blk" "$1" 2>/dev/null; }
  [ "$(run_flag "$tmp/b")" = "LOCK_FLAG=" ] || return 2
  [ "$(run_flag "$tmp/lt")" = "LOCK_FLAG=" ] || return 8 # a library with tests/examples/benches
  [ "$(run_flag "$tmp/d-src-main")" = "LOCK_FLAG=--locked" ] || return 3
  [ "$(run_flag "$tmp/a")" = "LOCK_FLAG=--locked" ] || return 4
  grep -qE '^[[:space:]]*fs_lock_flag \. >> "\$GITHUB_ENV"$' "$f" || return 5 # the result reaches the later steps
  local n; n="$(grep -cE "^[[:space:]]*(- run: )?($pat)( |\$)" "$f")"; [ "$n" -ge 1 ] || return 6
  ! grep -E "^[[:space:]]*(- run: )?($pat)( |\$)" "$f" | grep -qv '\$LOCK_FLAG' || return 7
  return 0
}
for wf in _windows-check.yml ci.yml; do chk "$wf: the flag block behaves (library, program, committed lock) and every cargo call carries \$LOCK_FLAG" wf_ok "$here/../.github/workflows/$wf"; done
wf_mutant() { # <name> <file> <sed -E>: the mutated copy must NOT pass wf_ok
  local src="$here/../.github/workflows/$2"; sed -E "$3" "$src" >"$tmp/wfm-$2"
  if cmp -s "$tmp/wfm-$2" "$src"; then bad "workflow mutant '$1' changed nothing (NOT APPLIED)"; return; fi
  if wf_ok "$tmp/wfm-$2"; then bad "workflow mutant '$1' SURVIVES"; else ok "workflow mutant '$1' is red"; fi
}
wf_mutant 'ci.yml: $LOCK_FLAG removed from cargo check' ci.yml 's/cargo check --all-targets \$LOCK_FLAG/cargo check --all-targets/'
wf_mutant 'ci.yml: the --locked branch is empty' ci.yml 's/else echo "LOCK_FLAG=--locked"/else echo "LOCK_FLAG="/'
wf_mutant '_windows-check.yml: condition inverted' _windows-check.yml 's/\[ "\$mode" = library \]/[ "$mode" != library ]/'
wf_mutant '_windows-check.yml: $LOCK_FLAG removed from cargo test' _windows-check.yml 's/ \$LOCK_FLAG "\$\{extra/ "${extra/'
wf_mutant 'ci.yml: result not exported' ci.yml 's/^( *)fs_lock_flag \. >> "\$GITHUB_ENV"/\1fs_lock_flag . >\/dev\/null/'
rm -f "$b/Cargo.lock"
# S6: in GitHub Actions FS_CI_BIN is ignored (a caller env: must not make the step green without a run)
GITHUB_ACTIONS=true run "$b"; rc=$?
chk "GITHUB_ACTIONS: FS_CI_BIN is ignored and said, fs-ci built by cargo run --locked" bash -c "grep -q 'FS_CI_BIN ignored' '$tmp/o.txt' && grep -q '^cargo run --locked' '$STUBLOG' && ! grep -q '^fs-release ' '$STUBLOG'"
# S5: the nachpruefung line of the step sources is an allowed command
chk "nachpruefung of step sources is bash {SCRIPTS}/sources-gate.sh {ROOT}" bash -c "grep -q 'sources) echo \"bash {SCRIPTS}/sources-gate.sh {ROOT}\"' '$here/gates.sh'"

# mutants: each must turn a case red
mutant_gates() { # <name> <sed -E expression> <case dir> <expected bad: 'rc0' (green but must not) | 'rc1'>
  sed -E "$2" "$here/gates.sh" >"$tmp/m.sh"
  if cmp -s "$tmp/m.sh" "$here/gates.sh"; then bad "mutant '$1' changed nothing (NOT APPLIED)"; return; fi
  local m="$tmp/mut"; mkrepo "$m" "$tmp/m.sh"; libsrc "$m"; [ "$3" != lock ] || printf 'version = 4\n' >"$m/Cargo.lock"; commit "$m"
  run "$m"
  if [ "$3" = lock ]; then { ! all_locked; } && ok "mutant '$1' is red (lock committed no longer keeps --locked)" || bad "mutant '$1' SURVIVES"
  else { ! grep -q '^gate sources: rc=' "$tmp/o.txt" || ! no_locked; } && ok "mutant '$1' is red" || bad "mutant '$1' SURVIVES"; fi
}
mutant_gates "mode always library" 's/^if \[ "\$lock_mode_out" = library \]; then$/if true; then/' lock
mutant_gates "step sources not run" 's/step sources error bash "\$here\/sources-gate.sh" "\$root"/true/' nolock
sed -E 's/ step package-line error bash "\$here\/package-line.sh" "\$root";//' "$here/gates.sh" >"$tmp/mp.sh"
if cmp -s "$tmp/mp.sh" "$here/gates.sh"; then bad "mutant 'step package-line not run' changed nothing (NOT APPLIED)"; else
  mkrepo "$tmp/mutp" "$tmp/mp.sh"; libsrc "$tmp/mutp"; commit "$tmp/mutp"; STUB_PACKAGE_RC=1 run "$tmp/mutp"; rc=$?
  { [ "$rc" -eq 0 ] && ! grep -q '^cargo package' "$STUBLOG"; } && ok "mutant 'step package-line not run' is red (a failing cargo package would stay green: the cases above see the call)" || bad "mutant 'step package-line not run' SURVIVES"
fi
mutant_lib() { # <name> <sed -E expression> <case> <file: lib_gates_list.sh or lock-mode.sh>
  cp "$here/lib_gates_list.sh" "$tmp/ml.sh"; cp "$here/lock-mode.sh" "$tmp/mlm.sh"
  local tf="$tmp/ml.sh"; [ "${4:-lib_gates_list.sh}" = lock-mode.sh ] && tf="$tmp/mlm.sh"
  sed -E -i "$2" "$tf"
  if cmp -s "$tf" "$here/${4:-lib_gates_list.sh}"; then bad "mutant '$1' changed nothing (NOT APPLIED)"; return; fi
  local m="$tmp/mutl"; mkrepo "$m" "" "$tmp/ml.sh" "$tmp/mlm.sh"; libsrc "$m"
  case "$3" in nolock) commit "$m" ;; untracked) commit "$m"; printf 'version = 4\n' >"$m/Cargo.lock"; echo "Cargo.lock" >>"$m/.gitignore"; git -C "$m" add .gitignore; git -C "$m" commit -qm i; git -C "$m" config --local freesynergy.identity-test-base HEAD ;;
    libtests) mkdir -p "$m/tests"; printf '//! Pattern: none (test).\n#[test]\nfn t() {}\n' >"$m/tests/a.rs"; commit "$m" ;;
    program) printf 'fn main() {}\n' >"$m/src/main.rs"; commit "$m" ;; esac
  run "$m"
  case "$3" in untracked) grep -q 'LIBRARY MODE' "$tmp/o.txt" && bad "mutant '$1' SURVIVES" || ok "mutant '$1' is red (the untracked lock case no longer gives library mode)" ;;
    nolock) no_locked && bad "mutant '$1' SURVIVES" || ok "mutant '$1' is red (--locked stays in library mode)" ;;
    libtests) grep -q 'LIBRARY MODE' "$tmp/o.txt" && bad "mutant '$1' SURVIVES" || ok "mutant '$1' is red (a library with tests/ is no library any more)" ;;
    program) grep -q 'LIBRARY MODE' "$tmp/o.txt" && ok "mutant '$1' is red (a program became library mode)" || bad "mutant '$1' SURVIVES" ;; esac
}
mutant_lib "mode from the existence of the lock file instead of git ls-files" 's|tracked="\$\(git -C "\$root" ls-files -- Cargo.lock\)"|tracked="$([ -f "$root/Cargo.lock" ] \&\& echo Cargo.lock)"|' untracked lock-mode.sh
mutant_lib "binary targets are not looked for (both fields)" 's/"kind":\["bin"\]/"kind":["nobin"]/; s/"crate_types":\["bin"\]/"crate_types":["nobin"]/' program lock-mode.sh
crate_expr=$'s/"kind":\\["bin"\\]\'\\*\\)/"kind":["bin"]\'*|*\'"crate_types":["bin"]\'*)/'
mutant_lib "crate_types branch back in (the bug of b84ef681: tests/examples/benches count as binaries)" "$crate_expr" libtests lock-mode.sh
mutant_lib "--locked not dropped" 's/\[ "\$a" = --locked \] \|\| printf/printf/' nolock
echo "test_gates_library_mode: $fails failure(s)"
[ "$fails" -eq 0 ]
