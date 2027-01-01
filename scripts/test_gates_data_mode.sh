#!/usr/bin/env bash
# Pattern: none (test).
# Self test of the data mode of scripts/gates.sh (workflow workflow-maintenance + bausatz-neu, order CI data mode): a pure data repo (scaffold.toml, NO Cargo.toml) runs identity, rust-rules, lock and files,
# the Cargo gates (fmt, clippy, test, doctest, licence) do NOT run, and the output says so ("Cargo gates skipped (kind data)", `gates-evidence: lokal NICHT gelaufen`): never silently green. A STUB cargo
# logs every call: in data mode it is never called. Regression: a repo WITH Cargo.toml runs all Cargo gates as before. A scaffold.toml repo that has Cargo.lock/crates/src but lost its Cargo.toml is red.
# Mutants of gates.sh must each turn a case red.
#   bash scripts/test_gates_data_mode.sh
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

# 1. a pure data repo: green, says so, cargo never called
d="$tmp/data"; datarepo "$d"; run "$d"; rc=$?
chk "data repo: gates rc 0" [ "$rc" -eq 0 ]
chk "data repo: says 'Cargo gates skipped (kind data'" grep -q 'Cargo gates skipped (kind data' "$tmp/o.txt"
chk "data repo: identity, data-mode, rust-rules, lock, files ran with rc=0" bash -c "for g in identity data-mode rust-rules lock files; do grep -q \"^gate \$g: rc=0\" '$tmp/o.txt' || exit 1; done"
chk "data repo: no Cargo gate has an rc line (fmt clippy test doctest licence)" bash -c "! grep -qE '^gate (fmt|clippy|test|doctest|licence|doors): ' '$tmp/o.txt'"
chk "data repo: the Beleg lists fmt, clippy, test, licence as NICHT gelaufen" bash -c "for g in fmt clippy test licence doors; do grep -q \"gates-evidence: lokal NICHT gelaufen: \$g (Cargo gate, kind data\" '$tmp/o.txt' || exit 1; done"
chk "data repo: cargo was never called" bash -c "[ ! -s '$STUBLOG' ]"
chk "data repo: the tree is unchanged" bash -c "[ -z \"\$(git -C '$d' status --porcelain)\" ]"

# 1b. module data mode: commands.toml at the root, NO scaffold.toml, NO Cargo.toml: data mode, the step `commands` runs, cargo is never called
m="$tmp/module"; mkrepo "$m"; printf 'extends = []\n' >"$m/commands.toml"; commit "$m"; run "$m"; rc=$?
chk "module data repo (commands.toml): gates rc 0" [ "$rc" -eq 0 ]
chk "module data repo: says 'Cargo gates skipped (kind data'" grep -q 'Cargo gates skipped (kind data' "$tmp/o.txt"
chk "module data repo: the step commands ran with rc=0" grep -q '^gate commands: rc=0' "$tmp/o.txt"
chk "module data repo: only the stub gate was called, cargo never" bash -c "grep -q 'commands-gate called' '$STUBLOG' && ! grep -q '^cargo' '$STUBLOG'"
# 1c. a commands.toml repo that hides a Rust crate is red (no crate around data)
printf 'pub fn x() {}\n' >"$m/lib.rs"; commit "$m"; run "$m"; rc=$?
chk "module data repo with a Rust file: gates rc 1" [ "$rc" -eq 1 ]

# 2. regression: a repo WITH Cargo.toml runs every Cargo gate as before, no data mode
c="$tmp/cargo"; mkrepo "$c"; printf '[package]\nname = "x"\nversion = "0.1.0"\n' >"$c/Cargo.toml"; printf 'schema = 2\n' >"$c/scaffold.toml"; commit "$c"; run "$c"; rc=$?; cp "$tmp/o.txt" "$tmp/cargo.out"
chk "cargo repo (even with a scaffold.toml): gates rc 0" [ "$rc" -eq 0 ]
chk "cargo repo: fmt, clippy, test, doctest, licence ran" bash -c "for g in fmt clippy test doctest licence doors; do grep -q \"^gate \$g: rc=0\" '$tmp/o.txt' || exit 1; done"
chk "cargo repo: no data-mode step, no 'skipped' line" bash -c "! grep -qE 'data-mode|Cargo gates skipped' '$tmp/o.txt'"
chk "cargo repo: cargo fmt, clippy were called" bash -c "grep -q 'cargo fmt' '$STUBLOG' && grep -q 'cargo clippy' '$STUBLOG'"

# 3. scaffold.toml + Cargo.lock but no Cargo.toml (a Rust repo that lost its manifest): red, the Cargo gates run (and would fail for real)
l="$tmp/lost"; mkrepo "$l"; printf 'schema = 2\n' >"$l/scaffold.toml"; : >"$l/Cargo.lock"; commit "$l"; run "$l"; rc=$?
chk "lost manifest: gates rc 1" [ "$rc" -eq 1 ]
chk "lost manifest: data-mode is red and says why" bash -c "grep -q '^gate data-mode: rc=1' '$tmp/o.txt' && grep -q 'not a pure data repo' '$tmp/o.txt'"
chk "lost manifest: the Cargo gates were not skipped" grep -q '^gate fmt: ' "$tmp/o.txt"
# 3b. crates/ without Cargo.toml
rm "$l/Cargo.lock"; mkdir -p "$l/crates/a"; echo x >"$l/crates/a/lib.rs"; commit "$l"; run "$l"; rc=$?
chk "lost manifest (crates/): gates rc 1" [ "$rc" -eq 1 ]

# 3c. ways around the data mode (review M1): a scaffold.toml repo that hides Rust code or a manifest must be red, the Cargo gates must run
hide() { # <name> <file> [<file>...]: scaffold.toml + the files, committed (untracked case below)
  local name="$1" f; shift
  datarepo "$tmp/h-$name"; for f in "$@"; do mkdir -p "$tmp/h-$name/$(dirname -- "$f")"; echo "x" >"$tmp/h-$name/./$f"; done; commit "$tmp/h-$name"
  run "$tmp/h-$name"; rc=$?
  chk "hidden Rust ($name): gates rc 1, data-mode red, fmt ran, no 'skipped'" bash -c "[ $rc -eq 1 ] && grep -q '^gate data-mode: rc=1' '$tmp/o.txt' && grep -q '^gate fmt: ' '$tmp/o.txt' && ! grep -q 'Cargo gates skipped' '$tmp/o.txt'"
}
hide sub-crate sub/Cargo.toml sub/src/main.rs
hide lib-rs-in-root lib.rs
hide build-rs-and-tests build.rs tests/a.rs
hide lowercase-manifest cargo.toml
hide lock-in-subfolder sub/Cargo.lock
hide uppercase-ext sub/X.rs
hide umlaut-dir "ü/Cargo.toml" "ü/src/main.rs"
hide umlaut-lib "ä/lib.rs"
hide invalid-utf8-name "$(printf 'q\377/lib.rs')"
hide upper-RS sub/x.RS
hide dash-name -lib.rs
hide long-path "$(printf 'd%.0s' $(seq 1 200))/$(printf 'e%.0s' $(seq 1 200))/lib.rs"
hide tab-in-name "$(printf 'a\tb.rs')"
datarepo "$tmp/h-untracked"; echo x >"$tmp/h-untracked/lib.rs"; run "$tmp/h-untracked"; rc=$?
chk "hidden Rust (untracked, not ignored lib.rs): rc 1" bash -c "[ $rc -eq 1 ] && grep -q '^gate data-mode: rc=1' '$tmp/o.txt'"
datarepo "$tmp/h-doc"; mkdir -p "$tmp/h-doc/docs"; echo "fn main() {}" >"$tmp/h-doc/docs/readme.md"; commit "$tmp/h-doc"; run "$tmp/h-doc"; rc=$?
chk "a .md or other text with Rust inside is no Rust file: data mode stays green" [ "$rc" -eq 0 ]

# 3d. symlinks: to a directory OUTSIDE the repo (its Rust code is invisible to git) = red; to a directory inside = green (its files are listed anyway)
mkdir -p "$tmp/outside/crate"; printf '[package]\nname = "x"\nversion = "0.1.0"\n' >"$tmp/outside/crate/Cargo.toml"
datarepo "$tmp/sl"; ln -s ../outside/crate "$tmp/sl/linked"; commit "$tmp/sl"; run "$tmp/sl"; rc=$?
chk "symlink to a directory outside the repo: rc 1, data-mode red, says symlink-outside" bash -c "[ $rc -eq 1 ] && grep -q '^gate data-mode: rc=1' '$tmp/o.txt' && grep -q 'symlink-outside' '$tmp/o.txt'"
datarepo "$tmp/sl2"; mkdir "$tmp/sl2/docs"; ln -s docs "$tmp/sl2/doclink"; commit "$tmp/sl2"; run "$tmp/sl2"; rc=$?
chk "symlink to a directory inside the repo: data mode stays green" [ "$rc" -eq 0 ]

# 3e. the function itself, called from a shell WITHOUT pipefail, with a git or grep that fails: rc 2, never an empty list with rc 0 (K7, K8)
mkdir -p "$tmp/stub-git" "$tmp/stub-grep"
realgit="$(command -v git)"; realgrep="$(command -v grep)"
printf '#!/usr/bin/env bash\nfor a in "$@"; do [ "$a" = ls-files ] && exit 1; done\nexec %s "$@"\n' "$realgit" >"$tmp/stub-git/git"
printf '#!/usr/bin/env bash\ncase "$*" in *-zaiE*) exit 2 ;; esac\nexec %s "$@"\n' "$realgrep" >"$tmp/stub-grep/grep"
chmod +x "$tmp/stub-git/git" "$tmp/stub-grep/grep"
fn_rc() { # <lib file> <stub dir>: rc of gates_rust_files on the data repo, in a plain bash (no pipefail); prints "rc=<n> out=<bytes>"
  env PATH="$2:$PATH" bash -c 'source "$1"; o="$(gates_rust_files "$2")"; echo "rc=$? out=${#o}"' _ "$1" "$datar" 2>/dev/null
}
datar="$tmp/fnrepo"; datarepo "$datar"
chk "function: a real git lists the data repo: rc=0 out=0" [ "$(fn_rc "$here/lib_gates_list.sh" "$tmp/none")" = "rc=0 out=0" ]
chk "function: git ls-files fails: rc 2" [ "$(fn_rc "$here/lib_gates_list.sh" "$tmp/stub-git")" = "rc=2 out=0" ]
chk "function: grep fails (rc 2), the caller has no pipefail: rc 2" [ "$(fn_rc "$here/lib_gates_list.sh" "$tmp/stub-grep")" = "rc=2 out=0" ]
mfn() { # <name> <sed -E expr> <stub dir> <what survives>: the mutated library must give rc 0 where the real one gives rc 2
  sed -E "$2" "$here/lib_gates_list.sh" >"$tmp/mf.sh"
  if cmp -s "$tmp/mf.sh" "$here/lib_gates_list.sh"; then bad "mutant '$1' changed nothing (NOT APPLIED)"; return; fi
  if [ "$(fn_rc "$tmp/mf.sh" "$3")" = "rc=0 out=0" ]; then ok "mutant '$1' lets the failure through (the real function gives rc 2)"; else bad "mutant '$1' SURVIVES (still rc 2)"; fi
}
mfn "git failure not checked" 's/ls-files -z -co --exclude-standard >"\$t" \|\| rc=2/ls-files -z -co --exclude-standard >"$t" || true/' "$tmp/stub-git"
mfn "pipefail not set inside" 's/\( set -o pipefail; /( /' "$tmp/stub-grep"
# the invalid UTF-8 mutant: without LC_ALL=C and -a the binary-file rule hides the name (tested on a real repo under C.UTF-8)
sed -E "s/LC_ALL=C grep -zaiE/grep -ziE/" "$here/lib_gates_list.sh" >"$tmp/mu.sh"
cmp -s "$tmp/mu.sh" "$here/lib_gates_list.sh" && bad "mutant 'no -a / LC_ALL=C' changed nothing (NOT APPLIED)"
m="$tmp/mutu"; datarepo "$m"; cp "$tmp/mu.sh" "$m/scripts/lib_gates_list.sh"; mkdir -p "$m/$(printf 'q\377')"; printf '//! Pattern: none (test).\n' >"$m/$(printf 'q\377/lib.rs')"; commit "$m"; run "$m"; rc=$?
if [ "$rc" -eq 0 ]; then ok "mutant 'no -a / LC_ALL=C' lets the invalid UTF-8 name through (the real case above is red)"; else bad "mutant 'no -a / LC_ALL=C' SURVIVES (still red)"; fi

# 4. neither scaffold.toml, commands.toml nor Cargo.toml: DOCS-ONLY mode (scripts/test_gates_docs_only.sh covers it); it is not the data mode: no `Cargo gates skipped (kind data` line, no step data-mode
n="$tmp/neither"; mkrepo "$n"; echo x >"$n/a.txt"; echo a >"$n/LICENSE-APACHE"; echo m >"$n/LICENSE-MIT"; commit "$n"; run "$n"
chk "neither file: docs-only, not data mode" bash -c "grep -q 'docs-only: cargo gates skipped' '$tmp/o.txt' && ! grep -qE 'Cargo gates skipped \\(kind data|^gate data-mode' '$tmp/o.txt'"

# 5. a data repo with a broken workflow yaml: the files gate stays red (the other gates still count)
y="$tmp/yaml"; datarepo "$y"; mkdir -p "$y/.github/workflows"; printf 'a: [unclosed\n' >"$y/.github/workflows/x.yml"; commit "$y"; run "$y"; rc=$?
if python3 -c 'import yaml' 2>/dev/null; then chk "data repo with broken yaml: red in the files gate" bash -c "[ $rc -eq 1 ] && grep -q '^gate files: rc=1' '$tmp/o.txt'"; else echo "skip yaml case (no PyYAML)"; fi

# mutants of gates.sh: each must turn a case red
mutant() { # <name> <sed -E expression>
  sed -E "$2" "$here/gates.sh" >"$tmp/m.sh"
  if cmp -s "$tmp/m.sh" "$here/gates.sh"; then bad "mutant '$1' changed nothing (NOT APPLIED)"; return; fi
  local m="$tmp/mut"; datarepo "$m" "$tmp/m.sh"
  run "$m"; rc=$?
  { [ "$rc" -ne 0 ] || grep -q "^gate fmt: " "$tmp/o.txt" || ! grep -q 'Cargo gates skipped' "$tmp/o.txt" || ! grep -q 'NICHT gelaufen: fmt' "$tmp/o.txt" || [ -s "$STUBLOG" ]; } && ok "mutant '$1' is red" || bad "mutant '$1' SURVIVES"
}
mutant "data mode never entered" 's/data_mode=1; fi/true; fi/'
mutant "no announcement step" 's/^    step data-mode error gates_data_mode_check "\$root"$/    true/'
mutant_hide() { # the detection looks only at the root: the sub-crate case must turn red (the mutant run is green = it survives)
  sed -E '/^gates_rust_files\(\) \{$/,/^\}$/c\
gates_rust_files() { ls "$1" | grep -iE "^cargo\\.(toml|lock)\$|\\.rs\$" || true; }' "$here/lib_gates_list.sh" >"$tmp/ml.sh"
  if cmp -s "$tmp/ml.sh" "$here/lib_gates_list.sh"; then bad "mutant 'detection root only' changed nothing (NOT APPLIED)"; return; fi
  local m="$tmp/mutl"; datarepo "$m"; cp "$tmp/ml.sh" "$m/scripts/lib_gates_list.sh"; mkdir -p "$m/sub/src"; printf '[package]\nname = "x"\nversion = "0.1.0"\n' >"$m/sub/Cargo.toml"; printf "//! Pattern: none (test).\\nfn main() {}\\n" >"$m/sub/src/main.rs"; commit "$m"
  run "$m"; rc=$?
  if [ "$rc" -eq 0 ]; then ok "mutant 'detection root only' lets the sub-crate case through (the real case above is red)"; else bad "mutant 'detection root only' SURVIVES (still red)"; fi
}
mutant_hide
mutant_noz() { # git without -z quotes umlaut/tab names: the umlaut case must go through (green = survives; the real case above is red)
  sed -E 's/ls-files -z -co/ls-files -co/; s/grep -ziE/grep -iE/' "$here/lib_gates_list.sh" >"$tmp/mz.sh"
  if cmp -s "$tmp/mz.sh" "$here/lib_gates_list.sh"; then bad "mutant 'without -z' changed nothing (NOT APPLIED)"; return; fi
  local m="$tmp/mutz"; datarepo "$m"; cp "$tmp/mz.sh" "$m/scripts/lib_gates_list.sh"; mkdir -p "$m/ä"; printf '//! Pattern: none (test).\n' >"$m/ä/lib.rs"; commit "$m"
  run "$m"; rc=$?
  if [ "$rc" -eq 0 ]; then ok "mutant 'without -z' lets the umlaut case through (the real case above is red)"; else bad "mutant 'without -z' SURVIVES (still red)"; fi
}
mutant_noz
# K4: a failing git must not look like "no Rust files": a repo whose git cannot list (broken index) is red, never data mode
g="$tmp/gitfail"; datarepo "$g"; printf 'garbage' >"$g/.git/index"; run "$g"; rc=$?
chk "git ls-files fails: not data mode, rc 1 (never green)" bash -c "[ $rc -ne 0 ] && ! grep -q 'Cargo gates skipped' '$tmp/o.txt'"
mutant "fmt not guarded" 's/^  if \[ -z "\$data_mode" \]; then$/  if true; then/'
echo
if [ "$fails" = 0 ]; then echo "test_gates_data_mode: all ok"; else echo "test_gates_data_mode: $fails failures"; exit 1; fi
