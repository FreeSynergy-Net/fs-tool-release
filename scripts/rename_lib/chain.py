"""ONE command for stage 2 over all repos, in fresh scratch clones: `chain clone`, `chain plan`, `chain write`. Pattern: Facade - the
driver only calls the tool's own modes (`dry-run`, `rename`) per repo group in the order of the map (`step`); it decides nothing.

  chain clone --map M --work DIR            fresh shallow clones of every repo of the map (+ `[source] extra_repos`) into DIR; existing ones stay
  chain plan  --map M --work DIR [--json F] one dry run per repo group in step order, report per repo green/red; writes nothing
  chain lock|check --map M --work DIR [--step N]... [--repo R]... [--build-slot SCRIPT]   (round 2, see chain_cargo.py)
  chain write --map M --work DIR [--json F] branch `unreviewed/rename-stage2` in every clone, ONE all-or-nothing `rename` over all clones
                                            with the whole table, one local commit per changed clone. No push, no tag, never the real checkouts.
  chain version --map M --work DIR (--index DIR | --snapshot FILE)   after `write`: the version line continues (T1), pins in dependents, CHANGELOG,
                                            semver.yml, golden files; one more commit per changed clone (see version.py)
  chain pointers --map M --work DIR (--index DIR | --snapshot FILE)  the generated pointer crates of the published old names, into DIR/.pointers/<old>/
                                            (NEVER into a repo: generated at publish time, so no copy is committed, 7a.8), cargo check against the sibling
"""
import json
import os
import subprocess
import sys

from .chain_cargo import run_all
from .common import BadInput, git

BRANCH = "unreviewed/rename-stage2"
IDENTITY = ("-c", "user.name=FreeSynergy", "-c", "user.email=support@freesynergy.net")
TOOL = os.path.join(os.path.dirname(os.path.dirname(os.path.realpath(__file__))), "rename")


def repos_of(s2, extra=True):
    names = sorted({p["repo"] for p in s2.pairs}, key=lambda r: (min(p["step"] for p in s2.pairs if p["repo"] == r), r))
    more = [r for r in s2.data.get("source", {}).get("extra_repos", []) if r not in names] if extra else []
    return names, more


def clones(work, frozen=()):
    """The scratch clones, without the frozen legacy programs (they keep their old pins: never given to the tool)."""
    return sorted(os.path.join(work, d) for d in os.listdir(work) if os.path.isdir(os.path.join(work, d, ".git")) and d not in frozen)


def clone(a, s2):
    names, more = repos_of(s2)
    more = [r for r in more if r not in frozen_of(s2)]
    url = s2.data.get("source", {}).get("url", "")
    for repo in [*names, *more]:
        dest = os.path.join(a.work, repo)
        if os.path.isdir(os.path.join(dest, ".git")):
            print(f"kept   {repo} (already cloned)")
            continue
        r = subprocess.run(["git", "clone", "-q", "--depth", "1", url.replace("{repo}", repo), dest], capture_output=True, text=True, check=False)
        print(f"cloned {repo}" if r.returncode == 0 else f"red: clone {repo}: {r.stderr.strip()[:200]}")
    return 0


def frozen_of(s2):
    return s2.data.get("source", {}).get("frozen", [])


def run_tool(mode, a, *more):
    return subprocess.run([sys.executable, "-I", TOOL, mode, "--map", a.map, *more], capture_output=True, text=True, check=False)


def plan(a, s2):
    names, _ = repos_of(s2, extra=False)
    report = []
    for repo in names:
        steps = sorted({p["step"] for p in s2.pairs if p["repo"] == repo})
        out = os.path.join(a.work, f".plan-{repo}.json")
        r = run_tool("dry-run", a, "--repo", repo, "--repos", *clones(a.work, frozen_of(s2)), "--world", a.work, "--json", out)
        try:
            data = json.load(open(out, encoding="utf-8"))
        except (OSError, ValueError):
            data = {"red": None, "problems": [r.stdout.strip()[-200:]], "plan": {}}
        os.remove(out) if os.path.exists(out) else None
        pairs = len([p for p in s2.pairs if p["repo"] == repo])
        open_hits = {k: len(v) for k, v in data["plan"].items() if isinstance(v, list) and v and k not in ("kept", "allowed", "untracked")}
        report.append({"repo": repo, "step": steps[0], "pairs": pairs, "green": data["red"] is False, "problems": data["problems"], "open": open_hits})
        print(f"{'green' if data['red'] is False else 'RED  '} step {steps[0]} {repo}: {pairs} pairs, open {sum(open_hits.values())}"
              + "".join(f"\n      {p}" for p in data["problems"][:5]))
    total, green = sum(r["pairs"] for r in report), sum(r["pairs"] for r in report if r["green"])
    print(f"summary: {green} of {total} pairs plan green ({sum(r['green'] for r in report)} of {len(report)} repos)")
    return report, 0 if green == total else 1


def fmt_clone(d):
    """`cargo fmt --all` in a changed Rust clone (the renamed `use fs_..` lines sort differently, CI runs `cargo fmt --check`). True when it ran."""
    if not os.path.isfile(os.path.join(d, "Cargo.toml")):
        return False
    r = subprocess.run(["cargo", "fmt", "--all"], cwd=d, capture_output=True, text=True, check=False)
    if r.returncode != 0:
        print(f"warn: cargo fmt --all failed in {d}: {r.stderr.strip()[-160:]}")
    return r.returncode == 0


def write(a, s2):
    dirs = clones(a.work, frozen_of(s2))
    for d in dirs:
        if subprocess.run(["git", "-C", d, "checkout", "-q", "-B", BRANCH], capture_output=True, check=False).returncode != 0:
            print(f"red: cannot make the branch {BRANCH} in {d}")
            return [], 1
    chosen = [x for n in a.step for x in ("--step", str(n))] + [x for r in a.repo for x in ("--repo", r)]  # the selection of rows is forwarded
    r = run_tool("rename", a, *chosen, "--repos", *dirs)
    print(r.stdout.rstrip())
    if r.returncode != 0:
        return [], r.returncode
    changed = []
    for d in dirs:
        if git(d, "status", "--porcelain").stdout.strip():
            if fmt_clone(d):
                print(f"rustfmt: {os.path.basename(d)}")
            git(d, "add", "-A")
            git(d, *IDENTITY, "commit", "-q", "-m", "rename stage 2: crate names by data/rename-stage2-map.toml (scratch run, not pushed)")
            changed.append(os.path.basename(d))
    print(f"committed locally in {len(changed)} clones on {BRANCH} (no push, no tag): {' '.join(changed)}")
    return [{"changed": changed}], 0


def chain(a, s2):
    if not a.work or (not os.path.isdir(a.work) and a.chain != "clone"):
        print("bad input: --work DIR (an existing scratch folder, never a checkout of the world) is required")
        return 2
    a.work = os.path.abspath(a.work)
    os.makedirs(a.work, exist_ok=True)
    if a.chain == "clone":
        return clone(a, s2)
    if a.chain in ("version", "pointers"):
        from .version import version  # late: version.py imports this module
        from .chain_pointers import pointers
        try:
            report, rc = (version if a.chain == "version" else pointers)(a, s2)
        except BadInput as e:
            print(f"bad input: {e}")
            return 2
        if a.json:
            json.dump({"mode": a.chain, "repos": report}, open(a.json, "w", encoding="utf-8"))
        return rc
    if a.chain in ("lock", "check"):
        repos, _ = repos_of(s2, extra=False)
        rows = [(r, min(p["step"] for p in s2.pairs if p["repo"] == r)) for r in repos]
        report, rc = run_all(a.chain, a, s2, rows, clones(a.work, frozen_of(s2)), a.build_slot.split() if a.build_slot else [])
    else:
        report, rc = plan(a, s2) if a.chain == "plan" else write(a, s2)
    if a.json:
        json.dump({"mode": a.chain, "repos": report}, open(a.json, "w", encoding="utf-8"))
    return rc
