#!/usr/bin/env bash
# Self test of scripts/rename stage 2 (crate names, --map): the table as data, the gaps G1-G10, the pointer generator and the chain driver
# (clone, plan, write in scratch clones), each with a counter-check. Throwaway fixtures only; no network, no cargo.
#   bash scripts/test_rename_stage2.sh
set -uo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
tool=(python3 -I "$here/rename")
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
fails=0

expect() { # expect <rc> <needle or -> <name> -- args...
  local want="$1" needle="$2" name="$3"
  shift 4
  local out rc
  out="$("${tool[@]}" "$@" 2>&1)"
  rc=$?
  if [ "$rc" -ne "$want" ] || { [ "$needle" != "-" ] && ! grep -qF -- "$needle" <<<"$out"; }; then
    echo "FAIL $name: rc=$rc (want $want), needle '$needle'"
    printf "    %s\n" "${out//$'\n'/$'\n    '}"
    fails=$((fails + 1))
  else
    echo "ok   $name"
  fi
}
check() { # check <name> <command...>: the command must succeed
  local name="$1"; shift
  if "$@" >/dev/null 2>&1; then echo "ok   $name"; else echo "FAIL $name"; fails=$((fails + 1)); fi
}
has() { grep -qF -- "$2" "$1"; }
gitc() { git -C "$1" -c user.name=t -c user.email=t@example.invalid "${@:2}"; }
mkrepo() { git init -q -b unreviewed/t "$1"; gitc "$1" add -A; gitc "$1" commit -q -m x; git -C "$1" update-ref refs/remotes/origin/main HEAD; }
repo() { mkrepo "$1" >/dev/null 2>&1; }

# === STAGE 2 (--map): the table as data, G1-G10, the pointer generator, the chain driver. Throwaway fixtures only.
n="$tmp/s2"; mkdir -p "$n"
smap() { # smap <file> <fixtures mode>: a small map with the worst cases of the real one
  cat >"$1" <<MAP
[source]
url = "file://$n/origin/{repo}"
extra_repos = ["fs-app"]
frozen = ["fs-frozen"]
[defaults]
allow = ["CHANGELOG*", "*/CHANGELOG*", "docs/adr/*"]
fixtures = "$2"
fixture_globs = ["tests/fixtures/*"]
[keep]
words = ["fs-release", "fs-module-board-service"]
paths = [".fs-*"]
[pointer]
registry = "freesynergy"
license = "MIT OR Apache-2.0"
repository = "https://example.invalid/{repo}"
[[pair]]
step = 0
repo = "fs-kernel-interfaces"
old = "fs-module"
new = "fs-kernel-module"
published = true
[[pair]]
step = 0
repo = "fs-lib-group-nesting"
old = "group-nesting"
new = "fs-lib-group-nesting"
published = false
[[pair]]
step = 1
repo = "fs-tool-release"
old = "fs-release"
new = "fs-tool-release"
published = false
[[pair]]
step = 1
repo = "fs-lib-rank"
old = "fs-rank"
new = "fs-lib-rank"
manual = "a move"
MAP
}
smap "$n/map.toml" skip
w="$n/w"; mkdir -p "$w"
# fs-kernel-interfaces: the crate fs-module, a neighbour fs-module-board (G1), a binary word, a fixture, history, env, capnp
m="$w/fs-kernel-interfaces"; mkdir -p "$m/crates/fs-module/src" "$m/crates/fs-module-board/src" "$m/tests/fixtures/doors/fs-module/src" "$m/docs/adr" "$m/.github/workflows" "$m/scripts" "$m/schema"
printf '[package]\nname = "fs-module"\nversion = "0.1.0"\n' >"$m/crates/fs-module/Cargo.toml"
printf '[package]\nname = "fs-module-board"\n[dependencies]\nfs-module = { path = "../fs-module" }\n[[bin]]\nname = "fs-module-board-service"\npath = "src/main.rs"\n' >"$m/crates/fs-module-board/Cargo.toml"
printf 'fn main() {}\n' >"$m/crates/fs-module-board/src/main.rs"; printf 'use fs_module::A;\n' >"$m/crates/fs-module/src/lib.rs"
printf '[package]\nname = "fs-module"\n' >"$m/tests/fixtures/doors/fs-module/Cargo.toml"; printf 'use fs_module::F;\n' >"$m/tests/fixtures/doors/fs-module/src/lib.rs"
printf -- '- fs-module 0.1 first\n' >"$m/CHANGELOG.md"; printf 'We chose fs-module.\n' >"$m/docs/adr/0001.md"
printf 'jobs:\n  b:\n    steps:\n      - run: cargo build -p fs-module -p fs-module-board\n      - run: cargo test --package=fs-module\n' >"$m/.github/workflows/ci.yml"
printf '#!/bin/sh\ncargo clippy -p fs-module\nexport FS_MODULE_ROOT=/x\necho fs-module done\ncargo run --bin fs-module-board-service\n' >"$m/scripts/x.sh"
printf '{"package": "fs-module", "name": "fs-module-board-service", "crate": "fs-module-board"}\n' >"$m/scripts/x.json"
printf 'fs-module\nfs-module-board\n' >"$m/scripts/crates.txt"
printf '# fs-module comment\n@0xabc;\n' >"$m/schema/a.capnp"
printf 'kit = { crate = "fs-module", entry = "x" }\nlink = { path = "../fs-module" }\n' >"$m/data.toml"
repo "$m"
# fs-lib-group-nesting: a name without fs- (G6)
g="$w/fs-lib-group-nesting"; mkdir -p "$g/src"; printf '[package]\nname = "group-nesting"\n' >"$g/Cargo.toml"; : >"$g/src/lib.rs"; repo "$g"
# fs-tool-release: the repo is named like the new crate (G5); a binary word stays (G2); a program folder stays (G3)
t="$w/fs-tool-release"; mkdir -p "$t/src" "$t/.github/workflows" "$t/.fs-release"
printf '[package]\nname = "fs-release"\n[[bin]]\nname = "fs-release"\npath = "src/main.rs"\n' >"$t/Cargo.toml"; printf 'fn main() {}\n' >"$t/src/main.rs"
printf 'run: cargo run --bin fs-release -- plan\nrun: cargo build -p fs-release\n' >"$t/.github/workflows/ci.yml"; printf 'x\n' >"$t/.fs-release/cfg"
repo "$t"
a="$w/fs-app"; mkdir -p "$a/src"; printf '[package]\nname = "fs-app"\n[dependencies]\nfs-module = "0.1"\ngroup-nesting = "1"\n' >"$a/Cargo.toml"; printf 'use fs_module::A;\nuse group_nesting::G;\n' >"$a/src/lib.rs"; repo "$a"
sargs=(--map "$n/map.toml" --repos "$m" "$g" "$t" "$a" --world "$w")
expect 0 "green" "S0 stage 2 dry run is green (G5: the repo folder fs-tool-release holds the OLD crate, no clash)" -- dry-run "${sargs[@]}"
expect 0 "manual: fs-rank" "S0 a manual row is shown, never written" -- dry-run "${sargs[@]}"
expect 0 "env: FS_MODULE_ROOT in 1 files (listed, not renamed)" "G9 the environment variable is listed" -- dry-run "${sargs[@]}"
"${tool[@]}" dry-run "${sargs[@]}" --json "$n/dry.json" >/dev/null 2>&1
check "G4 history files are allowed (why=history), not open" python3 -I -c '
import json,sys; p=json.load(open(sys.argv[1]))["plan"]
a={(h["file"],h["why"]) for h in p["allowed"]}
sys.exit(0 if ("CHANGELOG.md","history") in a and ("docs/adr/0001.md","history") in a else 1)' "$n/dry.json"
check "G10 fixture hits are allowed (why=fixture), not open" python3 -I -c '
import json,sys; p=json.load(open(sys.argv[1]))["plan"]
sys.exit(0 if any(h["why"]=="fixture" for h in p["allowed"]) and not any("fixtures" in h["file"] for k,v in p.items() if k not in ("kept","allowed","untracked") for h in v) else 1)' "$n/dry.json"
expect 2 "no row for repo" "S0 --repo without a row is bad input" -- dry-run --map "$n/map.toml" --repo fs-nope --repos "$m"
expect 2 "table of its own" "S0 --map does not mix with --old/--new" -- dry-run --map "$n/map.toml" --old fs-a --new fs-b --repos "$m"
printf 'x' >"$n/bad.toml"; expect 2 "--map" "S0 a map that is not TOML is bad input" -- dry-run --map "$n/bad.toml" --repos "$m"
sed 's/^old = "fs-release"/old = "fs-module"/' "$n/map.toml" >"$n/dup.toml"; expect 2 "stands twice" "S0 a name twice in the map is bad input" -- dry-run --map "$n/dup.toml" --repos "$m"
{ cat "$n/map.toml"; printf '\n[[pair]]\nstep = 2\nrepo = "fs-other"\nold = "fs-release"\nnew = "fs-kernel-other"\npublished = false\nonly_repo = true\n'; } >"$n/both.toml"; expect 2 "global row AND an only_repo row" "S0 K2 an old name with a global row and an only_repo row is bad input" -- dry-run --map "$n/both.toml" --repos "$m"
{ cat "$n/map.toml"; printf '\n[[pair]]\nstep = 2\nrepo = "fs-other"\nold = "fs-bad-pv"\nnew = "fs-kernel-bad-pv"\npublished = false\npointer_version = "seven"\n'; } >"$n/pv.toml"; expect 2 "pointer_version" "S0 a pointer_version that is not x.y.z is bad input" -- dry-run --map "$n/pv.toml" --repos "$m"
mkdir -p "$w/fs-dup"; printf '[package]\nname = "fs-kernel-module"\n' >"$w/fs-dup/Cargo.toml"; repo "$w/fs-dup"
expect 1 "already exists" "G5 a CRATE of the new name beside the old crate is red" -- dry-run "${sargs[@]}"
rm -rf "$w/fs-dup"
"${tool[@]}" rename "${sargs[@]}" >"$n/write.out" 2>&1; rc=$?
check "S1 the write run is green" test "$rc" -eq 0
check "G1 only table names are written: fs-module-board keeps name and folder, the key and the use path follow" eval \
  'has "$m/crates/fs-module-board/Cargo.toml" "name = \"fs-module-board\"" && has "$m/crates/fs-module-board/Cargo.toml" "fs-kernel-module = { path = \"../fs-module\" }" && has "$m/crates/fs-module/Cargo.toml" "name = \"fs-kernel-module\"" && has "$m/crates/fs-module/src/lib.rs" "use fs_kernel_module::A;" && [ -d "$m/crates/fs-module" ]'
check "G2 [[bin]] name, binary commands and program words stay" eval \
  'has "$m/crates/fs-module-board/Cargo.toml" "name = \"fs-module-board-service\"" && has "$m/scripts/x.sh" "cargo run --bin fs-module-board-service" && has "$t/.github/workflows/ci.yml" "cargo run --bin fs-release -- plan" && grep -A1 "^\[\[bin\]\]" "$t/Cargo.toml" | grep -qF "name = \"fs-release\""'
check "G2 -p and --package name the PACKAGE and are written (CI, script)" eval \
  'has "$m/.github/workflows/ci.yml" "cargo build -p fs-kernel-module -p fs-module-board" && has "$m/.github/workflows/ci.yml" "--package=fs-kernel-module" && has "$m/scripts/x.sh" "cargo clippy -p fs-kernel-module" && has "$t/.github/workflows/ci.yml" "cargo build -p fs-tool-release"'
check "G3 the .fs-release folder and a bare word in a script stay" eval '[ -f "$t/.fs-release/cfg" ] && has "$m/scripts/x.sh" "echo fs-module done"'
check "G7 the JSON package key and a list line are written; a JSON binary name and fs-module-board are not" eval \
  'has "$m/scripts/x.json" "\"package\": \"fs-kernel-module\"" && has "$m/scripts/x.json" "\"name\": \"fs-module-board-service\"" && has "$m/scripts/x.json" "\"crate\": \"fs-module-board\"" && [ "$(sed -n 1p "$m/scripts/crates.txt")" = fs-kernel-module ] && [ "$(sed -n 2p "$m/scripts/crates.txt")" = fs-module-board ]'
check "G7 a .capnp file is never written" has "$m/schema/a.capnp" "# fs-module comment"
check "G4 CHANGELOG and ADR are never written" eval 'has "$m/CHANGELOG.md" "- fs-module 0.1 first" && has "$m/docs/adr/0001.md" "We chose fs-module."'
check "G10 the fixture crate is skipped (contents and folder)" eval 'has "$m/tests/fixtures/doors/fs-module/Cargo.toml" "name = \"fs-module\"" && has "$m/tests/fixtures/doors/fs-module/src/lib.rs" "use fs_module::F;"'
check "G7 a TOML data file: the key crate = is written, a path = folder stays and is classified" eval \
  'has "$m/data.toml" "crate = \"fs-kernel-module\"" && has "$m/data.toml" "path = \"../fs-module\"" && has "$n/write.out" "(path or url (folder or repo name, stays))"'
check "G9 FS_MODULE_ROOT stays" has "$m/scripts/x.sh" "FS_MODULE_ROOT=/x"
check "G6 the old name group-nesting (no fs-) is renamed: package, consumer key and use path" eval \
  'has "$g/Cargo.toml" "name = \"fs-lib-group-nesting\"" && has "$a/Cargo.toml" "fs-lib-group-nesting = \"1\"" && has "$a/src/lib.rs" "use fs_lib_group_nesting::G;"'
check "S1 the hand list says what stays and why" eval \
  'has "$n/write.out" "(fixture)" && has "$n/write.out" "(history)" && has "$n/write.out" "(capnp (read only))" && has "$n/write.out" "(env var (listed, not renamed))"'
for d in "$m" "$g" "$t" "$a"; do git -C "$d" add -A; gitc "$d" commit -q -m r; done
expect 0 "nothing to do" "S1 the second stage 2 run has nothing to do (idempotent)" -- rename "${sargs[@]}"
# G10: fixtures = "rewrite" writes the contents and moves the fixture crate folder
smap "$n/map-rw.toml" rewrite
f="$n/f/fs-kernel-interfaces"; mkdir -p "$f/crates/fs-module/src" "$f/tests/fixtures/doors/fs-module/src"
printf '[package]\nname = "fs-module"\n' >"$f/crates/fs-module/Cargo.toml"; : >"$f/crates/fs-module/src/lib.rs"
printf '[package]\nname = "fs-module"\n' >"$f/tests/fixtures/doors/fs-module/Cargo.toml"; printf 'use fs_module::F;\n' >"$f/tests/fixtures/doors/fs-module/src/lib.rs"
repo "$f"
"${tool[@]}" rename --map "$n/map-rw.toml" --repo fs-kernel-interfaces --repos "$f" >"$n/rw.out" 2>&1
check "G10 rewrite: the fixture folder is moved with its contents, the contents are written" eval \
  '[ -d "$f/tests/fixtures/doors/fs-kernel-module/src" ] && [ ! -d "$f/tests/fixtures/doors/fs-module" ] && has "$f/tests/fixtures/doors/fs-kernel-module/Cargo.toml" "name = \"fs-kernel-module\"" && has "$f/tests/fixtures/doors/fs-kernel-module/src/lib.rs" "use fs_kernel_module::F;" && has "$n/rw.out" "moved:"'

# --- the pointer generator (user 14.12.): only published old names, generated, a PATCH of the last old version
printf 'fs-module 0.6.3 0.7.0 conformance,v7\n' >"$n/last.tsv"
expect 0 "pointer fs-module 0.6.4 -> fs-kernel-module 0.7.0" "P1 a published pair gets a pointer (patch of the last old version, depends on the new crate)" -- pointer --map "$n/map.toml" --out "$n/ptr" --last "$n/last.tsv"
expect 0 "skip fs-release: not published" "P1 an unpublished pair gets none" -- pointer --map "$n/map.toml" --out "$n/ptr" --last "$n/last.tsv"
check "P1 the files: name, version, dependency, re-export, README; none for unpublished" eval \
  'has "$n/ptr/fs-module/Cargo.toml" "name = \"fs-module\"" && has "$n/ptr/fs-module/Cargo.toml" "version = \"0.6.4\"" && has "$n/ptr/fs-module/Cargo.toml" "fs-kernel-module = { version = \"0.7.0\", registry = \"freesynergy\" }" && has "$n/ptr/fs-module/Cargo.toml" "publish = [\"freesynergy\"]" && has "$n/ptr/fs-module/Cargo.toml" "conformance = [\"fs-kernel-module/conformance\"]" && has "$n/ptr/fs-module/Cargo.toml" "v7 = [\"fs-kernel-module/v7\"]" && has "$n/ptr/fs-module/src/lib.rs" "pub use fs_kernel_module::*;" && has "$n/ptr/fs-module/README.md" "Moved to \`fs-kernel-module\`" && [ ! -e "$n/ptr/fs-release" ] && [ ! -e "$n/ptr/group-nesting" ]'
cp -r "$n/ptr" "$n/ptr1"; "${tool[@]}" pointer --map "$n/map.toml" --out "$n/ptr" --last "$n/last.tsv" >/dev/null
check "P1 the generator is deterministic (the second run equals the first byte for byte)" diff -r "$n/ptr" "$n/ptr1"
expect 0 "semver fs-module: skipped (local dry run, --semver-skip)" "P2 --semver-skip: a local dry run may skip the semver check" -- pointer --map "$n/map.toml" --out "$n/ptr" --last "$n/last.tsv" --semver --semver-skip
mkdir -p "$n/nobin"
out="$(env PATH="$n/nobin" "$(command -v python3)" -I "$here/rename" pointer --map "$n/map.toml" --out "$n/ptr" --last "$n/last.tsv" --semver 2>&1)"; rc=$?
if [ "$rc" -eq 1 ] && grep -qF "red: semver fs-module: cargo-semver-checks is not installed" <<<"$out"; then echo "ok   P2 --semver is RED without the tool (a publish never skips it)"; else echo "FAIL P2 semver without the tool: rc=$rc"; fails=$((fails + 1)); fi
# M1: a pointer without the registry on the dependency, or without publish = [registry], is refused (it would resolve from or go to crates.io)
expect 0 "ok fs-module" "M1 verify: the generated pointer passes" -- pointer --map "$n/map.toml" --out "$n/ptr" --verify
sed -i 's/, registry = "freesynergy" }/ }/' "$n/ptr/fs-module/Cargo.toml"
expect 1 "has no registry" "M1 verify: a dependency without registry is refused" -- pointer --map "$n/map.toml" --out "$n/ptr" --verify
"${tool[@]}" pointer --map "$n/map.toml" --out "$n/ptr" --last "$n/last.tsv" >/dev/null; sed -i '/^publish = /d' "$n/ptr/fs-module/Cargo.toml"
expect 1 "no publish" "M1 verify: a pointer without publish = [registry] is refused" -- pointer --map "$n/map.toml" --out "$n/ptr" --verify
grep -v '^registry' "$n/map.toml" >"$n/map-noreg.toml"
expect 1 "no [pointer] registry" "M1 the generator refuses to write a pointer when the map has no registry" -- pointer --map "$n/map-noreg.toml" --out "$n/ptr3" --last "$n/last.tsv"
# M3: the published marks against the registry index (pinned snapshot, offline); the real map must agree on every row
snap="$here/../data/crates-index-snapshot.tsv"; realmap="$here/../data/rename-stage2-map.toml"
expect 0 "marks ok: every published mark agrees with the index" "M3 every row of the real map agrees with the pinned fs-crates snapshot" -- index marks --map "$realmap" --snapshot "$snap"
sed '0,/^published = true/s//published = false/' "$realmap" >"$n/map-wrong.toml"
expect 1 "the map says published = False, the index says True" "M3 a flipped mark (published, but marked not) is red" -- index marks --map "$n/map-wrong.toml" --snapshot "$snap"
expect 0 "fs-setting	" "M3 fs-setting has a pointer row (it is in the registry)" -- index last --map "$realmap" --snapshot "$snap"
expect 2 "--index" "M3 index modes need --index or --snapshot" -- index marks --map "$realmap"
mkdir -p "$n/idx/fs/-t"; printf '{"name":"fs-types","vers":"0.1.9","yanked":false,"features":{"a":[]}}\n{"name":"fs-types","vers":"0.1.10","yanked":false,"features":{"conformance":[],"serde":[]}}\n{"name":"fs-types","vers":"0.1.11","yanked":true,"features":{}}\n' >"$n/idx/fs/-t/fs-types"
expect 0 "fs-types	0.1.10	0.1.11	conformance,serde" "M3 a real index checkout: the last NON-YANKED version and its features" -- index last --map "$realmap" --index "$n/idx"
: >"$n/none.tsv"
expect 1 "no line in --last" "P1 a published pair without versions is red" -- pointer --map "$n/map.toml" --out "$n/ptr2" --last "$n/none.tsv"
printf 'fs-module 0.6 0.7.0\n' >"$n/badlast.tsv"
expect 2 "--last line 1" "P1 a bad version line is bad input" -- pointer --map "$n/map.toml" --out "$n/ptr2" --last "$n/badlast.tsv"
expect 2 "--out" "P1 pointer needs --out and --last" -- pointer --map "$n/map.toml"

# --- the chain driver: clone, plan, write in fresh scratch clones; never push, never the real checkouts
o="$n/origin"; mkdir -p "$o"
for r in fs-kernel-interfaces fs-lib-group-nesting fs-tool-release fs-app; do git clone -q "$w/$r" "$o/$r" 2>/dev/null; git -C "$o/$r" reset -q --hard HEAD~1; done
heads() { for r in fs-kernel-interfaces fs-app; do git -C "$o/$r" rev-parse HEAD; done; }
# shellcheck disable=SC2034  # used inside the eval of the check below
before="$(heads)"
cw="$n/work"
expect 0 "cloned fs-kernel-interfaces" "C1 chain clone makes fresh clones from the source url" -- chain clone --map "$n/map.toml" --work "$cw"
expect 0 "kept   fs-app" "C1 a second clone run keeps what is there" -- chain clone --map "$n/map.toml" --work "$cw"
expect 0 "summary: 3 of 3 pairs plan green" "C2 chain plan: one dry run per repo group, a green/red line per repo" -- chain plan --map "$n/map.toml" --work "$cw" --json "$n/chain.json"
check "C2 the JSON has a row per repo with green" python3 -I -c '
import json,sys; d=json.load(open(sys.argv[1])); sys.exit(0 if d["mode"]=="plan" and len(d["repos"])==3 and all(r["green"] for r in d["repos"]) else 1)' "$n/chain.json"
expect 2 "--work" "C2 chain without --work is bad input" -- chain plan --map "$n/map.toml"
git clone -q "$o/fs-app" "$cw/fs-frozen" 2>/dev/null
# shellcheck disable=SC2034  # used inside the eval of the check below
frozen_head="$(git -C "$cw/fs-frozen" rev-parse HEAD)"
expect 0 "committed locally in" "C3 chain write: branch, one all-or-nothing run, local commits" -- chain write --map "$n/map.toml" --work "$cw"
check "C3 the clones are on the branch with the new names; the origins are untouched (no push)" eval \
  '[ "$(git -C "$cw/fs-app" rev-parse --abbrev-ref HEAD)" = unreviewed/rename-stage2 ] && has "$cw/fs-app/Cargo.toml" "fs-kernel-module = \"0.1\"" && [ "$before" = "$(heads)" ] && [ "$(git -C "$cw/fs-app" log -1 --format=%an)" = FreeSynergy ]'
check "C3 a frozen legacy program is never written (head and content unchanged)" eval '[ "$(git -C "$cw/fs-frozen" rev-parse HEAD)" = "$frozen_head" ] && has "$cw/fs-frozen/Cargo.toml" "fs-module = \"0.1\"" && [ "$(git -C "$cw/fs-frozen" rev-parse --abbrev-ref HEAD)" != unreviewed/rename-stage2 ]'
expect 0 "summary: 3 of 3 pairs plan green" "C3 the plan after the write is green again (idempotent)" -- chain plan --map "$n/map.toml" --work "$cw"

# --- features: `dep:old`, `old/f` and `old?/f` of a [features] table follow the renamed dependency key (cargo refuses the manifest otherwise)
ft="$n/feat/fs-app"; mkdir -p "$ft/src"
printf '[package]\nname = "fs-app"\n[dependencies]\nfs-module = { version = "1", optional = true }\nother = { version = "1", optional = true }\n[features]\nconformance = ["dep:fs-module", "fs-module?/x", "other/y"]\nplain = ["fs-module/z", "fs-modules/q"]\n' >"$ft/Cargo.toml"; : >"$ft/src/lib.rs"; repo "$ft"
printf '[[pair]]\nstep = 0\nrepo = "fs-app"\nold = "fs-module"\nnew = "fs-kernel-module"\n' >"$n/map-feat.toml"
expect 0 "green" "F1 stage 2 writes the feature references" -- rename --map "$n/map-feat.toml" --repos "$ft"
check "F1 dep:, old/f and old?/f are renamed; another dependency and a longer name stay" eval \
  'has "$ft/Cargo.toml" "conformance = [\"dep:fs-kernel-module\", \"fs-kernel-module?/x\", \"other/y\"]" && has "$ft/Cargo.toml" "plain = [\"fs-kernel-module/z\", \"fs-modules/q\"]"'

# --- [lib] name: a fixed lib name that is the snake form of the old crate follows the package (no hand work); a consumer's Rust paths follow too
lb="$n/lib/fs-module-person"; lc="$n/lib/fs-app"; mkdir -p "$lb/src" "$lc/src"
printf '[package]\nname = "fs-person"\n[lib]\nname = "fs_person"\n' >"$lb/Cargo.toml"; printf 'pub struct A;\n' >"$lb/src/lib.rs"; repo "$lb"
printf '[package]\nname = "fs-app"\n[dependencies]\nfs-person = "1"\n' >"$lc/Cargo.toml"; printf 'use fs_person::A;\n' >"$lc/src/lib.rs"; repo "$lc"
printf '[[pair]]\nstep = 0\nrepo = "fs-module-person"\nold = "fs-person"\nnew = "fs-module-person"\n' >"$n/map-lib.toml"
"${tool[@]}" rename --map "$n/map-lib.toml" --repos "$lb" "$lc" >"$n/lib.out" 2>&1
check "L1 the [lib] name follows the package and the consumer's Rust path follows the lib (nothing left for the hand list)" eval \
  'has "$lb/Cargo.toml" "name = \"fs_module_person\"" && has "$lb/Cargo.toml" "name = \"fs-module-person\"" && has "$lc/src/lib.rs" "use fs_module_person::A;" && ! has "$n/lib.out" "not renamed (Rust paths"'

# --- a crate that is a member of TWO repos (fs-settings-rpc) is red: one name cannot become the new name twice
d1="$n/dbl/fs-kernel-rpc"; d2="$n/dbl/fs-module-setting"; mkdir -p "$d1" "$d2"
printf '[package]\nname = "fs-settings-rpc"\n' >"$d1/Cargo.toml"; printf '[package]\nname = "fs-settings-rpc"\n' >"$d2/Cargo.toml"; repo "$d1"; repo "$d2"
printf '[[pair]]\nstep = 0\nrepo = "fs-module-setting"\nold = "fs-settings-rpc"\nnew = "fs-module-setting-rpc"\n' >"$n/map-dbl.toml"
expect 1 "is a DOUBLE" "D1 a crate of the old name in two checkouts is red" -- dry-run --map "$n/map-dbl.toml" --repos "$d1" "$d2"
rm -rf "$d1"
expect 0 "green" "D1 and green once the stale copy is gone" -- dry-run --map "$n/map-dbl.toml" --repos "$d2"

# --- the retired list of the gate is GENERATED from the map and the index snapshot, never hand-edited: it must equal `index retired`
"${tool[@]}" index retired --map "$realmap" --snapshot "$snap" >"$n/retired.gen" 2>&1
check "K1 data/retired-crate-names.tsv equals the output of index retired (generated, not hand-edited)" eval \
  'grep -v "^#" "$here/../data/retired-crate-names.tsv" | diff - "$n/retired.gen"'
check "K1 the double: fs-settings-rpc becomes fs-module-setting-rpc (the keyword of its owning repo)" has "$n/retired.gen" "fs-settings-rpc	fs-module-setting-rpc"

# --- G2: a binary named only by its package gets its [[bin]] block from the tool (the old flow stays red, see test_rename.sh)
b="$n/bin/fs-tool-door"; mkdir -p "$b/src"; printf '[package]\nname = "fs-door-check"\n' >"$b/Cargo.toml"; printf 'fn main() {}\n' >"$b/src/main.rs"; repo "$b"
printf '[[pair]]\nstep = 0\nrepo = "fs-tool-door"\nold = "fs-door-check"\nnew = "fs-tool-door-check"\n' >"$n/map-bin.toml"
expect 0 "moved: " "G2 stage 2: a plain main.rs moves to the default layout src/bin/<binary>.rs (green)" -- rename --map "$n/map-bin.toml" --repos "$b"
check "G2 the package is renamed, the binary keeps its name through src/bin/fs-door-check.rs, NO [[bin]] block and no path" eval 'has "$b/Cargo.toml" "name = \"fs-tool-door-check\"" && [ -f "$b/src/bin/fs-door-check.rs" ] && [ ! -e "$b/src/main.rs" ] && ! grep -q "^\[\[bin\]\]" "$b/Cargo.toml"'
git -C "$b" add -A; gitc "$b" commit -q -m r
expect 0 "nothing to do" "G2 the second run adds nothing (idempotent)" -- rename --map "$n/map-bin.toml" --repos "$b"
# a main.rs with a side file (`mod x;`) cannot move: the explicit [[bin]] name + path block is written and said
b2="$n/bin2/fs-tool-door2"; mkdir -p "$b2/src"; printf '[package]\nname = "fs-door-two"\n' >"$b2/Cargo.toml"; printf 'mod x;\nfn main() { x::f(); }\n' >"$b2/src/main.rs"; printf 'pub fn f() {}\n' >"$b2/src/x.rs"; repo "$b2"
printf '[[pair]]\nstep = 0\nrepo = "fs-tool-door2"\nold = "fs-door-two"\nnew = "fs-tool-door-two"\n' >"$n/map-bin2.toml"
expect 0 "main.rs cannot move" "G2 a main.rs with a side file keeps src/main.rs and gets the explicit block (said)" -- rename --map "$n/map-bin2.toml" --repos "$b2"
check "G2 the explicit block has name and path, main.rs stays" eval 'has "$b2/Cargo.toml" "path = \"src/main.rs\"" && [ -f "$b2/src/main.rs" ]'

# --- crate names as plain strings in TEST files (R-1 round c): an exact literal follows, a folder line, a longer string and a non-test file do not
sn="$n/strs/fs-strs"; mkdir -p "$sn/tests" "$sn/src"
printf '[package]\nname = "fs-strs"\n[dependencies]\nfs-module = "1"\n' >"$sn/Cargo.toml"
printf 'const ALLOWED_OWN: [&str; 2] = ["async-trait", "fs-module"];\nconst FOLDER: &str = "fs-module";\nconst LONG: &str = "fs-module = 1";\n' >"$sn/tests/placement.rs"
printf 'pub const NAME: &str = "fs-module";\n' >"$sn/src/lib.rs"
printf '# fs-strs\n\nRun `cargo run -p fs-module`, see fs-module.\n' >"$sn/README.md"; repo "$sn"
printf '[[pair]]\nstep = 0\nrepo = "fs-strs"\nold = "fs-module"\nnew = "fs-kernel-module"\n' >"$n/map-strs.toml"
"${tool[@]}" rename --map "$n/map-strs.toml" --repos "$sn" >"$n/strs.out" 2>&1
check "B1 an exact crate-name literal in a test file follows the rename" has "$sn/tests/placement.rs" '["async-trait", "fs-kernel-module"]'
check "C1 a README hit is listed for docs-follow, never written" has "$n/strs.out" "docs-follow: README.md: 1 lines name an old crate"
check "C1 the README is untouched" has "$sn/README.md" "-p fs-module"
check "B1 a folder line, a longer string and a non-test file keep the old text" eval 'has "$sn/tests/placement.rs" "FOLDER: &str = \"fs-module\"" && has "$sn/tests/placement.rs" "\"fs-module = 1\"" && has "$sn/src/lib.rs" "\"fs-module\""'

# --- pointer MEMBERS (R-1 round c): `pointer --into-repo` calls the Rust gate (ONE definition of the text); needs the binary: $FS_RELEASE_BIN or target/debug of the tool
gate_bin="${FS_RELEASE_BIN:-}"; [ -n "$gate_bin" ] || gate_bin="$(ls /srv/FreeSynergy/.scratch/target/tool/tool/debug/fs-release "$here/../target/debug/fs-release" 2>/dev/null | head -1)"
if [ -n "$gate_bin" ] && [ -x "$gate_bin" ]; then
  pm="$n/member/fs-own"; mkdir -p "$pm/crates/core/src"
  printf '[workspace]\nresolver = "2"\nmembers = ["crates/core"]\n\n[workspace.package]\nversion = "0.2.5"\n' >"$pm/Cargo.toml"
  printf '[package]\nname = "fs-kernel-own"\nversion.workspace = true\nedition = "2021"\n' >"$pm/crates/core/Cargo.toml"; : >"$pm/crates/core/src/lib.rs"; repo "$pm"
  printf '[pointer]\nregistry = "freesynergy"\nedition = "2021"\nlicense = "MIT"\nrepository = "https://example.invalid/{repo}"\nmembers_dir = "crates/pointers"\n[[pair]]\nstep = 0\nrepo = "fs-own"\nold = "fs-own-old"\nnew = "fs-kernel-own"\npublished = true\n[[pair]]\nstep = 0\nrepo = "fs-own"\nold = "fs-own-unpub"\nnew = "fs-kernel-own2"\n' >"$n/map-member.toml"
  expect 0 "pointers: fs-own: 1 published rows, 0 findings" "M1 pointer --into-repo writes the member and the gate is green" -- pointer --map "$n/map-member.toml" --repo fs-own --into-repo "$pm" --gate-bin "$gate_bin"
  check "M1 the member: workspace version, path+version+registry dependency, publish list, header, glob in members, no member for the unpublished row" eval \
    'f="$pm/crates/pointers/fs-own-old/Cargo.toml"; has "$f" "version.workspace = true" && has "$f" "fs-kernel-own = { path = \"../../../crates/core\", version = \"0.2.5\", registry = \"freesynergy\" }" && has "$f" "publish = [\"freesynergy\"]" && has "$f" "generated - do not edit" && has "$pm/Cargo.toml" "crates/pointers/*" && [ ! -e "$pm/crates/pointers/fs-own-unpub" ]'
  printf 'pub fn hand() {}\n' >>"$pm/crates/pointers/fs-own-old/src/lib.rs"
  gate_out="$("$gate_bin" check-pointers "$pm" --repo fs-own --map "$n/map-member.toml" 2>&1)"; rc=$?
  if [ "$rc" -eq 1 ] && grep -qF "differs from the generated text" <<<"$gate_out"; then echo "ok   M1 counter: a hand edit of the member is red in the gate"; else echo "FAIL M1 hand edit not red (rc=$rc)"; fails=$((fails + 1)); fi
else
  echo "skip M1 pointer members: no fs-release binary (set FS_RELEASE_BIN)"
fi

# --- a qualified path `<T as old::Trait>` is no alias `use x as old`: the file is still written (it was skipped whole before)
q="$n/qual/fs-app"; mkdir -p "$q/src"
printf '[package]\nname = "fs-app"\n[dependencies]\nfs-module = "1"\n' >"$q/Cargo.toml"; printf 'use fs_module::A;\nfn f() { let _ = <A as fs_module::T>::x(); }\n' >"$q/src/lib.rs"; repo "$q"
printf '[[pair]]\nstep = 0\nrepo = "fs-app"\nold = "fs-module"\nnew = "fs-kernel-module"\n' >"$n/map-qual.toml"
"${tool[@]}" rename --map "$n/map-qual.toml" --repos "$q" >/dev/null 2>&1
check "Q1 a file with <A as old::T> and use old::A is written (both paths)" eval 'has "$q/src/lib.rs" "use fs_kernel_module::A;" && has "$q/src/lib.rs" "<A as fs_kernel_module::T>"'

# --- rustfmt: the renamed `use fs_..` lines sort differently; `chain write` runs `cargo fmt --all` in the changed Rust clones (CI: cargo fmt --check)
fo="$n/fmto"; mkdir -p "$fo/fs-fmt-app/src"
printf '[package]\nname = "fs-fmt-app"\nversion = "0.1.0"\nedition = "2021"\n[dependencies]\nfs-alpha = "1"\nfs-beta = "1"\n' >"$fo/fs-fmt-app/Cargo.toml"
printf 'use fs_alpha::A;\nuse fs_beta::B;\n\npub fn f(_: A, _: B) {}\n' >"$fo/fs-fmt-app/src/lib.rs"; repo "$fo/fs-fmt-app"
printf '[source]\nurl = "file://%s/{repo}"\n[[pair]]\nstep = 0\nrepo = "fs-fmt-app"\nold = "fs-alpha"\nnew = "fs-lib-zeta"\npublished = false\n' "$fo" >"$n/fmtmap.toml"
expect 0 "cloned fs-fmt-app" "FM0 clone the fmt fixture" -- chain clone --map "$n/fmtmap.toml" --work "$n/fmtw"
expect 0 "rustfmt: fs-fmt-app" "FM1 chain write formats the changed Rust clone" -- chain write --map "$n/fmtmap.toml" --work "$n/fmtw"
check "FM1 the renamed use lines are sorted: cargo fmt --check is green and the tree is clean (one commit)" eval \
  '(cd "$n/fmtw/fs-fmt-app" && cargo fmt --all --check && [ -z "$(git status --porcelain)" ] && [ "$(git rev-list --count HEAD)" -eq 2 ] && [ "$(grep -n "fs_lib_zeta" src/lib.rs | cut -d: -f1)" = 2 ])'

# --- the compile PROBE of a pointer (T2, round b): a complete pointer is green, a pointer that misses a path or has its OWN type is red
if command -v cargo-semver-checks >/dev/null 2>&1 && command -v cargo >/dev/null 2>&1; then
  po="$n/probe"; mkdir -p "$po/old/src" "$po/new/src"
  items='pub struct S { pub x: u8 }
pub enum E { A }
pub trait T { fn t(&self) {} }
pub struct G<X>(pub X);
pub struct L<'"'"'a>(pub &'"'"'a str);
pub fn f() {}
pub mod m { pub fn g() {} }
'
  printf '[package]\nname = "fs-pold"\nversion = "0.1.0"\nedition = "2021"\n[workspace]\n' >"$po/old/Cargo.toml"; printf '%s' "$items" >"$po/old/src/lib.rs"
  printf '[package]\nname = "fs-lib-pnew"\nversion = "0.1.1"\nedition = "2021"\n[workspace]\n' >"$po/new/Cargo.toml"; printf '%s' "$items" >"$po/new/src/lib.rs"
  mkptr() { rm -rf "$po/ptr"; mkdir -p "$po/ptr/src"
    printf '[package]\nname = "fs-pold"\nversion = "0.1.1"\nedition = "2021"\n[workspace]\n[dependencies]\nfs-lib-pnew = { path = "../new" }\n' >"$po/ptr/Cargo.toml"; printf '%s\n' "$1" >"$po/ptr/src/lib.rs"; }
  pargs=(probe --old fs-pold --new fs-lib-pnew --pointer "$po/ptr" --new-dir "$po/new" --baseline "$po/old" --work "$po/work")
  mkptr 'pub use fs_lib_pnew::*;'
  expect 0 "compiles" "PR1 a complete pointer (pub use new::*) passes the probe: paths, identity lines, generic type by name only" -- "${pargs[@]}"
  expect 0 "1 name only" "PR1 the generic type with a type parameter is proven by its name only, the lifetime one gets an identity line" -- "${pargs[@]}"
  mkptr 'pub use fs_lib_pnew::{E, G, L, S, T, f};'
  expect 1 "does not compile" "PR2 a pointer that misses a path (mod m) is red" -- "${pargs[@]}"
  mkptr 'pub use fs_lib_pnew::*;
pub struct S { pub x: u8 }'
  expect 1 "does not compile" "PR3 a pointer with its OWN struct S (same name, other type) is red: one identity, not only a name" -- "${pargs[@]}"
else
  echo "skip PR: cargo-semver-checks is not installed (the probe needs it for the item list)"
fi

# --- the probe baseline skips a published POINTER: after publication the newest `.crate` of the old name is the pointer (no items), the baseline is the newest real one
nb="$n/nb"; mkdir -p "$nb/crates/fs-pb" "$nb/mk/real/fs-pb-0.1.10/src" "$nb/mk/ptr/fs-pb-0.1.11/src"
printf 'pub fn f() {}\n' >"$nb/mk/real/fs-pb-0.1.10/src/lib.rs"
printf '//! generated - do not edit. Pattern: Strangler Fig - the old name stays a thin pointer.\npub use fs_kernel_pb::*;\n' >"$nb/mk/ptr/fs-pb-0.1.11/src/lib.rs"
(cd "$nb/mk/real" && tar -czf "$nb/crates/fs-pb/fs-pb-0.1.10.crate" fs-pb-0.1.10); (cd "$nb/mk/ptr" && tar -czf "$nb/crates/fs-pb/fs-pb-0.1.11.crate" fs-pb-0.1.11)
check "NB1 the baseline is the newest REAL crate (0.1.10), not the published pointer 0.1.11" eval \
  '[ "$(python3 -I -c "import sys; sys.path.insert(0, \"$here/rename_lib/..\"); from rename_lib.member import newest_crate; print(newest_crate(\"$nb\", \"fs-pb\")[0])")" = "(0, 1, 10)" ]'
rm "$nb/crates/fs-pb/fs-pb-0.1.10.crate"
check "NB2 only a pointer in the registry: no baseline (None), never the pointer itself" eval \
  '[ "$(python3 -I -c "import sys; sys.path.insert(0, \"$here/rename_lib/..\"); from rename_lib.member import newest_crate; print(newest_crate(\"$nb\", \"fs-pb\"))")" = "None" ]'

# --- Cargo.lock: a tracked lock names the workspace members; after write + version it is refreshed offline and committed (CI runs --locked)
lo="$n/lko"; mkdir -p "$lo/fs-lib-lk/src" "$lo/fs-app-lk/src" "$n/lkidx/3/f"
printf '[package]\nname = "fs-lk"\nversion = "0.2.0"\nedition = "2021"\n' >"$lo/fs-lib-lk/Cargo.toml"; : >"$lo/fs-lib-lk/src/lib.rs"
printf '[package]\nname = "fs-app-lk"\nversion = "0.1.0"\nedition = "2021"\n[dependencies]\nfs-lk = { version = "0.2.0", registry = "freesynergy" }\n' >"$lo/fs-app-lk/Cargo.toml"; : >"$lo/fs-app-lk/src/lib.rs"
(cd "$lo/fs-lib-lk" && cargo generate-lockfile --offline >/dev/null 2>&1)
repo "$lo/fs-lib-lk"; repo "$lo/fs-app-lk"
mkdir -p "$n/lkidx/fs/-l"; printf '{"name":"fs-lk","vers":"0.2.0","yanked":false,"features":{}}\n' >"$n/lkidx/fs/-l/fs-lk"
printf '[source]\nurl = "file://%s/{repo}"\nextra_repos = ["fs-app-lk"]\n[pointer]\nregistry = "freesynergy"\n[[pair]]\nstep = 0\nrepo = "fs-lib-lk"\nold = "fs-lk"\nnew = "fs-lib-lk"\npublished = true\n' "$lo" >"$n/lkmap.toml"
expect 0 "cloned fs-lib-lk" "LK0 clone the lock fixture" -- chain clone --map "$n/lkmap.toml" --work "$n/lkw"
expect 0 "committed locally in" "LK1 chain write" -- chain write --map "$n/lkmap.toml" --work "$n/lkw"
expect 0 "lock: fs-lib-lk: Cargo.lock refreshed offline and committed" "LK2 chain version refreshes the tracked lock and commits it; a dependent that cannot resolve is 'at its step'" -- chain version --map "$n/lkmap.toml" --work "$n/lkw" --index "$n/lkidx"
check "LK2 cargo metadata --locked --offline is green and the lock names the new member at the continued version" eval \
  '(cd "$n/lkw/fs-lib-lk" && cargo metadata --format-version 1 --locked --offline >/dev/null 2>&1 && grep -q "name = \"fs-lib-lk\"" Cargo.lock && [ -z "$(git status --porcelain)" ])'

# --- chain version (T1): the version line continues under the new name, pins in dependents, CHANGELOG, semver.yml, golden; `--step` and `only_repo`
vo="$n/vorigin"; vw="$n/vwork"; mkdir -p "$vo"
va="$vo/fs-lib-a"; vb="$vo/fs-app"; vc="$vo/fs-kernel-types"
mkdir -p "$va/crates/fs-a/src" "$va/crates/fs-a-bin/src" "$va/.github/workflows" "$va/crates/fs-a-bin/tests/golden" "$vb/src" "$vc/crates/regenerate/src" "$vo/fs-lib-keep/crates/regenerate/src" "$vo/fs-lib-keep/crates/fs-b/src"
printf '[workspace]\nmembers = ["crates/fs-a", "crates/fs-a-bin"]\n[workspace.package]\nversion = "0.3.0"\n' >"$va/Cargo.toml"
printf '[package]\nname = "fs-a"\nversion.workspace = true\n' >"$va/crates/fs-a/Cargo.toml"; : >"$va/crates/fs-a/src/lib.rs"
printf '[package]\nname = "fs-a-bin"\nversion.workspace = true\n[dependencies]\nfs-a = { path = "../fs-a", version = "0.3.0" }\nserde = { version = "0.3.0" }\n' >"$va/crates/fs-a-bin/Cargo.toml"; : >"$va/crates/fs-a-bin/src/lib.rs"
printf '{"tool": "fs-a-bin 0.3.0"}\n' >"$va/crates/fs-a-bin/tests/golden/m.json"
printf '# Changelog\n\n## 0.3.0\n\n### English\n\n- first.\n' >"$va/CHANGELOG.md"
printf 'jobs:\n  semver:\n    steps:\n      - name: semver fs-a\n        with:\n          package: fs-a\n          version: "0.3.0"\n' >"$va/.github/workflows/semver.yml"
printf '[package]\nname = "fs-app"\nversion = "0.0.1"\n[dependencies]\nfs-a = { version = "0.3.0", registry = "freesynergy" }\nfs-g = { git = "https://example.invalid/fs-a", rev = "abc" }\n' >"$vb/Cargo.toml"; printf 'x\n' >"$vb/src/lib.rs"
printf '[workspace]\nmembers = ["crates/regenerate"]\n[workspace.package]\nversion = "0.1.0"\n' >"$vc/Cargo.toml"; printf '[package]\nname = "regenerate"\nversion.workspace = true\n' >"$vc/crates/regenerate/Cargo.toml"; : >"$vc/crates/regenerate/src/lib.rs"
printf '# Changelog\n\n## Unreleased\n\n- something\n' >"$vc/CHANGELOG.md"
printf '[workspace]\nmembers = ["crates/regenerate"]\n[workspace.package]\nversion = "0.2.0"\n' >"$vo/fs-lib-keep/Cargo.toml"; printf '[package]\nname = "regenerate"\nversion.workspace = true\n' >"$vo/fs-lib-keep/crates/regenerate/Cargo.toml"; : >"$vo/fs-lib-keep/crates/regenerate/src/lib.rs"
printf '[package]\nname = "fs-b"\nversion = "0.2.0"\n' >"$vo/fs-lib-keep/crates/fs-b/Cargo.toml"
for r in "$va" "$vb" "$vc" "$vo/fs-lib-keep"; do repo "$r"; done
cat >"$n/vmap.toml" <<MAP
[source]
url = "file://$vo/{repo}"
extra_repos = ["fs-app", "fs-lib-keep"]
[pointer]
registry = "freesynergy"
[[pair]]
step = 0
repo = "fs-lib-a"
old = "fs-a"
new = "fs-lib-a"
published = true
[[pair]]
step = 0
repo = "fs-lib-a"
old = "fs-a-bin"
new = "fs-lib-a-bin"
published = false
[[pair]]
step = 0
repo = "fs-kernel-types"
old = "regenerate"
new = "fs-kernel-types-regenerate"
published = false
only_repo = true
[[pair]]
step = 1
repo = "fs-lib-keep"
old = "fs-b"
new = "fs-lib-b"
published = false
MAP
mkdir -p "$n/vidx/3/f" "$n/vidx/fs/-a"; printf '{"name":"fs-a","vers":"0.2.9","yanked":false,"features":{}}\n{"name":"fs-a","vers":"0.3.0","yanked":false,"features":{"x":[]}}\n' >"$n/vidx/fs/-a/fs-a"
expect 0 "cloned fs-lib-a" "V0 chain clone for the version fixture" -- chain clone --map "$n/vmap.toml" --work "$vw"
expect 0 "committed locally in" "V0 chain write --step 0 forwards the step (the step 1 row is not written)" -- chain write --map "$n/vmap.toml" --step 0 --work "$vw"
check "V0 --step: the step 1 crate keeps its name; only_repo: regenerate is renamed in its own repo only" eval \
  'has "$vw/fs-lib-keep/crates/fs-b/Cargo.toml" "name = \"fs-b\"" && has "$vw/fs-lib-keep/crates/regenerate/Cargo.toml" "name = \"regenerate\"" && has "$vw/fs-kernel-types/crates/regenerate/Cargo.toml" "name = \"fs-kernel-types-regenerate\""'
expect 0 "versions: fs-lib-a 0.3.1" "V1 chain version: the new version is the next patch of the LAST published old version" -- chain version --map "$n/vmap.toml" --step 0 --work "$vw" --index "$n/vidx"
check "V1 workspace version, path dependency version and a non-path version of a foreign crate" eval \
  'has "$vw/fs-lib-a/Cargo.toml" "version = \"0.3.1\"" && has "$vw/fs-lib-a/crates/fs-a-bin/Cargo.toml" "fs-lib-a = { path = \"../fs-a\", version = \"0.3.1\" }" && has "$vw/fs-lib-a/crates/fs-a-bin/Cargo.toml" "serde = { version = \"0.3.0\" }"'
check "V1 the dependent pins the new name at the continued version; a git dependency is left alone" eval \
  'has "$vw/fs-app/Cargo.toml" "fs-lib-a = { version = \"0.3.1\", registry = \"freesynergy\" }" && has "$vw/fs-app/Cargo.toml" "fs-g = { git"'
check "V1 CHANGELOG line in the English part of the new section, semver.yml head version, golden tool version" eval \
  'grep -q "^## 0.3.1" "$vw/fs-lib-a/CHANGELOG.md" && grep -q "Renamed (name wave, stage 2): \`fs-a\` is now \`fs-lib-a\`" "$vw/fs-lib-a/CHANGELOG.md" && has "$vw/fs-lib-a/.github/workflows/semver.yml" "version: \"0.3.1\"" && has "$vw/fs-lib-a/crates/fs-a-bin/tests/golden/m.json" "fs-a-bin 0.3.1"'
check "V1 a repo of unpublished rows only keeps its version and an Unreleased heading is untouched" eval \
  '! git -C "$vw/fs-kernel-types" show HEAD --stat | grep -q Cargo.toml || has "$vw/fs-kernel-types/CHANGELOG.md" "## Unreleased"'
check "V1 one more commit in the changed clones, the origins untouched" eval '[ "$(git -C "$vw/fs-lib-a" rev-list --count HEAD)" -ge 3 ] && [ "$(git -C "$vo/fs-lib-a" rev-list --count HEAD)" -eq 1 ]'
expect 0 "nothing to do" "V2 chain version is idempotent" -- chain version --map "$n/vmap.toml" --step 0 --work "$vw" --index "$n/vidx"
expect 2 "--index" "V3 chain version needs the index" -- chain version --map "$n/vmap.toml" --step 0 --work "$vw"
printf '{"name":"fs-a","vers":"0.3.0","yanked":false,"features":{}}\n' >"$n/vidx/fs/-a/fs-a"

# --- the pointer-probe step of semver.yml must stay valid YAML: a plain scalar name must not hold ": " (first real run: "workflow file issue")
check "M2 the generated pointer-probe step name has no colon followed by a space" env HERE="$here" python3 -I -c '
import os, re
src = open(os.path.join(os.environ["HERE"], "rename_lib", "member.py")).read()
m = re.search(r"- name: \{PROBE_NAME\} (\([^\n]*?\))\\n", src)
assert m and ": " not in m.group(1), m and m.group(1)
'

if [ "$fails" -eq 0 ]; then echo "all ok"; else echo "$fails failed"; exit 1; fi
