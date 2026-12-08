#!/usr/bin/env bash
# Self test of scripts/umbenennen with small fixtures: dry run (plan, clashes, retired names), after-check (leftovers, replaces,
# retired list) and the name lock, with counter-checks (every rule must really turn the result red).
#   bash scripts/test_umbenennen.sh
set -uo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
tool=(python3 -I "$here/umbenennen")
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

has() { grep -qF -- "$2" "$1"; }
mk() { # mk <dir>: the world before the rename
  mkdir -p "$1/fs-wiki/crates/fs-wiki-core" "$1/fs-wiki/.github/workflows" "$1/fs-app" "$1/fs-catalog" "$1/fs-documentation/docs/de"
  printf '[package]\nname = "fs-wiki-core"\nversion = "0.0.10"\n' >"$1/fs-wiki/crates/fs-wiki-core/Cargo.toml"
  printf '[package]\nname = "fs-wiki"\n' >"$1/fs-wiki/Cargo.toml"
  printf 'jobs:\n  b:\n    steps:\n      - run: cargo build -p fs-wiki-*\n' >"$1/fs-wiki/.github/workflows/release.yml"
  printf '[dependencies]\nfs-wiki-core = { git = "https://github.com/FreeSynergy-Net/fs-wiki", tag = "v0.0.10" }\n' >"$1/fs-app/Cargo.toml"
  printf '[[package]]\nid = "fs-wiki"\nkind = "program"\n' >"$1/fs-catalog/packages.toml"
  printf 'Das Wiki fs-wiki ist ein Programm. Nicht fs-wikipedia.\n' >"$1/fs-documentation/docs/de/wiki.md"
  : >"$1/retired.txt"
}
# the crate table of the program: every crate is a row of its own (no prefix rule)
printf 'fs-wiki fs-text\nfs-wiki-core fs-text-core  # a crate of the program\n' >"$tmp/wiki.tsv"
args() { echo --table "$tmp/wiki.tsv" --old fs-wiki --new fs-text --repos "$1/fs-wiki" "$1/fs-app" --catalog "$1/fs-catalog" --docs "$1/fs-documentation" --retired "$1/retired.txt" --state "$1/state.$RANDOM"; }

w="$tmp/w1"; mk "$w"
# shellcheck disable=SC2046
expect 0 "crates: 2" "dry run lists crates, CI, pins, catalog, docs" -- dry-run $(args "$w")
# shellcheck disable=SC2046
expect 0 "new=fs-text-core" "dry run plans the new crate name" -- dry-run $(args "$w")
# shellcheck disable=SC2046
expect 0 "docs: 1" "fs-wikipedia is not the old name" -- dry-run $(args "$w")

echo "fs-text -> fs-other  # test" >"$w/retired.txt"
# shellcheck disable=SC2046
expect 1 "never given out again" "red: the new name was given up before" -- dry-run $(args "$w")
printf 'fs-wiki -> fs-x\n' >"$w/retired.txt"
# shellcheck disable=SC2046
expect 1 "already retired" "red: the old name is already retired" -- dry-run $(args "$w")
: >"$w/retired.txt"

mkdir "$w/fs-text"
# shellcheck disable=SC2046
expect 1 "already exists" "red: a checkout of the new name exists" -- dry-run --old fs-wiki --new fs-text --repos "$w/fs-wiki" "$w/fs-app" "$w/fs-text"
rmdir "$w/fs-text"
printf '[[package]]\nid = "fs-text"\n' >>"$w/fs-catalog/packages.toml"
# shellcheck disable=SC2046
expect 1 "catalog already has an entry" "red: catalog entry of the new name exists" -- dry-run $(args "$w")

expect 1 "not of the form" "red: bad name form" -- dry-run --old wiki --new fs-text --repos "$w/fs-wiki"
expect 1 "are equal" "red: equal names" -- dry-run --old fs-wiki --new fs-wiki --repos "$w/fs-wiki"
expect 2 "not a folder" "bad input: missing folder" -- dry-run --old fs-wiki --new fs-text --repos "$w/nope"
mkdir "$tmp/empty"
expect 1 "nothing in the given places" "red: wrong folders" -- dry-run --old fs-wiki --new fs-text --repos "$tmp/empty"

# --- after: the finished state
v="$tmp/w2"; mk "$v"
rm -rf "$v/fs-wiki/crates/fs-wiki-core"; mkdir -p "$v/fs-wiki/crates/fs-text-core"
printf '[package]\nname = "fs-text-core"\n' >"$v/fs-wiki/crates/fs-text-core/Cargo.toml"
printf '[package]\nname = "fs-text"\n' >"$v/fs-wiki/Cargo.toml"
printf 'jobs:\n  b:\n    steps:\n      - run: cargo build -p fs-text-*\n' >"$v/fs-wiki/.github/workflows/release.yml"
printf '[dependencies]\nfs-text-core = { git = "https://github.com/FreeSynergy-Net/fs-text", tag = "v0.0.11" }\n' >"$v/fs-app/Cargo.toml"
printf '[[package]]\nid = "fs-text"\nreplaces = ["fs-wiki"]\n' >"$v/fs-catalog/packages.toml"
printf 'Das Programm fs-text.\n' >"$v/fs-documentation/docs/de/wiki.md"
printf 'fs-wiki -> fs-text  # ADR 0080\n' >"$v/retired.txt"
# shellcheck disable=SC2046
expect 0 "green" "after: everything renamed" -- after $(args "$v")

printf '[package]\nname = "fs-wiki-core"\n' >"$v/fs-wiki/crates/fs-text-core/Cargo.toml"
# shellcheck disable=SC2046
expect 1 "crate 'fs-wiki-core' still named" "red: old crate name left" -- after $(args "$v")
printf '[package]\nname = "fs-text-core"\n' >"$v/fs-wiki/crates/fs-text-core/Cargo.toml"

printf 'fs-wiki-core = { git = "https://github.com/FreeSynergy/fs-wiki", tag = "v0.0.10" }\n' >"$v/fs-app/Cargo.toml"
# shellcheck disable=SC2046
expect 1 "pin to the old name" "red: old pin left" -- after $(args "$v")
printf 'fs-text-core = { git = "https://github.com/FreeSynergy-Net/fs-text", tag = "v0.0.11" }\n' >"$v/fs-app/Cargo.toml"

printf 'cargo build -p fs-wiki-core\n' >"$v/fs-wiki/.github/workflows/release.yml"
# shellcheck disable=SC2046
expect 1 "old name is still in" "red: old name in CI" -- after $(args "$v")
printf 'cargo build -p fs-text-core\n' >"$v/fs-wiki/.github/workflows/release.yml"

printf 'Siehe fs-wiki.\n' >"$v/fs-documentation/docs/de/wiki.md"
# shellcheck disable=SC2046
expect 1 "old name still in the docs" "red: old name in docs" -- after $(args "$v")
# shellcheck disable=SC2046
expect 0 "green" "old name in an allowed history page" -- after $(args "$v") --allow 'docs/de/wiki.md'
printf 'Das Programm fs-text.\n' >"$v/fs-documentation/docs/de/wiki.md"

printf '[[package]]\nid = "fs-text"\n' >"$v/fs-catalog/packages.toml"
# shellcheck disable=SC2046
expect 1 "has no replaces" "red: replaces missing" -- after $(args "$v")
printf '[[package]]\nid = "fs-text"\nreplaces = ["fs-wiki"]\n' >"$v/fs-catalog/packages.toml"

: >"$v/retired.txt"
# shellcheck disable=SC2046
expect 1 "not on the retired list" "red: old name not retired" -- after $(args "$v")

# --- retire
expect 0 "retired: fs-wiki -> fs-text" "retire appends" -- retire --old fs-wiki --new fs-text --retired "$v/retired.txt"
expect 0 "already retired, same pair" "retire twice for the same pair is a no-op (the loop back to umbau)" -- retire --old fs-wiki --new fs-text --retired "$v/retired.txt"
if [ "$(grep -c '^fs-wiki -> fs-text' "$v/retired.txt")" -eq 1 ]; then echo "ok   retire twice: still exactly one entry"; else echo "FAIL retire twice wrote a second entry"; fails=$((fails + 1)); fi
expect 1 "already retired" "retire for the same old name with ANOTHER new name is refused" -- retire --old fs-wiki --new fs-other --retired "$v/retired.txt"
expect 1 "never given out again" "retire onto a retired name is refused" -- retire --old fs-text --new fs-wiki --retired "$v/retired.txt"
# shellcheck disable=SC2046
expect 0 "green" "after is green once retired" -- after $(args "$v")

# --- A1: the same pair is idempotent only while the new name was not given up in the meantime
printf 'fs-a -> fs-b\nfs-b -> fs-c\n' >"$v/recycle.txt"
expect 1 "never given out again" "retire a -> b is refused when b was given up (b -> c)" -- retire --old fs-a --new fs-b --retired "$v/recycle.txt"
printf 'fs-a -> fs-x\nfs-a -> fs-b\n' >"$v/twice.txt"
expect 1 "already retired" "retire a -> b is refused when the list has another entry for a" -- retire --old fs-a --new fs-b --retired "$v/twice.txt"
if [ "$(wc -l <"$v/recycle.txt")" -eq 2 ] && [ "$(wc -l <"$v/twice.txt")" -eq 2 ]; then echo "ok   the refused retires wrote nothing"; else echo "FAIL a refused retire wrote"; fails=$((fails + 1)); fi
cp "$v/retired.txt" "$v/retired.keep"
printf 'fs-text -> fs-neu\n' >>"$v/retired.txt"
# shellcheck disable=SC2046
expect 1 "inconsistent" "after is red when the new name was given up since" -- after $(args "$v")
cp "$v/retired.keep" "$v/retired.txt"

# --- round counter of `after` (the script counts, rc 3 from the third red round, green resets)
printf 'Siehe fs-wiki.\n' >"$v/fs-documentation/docs/de/wiki.md"
st=(--table "$tmp/wiki.tsv" --old fs-wiki --new fs-text --repos "$v/fs-wiki" "$v/fs-app" --catalog "$v/fs-catalog" --docs "$v/fs-documentation" --retired "$v/retired.txt" --state "$v/rounds")
expect 1 "runde=1" "after: red round 1" -- after "${st[@]}"
expect 1 "runde=2" "after: red round 2" -- after "${st[@]}"
expect 3 "runde=3" "after: red round 3 escalates (rc 3)" -- after "${st[@]}"
printf 'Das Programm fs-text.\n' >"$v/fs-documentation/docs/de/wiki.md"
expect 0 "runde=0" "after: green resets the counter" -- after "${st[@]}"
printf 'Siehe fs-wiki.\n' >"$v/fs-documentation/docs/de/wiki.md"
expect 1 "runde=1" "after: red starts at 1 again after green" -- after "${st[@]}"
js="$tmp/after.json"
"${tool[@]}" after "${st[@]}" --json "$js" >/dev/null
if python3 -I -c 'import json,sys; d=json.load(open(sys.argv[1])); sys.exit(0 if d["red"] is True and d["runde"]==2 else 1)' "$js"; then
  echo "ok   after: the JSON carries red and runde"; else echo "FAIL after: JSON"; fails=$((fails + 1)); fi
"${tool[@]}" dry-run --old fs-wiki --new fs-text --repos "$tmp/nope" --json "$js" >/dev/null
if python3 -I -c 'import json,sys; d=json.load(open(sys.argv[1])); sys.exit(0 if d["red"] is None else 1)' "$js"; then
  echo "ok   bad input: the JSON has red = null (never green)"; else echo "FAIL bad input JSON"; fails=$((fails + 1)); fi

# --- state file: the default is a private per-user folder (never a predictable name in /tmp), and a symlink is never followed
xs="$tmp/xdg"; mkdir -p "$xs"
nostate=(--old fs-wiki --new fs-text --repos "$v/fs-wiki" "$v/fs-app" --catalog "$v/fs-catalog" --docs "$v/fs-documentation" --retired "$v/retired.txt")
XDG_STATE_HOME="$xs" "${tool[@]}" after "${nostate[@]}" >/dev/null 2>&1
if [ -f "$xs/freesynergy/umbenennen-fs-wiki-fs-text-runde" ] && [ "$(stat -c %a "$xs/freesynergy")" = 700 ]; then
  echo "ok   default state file lies in the private state folder (0700)"; else echo "FAIL default state folder"; fails=$((fails + 1)); fi
victim="$tmp/victim"; : >"$victim"; rm -f "$xs/freesynergy/umbenennen-fs-wiki-fs-text-runde"
ln -s "$victim" "$xs/freesynergy/umbenennen-fs-wiki-fs-text-runde"
out="$(XDG_STATE_HOME="$xs" "${tool[@]}" after "${nostate[@]}" 2>&1)"; rc=$?
if [ "$rc" -eq 2 ] && [ ! -s "$victim" ]; then echo "ok   a symlinked state file is refused (rc 2) and the target stays untouched"; else
  echo "FAIL symlink state: rc=$rc"; fails=$((fails + 1)); fi

# --- the catalog is read by `id` (not `name`): an entry with only a display name `fs-wiki` is no catalog hit
c="$tmp/w3"; mk "$c"
printf '[[package]]\nname = "fs-wiki"\n' >"$c/fs-catalog/packages.toml"
# shellcheck disable=SC2046
expect 0 "catalog: 0" "catalog by id: a display name fs-wiki is no entry" -- dry-run $(args "$c")
mk "$c"
# shellcheck disable=SC2046
expect 0 "catalog: 1" "catalog by id: id = fs-wiki is the entry (counter-check of the line above)" -- dry-run $(args "$c")

# --- more places: .desktop, Cargo.lock, source strings, FS_<OLD>_ROOT
d="$tmp/w4"; mk "$d"
mkdir -p "$d/fs-wiki/packaging" "$d/fs-wiki/src"
printf '[Desktop Entry]\nName=Wiki\nExec=fs-wiki %%U\n' >"$d/fs-wiki/packaging/net.freesynergy.Wiki.desktop"
printf '[[package]]\nname = "fs-wiki-core"\nversion = "0.0.10"\n' >"$d/fs-wiki/Cargo.lock"
printf 'const ROOT: &str = "FS_WIKI_ROOT";\nconst DIR: &str = ".local/share/fs-wiki";\nfn m() { eprintln!("fs-wiki: failed"); }\nuse fs_wiki_core::x;\nlet fs_wikipedia = 1;\n' >"$d/fs-wiki/src/main.rs"
# shellcheck disable=SC2046
expect 0 "desktop: 1" "dry run lists the .desktop file (Exec=)" -- dry-run $(args "$d")
# shellcheck disable=SC2046
expect 0 "lock: 1" "dry run lists Cargo.lock" -- dry-run $(args "$d")
# shellcheck disable=SC2046
expect 0 "source: 4" "dry run lists source strings (env, path, message, snake path), not fs_wikipedia" -- dry-run $(args "$d")
# shellcheck disable=SC2046
expect 1 "old name still in the source" "after: red for a source string" -- after $(args "$d")
# shellcheck disable=SC2046
expect 1 "old name still in the desktop file" "after: red for the .desktop file" -- after $(args "$d")
# shellcheck disable=SC2046
expect 1 "old name still in the lock" "after: red for Cargo.lock" -- after $(args "$d")

# --- keep (L2): kept with grund and bereich, the others stay open, stale patterns are red, bad input is rc 2
kj='[{"pattern":"FS_WIKI_ROOT","grund":"Datenpfad bleibt","bereich":"sonstiges"},{"pattern":"packaging/.*desktop Name|Exec=fs-wiki","grund":"Binary als Link","bereich":"PROGRAM"}]'
# shellcheck disable=SC2046
expect 0 "kept: 2" "keep: two hits kept on purpose" -- dry-run $(args "$d") --keep "$kj"
# shellcheck disable=SC2046
expect 0 "source: 3" "keep: the other source hits stay open" -- dry-run $(args "$d") --keep "$kj"
# shellcheck disable=SC2046
expect 0 "bereich=PROGRAM" "keep: bereich is in the result" -- dry-run $(args "$d") --keep "$kj"
# shellcheck disable=SC2046
expect 0 "grund=Binary als Link" "keep: grund is in the result" -- dry-run $(args "$d") --keep "$kj"
# shellcheck disable=SC2046
expect 1 "matches no hit" "keep: a stale pattern is red" -- dry-run $(args "$d") --keep '[{"pattern":"NOTHING_LIKE_THIS","grund":"x","bereich":"Typ"}]'
# shellcheck disable=SC2046
expect 2 "bereich" "keep: an unknown bereich is bad input" -- dry-run $(args "$d") --keep '[{"pattern":"a","grund":"x","bereich":"Zeug"}]'
# shellcheck disable=SC2046
expect 2 "--keep" "keep: not JSON is bad input" -- dry-run $(args "$d") --keep 'nope'
# the [[bin]] name line of a Cargo.toml is told apart from the [package] name line by its section
printf '[package]\nname = "fs-wiki"\n[[bin]]\nname = "fs-wiki"\n' >"$d/fs-wiki/Cargo.toml"
kb='[{"pattern":"\\[\\[bin\\]\\] name = \"fs-wiki\"","grund":"Binary als Link","bereich":"PROGRAM"}]'
js="$tmp/keep.json"
# args prints plain words (mktemp paths without blanks) and must split into separate options
# shellcheck disable=SC2046
"${tool[@]}" dry-run $(args "$d") --keep "$kb" --json "$js" >/dev/null
if python3 -I -c 'import json,sys; d=json.load(open(sys.argv[1])); sys.exit(0 if len(d["plan"]["kept"])==1 and len([c for c in d["plan"]["crates"] if c["file"]=="Cargo.toml"])==1 else 1)' "$js"; then
  echo "ok   keep: only the [[bin]] line is kept, the [package] line stays a crate hit"; else echo "FAIL keep by section"; fails=$((fails + 1)); fi
# after: green only when every remaining hit is kept (everything else renamed)
e="$tmp/w5"; mk "$e"; rm -rf "$e/fs-wiki/crates/fs-wiki-core"
printf '[package]\nname = "fs-text"\n[[bin]]\nname = "fs-wiki"\n' >"$e/fs-wiki/Cargo.toml"
printf '[[package]]\nid = "fs-text"\nreplaces = ["fs-wiki"]\n' >"$e/fs-catalog/packages.toml"
printf 'x\n' >"$e/fs-documentation/docs/de/wiki.md"; printf 'fs-wiki -> fs-text\n' >"$e/retired.txt"
printf 'jobs: {}\n' >"$e/fs-wiki/.github/workflows/release.yml"; printf 'fs-text = 1\n' >"$e/fs-app/Cargo.toml"
# shellcheck disable=SC2046
expect 1 "old name still in the source" "after: the bin name is open without keep" -- after $(args "$e")
# shellcheck disable=SC2046
expect 0 "kept: 1" "after: green when the only hit is kept" -- after $(args "$e") --keep "$kb"
# shellcheck disable=SC2046
expect 1 "stale entry" "after: a kept name that vanished is red" -- after $(args "$e") --keep '[{"pattern":"Exec=fs-wiki","grund":"x","bereich":"PROGRAM"}]'

# --- allow works in the dry run too
printf 'Siehe fs-wiki.\n' >"$d/fs-documentation/docs/de/wiki.md"
# shellcheck disable=SC2046
expect 0 "allowed: 1" "allow in the dry run: the history page is allowed" -- dry-run $(args "$d") --allow 'docs/de/wiki.md'
# shellcheck disable=SC2046
expect 0 "docs: 0" "allow in the dry run: no open docs hit" -- dry-run $(args "$d") --allow 'docs/de/wiki.md'

# --- git: only tracked files are hits, untracked ones are a warning; a repo outside --repos is searched on origin/main
g="$tmp/w6"; mk "$g"
gitc() { git -C "$1" -c user.name=t -c user.email=t@example.invalid "${@:2}"; }
mkrepo() { git init -q -b unreviewed/t "$1"; gitc "$1" add -A; gitc "$1" commit -q -m x; git -C "$1" update-ref refs/remotes/origin/main HEAD; }
printf 'fs-wiki-tmp\n' >"$g/fs-wiki/.gitignore.tmp"; rm "$g/fs-wiki/.gitignore.tmp"
mkrepo "$g/fs-wiki"
printf 'notes: fs-wiki\n' >"$g/fs-wiki/NOTES.txt"
printf 'build/\n' >"$g/fs-wiki/.gitignore"; mkdir -p "$g/fs-wiki/build"; printf 'fs-wiki\n' >"$g/fs-wiki/build/out.txt"
mkdir -p "$g/fs-other"; printf 'fs-wiki wird gebraucht\n' >"$g/fs-other/README.md"; mkrepo "$g/fs-other"
# shellcheck disable=SC2046
expect 0 "untracked: 1" "git: an untracked file naming the old name is only a warning" -- dry-run $(args "$g")
# shellcheck disable=SC2046
expect 0 "warn: 1 untracked" "git: the warning is printed" -- dry-run $(args "$g")
# shellcheck disable=SC2046
expect 0 "source: 0" "git: untracked and ignored files are not hits" -- dry-run $(args "$g")
# shellcheck disable=SC2046
expect 0 "outside: 1" "outside: fs-other on origin/main names the old name" -- dry-run $(args "$g")
# shellcheck disable=SC2046
expect 0 "repo=$g/fs-other" "outside: the repo and file are listed" -- dry-run $(args "$g")
# shellcheck disable=SC2046
expect 0 "kept: 1" "outside: kept by a pattern with the repo name" -- dry-run $(args "$g") --keep '[{"pattern":"fs-other README.md","grund":"gehoert dem anderen Repo","bereich":"sonstiges"}]'
# shellcheck disable=SC2046
expect 0 "outside: 0" "outside: --repos names the repo, so it is not searched twice" -- dry-run --old fs-wiki --new fs-text --repos "$g/fs-wiki" "$g/fs-other" --world "$g"
printf 'wieder fs-wiki\n' >"$g/fs-other/README.md"
# a change that is not on origin/main (not committed) does not count: the search reads origin/main
# shellcheck disable=SC2046
expect 0 "outside: 1" "outside: only origin/main counts, not the working tree" -- dry-run $(args "$g")

# --- rename: only the table, only manifests and Rust paths, keep lines skipped, idempotent, never on main
r="$tmp/w7"; mk "$r"; mkdir -p "$r/fs-wiki/crates/fs-wiki" "$r/fs-wiki/src"
printf '[package]\nname = "fs-wiki"\n[[bin]]\nname = "fs-wiki"\n' >"$r/fs-wiki/crates/fs-wiki/Cargo.toml"
printf 'use fs_wiki_core::x; // fs-wikipedia stays\nconst P: &str = "fs-wiki-core";\nextern crate fs_wiki as w;\n' >"$r/fs-wiki/src/lib.rs"
printf '[dependencies.fs-wiki-core]\npath = "x"\n[dependencies]\nw = { package = "fs-wiki", path = "y" }\n[features]\nf = ["fs-wiki-core/a"]\n' >"$r/fs-wiki/crates/fs-wiki-core/extra.txt"
cat "$r/fs-wiki/crates/fs-wiki-core/extra.txt" >>"$r/fs-wiki/crates/fs-wiki-core/Cargo.toml"; rm "$r/fs-wiki/crates/fs-wiki-core/extra.txt"
printf '[dependencies]\nfs-wiki-core = { git = "https://github.com/FreeSynergy-Net/fs-wiki", tag = "v0.0.10" }\n' >>"$r/fs-wiki/Cargo.toml"
printf 'siehe https://github.com/FreeSynergy-Net/fs-wiki/releases und fs-wiki-core\n' >"$r/fs-wiki/README.md"
mkrepo "$r/fs-wiki"
wt=(--table "$tmp/wiki.tsv" --old fs-wiki --new fs-text --repos "$r/fs-wiki")
printf 'dirty\n' >"$r/fs-wiki/untracked-but-tracked.txt"; git -C "$r/fs-wiki" add untracked-but-tracked.txt
expect 1 "uncommitted changes" "rename refuses a dirty tree" -- rename "${wt[@]}"
git -C "$r/fs-wiki" -c user.name=t -c user.email=t@t commit -q -m dirty
rk='[{"pattern":"extern crate","grund":"bleibt","bereich":"sonstiges"}]'
"${tool[@]}" rename "${wt[@]}" --keep "$rk" >"$tmp/rename.out" 2>&1; rc=$?
core="$r/fs-wiki/crates/fs-wiki-core/Cargo.toml"
if [ "$rc" -eq 0 ] && grep -qx 'name = "fs-text-core"' "$core" && grep -qx '\[dependencies.fs-text-core\]' "$core" \
  && grep -qF 'w = { package = "fs-text", path = "y" }' "$core" && grep -qF '"fs-wiki-core/a"' "$core" \
  && grep -q '^use fs_text_core::x; // fs-wikipedia stays' "$r/fs-wiki/src/lib.rs" && grep -qF '"fs-wiki-core"' "$r/fs-wiki/src/lib.rs" \
  && grep -qF 'extern crate fs_wiki as w;' "$r/fs-wiki/src/lib.rs" && grep -qF 'fs-wiki/releases und fs-wiki-core' "$r/fs-wiki/README.md" \
  && [ -d "$r/fs-wiki/crates/fs-wiki" ] && grep -qF 'f = ["fs-wiki-core/a"]' "$tmp/rename.out"; then
  echo "ok   rename: names, keys, package = and Rust paths; strings, docs, folders, features and the kept line stay (and are listed)"
else echo "FAIL rename: rc=$rc"; cat "$tmp/rename.out" "$core"; fails=$((fails + 1)); fi
git -C "$r/fs-wiki" add -A; git -C "$r/fs-wiki" -c user.name=t -c user.email=t@t commit -q -m rename
expect 0 "nothing to do" "rename twice is a no-op" -- rename "${wt[@]}" --keep "$rk"
if [ -z "$(git -C "$r/fs-wiki" status --porcelain)" ]; then echo "ok   rename twice changes nothing"; else echo "FAIL rename twice changed files"; fails=$((fails + 1)); fi
expect 2 "--pins" "--pins never takes a crate table" -- rename "${wt[@]}" --pins
expect 2 "come together" "--old without --new is bad input" -- rename --old fs-wiki --repos "$r/fs-wiki"
printf 'fs-a fs-b\nfs-b fs-c\n' >"$tmp/chain.tsv"
expect 2 "also an old name" "a chain in the table is bad input" -- rename --table "$tmp/chain.tsv" --repos "$r/fs-wiki"
expect 0 "green" "dry run from the table alone" -- dry-run --table "$tmp/wiki.tsv" --repos "$r/fs-wiki"
# --pins: only the git URL of a dependency, after the GitHub rename; documents are never touched
expect 0 "green" "rename --pins" -- rename --old fs-wiki --new fs-text --repos "$r/fs-wiki" --pins
if grep -qF 'github.com/FreeSynergy-Net/fs-text", tag' "$r/fs-wiki/Cargo.toml" && grep -qF 'FreeSynergy-Net/fs-wiki/releases' "$r/fs-wiki/README.md"; then echo "ok   rename --pins: only the dependency URL"; else echo "FAIL --pins"; fails=$((fails + 1)); fi
git -C "$r/fs-wiki" add -A; git -C "$r/fs-wiki" -c user.name=t -c user.email=t@t commit -q -m pins
git -C "$r/fs-wiki" checkout -q -b main 2>/dev/null
expect 1 "only in a worktree branch" "rename refuses on main" -- rename --old fs-wiki --new fs-other --repos "$r/fs-wiki"

# --- N-3, G1-G5 (stage 2, crate names). Only throwaway fixtures. Worst cases: fs-module, fs-settings, fs-release.
check() { # check <name> <command...>: the command must succeed
  local name="$1"; shift
  if "$@" >/dev/null 2>&1; then echo "ok   $name"; else echo "FAIL $name"; fails=$((fails + 1)); fi
}
repo() { mkrepo "$1" >/dev/null 2>&1; }

# G1: no prefix rule - fs-module must not eat fs-module-person, fs-module-board or fs_module_x
n="$tmp/g1"; m="$n/fs-kernel-interfaces"; mkdir -p "$m/crates/fs-module/src" "$m/crates/fs-module-board"
printf '[package]\nname = "fs-module"\n[dependencies]\nfs-module-person = "1"\n' >"$m/crates/fs-module/Cargo.toml"
printf '[package]\nname = "fs-module-board"\n[dependencies]\nfs-module = { path = "../fs-module" }\n' >"$m/crates/fs-module-board/Cargo.toml"
printf 'use fs_module::A;\nuse fs_module_x::B;\nuse fs_module_person::C;\nuse crate::fs_module::D;\nfn f() -> ::fs_module::E {}\n' >"$m/crates/fs-module/src/lib.rs"
repo "$m"
"${tool[@]}" rename --old fs-module --new fs-kernel-module --repos "$m" >"$n/out" 2>&1
check "G1 the table crate is renamed (package name, dependency key, use path)" eval \
  'cat "$m"/crates/*/Cargo.toml | grep -q "^name = \"fs-kernel-module\"" && cat "$m"/crates/*/Cargo.toml | grep -q "^fs-kernel-module = " && grep -rqF "use fs_kernel_module::A;" "$m/crates"'
check "G1 fs-module-board and fs-module-person keep their names and folders" eval \
  '[ -d "$m/crates/fs-module-board" ] && grep -rqF "name = \"fs-module-board\"" "$m/crates" && grep -rqF "fs-module-person = \"1\"" "$m/crates"'
check "G1 fs_module_x, fs_module_person and crate::fs_module stay" eval \
  'grep -rqF "use fs_module_x::B;" "$m/crates" && grep -rqF "use fs_module_person::C;" "$m/crates" && grep -rqF "use crate::fs_module::D;" "$m/crates"'
q="$n/q/fs-app"; mkdir -p "$q"; printf 'run: cargo build -p fs-settings-rpc -p fs-settings-bin\n' >"$q/ci.sh"
expect 1 "nothing in the given places" "G1 dry run: fs-settings-rpc and -bin are not fs-settings" -- dry-run --old fs-settings --new fs-kernel-components-settings --repos "$q"

check "G1 a leading ::fs_module path is the crate" eval 'grep -rqF -- "-> ::fs_kernel_module::E" "$m/crates"'
# a fixed [lib] name is the crate path in EVERY repository, not only in the one that declares it
n="$tmp/lib"; mkdir -p "$n/fs-module-person/src" "$n/fs-app/src"
printf '[package]\nname = "fs-person"\n[lib]\nname = "fs_person"\n' >"$n/fs-module-person/Cargo.toml"; : >"$n/fs-module-person/src/lib.rs"
printf '[package]\nname = "fs-app"\n[dependencies]\nfs-person = "1"\n' >"$n/fs-app/Cargo.toml"; printf 'use fs_person::A;\n' >"$n/fs-app/src/lib.rs"
repo "$n/fs-module-person"; repo "$n/fs-app"
expect 0 "[lib] name" "a fixed [lib] name is reported" -- rename --old fs-person --new fs-module-person --repos "$n/fs-app" "$n/fs-module-person"
check "the consumer gets the new dependency key and keeps the crate path" eval 'has "$n/fs-app/Cargo.toml" "fs-module-person = \"1\"" && has "$n/fs-app/src/lib.rs" "use fs_person::A;"'
git -C "$n/fs-app" add -A; gitc "$n/fs-app" commit -q -m r
expect 0 "no given repository holds" "without the crate's own repository the tool says it cannot see its [lib] name" -- rename --old fs-person --new fs-module-person --repos "$n/fs-app"

# G2: binary names and command words stay, they are printed as a hand list
n="$tmp/g2"; m="$n/fs-tool-release"; mkdir -p "$m/crates/fs-release/src" "$m/.github/workflows" "$m/scripts"
printf '[package]\nname = "fs-release"\n[[bin]]\nname = "fs-release"\npath = "src/main.rs"\n' >"$m/crates/fs-release/Cargo.toml"
printf 'fn main() { eprintln!("fs-release: failed"); }\n' >"$m/crates/fs-release/src/main.rs"
printf 'run: cargo run --bin fs-release\n' >"$m/.github/workflows/ci.yml"
printf 'fs-release plan\n' >"$m/scripts/x.sh"
repo "$m"
"${tool[@]}" rename --old fs-release --new fs-tool-release-cli --repos "$m" >"$n/out" 2>&1
check "G2 the package is renamed" eval 'grep -rqF "name = \"fs-tool-release-cli\"" "$m/crates"'
check "G2 the [[bin]] name stays" eval 'cat "$m"/crates/*/Cargo.toml | grep -A1 "^\[\[bin\]\]" | grep -qF "name = \"fs-release\""'
check "G2 CI, script and message keep the command word" eval \
  'has "$m/.github/workflows/ci.yml" "--bin fs-release" && has "$m/scripts/x.sh" "fs-release plan" && grep -rqF "\"fs-release: failed\"" "$m/crates"'
check "G2 they are in the hand list" eval 'has "$n/out" "hand list" && has "$n/out" "scripts/x.sh:1:" && has "$n/out" ".github/workflows/ci.yml:1:"'
i="$n/implicit/fs-tool-door"; mkdir -p "$i/src"; printf '[package]\nname = "fs-door-check"\n' >"$i/Cargo.toml"; printf 'fn main() {}\n' >"$i/src/main.rs"; repo "$i"
expect 1 "binary" "G2 a binary named only by the package is red (it would change)" -- rename --old fs-door-check --new fs-tool-door-check --repos "$i"
check "G2 and that repo stays untouched" eval '[ -z "$(git -C "$i" status --porcelain)" ]'

# G3: the same word as folder, program or repository name stays
n="$tmp/g3"; m="$n/fs-app"; mkdir -p "$m/src"
printf '[package]\nname = "fs-app"\n[dependencies]\nfs-settings = { git = "https://github.com/FreeSynergy-Net/fs-settings", tag = "v1" }\n' >"$m/Cargo.toml"
printf 'const DIR: &str = ".fs-release";\nconst APP: &str = "fs-settings";\n' >"$m/src/lib.rs"
repo "$m"
"${tool[@]}" rename --old fs-settings --new fs-kernel-components-settings --repos "$m" >"$n/out" 2>&1
check "G3 the dependency key is renamed, the git URL stays" has "$m/Cargo.toml" 'fs-kernel-components-settings = { git = "https://github.com/FreeSynergy-Net/fs-settings", tag = "v1" }'
check "G3 the program word in a string stays" has "$m/src/lib.rs" '"fs-settings"'
git -C "$m" add -A; gitc "$m" commit -q -m r
"${tool[@]}" rename --old fs-release --new fs-tool-release --repos "$m" >"$n/out" 2>&1
check "G3 the folder name .fs-release stays" has "$m/src/lib.rs" '".fs-release"'
a="$n/alias/fs-x"; mkdir -p "$a/src"
printf '[package]\nname = "fs-x"\n[dependencies]\nfs-settings = { package = "fs-program-settings", version = "1" }\n' >"$a/Cargo.toml"
printf 'use fs_settings::A;\n' >"$a/src/lib.rs"; repo "$a"
"${tool[@]}" rename --old fs-settings --new fs-kernel-components-settings --repos "$a" >"$n/out" 2>&1
check "G3 an alias of that name (package = another crate) and its paths stay" eval \
  'has "$a/Cargo.toml" "fs-settings = { package = \"fs-program-settings\"" && has "$a/src/lib.rs" "use fs_settings::A;"'

# G4: history and docs are never rewritten
n="$tmp/g4"; m="$n/fs-app"; mkdir -p "$m"
printf '[package]\nname = "fs-app"\n[dependencies]\nfs-release = "1"\n' >"$m/Cargo.toml"
printf -- '- fs-release 0.1: first\n' >"$m/CHANGELOG.md"; printf 'cargo install fs-release\n' >"$m/README.md"
printf '[[package]]\nname = "fs-release"\n' >"$m/Cargo.lock"; repo "$m"
"${tool[@]}" rename --old fs-release --new fs-tool-release --repos "$m" >"$n/out" 2>&1
check "G4 CHANGELOG, README and the lock stay" eval \
  'has "$m/CHANGELOG.md" "- fs-release 0.1: first" && has "$m/README.md" "cargo install fs-release" && has "$m/Cargo.lock" "name = \"fs-release\""'
check "G4 they are listed for the person" eval 'has "$n/out" "CHANGELOG.md" && has "$n/out" "README.md:1:" && has "$n/out" "Cargo.lock"'
check "G4 the dependency is renamed" has "$m/Cargo.toml" 'fs-tool-release = "1"'

# G5: a repository may carry its main crate's new name
n="$tmp/g5"; m="$n/fs-tool-release"; mkdir -p "$m/crates/fs-release"
printf '[package]\nname = "fs-release"\n' >"$m/crates/fs-release/Cargo.toml"; repo "$m"
expect 0 "green" "G5 dry run: the repo has the new name of its own crate" -- dry-run --old fs-release --new fs-tool-release --repos "$m"
mkdir -p "$n/other/fs-tool-release" "$n/other/fs-app"; printf 'fs-release\n' >"$n/other/fs-app/x"
expect 1 "already exists" "G5 a checkout of the new name WITHOUT the old crate is still a clash" -- dry-run --old fs-release --new fs-tool-release --repos "$n/other/fs-app" "$n/other/fs-tool-release"

# --- self-check: exact names, idempotent, nothing outside the table, dry run covers every write, dirty tree, the lock
n="$tmp/self"; m="$n/fs-app"; mkdir -p "$m/src"
printf '[package]\nname = "fs-app"\n[dependencies]\nfs-types = "1"\nfs-types-records = "1"\nxfs-types = "1"\nfs-typesx = "1"\nalias = { package = "fs-types", version = "1" }\n' >"$m/Cargo.toml"
printf 'use fs_types::A;\nuse fs_types_records::B;\nuse my_fs_types::C;\nuse fs_typesx::D;\nuse xfs_types::E;\nfn f() { let _ = "fs-types fs_types"; fs_types::g() }\n' >"$m/src/lib.rs"
printf '[package]\r\nname = "fs-types"\r\n# CRLF stays\r\n' >"$m/crlf.toml"; mkdir "$m/crlf"; mv "$m/crlf.toml" "$m/crlf/Cargo.toml"
printf 'use fs_types::A;\r\nfn untouched() {}\r\n' >"$m/src/crlf.rs"
printf 'fs-types\n' >"$m/README.md"; printf '[[package]]\nname = "fs-types"\n' >"$m/Cargo.lock"
repo "$m"; cp -r "$m" "$n/before"
printf 'fs-types fs-kernel-types\n' >"$n/t.tsv"
"${tool[@]}" dry-run --table "$n/t.tsv" --repos "$m" --json "$n/dry.json" >/dev/null 2>&1
"${tool[@]}" rename --table "$n/t.tsv" --repos "$m" >"$n/out" 2>&1
taken_back() { # every file, with the new name replaced by the old one, equals the file before
  local f
  for f in Cargo.toml src/lib.rs src/crlf.rs crlf/Cargo.toml README.md Cargo.lock; do
    sed "s/fs-kernel-types/fs-types/g; s/fs_kernel_types/fs_types/g" "$m/$f" | cmp -s - "$n/before/$f" || return 1
  done
}
check "self 1+3: taking the new name back out gives the old tree byte for byte (only exact table names were written)" taken_back
check "self 1: longer and embedded names are not written" eval \
  'has "$m/Cargo.toml" "fs-types-records = \"1\"" && has "$m/Cargo.toml" "xfs-types = \"1\"" && has "$m/Cargo.toml" "fs-typesx = \"1\"" && has "$m/src/lib.rs" "use fs_types_records::B;" && has "$m/src/lib.rs" "use my_fs_types::C;" && has "$m/src/lib.rs" "use xfs_types::E;"'
check "self 4: every line the write run changed is in the dry run" python3 -I -c '
import json,sys,subprocess,re
plan=json.load(open(sys.argv[1]))["plan"]; repo=sys.argv[2]
listed={(h["file"],h["line"]) for k,v in plan.items() if k not in ("kept","allowed","untracked") for h in v}
diff=subprocess.run(["git","-C",repo,"diff","-U0"],capture_output=True,text=True,check=True).stdout
written=set()
for line in diff.split("\n"):
    if line.startswith("+++ b/"): f=line[6:]
    m=re.match(r"@@ -(\d+)(?:,(\d+))? ",line)
    if m: written|={(f,int(m[1])+i) for i in range(int(m[2] or 1))}
sys.exit(0 if written and written<=listed else 1)' "$n/dry.json" "$m"
git -C "$m" add -A; gitc "$m" commit -q -m r
expect 0 "nothing to do" "self 2: the second run has nothing to do" -- rename --table "$n/t.tsv" --repos "$m"
check "self 2: and the tree stays clean" eval '[ -z "$(git -C "$m" status --porcelain)" ]'
cp "$n/before/Cargo.toml" "$m/Cargo.toml"
expect 1 "uncommitted changes" "self 5: a modified file is refused" -- rename --table "$n/t.tsv" --repos "$m"
git -C "$m" add -A
expect 1 "uncommitted changes" "self 5: a staged change is refused" -- rename --table "$n/t.tsv" --repos "$m"
gitc "$m" commit -q -m back; : >"$m/new-file"
expect 1 "uncommitted changes" "self 5: an untracked file is refused" -- rename --table "$n/t.tsv" --repos "$m"
check "self 5: nothing was written by the refused runs" cmp -s "$m/Cargo.toml" "$n/before/Cargo.toml"
check "self 6: Cargo.lock is not written, only listed" eval 'cmp -s "$m/Cargo.lock" "$n/before/Cargo.lock" && has "$n/out" "Cargo.lock: 1 lines (cargo rewrites the lock)"'

# --- K1: a run over several repositories is all-or-nothing (the clean one comes first on purpose)
n="$tmp/k1"; a="$n/fs-a"; b="$n/fs-b"; mkdir -p "$a/src" "$b/src"
printf '[package]\nname = "fs-a"\n[dependencies]\nfs-module = "1"\n' >"$a/Cargo.toml"; printf 'use fs_module::A;\n' >"$a/src/lib.rs"
printf '[package]\nname = "fs-b"\n[dependencies]\nfs-module = "1"\n' >"$b/Cargo.toml"; : >"$b/src/lib.rs"
repo "$a"; repo "$b"; : >"$b/untracked"; cp -r "$a" "$n/before"
expect 1 "uncommitted changes" "K1 a dirty second repository makes the run red" -- rename --old fs-module --new fs-kernel-module --repos "$a" "$b"
check "K1 and the clean first repository is unchanged byte for byte" eval 'cmp "$a/Cargo.toml" "$n/before/Cargo.toml" && cmp "$a/src/lib.rs" "$n/before/src/lib.rs"'

# --- K2: a crate path inside a string literal is data: never written, listed by hand; code and comments follow
n="$tmp/k2"; m="$n/fs-app"; mkdir -p "$m/src"
printf '[package]\nname = "fs-app"\n[dependencies]\nfs-module = "1"\n' >"$m/Cargo.toml"
printf 'pub const KIND: &str = "fs_module::Thing";\n/// [`fs_module::Doc`] says "fs_module::InDoc"\nconst Q: (char, &str, fs_module::T) = (%s, "a \\" // fs_module::Esc", fs_module::t()); // fs_module::Note\n' "'\"'" >"$m/src/lib.rs"
printf 'const R: &str = r#"say "fs_module::Raw" "#;\nconst M: &str = "first\nuse fs_module::Multi;\n";\nconst B: &[u8] = br"fs_module::Byte\\";\n/* /* " */ fs_module::Block */\nfn f() { fs_module::after() }\n' >"$m/src/forms.rs"
repo "$m"
"${tool[@]}" rename --old fs-module --new fs-kernel-module --repos "$m" >"$n/out" 2>&1
check "K2 the string stays and its line is in the hand list" eval \
  'has "$m/src/lib.rs" "KIND: &str = \"fs_module::Thing\";" && has "$n/out" "src/lib.rs:1:"'
check "K2 doc lines, comments and the code beside a string or a quote char are written" eval \
  'has "$m/src/lib.rs" "[\`fs_kernel_module::Doc\`] says \"fs_kernel_module::InDoc\"" && has "$m/src/lib.rs" "fs_kernel_module::T) = (" && has "$m/src/lib.rs" "// fs_module::Esc\", fs_kernel_module::t()); // fs_kernel_module::Note"'
check "K2 raw, byte and multi-line strings stay and are listed; code after them is written" eval \
  'has "$m/src/forms.rs" "\"fs_module::Raw\"" && has "$m/src/forms.rs" "use fs_module::Multi;" && has "$m/src/forms.rs" "br\"fs_module::Byte" && has "$m/src/forms.rs" "fs_kernel_module::Block" && has "$m/src/forms.rs" "fs_kernel_module::after()" && has "$n/out" "src/forms.rs:1:" && has "$n/out" "src/forms.rs:3:" && has "$n/out" "src/forms.rs:5:"'

if [ "$fails" -eq 0 ]; then echo "all ok"; else echo "$fails failed"; exit 1; fi
