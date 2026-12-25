#!/usr/bin/env bash
# Self test of the LIBRARY-MODE jobs of .github/workflows/release.yml (R1 of the release-lines cut; spec workflows/library-package.toml). No GitHub, no network: it reads the YAML (python3 -I, PyYAML)
# and asserts: semver -> package -> library -> attest / attest-listed with their `needs`; permissions exactly (id-token and attestations only in the attest jobs, contents: write only there and in
# `library`); no `secrets:` in semver/package; every `uses:` a 40-hex sha; no --no-verify, no --allow-dirty; `cargo package --workspace --locked` in package; the lock check is the first step of package;
# attest jobs have no checkout and no cargo; the security list is read from the data file (not named in the YAML); every other job is byte-equal (canonical sha256, the pins of the tool masked) to its state before R1.
# Mutations on copies (a --no-verify added, id-token added to package, a checkout added to attest, a tag instead of a sha) must turn it red.
#   bash scripts/test_release_library_package.sh
set -uo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
repo="$(cd "$here/.." && pwd)"
base="${BUILD_SLOT_TEST_TMP:-$repo/tmp}" # never /tmp (tmpfs)
mkdir -p "$base"
tmp="$(mktemp -d -p "$base" rlp.XXXXXX)"
trap 'rm -rf "$tmp"' EXIT
python3 -I -c "import yaml" 2>/dev/null || { echo "skipped: no PyYAML (the workflow structure was NOT checked)"; exit 2; }
cat >"$tmp/check.py" <<'PY'
import hashlib, json, re, sys
import yaml

path, fixture, inputs_file = sys.argv[1], sys.argv[2], sys.argv[3]
doc = yaml.safe_load(open(path))
text = open(path).read()
jobs = doc["jobs"]
errs = []
def err(m): errs.append(m)
def needs(j): n = jobs[j].get("needs", []); return [n] if isinstance(n, str) else n
def steps(j): return jobs[j].get("steps", [])
def dump(j): return json.dumps(jobs[j])

for j in ["semver", "package", "attest", "attest-listed", "library"]:
    if j not in jobs: err(f"job {j} missing"); 
if errs: print("\n".join(errs)); sys.exit(1)
if "plan" not in needs("semver"): err("semver needs plan")
if "semver" not in needs("package"): err("package needs semver")
if "package" not in needs("library"): err("library needs package")
for j in ["attest", "attest-listed"]:
    if not {"package", "library"} <= set(needs(j)): err(f"{j} needs package and library")
perm = lambda j: jobs[j].get("permissions", {})
if perm("semver") != {"contents": "read"}: err("semver permissions must be exactly contents: read")
if perm("package") != {"contents": "read"}: err("package permissions must be exactly contents: read")
for j in ["attest", "attest-listed"]:
    if perm(j) != {"contents": "write", "id-token": "write", "attestations": "write"}: err(f"{j} permissions wrong")
for j, p in [(j, perm(j)) for j in jobs]:
    if j not in ("attest", "attest-listed", "finalize"):
        if "id-token" in p or "attestations" in p and p["attestations"] == "write": err(f"{j}: id-token/attestations write outside attest")
        if j != "library" and p.get("contents") == "write" and j not in ("publish",): err(f"{j}: contents write outside attest/library")
for j in ["semver", "package"]:
    if "secrets" in dump(j) or "secrets." in dump(j): err(f"{j} must not touch secrets")
    if jobs[j].get("environment"): err(f"{j} must have no environment")
if jobs["attest-listed"].get("environment") != "release-signing": err("attest-listed runs in the environment release-signing")
if jobs["attest"].get("environment"): err("attest (unlisted) has no environment")
for m in re.finditer(r"uses:\s*(\S+)", text):
    ref = m.group(1)
    if ref.startswith("./"): continue
    if not re.fullmatch(r".+@[0-9a-f]{40}", ref): err(f"uses not pinned by a 40-hex sha: {ref}")
lib = "".join(dump(j) for j in ["semver", "package", "attest", "attest-listed"])
for bad in ["--no-verify", "--allow-dirty"]:
    if bad in lib: err(f"{bad} in a library job")
if "cargo package --workspace --locked" not in dump("package"): err("package lacks `cargo package --workspace --locked`")
first = steps("package")[1:2]
if not first or "ls-files --error-unmatch Cargo.lock" not in json.dumps(first): err("the lock check is not the first step of package after the checkout")
for j in ["attest", "attest-listed"]:
    d = dump(j)
    if "checkout" in d: err(f"{j} has a checkout")
    if "cargo" in d: err(f"{j} runs cargo")
    if "subject-checksums" not in d: err(f"{j} must attest by checksums (name + sha256), not a path")
    if "sha256sum -c" not in d: err(f"{j} must recompute the sha256")
if "security-list" in dump("package") or "security-list" in dump("attest"): err("the security list is named in the YAML jobs (must be read from the data file by the action)")
# pins: every pin of the tool itself in the library jobs equals the pins of the other jobs of the same file (the pin round moves them all together)
tool_pin = re.compile(r"fs-tool-release/[^@\s]+@([0-9a-f]{40})")
lib_jobs = ("semver", "package", "attest", "attest-listed", "library")
other = {m for j, job in jobs.items() if j not in lib_jobs for m in tool_pin.findall(json.dumps(job))}
mine = {m for j in lib_jobs for m in tool_pin.findall(dump(j))}
if len(other) != 1 or not mine or mine - other: err(f"pins of the library jobs {sorted(mine)} differ from the pins of the other jobs {sorted(other)}")
for j in ["attest", "attest-listed"]:
    if "grep -F" in dump(j) or "$2 == f" not in dump(j): err(f"{j} must match a file name against the sha256 list EXACTLY (awk '$2 == f'), never as a substring")
for j in ["semver", "package"]:
    if "\"tag\": \"${{ fromJSON(needs.plan.outputs.plan).tag }}\"" not in dump(j): err(f"{j}: library-plan must be given the tag (every crate must be at the tag version)")
if "--strictly-lower" not in dump("semver"): err("semver baseline must be strictly lower")
# inputs: only `crates` is new (an optional list of names); no path, command or artifact input is added; the library jobs read no input but `crates`
on = doc.get(True, doc.get("on"))
have = set(on["workflow_call"]["inputs"])
old = set(open(inputs_file).read().split())
if have - old != {"crates"}: err(f"the inputs may only gain `crates`, got {sorted(have - old)}")
if old - have: err(f"inputs removed: {sorted(old - have)}")
for j in ["semver", "package", "attest", "attest-listed"]:
    used = set(re.findall(r"inputs\.([A-Za-z0-9_-]+)", dump(j)))
    if used - {"crates"}: err(f"{j} reads inputs other than crates: {sorted(used - {'crates'})} (a caller can never name a path, command or artifact)")
if "actions/download-artifact" in dump("package") or "download-artifact" in dump("semver"): err("package/semver must not take an artifact from anywhere")
# every other job unchanged
want = dict(l.split() for l in open(fixture).read().splitlines())
for j, job in sorted(jobs.items()):
    if j in ("semver", "package", "attest", "attest-listed", "library"): continue
    # the pins of the tool itself move with every pin round: they are masked, everything else of the job must be byte-equal
    h = hashlib.sha256(re.sub(r"(fs-tool-release/[^@\s\"]+@)[0-9a-f]{40}", r"\1PIN", json.dumps(job, sort_keys=True)).encode()).hexdigest()
    if want.get(j) != h: err(f"job {j} changed against its state before R1")
print("\n".join(errs) if errs else "all ok")
sys.exit(1 if errs else 0)
PY
fails=0
ok() { echo "ok   $1"; }
bad() { echo "FAIL $1"; fails=$((fails + 1)); }
yml="$repo/.github/workflows/release.yml"
fix="$here/fixtures/release-other-jobs.sha256"
in="$here/fixtures/release-inputs.txt"
out="$(python3 -I "$tmp/check.py" "$yml" "$fix" "$in")" && ok "release.yml: library jobs, permissions, pins, order, other jobs unchanged" || bad "release.yml: $out"
# the data file exists and is read by the action, not hard-coded
grep -q 'data/security-list.toml' "$repo/actions/library-plan/action.yml" && ! grep -rq 'security-listed-crates' "$repo/actions" "$repo/.github" "$repo/workflows" "$repo/crates" && [ ! -e "$repo/data/security-listed-crates.toml" ] && ok "security list: the ONE data/security-list.toml read by the action; no second copy exists" || bad "security list data file"
# the exact file-name match: a name that is a prefix or suffix of another must not match
sums=$'aaa  fx-1.crate\nbbb  xfx-1.crate\nccc  fx-1.crate.bak'
[ "$(awk -v f="fx-1.crate" '$2 == f' <<<"$sums")" = "aaa  fx-1.crate" ] && [ "$(grep -cF "  fx-1.crate" <<<"$sums")" = 2 ] && ok "exact name match picks one line where a substring match picks two" || bad "exact name match"
# mutations
mut() { # <name> <sed expr>
  sed "$2" "$yml" >"$tmp/m.yml"
  if cmp -s "$yml" "$tmp/m.yml"; then bad "mutation $1 changed nothing"; return; fi
  if python3 -I "$tmp/check.py" "$tmp/m.yml" "$fix" "$in" >/dev/null; then bad "mutation $1 stayed green"; else ok "mutation $1 is red"; fi
}
mut caller-path-in-package 's#workspace: .\n          crates: \${{ inputs.crates }}#&#;0,/crates: \${{ inputs.crates }}/s##crates: ${{ inputs.working-directory }}#'
mut no-verify 's/cargo package --workspace --locked/cargo package --no-verify --workspace --locked/'
mut allow-dirty 's/cargo package --workspace --locked/cargo package --allow-dirty --workspace --locked/'
mut unpinned-tag 's#actions/download-artifact@9000827ccba6bdab643e8b6fd33ac0654aef8333#actions/download-artifact@v8#'
mut changed-other-job 's/timeout-minutes: 165/timeout-minutes: 166/'
mut path-input 's/      crates: { type: string/      crates-path: { type: string/'
mut substring-match 's/awk -v f="$f" .\$2 == f./grep -F "  $f"/'
mut lenient-baseline 's/ --strictly-lower//'
mut pin-differs-in-library-job '0,/actions\/library-plan@[0-9a-f]\{40\}/s##actions/library-plan@0000000000000000000000000000000000000000#'
python3 -I - "$yml" >"$tmp/m2.yml" <<'PY'
import sys, yaml
d = yaml.safe_load(open(sys.argv[1]))
d["jobs"]["package"]["permissions"]["id-token"] = "write"
d["jobs"]["attest"]["steps"].insert(0, {"uses": "actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1"})
print(yaml.safe_dump(d))
PY
python3 -I "$tmp/check.py" "$tmp/m2.yml" "$fix" "$in" >/dev/null && bad "mutation id-token + checkout stayed green" || ok "mutation id-token in package + checkout in attest is red"
if [ "$fails" = 0 ]; then echo "test_release_library_package: all ok"; else echo "test_release_library_package: $fails failures"; exit 1; fi
