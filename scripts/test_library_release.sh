#!/usr/bin/env bash
# Self test of the library mode of release.yml with counter-checks on fixtures (no network, fake `gh`):
#   notes.py      ok case; wrong tag name, version != tag, missing / empty / blank-only section = rc 1 and no notes file; notes over GitHub's limit of
#                 125000 characters are cut at a line boundary and end with the sentence and link, shorter ones stay byte-identical
#   plan.py       kind library + empty binaries gives a library plan (no platform job); empty binaries WITHOUT kind library, kind library with
#                 binaries and a binary release with a bad tag still fail
#   release.sh    draft first, then Pre-release; an existing release and a leftover draft are refused (named); dry-run creates nothing; a tag commit
#                 that is not an ancestor of origin/main is refused
#   release.yml   platform jobs, finalize (SBOM, signatures, secrets) and publish are off in library mode; the job `library` has no secret and no
#                 sign / checksum / sbom step
# Mutations on copies (the version check removed, the `library` guard of finalize removed, a secret added to the library job) must turn the tests red.
#   bash scripts/test_library_release.sh
set -uo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
repo="$(cd "$here/.." && pwd)"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
fails=0
ok() { echo "ok   $1"; }
bad() { echo "FAIL $1"; fails=$((fails + 1)); }
python3 -c "import yaml" 2>/dev/null || { echo "skipped: no PyYAML (the workflow structure was NOT checked)"; exit 2; }

# fixture <dir> <cargo version> <changelog text>
fixture() {
  mkdir -p "$1"
  printf '[workspace]\nmembers = []\n[workspace.package]\nversion = "%s"\n' "$2" >"$1/Cargo.toml"
  printf '%s' "$3" >"$1/CHANGELOG.md"
}
notes() { GITHUB_REPOSITORY=O/fs-lib python3 -I "$1/actions/library-release/notes.py" "$2" "$3" "$2/notes.out" 2>&1; }
# expect_notes <root of the actions> <name> <rc> <dir> <tag> [needle]
expect_notes() {
  local out rc
  rm -f "$4/notes.out"
  out="$(notes "$1" "$4" "$5")"; rc=$?
  if [ "$rc" -ne "$3" ]; then bad "$2: rc=$rc (want $3): $out"; return; fi
  if [ "$3" -ne 0 ] && [ -e "$4/notes.out" ]; then bad "$2: a notes file was written on a failure"; return; fi
  if [ -n "${6:-}" ] && ! grep -qF -- "$6" <<<"$out"; then bad "$2: needle '$6' missing in: $out"; return; fi
  ok "$2"
}

run_notes_cases() { # <actions root> <label>
  local r="$1" l="$2"
  fixture "$tmp/$l-ok" 0.1.2 $'# Changelog\n\n## 0.1.2\n\n- first\n- second\n\n## 0.1.1\n\n- old\n'
  expect_notes "$r" "$l: tag = version = section" 0 "$tmp/$l-ok" v0.1.2
  if [ "$(cat "$tmp/$l-ok/notes.out" 2>/dev/null)" = $'- first\n- second' ]; then ok "$l: the notes are exactly the section"; else bad "$l: notes differ: $(cat "$tmp/$l-ok/notes.out" 2>/dev/null)"; fi
  fixture "$tmp/$l-named" 0.1.2 $'## fs-components 0.1.2\n\n- x\n'
  expect_notes "$r" "$l: heading with a name" 0 "$tmp/$l-named" v0.1.2
  for t in 0.1.2 v0.1 vx.1.2 v01.1.2 v0.1.2.3 V0.1.2; do expect_notes "$r" "$l: wrong tag name '$t'" 1 "$tmp/$l-ok" "$t" "not a SemVer"; done
  expect_notes "$r" "$l: version != tag" 1 "$tmp/$l-ok" v0.1.3 "differs from the workspace version"
  fixture "$tmp/$l-vdiff" 0.1.1 $'## 0.1.2\n\n- x\n'
  expect_notes "$r" "$l: Cargo version differs from the tag" 1 "$tmp/$l-vdiff" v0.1.2 "differs from the workspace version"
  fixture "$tmp/$l-empty" 0.1.2 $'## 0.1.2\n\n## 0.1.1\n\n- old\n'
  expect_notes "$r" "$l: empty section" 1 "$tmp/$l-empty" v0.1.2 "no non-empty section"
  fixture "$tmp/$l-blank" 0.1.2 $'## 0.1.2\n   \n\t\n'
  expect_notes "$r" "$l: blank-only section" 1 "$tmp/$l-blank" v0.1.2 "no non-empty section"
  fixture "$tmp/$l-missing" 0.1.2 $'## 0.1.1\n\n- old\n'
  expect_notes "$r" "$l: missing section" 1 "$tmp/$l-missing" v0.1.2 "no non-empty section"
  per_crate_cases "$r" "$l"
  long_notes_cases "$r" "$l"
}
# the per-crate tag `<crate>-vX.Y.Z`: ONE crate, its own version and its own CHANGELOG; the name is matched EXACTLY (never by prefix)
per_crate_cases() { # <actions root> <label>
  local r="$1" l="$2" d="$tmp/$2-percrate"
  mkdir -p "$d/crates/fs-rpc/src" "$d/crates/fs-rpc-service/src"
  printf '[workspace]\nmembers = ["crates/*"]\nresolver = "2"\n' >"$d/Cargo.toml"
  printf '[package]\nname = "fs-rpc"\nversion = "0.14.5"\nedition = "2021"\n' >"$d/crates/fs-rpc/Cargo.toml"
  printf '[package]\nname = "fs-rpc-service"\nversion = "0.2.0"\nedition = "2021"\n' >"$d/crates/fs-rpc-service/Cargo.toml"
  : >"$d/crates/fs-rpc/src/lib.rs"; : >"$d/crates/fs-rpc-service/src/lib.rs"
  printf '## 0.14.5\n\n- own notes of fs-rpc\n' >"$d/crates/fs-rpc/CHANGELOG.md"
  printf '## 0.2.0\n\n- root notes\n' >"$d/CHANGELOG.md"
  expect_notes "$r" "$l: per-crate tag, the crate's own version and CHANGELOG" 0 "$d" fs-rpc-v0.14.5
  if [ "$(cat "$d/notes.out" 2>/dev/null)" = '- own notes of fs-rpc' ]; then ok "$l: per-crate notes are the section of THAT crate's CHANGELOG"; else bad "$l: per-crate notes differ: $(cat "$d/notes.out" 2>/dev/null)"; fi
  expect_notes "$r" "$l: per-crate tag with another version" 1 "$d" fs-rpc-v0.2.0 "differs from the version of the crate fs-rpc"
  expect_notes "$r" "$l: a crate whose name has a prefix crate (no prefix match)" 0 "$d" fs-rpc-service-v0.2.0
  expect_notes "$r" "$l: a name that is only a prefix of a crate" 1 "$d" fs-rpc-s-v0.2.0 "no package of the workspace"
  expect_notes "$r" "$l: an unknown crate" 1 "$d" other-v0.2.0 "no package of the workspace"
}
# GitHub refuses a release text over 125000 characters (HTTP 422). long_fixture <dir> <number of 100-character lines> [first line of the section]
long_fixture() {
  fixture "$1" 0.1.2 ''
  python3 - "$1/CHANGELOG.md" "$2" "${3:-}" <<'PY'
import sys
lines = [sys.argv[3]] if sys.argv[3] else []
lines += [f"- {i:05d} " + "\u00e4" * 92 for i in range(int(sys.argv[2]))]
open(sys.argv[1], "w", encoding="utf-8").write("## 0.1.2\n\n" + "\n".join(lines) + "\n\n## 0.1.1\n\n- old\n")
PY
}
# check_cut <dir> <name>: the notes are short enough, whole lines of the section from its start, then the one sentence with the link at the tag
check_cut() {
  if python3 - "$1" <<'PY'
import sys
out = open(sys.argv[1] + "/notes.out", encoding="utf-8").read()
full = open(sys.argv[1] + "/CHANGELOG.md", encoding="utf-8").read().split("## 0.1.2\n\n")[1].split("\n\n## 0.1.1")[0].split("\n")
end = "\n\nThis text is shortened because GitHub limits the length of release notes; the full text is in [CHANGELOG.md](https://github.com/O/fs-lib/blob/v0.1.2/CHANGELOG.md).\n"
assert len(out) <= 125000, len(out)
assert out.endswith(end), out[-300:]
kept = out[: -len(end)].split("\n")
assert kept == full[: len(kept)] and 0 < len(kept) < len(full), "not whole lines from the start"
assert sum(1 for l in kept if l.startswith("```")) % 2 == 0, "open code block swallows the link"
PY
  then ok "$2"; else bad "$2"; fi
}
long_notes_cases() { # <actions root> <label>
  local r="$1" l="$2"
  long_fixture "$tmp/$l-long" 2600
  expect_notes "$r" "$l: notes over the limit" 0 "$tmp/$l-long" v0.1.2 "shortened"
  check_cut "$tmp/$l-long" "$l: long notes are cut at a line and end with sentence and link"
  long_fixture "$tmp/$l-fence" 2600 '```'
  sed -i 's/^- 00005 .*/```/' "$tmp/$l-fence/CHANGELOG.md" # closed early: an even number, the cut must keep it as it is
  expect_notes "$r" "$l: long notes with a closed code block" 0 "$tmp/$l-fence" v0.1.2
  check_cut "$tmp/$l-fence" "$l: a closed code block stays"
  long_fixture "$tmp/$l-open" 2600
  sed -i 's/^- 00900 .*/```/; s/^- 02500 .*/```/' "$tmp/$l-open/CHANGELOG.md" # the cut falls inside this code block
  expect_notes "$r" "$l: long notes cut inside a code block" 0 "$tmp/$l-open" v0.1.2
  check_cut "$tmp/$l-open" "$l: the cut moves before the open code block"
  long_fixture "$tmp/$l-near" 1100 # 110000 characters: below the bound, byte-identical
  expect_notes "$r" "$l: long notes below the limit" 0 "$tmp/$l-near" v0.1.2
  if python3 - "$tmp/$l-near" <<'PY'
import sys
full = open(sys.argv[1] + "/CHANGELOG.md", "rb").read().split(b"## 0.1.2\n\n")[1].split(b"\n\n## 0.1.1")[0]
assert open(sys.argv[1] + "/notes.out", "rb").read() == full + b"\n"
PY
  then ok "$l: notes below the limit stay byte-identical"; else bad "$l: notes below the limit were changed"; fi
}
run_notes_cases "$repo" real

# plan.py: library mode must be asked for (kind library); an empty binaries WITHOUT it stays an error
mkdir -p "$tmp/plan"
plan_run() { # <actions root> <env assignments...>: runs plan.py, prints rc
  local r="$1"; shift
  rm -f "$tmp/plan/out"
  (cd "$tmp/plan" && env "$@" GITHUB_OUTPUT="$tmp/plan/out" GITHUB_REPOSITORY=O/fs-lib python3 -I "$r/actions/plan/plan.py" >"$tmp/plan/log" 2>&1); echo $?
}
plan_cases() { # <actions root> <label>
  local r="$1" l="$2"
  [ "$(plan_run "$r" TAG=v0.1.2 KIND=library BINARIES=)" = 0 ] && python3 - "$tmp/plan/out" <<'PY' && ok "$l plan.py: kind library + empty binaries = library plan, no platform" || bad "$l plan.py library plan"
import json, sys
line = [l for l in open(sys.argv[1]) if l.startswith("plan=")][0][5:]
p = json.loads(line)
assert p["library"] is True and p["binaries"] == [] and not (p["has_linux"] or p["has_windows"] or p["has_macos"] or p["has_arch"]), p
PY
  [ "$(plan_run "$r" TAG=v0.1.2 BINARIES=)" = 1 ] && grep -q "kind: library" "$tmp/plan/log" && ok "$l plan.py: empty binaries WITHOUT kind library is an error" || bad "$l plan.py: an app repo with empty binaries was accepted"
  [ "$(plan_run "$r" TAG=v0.1.2 KIND=cli BINARIES=)" = 1 ] && ok "$l plan.py: kind cli with empty binaries is an error" || bad "$l plan.py: kind cli, empty binaries accepted"
  [ "$(plan_run "$r" TAG=v0.1.2 KIND=library BINARIES=x)" = 1 ] && ok "$l plan.py: kind library with binaries is an error" || bad "$l plan.py: library + binaries accepted"
  [ "$(plan_run "$r" TAG=1.2 KIND=library BINARIES=)" = 1 ] && ok "$l plan.py: library with a bad tag name is red" || bad "$l plan.py: bad tag in library mode was accepted"
  [ "$(plan_run "$r" TAG=1.2 BINARIES=x)" = 1 ] && ok "$l plan.py: binary release with a bad tag is still red" || bad "$l plan.py: binary release lost its tag check"
  [ "$(plan_run "$r" TAG=fs-rpc-v0.14.5 KIND=library BINARIES=)" = 0 ] && grep -q "\"crate\":\"fs-rpc\"" "$tmp/plan/out" && ok "$l plan.py: a per-crate tag in library mode names its crate" || bad "$l plan.py: a per-crate library tag was refused or lost its crate"
  [ "$(plan_run "$r" TAG=fs-rpc-v0.14.5 BINARIES=x)" = 1 ] && ok "$l plan.py: a per-crate tag is refused for a binary release" || bad "$l plan.py: a binary release took a per-crate tag"
  [ "$(plan_run "$r" TAG=fs-rpc-1.2.3 KIND=library BINARIES=)" = 1 ] && ok "$l plan.py: a per-crate tag without the v is red" || bad "$l plan.py: crate-1.2.3 accepted"
}
plan_cases "$repo" real

# release.sh with a fake gh that records its calls
mkdir -p "$tmp/bin"
cat >"$tmp/bin/gh" <<'GH'
#!/usr/bin/env bash
echo "$*" >>"$GH_LOG"
if [ "$1 $2" = "release view" ]; then
  [ -z "${GH_EXISTS:-}" ] && exit 1
  case "$*" in *--json*) [ "$GH_EXISTS" = draft ] && echo true || echo false ;; esac
  exit 0
fi
exit 0
GH
chmod +x "$tmp/bin/gh"
printf '%s\n' '- first' >"$tmp/notes.md"
# a clone whose origin/main holds the commit of the tag (good) and a second commit that is NOT on main (bad)
git init -q "$tmp/clone" && git -C "$tmp/clone" -c user.name=t -c user.email=t@example.invalid commit -q --allow-empty -m one
good="$(git -C "$tmp/clone" rev-parse HEAD)"
git -C "$tmp/clone" update-ref refs/remotes/origin/main "$good"
git -C "$tmp/clone" -c user.name=t -c user.email=t@example.invalid commit -q --allow-empty -m side
side="$(git -C "$tmp/clone" rev-parse HEAD)"
# rel <root of the actions> <sha> [env assignments...]: runs release.sh in the clone, prints rc
rel() {
  local r="$1" sha="$2"; shift 2
  : >"$tmp/gh.log"
  (cd "$tmp/clone" && env "$@" PATH="$tmp/bin:$PATH" GH_LOG="$tmp/gh.log" TAG=v0.1.2 REPO=O/fs-lib GH_TOKEN=x NOTES="$tmp/notes.md" GITHUB_SHA="$sha" bash "$r/actions/library-release/release.sh" >"$tmp/rel.out" 2>&1); echo $?
}
release_cases() { # <actions root> <label>
  local r="$1" l="$2" rc
  rc="$(rel "$r" "$good" X=1)"
  if [ "$rc" -eq 0 ] && grep -q '^release create v0.1.2 --draft --prerelease --verify-tag .*--notes-file' "$tmp/gh.log" && grep -q '^release edit v0.1.2 --draft=false --prerelease' "$tmp/gh.log"; then ok "$l release.sh: draft, then Pre-release"; else bad "$l release.sh: rc=$rc log: $(cat "$tmp/gh.log")"; fi
  if grep -q -- '--generate-notes' "$tmp/gh.log"; then bad "$l release.sh: generated notes instead of the CHANGELOG"; else ok "$l release.sh: notes come from the file, not generated"; fi
  rc="$(rel "$r" "$good" GH_EXISTS=yes)"
  if [ "$rc" -eq 1 ] && ! grep -q 'release create\|release edit' "$tmp/gh.log" && grep -q "exists - refusing" "$tmp/rel.out"; then ok "$l release.sh: an existing release is refused and untouched"; else bad "$l release.sh existing: rc=$rc log: $(cat "$tmp/gh.log")"; fi
  rc="$(rel "$r" "$good" GH_EXISTS=draft)"
  if [ "$rc" -eq 1 ] && ! grep -q 'release create\|release edit' "$tmp/gh.log" && grep -q "left over" "$tmp/rel.out"; then ok "$l release.sh: a leftover DRAFT is recognised and named"; else bad "$l release.sh draft: rc=$rc out: $(cat "$tmp/rel.out")"; fi
  rc="$(rel "$r" "$good" DRY_RUN=true)"
  if [ "$rc" -eq 0 ] && ! grep -q 'release create\|release edit' "$tmp/gh.log"; then ok "$l release.sh: dry-run creates nothing"; else bad "$l release.sh dry-run: rc=$rc log: $(cat "$tmp/gh.log")"; fi
  rc="$(rel "$r" "$side" X=1)"
  if [ "$rc" -eq 1 ] && ! grep -q 'release create\|release edit' "$tmp/gh.log" && grep -q "not on main" "$tmp/rel.out"; then ok "$l release.sh: a tag commit that is not on main is refused"; else bad "$l release.sh off-main: rc=$rc log: $(cat "$tmp/gh.log")"; fi
  rc="$(rel "$r" "$side" DRY_RUN=true)"
  [ "$rc" -eq 1 ] && ok "$l release.sh: the main check also holds in dry-run" || bad "$l release.sh dry-run off-main: rc=$rc"
}
release_cases "$repo" real

# structure of release.yml in library mode
structure() { # <release.yml> <label>: prints FAIL lines
  python3 - "$1" <<'PY'
import sys, yaml
w = yaml.safe_load(open(sys.argv[1]))
jobs = w["jobs"]
on = w[True] if True in w else w["on"]
bad = []
def cond(j): return str(jobs[j].get("if", ""))
lib = "fromJSON(needs.plan.outputs.plan).library"
for j in ("linux", "windows", "macos"):
    # off through the has_* flags of the plan, which the library plan sets to false
    if f"has_{ {'linux':'linux','windows':'windows','macos':'macos'}[j] }" not in cond(j):
        bad.append(f"job {j} is not guarded by its has_* flag")
for j in ("flatpak", "container", "mobile", "finalize"):
    if f"!{lib}" not in cond(j):
        bad.append(f"job {j} is not off in library mode")
if "publish" in jobs and "finalize.result == 'success'" not in cond("publish"):
    bad.append("publish does not depend on finalize")
L = jobs.get("library")
if not L:
    bad.append("no job library")
else:
    if lib not in str(L.get("if", "")): bad.append("job library does not run only in library mode")
    text = yaml.dump(L)
    # the job `library` itself builds nothing (R1: `package` is a job of its own that it only WAITS for, `needs: [plan, package]`)
    text = text.replace("package", "") if sorted(L.get("needs", [])) == ["package", "plan"] else text
    for word in ("secrets", "GPG", "sign-files", "sbom", "checksums", "draft-release", "attest", "id-token", "package"):
        if word in text: bad.append(f"job library contains '{word}'")
    if L.get("permissions") != {"contents": "write"}: bad.append("job library permissions are not exactly contents: write")
if on["workflow_call"]["inputs"]["binaries"].get("required"): bad.append("binaries is still required")
for b in bad: print("FAIL", b)
PY
}
out="$(structure "$repo/.github/workflows/release.yml" real)"
if [ -z "$out" ]; then ok "release.yml: library mode switches off packages, signing, publish; the library job has no secret"; else bad "release.yml structure: $out"; fi

# mutations on copies: every one must turn its check red
mutate() { # <name> <file in the copy> <sed expression> <test kind>
  local d="$tmp/mut-$1"
  mkdir -p "$d" && cp -r "$repo/actions" "$d/" && mkdir -p "$d/.github/workflows" && cp "$repo/.github/workflows/release.yml" "$d/.github/workflows/"
  sed -i "$3" "$d/$2"
  if cmp -s "$d/$2" "$repo/$2"; then bad "mutation $1 changed nothing"; return; fi
  case "$4" in
    notes) (run_notes_cases "$d" "mut-$1") >"$tmp/mut.out" 2>&1; grep -q '^FAIL' "$tmp/mut.out" && ok "mutation $1 turns the notes cases red" || bad "mutation $1 stayed green" ;;
    plan) (plan_cases "$d" "mut-$1") >"$tmp/mut.out" 2>&1; grep -q '^FAIL' "$tmp/mut.out" && ok "mutation $1 turns the plan cases red" || bad "mutation $1 stayed green" ;;
    release) (release_cases "$d" "mut-$1") >"$tmp/mut.out" 2>&1; grep -q '^FAIL' "$tmp/mut.out" && ok "mutation $1 turns the release.sh cases red" || bad "mutation $1 stayed green" ;;
    structure) [ -n "$(structure "$d/$2")" ] && ok "mutation $1 turns the structure check red" || bad "mutation $1 stayed green" ;;
  esac
}
mutate explicit actions/plan/plan.py 's/    if kind != "library" and not binaries:/    if False:/' plan
mutate libbin actions/plan/plan.py 's/    if kind == "library" and binaries:/    if False:/' plan
mutate onmain actions/library-release/release.sh 's/if ! git merge-base --is-ancestor/if false \&\& ! git merge-base --is-ancestor/' release
mutate draft actions/library-release/release.sh 's/  if \[\[ "\$state" == "true" \]\]; then/  if false; then/' release
mutate version actions/library-release/notes.py 's/    if have != version:/    if False:/' notes
mutate section actions/library-release/notes.py 's/    if notes is None or not notes.strip():/    if notes is None:/' notes
mutate semver actions/library-release/notes.py 's/    if not m or not SEMVER.match(m.group("version")):/    if False:/' notes
mutate limit actions/library-release/notes.py 's/    if len(text) <= NOTES_LIMIT:/    if True:/' notes
mutate finalize .github/workflows/release.yml "s/ \&\& !fromJSON(needs.plan.outputs.plan).library \&\& !contains/ \&\& !contains/" structure
mutate secret .github/workflows/release.yml 's/          token: \${{ github.token }}\n*$/&/; /name: \${{ inputs.name }}/a\          private-key: ${{ secrets.GPG_PRIVATE_KEY }}' structure
mutate permissions .github/workflows/release.yml '/^  library:/,/^  publish:/ s/      contents: write/      contents: write\n      id-token: write/' structure

if [ "$fails" -eq 0 ]; then echo "all ok"; else echo "$fails failed"; exit 1; fi
