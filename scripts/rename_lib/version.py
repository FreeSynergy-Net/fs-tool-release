"""`chain version`: the version line CONTINUES under the new name (advisor T1) and the dependents pin the new name at that version.
Pattern: Facade - the driver only edits text in the scratch clones, it decides nothing the map and the registry index do not say.

A rename with a pointer is no break: the new crate takes the NEXT PATCH of the last published version of the old name (fs-types 0.1.10 ->
fs-kernel-types 0.1.11) and the generated pointer of the old name is that same version (scripts/rename_lib/pointer.py), so an old `^0.1`
requirement picks the pointer up and sees one type identity. The last version comes from the registry index (`--index DIR` or `--snapshot FILE`,
`index last`), never from the tree. Per repo with a published row (all published rows of one repo must agree, they share the workspace version):
  1. Cargo.toml: `[workspace.package] version` / `[package] version` and the version of every path dependency on a crate of the workspace;
  2. every dependent in the scratch clones (`registry`/version requirements on a NEW name of a published row) is pinned to the new version;
     a dependency by `git` or an unknown form is listed, never guessed;
  3. CHANGELOG.md: one English line about the rename in the section of the new version (an `Unreleased` heading becomes the version);
  4. `.github/workflows/semver.yml`: the `version:` value of the step of the renamed package;
  5. golden files under `tests/` that carry `<crate> <old version>` (the tool prints its own version).
A repo whose rows are all unpublished (renamed in place) keeps its version. Idempotent: a tree that already has the new version is left alone.
  6. Cargo.lock (tracked ones): `cargo update --workspace --offline`, committed when it resolves, else 'at its step' (no commit).
Not here: README lines that tell the version.
"""
import os
import re
import subprocess
import tomllib

from .chain import BRANCH, IDENTITY, clones, frozen_of, repos_of
from .common import SECTION, file_lists, git, text_of
from .index import load as index_load
from .pointer import patch_of

VER_LINE = re.compile(r'^(\s*version\s*=\s*")(\d+\.\d+\.\d+)(")', re.M)
DEP_VERSION = re.compile(r'(\bversion\s*=\s*")(\d[^"]*)(")')
WORKSPACE_VERSION = re.compile(r"\[workspace\.package\]")


def new_versions(s2, found):
    """({repo: version}, [red lines]): the next patch of the last published version of the old name of every published row of the repo."""
    per_repo, problems = {}, []
    for p in s2.pairs:
        if p["old"] in found:
            per_repo.setdefault(p["repo"], {})[p["old"]] = patch_of(found[p["old"]][0])
    out = {}
    for repo, rows in per_repo.items():
        if len(set(rows.values())) != 1:
            problems.append(f"red: {repo}: the published rows disagree on the new version {rows} (one workspace version)")
        else:
            out[repo] = next(iter(rows.values()))
    return out, problems


def _section_version(text):
    """The version of `[workspace.package]` (or the first `[package]`) of one manifest text, or ''."""
    section = ""
    for line in text.split("\n"):
        m = SECTION.match(line)
        if m:
            section = m.group(1)
        elif section in ("[workspace.package]", "[package]"):
            v = VER_LINE.match(line)
            if v:
                return v.group(2)
    return ""


def bump_manifests(repo, tracked, new, out):
    """Step 1: own versions and the versions of path dependencies. Returns (old version, [red]) ; red if there is no version to continue from."""
    old = ""
    texts = {}
    for rel in tracked:
        if os.path.basename(rel) == "Cargo.toml" and not rel.startswith(".github/"):
            texts[rel] = text_of(os.path.join(repo, rel)) or ""
    root = texts.get("Cargo.toml", "")
    old = _section_version(root) if WORKSPACE_VERSION.search(root) else ""
    if not old:
        found = {_section_version(t) for t in texts.values()} - {""}
        old = next(iter(found)) if len(found) == 1 else ""
    if not old:
        return "", [f"red: {os.path.basename(repo)}: no single workspace version found in the manifests"]
    if old == new:
        return old, []
    for rel, text in texts.items():
        lines, section, changed = text.split("\n"), "", 0
        for i, line in enumerate(lines):
            m = SECTION.match(line)
            if m:
                section = m.group(1)
                continue
            if section in ("[workspace.package]", "[package]"):
                v = VER_LINE.match(line)
                if v and v.group(2) == old:
                    lines[i], changed = VER_LINE.sub(lambda x: x.group(1) + new + x.group(3), line, 1), changed + 1
            elif "path" in line and re.search(r'\bpath\s*=', line):
                v = DEP_VERSION.search(line)
                if v and v.group(2) == old:
                    lines[i], changed = DEP_VERSION.sub(lambda x: x.group(1) + new + x.group(3), line, 1), changed + 1
        if changed:
            with open(os.path.join(repo, rel), "w", encoding="utf-8", newline="") as f:
                f.write("\n".join(lines))
            out.append(f"changed: {os.path.basename(repo)}/{rel} ({changed} version lines {old} -> {new})")
    return old, []


def pin_dependents(repo, tracked, pins, out):
    """Step 2: a dependency on a NEW name of a published row asks for the continued version. `pins` = {new name: version}."""
    name = os.path.basename(repo)
    for rel in tracked:
        if os.path.basename(rel) != "Cargo.toml" or rel.startswith(".github/"):
            continue
        text = text_of(os.path.join(repo, rel)) or ""
        lines, section, table, changed = text.split("\n"), "", None, 0
        for i, line in enumerate(lines):
            m = SECTION.match(line)
            if m:
                section = m.group(1)
                t = re.fullmatch(r'\s*\[(?:target\..+\.)?(?:workspace\.)?(?:dev-|build-)?dependencies\.\"?([\w-]+)\"?\].*', line)
                table = t.group(1) if t else None
                continue
            dep_section = bool(re.fullmatch(r"\[(?:target\..+\.)?(?:workspace\.)?(?:dev-|build-)?dependencies\]", section))
            key = table
            body = line
            if dep_section:
                k = re.match(r'\s*"?([\w-]+)"?\s*=\s*(.*)', line)
                if not k:
                    continue
                key, body = k.group(1), k.group(2)
                pkg = re.search(r'\bpackage\s*=\s*"([\w-]+)"', body)
                key = pkg.group(1) if pkg else key
            elif table:
                pkg = re.match(r'\s*package\s*=\s*"([\w-]+)"', line)
                key = pkg.group(1) if pkg else table
            if key not in pins:
                continue
            if re.match(r'\s*"?[\w-]+"?\s*=\s*"\d', line) and dep_section:  # name = "0.1.8"
                new = re.sub(r'(=\s*")(\d[^"]*)(")', lambda x: x.group(1) + pins[key] + x.group(3), line, 1)
            elif re.search(r'\bversion\s*=\s*"\d', line):
                new = DEP_VERSION.sub(lambda x: x.group(1) + pins[key] + x.group(3), line, 1)
            else:
                if re.search(r'\bgit\s*=', line):
                    out.append(f"hand: {name}/{rel}:{i + 1}: {key} is a git dependency, not pinned by the tool")
                continue
            if new != line:
                lines[i], changed = new, changed + 1
        if changed:
            with open(os.path.join(repo, rel), "w", encoding="utf-8", newline="") as f:
                f.write("\n".join(lines))
            out.append(f"changed: {name}/{rel} ({changed} pins -> the continued version)")


def changelog(repo, rows, old, new, out):
    """Step 3: one English line in the section of the new version (an `Unreleased` heading becomes the version; none = a new section)."""
    path = os.path.join(repo, "CHANGELOG.md")
    text = text_of(path)
    if text is None:
        out.append(f"hand: {os.path.basename(repo)}: no CHANGELOG.md")
        return
    names = ", ".join(f"`{o}` is now `{n}`" for o, n in rows)
    entry = (f"- Renamed (name wave, stage 2): {names}. The version line continues ({old} -> {new}); each old name gets one generated pointer "
             f"version {new} that only re-exports the new crate, so old requirements keep working. No code change. "
             "Written with AI help (Claude Sonnet 5.5, worker).")
    lines = text.split("\n")
    head = re.compile(r"## (?:Unreleased|\[?\d)")
    here = next((i for i, ln in enumerate(lines) if re.match(rf"## \[?{re.escape(new)}\]?(?:\s|$)", ln)), None)
    if here is None:
        j = next((i for i, ln in enumerate(lines) if head.match(ln)), len(lines))
        if j < len(lines) and lines[j].startswith("## Unreleased"):
            lines[j], here = f"## {new}", j
        else:
            lines[j:j] = [f"## {new}", "", entry, ""]
            here = None
    if here is not None:
        end = next((i for i in range(here + 1, len(lines)) if lines[i].startswith("## ")), len(lines))
        start = next((i for i in range(here + 1, end) if lines[i].startswith("### English")), here)
        k = next((i for i in range(start + 1, end) if lines[i].startswith("- ")), None)
        if k is None:
            lines[start + 1:start + 1] = ["", entry]
        else:
            lines[k:k] = [entry]
    with open(path, "w", encoding="utf-8", newline="") as f:
        f.write("\n".join(lines))
    out.append(f"changed: {os.path.basename(repo)}/CHANGELOG.md (rename line in {new})")


def semver_yml(repo, rows, old, new, out):
    """Step 4: `version:` after `package: <new name>` in the semver workflow is the version of this head."""
    rel = ".github/workflows/semver.yml"
    text = text_of(os.path.join(repo, rel))
    if text is None:
        return
    names = {n for _, n in rows}
    lines, changed = text.split("\n"), 0
    for i, ln in enumerate(lines):
        m = re.match(r"(\s*package:\s*)([\w-]+)\s*$", ln)
        if m and m.group(2) in names:
            for j in range(i + 1, min(i + 4, len(lines))):
                v = re.match(r'(\s*version:\s*")([^"]+)(")', lines[j])
                if v and v.group(2) == old:
                    lines[j], changed = v.group(1) + new + v.group(3), changed + 1
    if changed:
        with open(os.path.join(repo, rel), "w", encoding="utf-8", newline="") as f:
            f.write("\n".join(lines))
        out.append(f"changed: {os.path.basename(repo)}/{rel} ({changed} version values)")


def golden(repo, tracked, crates, old, new, out):
    """Step 5: `<crate> <old version>` in golden files of the tests (the tool prints its own version)."""
    rx = re.compile(rf"(?<![\w-])({'|'.join(map(re.escape, sorted(crates, key=len, reverse=True)))}) {re.escape(old)}(?![\d.])")
    for rel in tracked:
        if not (rel.startswith("tests/") or "/tests/" in rel) or not rel.endswith((".json", ".txt", ".golden", ".md", ".html")):
            continue
        text = text_of(os.path.join(repo, rel))
        if text and rx.search(text):
            with open(os.path.join(repo, rel), "w", encoding="utf-8", newline="") as f:
                f.write(rx.sub(lambda m: f"{m.group(1)} {new}", text))
            out.append(f"changed: {os.path.basename(repo)}/{rel} (golden: tool version {old} -> {new})")


def crates_of(repo, tracked):
    names = set()
    for rel in tracked:
        if os.path.basename(rel) == "Cargo.toml":
            try:
                with open(os.path.join(repo, rel), "rb") as f:
                    n = tomllib.load(f).get("package", {}).get("name")
            except (OSError, tomllib.TOMLDecodeError):
                continue
            if n:
                names.add(n)
    return names


def refresh_lock(d):
    """`cargo update --workspace --offline` in a clone whose Cargo.lock is tracked: the workspace members under their new names and versions (CI runs
    `--locked`). True = the lock was refreshed and is committed by the caller; False = it does not resolve offline yet (a dependency on a renamed crate that
    is not in the index before its tag): the lock stays untouched, 'at its step'. None = no tracked lock."""
    tracked = git(d, "ls-files", "--error-unmatch", "Cargo.lock")
    if tracked is None or tracked.returncode != 0 or not os.path.isfile(os.path.join(d, "Cargo.toml")):
        return None
    r = subprocess.run(["cargo", "update", "--workspace", "--offline"], cwd=d, capture_output=True, text=True, check=False)
    if r.returncode != 0:
        git(d, "checkout", "--", "Cargo.lock")
        return False
    return True


def version(a, s2):
    """The driver: needs the branch of `chain write` in every clone; one commit per changed clone (message says what it is)."""
    found = index_load(a, s2)
    versions, problems = new_versions(s2, found)
    if problems:
        print("\n".join(problems))
        return [], 1
    dirs = clones(a.work, frozen_of(s2))
    pins = {p["new"]: versions[p["repo"]] for p in s2.pairs if p["old"] in found and p["repo"] in versions}
    out, changed = [], []
    for d in dirs:
        if (git(d, "rev-parse", "--abbrev-ref", "HEAD").stdout or b"").decode().strip() != BRANCH:
            print(f"red: {d} is not on {BRANCH}; run `chain write` first")
            return [], 1
    for d in dirs:
        repo = os.path.basename(d)
        tracked = file_lists(d)[0]
        before = len(out)
        if repo in versions:
            old, red = bump_manifests(d, tracked, versions[repo], out)
            if red:
                print("\n".join(red))
                return [], 1
            rows = [(p["old"], p["new"]) for p in s2.pairs if p["repo"] == repo and p["old"] in found]
            if old != versions[repo]:
                changelog(d, rows, old, versions[repo], out)
                semver_yml(d, rows, old, versions[repo], out)
                golden(d, tracked, sorted(crates_of(d, tracked) | {o for o, _ in rows} | {p["old"] for p in s2.pairs if p["repo"] == repo}),
                       old, versions[repo], out)
        pin_dependents(d, tracked, {n: v for n, v in pins.items() if repo != next((p["repo"] for p in s2.pairs if p["new"] == n), "")}, out)
        if len(out) > before and git(d, "status", "--porcelain").stdout.strip():
            git(d, "add", "-A")
            what = f"version line continues at {versions[repo]}" if repo in versions else "pins on the continued versions"
            git(d, *IDENTITY, "commit", "-q", "-m", f"rename stage 2: {what} (scratch run, not pushed)")
            changed.append(repo)
    locks = {}
    for d in dirs:
        repo = os.path.basename(d)
        state = refresh_lock(d)
        if state is not None:
            locks[repo] = state
        if state and git(d, "status", "--porcelain").stdout.strip():
            git(d, "add", "-A")
            git(d, *IDENTITY, "commit", "-q", "-m", "Cargo.lock: the workspace members under their new names (scratch run, not pushed)")
            out.append(f"lock: {repo}: Cargo.lock refreshed offline and committed")
        elif state is False:
            out.append(f"lock: {repo}: Cargo.lock does not resolve offline yet, at its step (after the new crates are indexed)")
    print("\n".join(out) or "nothing to do")
    print(f"version commits in {len(changed)} clones on {BRANCH} (no push, no tag): {' '.join(changed)}")
    print("versions: " + ", ".join(f"{r} {v}" for r, v in sorted(versions.items())))
    return [{"versions": versions, "changed": changed, "locks": locks}], 0
