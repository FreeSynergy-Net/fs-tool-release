#!/usr/bin/env bash
# Pattern: none (test).
# Self test of `extra_binaries` in actions/plan/plan.py: kind module with a service binary + the top-level key `extra_binaries` of module.toml = a plan that lists
# each extra binary with its OWN cargo package; every wrong shape is refused (under [module], not a list, bad or long or duplicate name, too many, the service
# itself, wrong stem, no package builds it, the service package builds it, a kind other than module). Nothing is built, cargo only reads metadata.
#   bash scripts/test_plan_extra_binaries.sh
set -uo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
tmp="$(mktemp -d "${TEST_TMPDIR:-$here/../.test-tmp}.XXXXXX" 2>/dev/null || mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
fails=0
ok() { echo "ok   $1"; }
bad() { echo "FAIL $1"; fails=$((fails + 1)); }
pkg() { # <dir> <package> <binary>
  mkdir -p "$1/src"
  printf '[package]\nname = "%s"\nversion = "0.0.4"\nedition = "2021"\nauthors = ["x"]\ndescription = "d"\nlicense = "MIT"\nrepository = "https://example.org/r"\n[[bin]]\nname = "%s"\npath = "src/main.rs"\n' "$2" "$3" >"$1/Cargo.toml"
  printf 'fn main() {}\n' >"$1/src/main.rs"
}
# <dir> <module.toml text>: workspace with the service package fs-module-demo-service (bin fs-demo-service) and the package fs-demo-take (bin fs-demo-take)
mk() {
  mkdir -p "$1"
  printf '[workspace]\nmembers = ["crates/svc", "crates/take", "crates/other"]\nresolver = "2"\n' >"$1/Cargo.toml"
  pkg "$1/crates/svc" fs-module-demo-service fs-demo-service
  pkg "$1/crates/take" fs-demo-take fs-demo-take
  pkg "$1/crates/other" fs-demo-other fs-demo-other
  printf '%s' "$2" >"$1/module.toml"
}
plan() { # <dir> <kind> [name]
  : >"$tmp/out"
  env -i PATH="$PATH" HOME="$HOME" GITHUB_OUTPUT="$tmp/out" GITHUB_REPOSITORY="O/${REPO:-fs-module-demo}" TAG=v0.0.4 KIND="$2" NAME="${3:-demo}" BINARIES=fs-demo-service \
    CARGO_PACKAGE="" IGNORE_BINARIES="${IGNORE:-}" WORKDIR="$1" LINUX_TARGETS=x86_64 WINDOWS_TARGETS=x86_64 python3 -I "$here/../actions/plan/plan.py" >"$tmp/log" 2>&1
}
red() { # <name> <dir> <fragment of the message> [kind]
  plan "$2" "${4:-module}"; local rc=$?
  [ "$rc" -ne 0 ] && grep -q -- "$3" "$tmp/log" && ok "$1: refused" || bad "$1: rc $rc, wanted '$3': $(tail -2 "$tmp/log")"
}
export IGNORE="fs-demo-other"
mk "$tmp/ok" 'extra_binaries = ["fs-demo-take"]
schema = 2
[module]
name = "fs-module-demo"
'
plan "$tmp/ok" module; rc=$?
[ "$rc" -eq 0 ] && ok "a listed extra binary: rc 0" || bad "a listed extra binary: rc $rc: $(tail -3 "$tmp/log")"
p="$(sed -n 's/^plan=//p' "$tmp/out")"
for q in '.extra_binaries == [{"name":"fs-demo-take","package":"fs-demo-take"}]' '.binaries == ["fs-demo-service"]' '.kind == "module"'; do
  jq -e "$q" <<<"$p" >/dev/null 2>&1 && ok "plan: $q" || bad "plan: $q in $p"
done
mk "$tmp/none" 'schema = 2
'
IGNORE="fs-demo-other,fs-demo-take" plan "$tmp/none" module; rc=$?; p="$(sed -n 's/^plan=//p' "$tmp/out")"
[ "$rc" -eq 0 ] && jq -e 'has("extra_binaries") | not' <<<"$p" >/dev/null 2>&1 && ok "no key: the plan has no extra_binaries key" || bad "no key: rc $rc: $(tail -2 "$tmp/log")"
rm "$tmp/none/module.toml"; IGNORE="fs-demo-other,fs-demo-take" plan "$tmp/none" module; [ $? -eq 0 ] && ok "no module.toml: still a plan" || bad "no module.toml: refused"
# a built binary that is not listed stays the old rule (loose binaries under crates/)
mk "$tmp/loose" 'schema = 2
'
IGNORE="" red "an unlisted binary under crates/" "$tmp/loose" "binaries under crates/ are not packaged"
mk "$tmp/under" 'schema = 2
[module]
extra_binaries = ["fs-demo-take"]
'
red "the key under [module]" "$tmp/under" "top of the file"
mk "$tmp/str" 'extra_binaries = "fs-demo-take"
'
red "a string, not a list" "$tmp/str" "must be a list"
mk "$tmp/up" 'extra_binaries = ["fs-Demo-take"]
'
red "an upper case name" "$tmp/up" "only a-z"
mk "$tmp/long" 'extra_binaries = ["fs-demo-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"]
'
red "a name over 48 characters" "$tmp/long" "at most 48"
mk "$tmp/dup" 'extra_binaries = ["fs-demo-take", "fs-demo-take"]
'
red "a duplicate" "$tmp/dup" "twice"
mk "$tmp/five" 'extra_binaries = ["fs-demo-a", "fs-demo-b", "fs-demo-c", "fs-demo-d", "fs-demo-e"]
'
red "five names" "$tmp/five" "at most 4"
mk "$tmp/self" 'extra_binaries = ["fs-demo-service"]
'
red "the service itself" "$tmp/self" "the service binary itself"
mk "$tmp/stem" 'extra_binaries = ["fs-other-take"]
'
red "a wrong stem" "$tmp/stem" "must start with 'fs-demo-'"
mk "$tmp/missing" 'extra_binaries = ["fs-demo-ghost"]
'
red "no package builds it" "$tmp/missing" "no cargo package builds it"
mk "$tmp/same" 'extra_binaries = ["fs-demo-service"]
'
printf '[[bin]]\nname = "fs-demo-extra"\npath = "src/extra.rs"\n' >>"$tmp/same/crates/svc/Cargo.toml"; printf 'fn main() {}\n' >"$tmp/same/crates/svc/src/extra.rs"
printf 'extra_binaries = ["fs-demo-extra"]\n' >"$tmp/same/module.toml"
red "built by the service package" "$tmp/same" "same cargo package as the service"
REPO=fs-module-other red "a repo that is not the module (stem claimed for another module)" "$tmp/ok" "the name must be 'other'"
mk "$tmp/twice" 'extra_binaries = ["fs-demo-take"]
'
pkg "$tmp/twice/crates/other" fs-demo-other fs-demo-take
red "the same binary name in two packages" "$tmp/twice" "more than one cargo package"
red "a kind other than module" "$tmp/ok" "only kind 'module'" cli
[ "$fails" -eq 0 ] && echo "test_plan_extra_binaries: all ok" || { echo "test_plan_extra_binaries: $fails failed"; exit 1; }
