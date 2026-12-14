"""`pointer --into-repo CLONE --repo R`: the pointer crates of the published old names of repo R as WORKSPACE MEMBERS of the clone that owns the new crates
(decision of advisor b9, option d: no new repo, same tag, same index run). Pattern: Facade - the text of a member has ONE definition, the Rust gate
`fs-release check-pointers` (crates/fs-release/src/pointers); this module only calls it (`--write`, then `--check`) and refreshes `Cargo.lock`.

The binary is `--gate-bin PATH` or `$FS_RELEASE_BIN`, else `cargo run -p fs-release` in the tool checkout. A member is written to
`<clone>/<[pointer] members_dir>/<old>/`, the glob `<members_dir>/*` goes into the workspace `members`, the version is the workspace version.
Every value (registry, edition, licence, repository, folder) is read from the map `[pointer]` table by the gate. R-7 removes the members.
"""
import os
import re
import shutil
import subprocess
import tomllib

from .common import BadInput

TOOL_ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.realpath(__file__))))


def gate_command(a):
    binary = getattr(a, "gate_bin", None) or os.environ.get("FS_RELEASE_BIN")
    return [binary] if binary else ["cargo", "run", "--locked", "-q", "--manifest-path", os.path.join(TOOL_ROOT, "Cargo.toml"), "-p", "fs-release", "--"]


def into_repo(a, s2):
    """(lines, red). One repo (`--repo`), one clone (`--into-repo`)."""
    clone = os.path.abspath(a.into_repo)
    if len(a.repo) != 1:
        raise BadInput("--into-repo needs exactly one --repo R (the repo that owns the new crates)")
    repo = a.repo[0]
    if not os.path.isfile(os.path.join(clone, "Cargo.toml")):
        raise BadInput(f"--into-repo {clone}: no Cargo.toml (a clone of {repo}?)")
    published = [p for p in s2.pairs if p["repo"] == repo and p.get("published")]
    if not published:
        return [f"skip {repo}: no published row in the map (nothing to write)"], False
    base = [*gate_command(a), "check-pointers", clone, "--repo", repo, "--map", os.path.abspath(a.map)]
    w = subprocess.run([*base, "--write"], capture_output=True, text=True, check=False)
    lines = w.stdout.strip().splitlines()
    if w.returncode != 0:
        return [*lines, "red: " + w.stderr.strip()[-300:]], True
    lock = subprocess.run(["cargo", "update", "--workspace", "--offline"], cwd=clone, capture_output=True, text=True, check=False)
    lines.append("Cargo.lock refreshed offline" if lock.returncode == 0 else "warn: cargo update --workspace --offline failed (resolve the lock online): " + lock.stderr.strip()[-160:])
    c = subprocess.run(base, capture_output=True, text=True, check=False)
    lines += c.stdout.strip().splitlines()
    pin = getattr(a, "tool_pin", None)
    lines.append(add_probe_step(clone, repo, pin) if pin else "note: no --tool-pin SHA: the pointer-probe step is NOT added to .github/workflows/semver.yml (give the landed head of fs-tool-release)")
    return lines, c.returncode != 0


PROBE_NAME = "pointer probe"


def add_probe_step(clone, repo, pin):
    """The CI call of the T2 probe: one step of the action `pointer-probe` at the end of the job `semver` of `.github/workflows/semver.yml` (the repo's early-signal
    workflow; hand-written per repo, pinned to a fs-release commit, not generated: found in R-1 round c). Idempotent; a missing file or a missing job is said, never invented."""
    path = os.path.join(clone, ".github", "workflows", "semver.yml")
    if not os.path.isfile(path):
        return f"warn: {path} does not exist: add the pointer-probe step to the repo's CI by hand (actions/pointer-probe/action.yml)"
    text = open(path, encoding="utf-8").read()
    if "actions/pointer-probe@" in text:
        return "pointer-probe step already in semver.yml"
    step = (f"      - name: {PROBE_NAME} (T2, every pointer member compiles against the old public API)\n"
            f"        uses: FreeSynergy-Net/fs-tool-release/actions/pointer-probe@{pin}\n        with:\n          repo: {repo}\n")
    m = re.search(r"^  semver:\n(?:(?: {4}.*|[ \t]*)\n)*", text, re.M)
    if not m:
        return "warn: semver.yml has no job `semver`: add the pointer-probe step by hand"
    end = m.end()
    while text[:end].endswith("\n\n"):
        end -= 1
    open(path, "w", encoding="utf-8", newline="\n").write(text[:end] + step + text[end:])
    return f"pointer-probe step added to semver.yml (pin {pin[:8]})"


POINTER_MARK = "//! generated - do not edit."


def is_pointer_crate(path):
    """Whether a `.crate` is itself a generated pointer (its `src/lib.rs` starts with the generated mark): such a crate re-exports the new name and has no
    public items of its own, so it can never be the baseline of the old public API."""
    names = subprocess.run(["tar", "-tzf", path], capture_output=True, text=True, check=True).stdout.split()
    lib = next((n for n in names if n.endswith("/src/lib.rs") and n.count("/") == 2), None)
    if lib is None:
        return False
    text = subprocess.run(["tar", "-xzOf", path, lib], capture_output=True, text=True, check=True).stdout
    return text.startswith(POINTER_MARK)


def newest_crate(registry, old):
    """(version, path of the newest REAL `.crate` of the old name in a registry checkout, yanked or not: the shape of the old public API is what counts), or None.
    A published pointer of the same name is skipped (it holds no items by design: after the pointers are published it would be the newest one and nothing could be proven)."""
    folder = os.path.join(registry, "crates", old)
    found = []
    if os.path.isdir(folder):
        for f in os.listdir(folder):
            m = re.fullmatch(re.escape(old) + r"-(\d+)\.(\d+)\.(\d+)\.crate", f)
            if m and not is_pointer_crate(os.path.join(folder, f)):
                found.append((tuple(int(x) for x in m.groups()), os.path.join(folder, f)))
    return max(found) if found else None


def probe_repo(a, s2):
    """`probe --map M --repo R --into-repo CLONE --registry DIR`: the T2 compile probe of every pointer member of the clone. The baseline of a pointer is the newest
    `.crate` of its OLD name in the registry checkout (the old public API); a first publication without a baseline has nothing to prove (listed)."""
    from .probe import run_probe
    clone = os.path.abspath(a.into_repo)
    if len(a.repo) != 1 or not a.registry:
        raise BadInput("probe --map needs one --repo R, --into-repo CLONE and --registry DIR (a checkout of the registry)")
    work = os.path.abspath(a.work or os.path.join(clone, "target", "pointer-probe"))
    members = s2.data.get("pointer", {}).get("members_dir", "")
    registry = s2.data.get("pointer", {}).get("registry", "")
    env = {**os.environ, "CARGO_REGISTRIES_" + registry.upper().replace("-", "_") + "_INDEX": s2.data.get("source", {}).get("index", "")}  # the probe crate lives outside the repo: it does not see the repo's `.cargo/config.toml`
    lines, red = [], False
    for p in [p for p in s2.pairs if p["repo"] == a.repo[0] and p.get("published")]:
        pointer = os.path.join(clone, members, p["old"])
        manifest = os.path.join(pointer, "Cargo.toml")
        if not os.path.isfile(manifest):
            lines.append(f"red: probe {p['old']}: no pointer member at {pointer} (run `rename pointer --into-repo`)")
            red = True
            continue
        dep = re.search(rf'^{re.escape(p["new"])} = \{{ path = "([^"]+)"', open(manifest, encoding="utf-8").read(), re.M)
        newest = newest_crate(a.registry, p["old"])
        if not dep or not newest:
            lines.append(f"red: probe {p['old']}: " + ("the pointer has no path dependency on the new crate" if not dep else "no .crate of the old name in the registry (nothing to probe against)"))
            red = True
            continue
        with open(manifest, "rb") as f:
            features = sorted(tomllib.load(f).get("features", {}))  # every forwarded feature: the old API behind a feature is part of the spec
        baseline = os.path.join(work, ".baseline", p["old"])
        shutil.rmtree(baseline, ignore_errors=True)
        os.makedirs(baseline)
        subprocess.run(["tar", "-xzf", newest[1], "-C", baseline, "--strip-components=1"], check=True)
        ok, more = run_probe(work, p["old"], p["new"], pointer, os.path.normpath(os.path.join(pointer, dep.group(1))), baseline, features, env)
        lines += more
        red = red or not ok
    return lines, red
