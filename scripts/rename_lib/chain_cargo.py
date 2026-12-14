"""`chain lock` and `chain check`: the lock and `cargo check` per repo in step order, inside the scratch clones only. Pattern: Facade - the driver
calls cargo, decides nothing.

A renamed crate is not in the registry before its tag, so a dependent cannot resolve it. The run therefore patches EVERY renamed crate to its
sibling scratch clone with `cargo --config 'patch.<registry>.<new>.path="<clone>/<crate dir>"'`: the patch lives on the command line only (no
file of any repo is written, so it can never reach a commit or a push). The sibling carries the continued version (`chain version`), so it satisfies the pins of the dependents; the generated pointers of the published old
names (`chain pointers`, run before) are patched too, so a registry crate that still names an old crate sees the re-export. `lock` resolves the workspace under the patch (`cargo metadata`) and `check` runs `cargo check --workspace --all-targets --all-features`
(no tests, CLAUDE.md 4); both restore Cargo.lock afterwards (the real lock is made after the tags, because a patched lock names path sources).
Not covered: a dependency by `git` or `path` on a renamed crate (reported by cargo, not patched). One line per repo: green or red with the first error.
"""
import os
import subprocess
import tomllib

from .common import file_lists, git


def sibling_crates(s2, dirs):
    """{new crate name: its folder} for every crate of the scratch clones that carries a new name of the map."""
    news = {p["new"] for p in s2.data.get("pair", []) if not p.get("manual")}
    home = {p["new"]: p["repo"] for p in s2.data.get("pair", []) if not p.get("manual")}  # a double crate: the row's repo is the source
    found = {}
    for d in dirs:
        for rel in file_lists(d)[0]:
            if os.path.basename(rel) != "Cargo.toml":
                continue
            try:
                with open(os.path.join(d, rel), "rb") as f:
                    name = tomllib.load(f).get("package", {}).get("name")
            except (OSError, tomllib.TOMLDecodeError):
                continue
            if name in news and (name not in found or os.path.basename(d) == home[name]):
                found[name] = os.path.dirname(os.path.join(d, rel))
    return found


def pointer_crates(s2, work, skip=""):
    """{old crate name: its generated pointer folder} (`chain pointers` writes them to <work>/.pointers). A registry crate of ours that still
    names the OLD crate (fs-interfaces on fs-types) then resolves it to the pointer, which re-exports the sibling: one type identity (T2)."""
    found = {}
    for p in s2.data.get("pair", []):
        path = os.path.join(work, ".pointers", p["old"], "Cargo.toml")
        if p.get("published") and not p.get("manual") and p["old"] != skip and os.path.isfile(path):
            found[p["old"]] = os.path.dirname(path)
    return found


def git_patches(repo, crates):
    """{git url: {crate: folder}} for the dependencies of the repo that name a sibling crate by `git =` (an old tag or rev of the old repo address):
    patched to the sibling too, so the check runs before the tags."""
    found = {}
    for rel in file_lists(repo)[0]:
        if os.path.basename(rel) != "Cargo.toml":
            continue
        try:
            with open(os.path.join(repo, rel), "rb") as f:
                table = tomllib.load(f)
        except (OSError, tomllib.TOMLDecodeError):
            continue
        for kind in ("dependencies", "dev-dependencies", "build-dependencies"):
            for name, spec in {**table.get(kind, {}), **table.get("workspace", {}).get(kind, {})}.items():
                real = spec.get("package", name) if isinstance(spec, dict) else name
                if isinstance(spec, dict) and "git" in spec and real in crates:
                    found.setdefault(spec["git"], {})[real] = crates[real]
    return found


def config_args(registry, crates, git=None):
    args = [x for name, path in sorted(crates.items()) for x in ("--config", f'patch.{registry}.{name}.path="{path}"')]
    for url, found in sorted((git or {}).items()):
        args += [x for name, path in sorted(found.items()) for x in ("--config", f'patch."{url}".{name}.path="{path}"')]
    return args


def first_error(text):
    lines = [ln for ln in text.split("\n") if ln.startswith("error")]
    return (lines[0] if lines else (text.strip().split("\n") or [""])[-1])[:240]


def restore_lock(repo):
    tracked = git(repo, "ls-files", "--error-unmatch", "Cargo.lock")
    if tracked is not None and tracked.returncode == 0:
        git(repo, "checkout", "--", "Cargo.lock")
    elif os.path.exists(os.path.join(repo, "Cargo.lock")):
        os.remove(os.path.join(repo, "Cargo.lock"))


def run_repo(mode, repo, crates, s2, slot, target, logs):
    registry = s2.data.get("pointer", {}).get("registry", "")
    index = s2.data.get("source", {}).get("index", "")
    cmd = ["cargo", "metadata", "--format-version", "1"] if mode == "lock" else ["cargo", "check", "--workspace", "--all-targets", "--all-features"]
    cmd = [*cmd, *config_args(registry, crates, git_patches(repo, crates))]
    env = {**os.environ, "CARGO_TARGET_DIR": target}
    if index:
        env.setdefault("CARGO_REGISTRIES_" + registry.upper().replace("-", "_") + "_INDEX", index)
    r = subprocess.run([*slot, *cmd], cwd=repo, capture_output=True, text=True, check=False, env=env)
    restore_lock(repo)
    if mode == "check" and r.returncode == 0:  # CI runs `cargo fmt --check`: the renamed use lines must be sorted
        f = subprocess.run(["cargo", "fmt", "--all", "--check"], cwd=repo, capture_output=True, text=True, check=False)
        if f.returncode != 0:
            return False, "cargo fmt --all --check is red (" + (f.stdout.strip().splitlines() or [""])[0][:120] + ")"
    if mode == "check" and r.returncode == 0:  # information, never red: does the committed lock resolve offline as it is (CI runs --locked)?
        locked = subprocess.run(["cargo", "metadata", "--format-version", "1", "--locked", "--offline"], cwd=repo, capture_output=True, text=True, check=False)
        print(f"      locked: {'ok' if locked.returncode == 0 else 'at its step (the lock needs the new crates in the index)'}: {os.path.basename(repo)}")
        restore_lock(repo)
    with open(os.path.join(logs, f"{os.path.basename(repo)}.{mode}.log"), "w", encoding="utf-8") as f:
        f.write(r.stderr + (r.stdout if mode == "check" else ""))
    return r.returncode == 0, first_error(r.stderr)


def run_all(mode, a, s2, repos, dirs, slot):
    crates = {**sibling_crates(s2, dirs), **pointer_crates(s2, a.work)}
    target, logs = os.path.join(a.work, ".target"), os.path.join(a.work, ".logs")
    os.makedirs(logs, exist_ok=True)
    report = []
    for repo, step in repos:
        ok, why = run_repo(mode, os.path.join(a.work, repo), crates, s2, slot, target, logs)
        report.append({"repo": repo, "step": step, "green": ok, "error": "" if ok else why})
        print(f"{'green' if ok else 'RED  '} {mode} step {step} {repo}" + ("" if ok else f": {why}"))
    print(f"summary: {mode} green in {sum(r['green'] for r in report)} of {len(report)} repos (logs: {logs})")
    return report, 0 if all(r["green"] for r in report) else 1
