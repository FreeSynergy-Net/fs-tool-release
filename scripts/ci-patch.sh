#!/usr/bin/env bash
# Pattern: none (script). The step "Patch by sha" of the setup-rust action: runs BEFORE the first fetch or resolve of every job that sets up Rust (env: REF = the ref of the run, WD = the workspace directory).
# Patch by sha: a branch whose neighbour crates are not in the index yet carries `.fs/ci-patch.toml` (a cargo config fragment). It is read ONLY on `unreviewed/*` branches (a tag or main run
# with the file is red) and validated: tables `registries.freesynergy.index` = the org index (the sparse index of Repository: `sparse+https://raw.githubusercontent.com/FreeSynergy-Net/Repository/main/crates/`) and `patch.freesynergy.<crate> = { git = https://github.com/FreeSynergy-Net/<repo>, rev = <40 hex> }`,
# nothing else, at most 64 crates, no crate twice (`-` and `_` are one spelling). A rev must be a commit that a branch (refs/heads/*) of that ORG repo contains: GitHub serves a commit of any
# fork of the network by its sha, so the sha alone proves nothing; each repo is cloned bare and blobless and asked `for-each-ref --contains`. The validated text goes to a CARGO_HOME of THIS job
# (under RUNNER_TEMP, through GITHUB_ENV), never into a home that outlives the job. The lock is made in CI and never committed (library mode runs without --locked); a tracked lock is taken away in
# this workspace only. FS_CI_PATCH_MODE=1 lets the sources gates accept git sources of github.com/FreeSynergy-Net in this mode and says so in their output; main and tags keep the full gates.
# Self test: scripts/test_check_ci_patch.sh (made-up GITHUB_ENV and a local git server of bare repos).
set -euo pipefail
WD="${WD:-.}"
file="$WD/.fs/ci-patch.toml"
[ -f "$file" ] || { echo "no .fs/ci-patch.toml: nothing to patch"; exit 0; }
case "$REF" in refs/heads/unreviewed/*) ;; *) echo "::error::.fs/ci-patch.toml is read only on unreviewed/* branches (ref $REF)"; exit 1 ;; esac
py=python3; command -v python3 >/dev/null 2>&1 || py=python
work="${RUNNER_TEMP:-${TMPDIR:-/tmp}}/ci-patch.$$"; mkdir -p "$work/home"
FILE="$file" OUT="$work/config.toml" PAIRS="$work/pairs.txt" "$py" -I - <<'PY'
import os, re, sys, tomllib
d = tomllib.load(open(os.environ["FILE"], "rb"))
def bad(m):
    print("::error::.fs/ci-patch.toml refused: " + m, file=sys.stderr)
    sys.exit(1)
if set(d) - {"registries", "patch"}: bad("only the tables registries and patch are allowed")
r = d.get("registries", {})
if set(r) - {"freesynergy"} or set(r.get("freesynergy", {})) - {"index"}: bad("registries: only freesynergy.index")
INDEX = "sparse+https://raw.githubusercontent.com/FreeSynergy-Net/Repository/main/crates/"
if r.get("freesynergy", {}).get("index", INDEX) != INDEX: bad("registries.freesynergy.index must be the org index " + INDEX)
p = d.get("patch", {})
if set(p) - {"freesynergy"}: bad("patch: only the table freesynergy")
entries = p.get("freesynergy", {})
if len(entries) > 64: bad("more than 64 patched crates")
seen = set(); out = ['[registries.freesynergy]', 'index = "' + INDEX + '"', '', '[patch.freesynergy]']; pairs = set()
for name, v in entries.items():
    if not re.fullmatch(r"[a-z0-9_-]+", name): bad("crate name " + repr(name))
    if name.replace("_", "-") in seen: bad(name + " twice (- and _ are one spelling)")
    seen.add(name.replace("_", "-"))
    if not isinstance(v, dict) or not {"git", "rev"} <= set(v) or set(v) - {"git", "rev", "package"}: bad(name + ": git and rev, and optionally package")
    pkg = v.get("package")
    if pkg is not None and (not isinstance(pkg, str) or not re.fullmatch(r"[a-z0-9_-]+", pkg)): bad(name + ": package must be a crate name")
    if not re.fullmatch(r"https://github\.com/FreeSynergy-Net/[A-Za-z0-9._-]+", v["git"]): bad(name + ": git must be a repo of FreeSynergy-Net on github.com")
    if not re.fullmatch(r"[0-9a-f]{40}", v["rev"]): bad(name + ": rev must be a full 40-hex commit sha")
    out.append(f'{name} = {{ git = "{v["git"]}", rev = "{v["rev"]}"' + (f', package = "{pkg}"' if pkg else "") + " }")
    pairs.add(v["git"] + " " + v["rev"])
open(os.environ["OUT"], "w", newline="\n").write("\n".join(out) + "\n")
open(os.environ["PAIRS"], "w", newline="\n").write("\n".join(sorted(pairs)) + "\n")
PY
# every rev must be a commit that a branch of that org repo contains (the base of the clone is FS_CI_PATCH_BASE, only for the self test)
base="${FS_CI_PATCH_BASE:-https://github.com}"
while read -r url rev; do
  url="${url%$'\r'}"; rev="${rev%$'\r'}" # a CR must never stay on a sha (Windows bash)
  [ -n "$url" ] || continue
  repo="${url##*/}"; clone="$work/clone-$repo"
  if [ ! -d "$clone" ]; then git clone --quiet --bare --filter=blob:none --no-checkout "$base/FreeSynergy-Net/$repo.git" "$clone" || { echo "::error::cannot clone $url"; exit 1; }; fi
  git -C "$clone" cat-file -e "$rev^{commit}" 2>/dev/null || { echo "::error::$rev is no commit of $url (a commit of a fork or a sha that is not pushed)"; exit 1; }
  [ -n "$(git -C "$clone" for-each-ref --contains "$rev" refs/heads/ | head -n 1)" ] || { echo "::error::$rev of $url is on no branch of that repo"; exit 1; }
done < "$work/pairs.txt"
{ echo "FS_CI_ORIG_CARGO_HOME=${CARGO_HOME:-${HOME:-${USERPROFILE:-}}/.cargo}"; echo "CARGO_HOME=$work/home"; echo "FS_CI_PATCH_MODE=1"; } >> "${GITHUB_ENV:-/dev/null}"
{ echo "# --- from .fs/ci-patch.toml (validated, job-own home) ---"; cat "$work/config.toml"; } > "$work/home/config.toml"
# a tracked Cargo.lock cannot hold the patched sources: in this CI workspace only (nothing is committed) it is taken away, so the gates run in library mode and make the lock
if git -C "$WD" ls-files --error-unmatch Cargo.lock >/dev/null 2>&1; then git -C "$WD" rm -q --cached Cargo.lock && rm -f "$WD/Cargo.lock"; echo "tracked Cargo.lock removed in this CI workspace (patch mode makes its own)"; fi
echo "patch mode: $(grep -c '^fs-' "$work/home/config.toml" || true) crate(s) patched from pushed branch commits of org repos; git sources of FreeSynergy-Net are accepted by the sources gates in this run" | tee -a "${GITHUB_STEP_SUMMARY:-/dev/null}"
