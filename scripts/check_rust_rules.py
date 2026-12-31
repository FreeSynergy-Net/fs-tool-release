#!/usr/bin/env python3
"""Check ADR 0043 coding rules in one or more Rust repos.

Checks (exit 1 on any violation):
  * file length: > 300 lines = error, > 200 = warning (generated files `*_capnp.rs`, `generated/` exempt)
  * every `src/**/*.rs` starts with a `//!` module doc
  * every module doc names its pattern (`Pattern:` line) — except mod.rs/lib.rs/main.rs which may only re-export
  * `lib.rs`/`mod.rs` contain no `fn` bodies (only declarations/re-exports)
  * Blinc lives in one place, ONLY in a repo whose root has `.fs-rules.toml` with `blinc = "components-only"` (default
    off until the repo is migrated by hand): no `blinc*` dependency, NO `[patch]`/`[replace]` on blinc or fs-components
    (also in `.cargo/config(.toml)`: `paths`, `[source]` replacement naming them), one single fs-components tag/rev,
    and the git url of fs-components must be exactly github.com/FreeSynergy/fs-components (no forks).
    fs-components itself is exempt: `crates/fs-components/Cargo.toml` with name "fs-components" AND the identity
    github.com/FreeSynergy/fs-components (package `repository`, or the git `origin` of the repo root).
    LIMIT: these are file checks. Whoever deletes `.fs-rules.toml` (or fakes the identity of the exempt repo in a
    repo whose origin is elsewhere AND whose Cargo.toml says so) turns the rule off; only review catches that.
    Programs take Blinc through `fs_components::blinc`.
  * Frozen folder (`locks/<folder name>.sha256` checked in at the repo root): ONLY the rule "module doc has a `Pattern:` line"
    is skipped for the `.rs` files below that folder, and only while the file's `folder:` (repo-relative path, its last part = the
    file name) exists AND its `sha256:` equals the folder hash (same procedure as scripts/hash-folder.sh). Any change to the
    folder breaks the hash and the rule applies again. No lock file, wrong hash, other name or path = no exemption.
    Format (see docs/usage.md): lines `folder: crates/x/src/groups_v1` and `sha256: <64 hex>`; other lines are comments.
  * Cargo.lock (every repo, no switch): Blinc packages (blinc*, any fork such as blinc-app-fix) only from
    github.com/FreeSynergy/Blinc at the ONE approved fs-blinc tag + full sha of scripts/blinc-approved.txt
    (scripts/check_blinc_lock.py; crates.io, path, other tags/shas, two Blinc sources are errors). With Blinc in the lock,
    `.cargo/config(.toml)` may have no `paths` and no `[source.*] replace-with` (always on). Only the root lock is read.

    python3 scripts/check_rust_rules.py /srv/FreeSynergy/fs-packages [/srv/FreeSynergy/fs-registry …]
"""
import hashlib, importlib.util, re, subprocess, sys, tomllib
from pathlib import Path

BLINC_APPROVED = None     # --blinc-approved FILE: a local approved file for every repo (developer tools); None = main of fs-release (own checkout: own file)

def _blinc_lock_errors(repo: Path):
    """Cargo.lock of every repo: Blinc only from the approved fs-blinc tag (scripts/check_blinc_lock.py, scripts/blinc-approved.txt).
    Only the root lock is read (known limit: nested locks, e.g. scripts/typing-test/inject/, are not). A repo with Blinc in its
    lock also may not hide a replacement in `.cargo/config(.toml)` (`paths`, `[source.*] replace-with`): always on, no switch."""
    spec = importlib.util.spec_from_file_location("check_blinc_lock", Path(__file__).resolve().parent / "check_blinc_lock.py")
    mod = importlib.util.module_from_spec(spec); spec.loader.exec_module(mod)
    # no option = the approval of fs-release main (data, with the head sha in the log); fs-release's OWN checkout reads its own file,
    # so a change to blinc-approved.txt is testable before it lands (only when the checked repo IS the checkout of this script)
    own = repo.resolve() == Path(__file__).resolve().parent.parent
    errors = mod.check_repo_lock(repo, BLINC_APPROVED or (mod.APPROVED if own else None))
    lock = repo / "Cargo.lock"
    if lock.is_file() and mod.lock_has_blinc(lock.read_text(encoding="utf-8")):
        for name in ("config.toml", "config"):
            for f in _walk(repo, f".cargo/{name}"):
                for rel, doc, err in _config_docs(f, repo, set()):
                    errors.extend([err] if err else _bypass_errors(rel, doc))
    return errors

def _bypass_errors(rel, doc):
    """A cargo config that swaps sources under an unchanged Cargo.lock (vendored fork): `paths`, `[source.*] replace-with`."""
    if doc.get("paths"):
        yield f"{rel}: `paths` override in a repo with Blinc in Cargo.lock: it can replace Blinc unseen by the lock check"
    for name, spec in (doc.get("source") or {}).items():
        if isinstance(spec, dict) and "replace-with" in spec:
            yield f"{rel}: [source.{name}] replace-with in a repo with Blinc in Cargo.lock: a vendored fork would pass the lock check"

HARD, SOFT = 300, 200

DEP_TABLES = ("dependencies", "dev-dependencies", "build-dependencies")
SWITCH_FILE = ".fs-rules.toml"
SKIP_DIRS = {"target", ".git", "node_modules"}
COMPONENTS_ANY = re.compile(r"/fs-components(\.git)?/?$", re.I)       # any repo named fs-components
COMPONENTS_GIT = re.compile(r"^(https://(www\.)?|ssh://git@|git@)github\.com[/:]FreeSynergy(-Net)?/fs-components(\.git)?/?$", re.I)  # the FreeSynergy one

def _walk(repo: Path, pattern: str):
    """rglob without target/, .git/, node_modules/ and nested worktrees (.wt-*)."""
    for f in sorted(repo.rglob(pattern)):
        parts = f.relative_to(repo).parts[:-1]
        if any(p in SKIP_DIRS or p.startswith(".wt-") for p in parts): continue
        yield f

def _dep_tables(doc):
    """Yield every dependency table of a parsed Cargo.toml (also `target.*` and workspace ones)."""
    for k, v in doc.items():
        if k in DEP_TABLES and isinstance(v, dict): yield v
    for t in doc.get("target", {}).values(): yield from _dep_tables(t)
    if isinstance(doc.get("workspace"), dict): yield from _dep_tables(doc["workspace"])

def blinc_mode(repo: Path):
    """(mode, errors) from `.fs-rules.toml`: blinc = "off" (default, repo not migrated) | "components-only"."""
    f = repo / SWITCH_FILE
    if not f.is_file(): return "off", []
    try: mode = tomllib.loads(f.read_text(encoding="utf-8")).get("blinc", "off")
    except tomllib.TOMLDecodeError as e: return "off", [f"{SWITCH_FILE}: not valid TOML ({e})"]
    if mode not in ("off", "components-only"):
        return "off", [f'{SWITCH_FILE}: blinc = {mode!r}: use "off" or "components-only"']
    return mode, []

def _origin_url(repo: Path) -> str:
    """git origin of `repo` itself (not of a parent repository); "" when it is no repo root or has no origin."""
    try:
        top = subprocess.run(["git", "-C", str(repo), "rev-parse", "--show-toplevel"], capture_output=True, text=True, timeout=20)
        if top.returncode or Path(top.stdout.strip()).resolve() != repo.resolve(): return ""
        r = subprocess.run(["git", "-C", str(repo), "remote", "get-url", "origin"], capture_output=True, text=True, timeout=20)
        return r.stdout.strip() if r.returncode == 0 else ""
    except (OSError, subprocess.SubprocessError): return ""

def is_components_repo(repo: Path) -> bool:
    """The one repo that may carry Blinc: crates/fs-components is a package named fs-components AND the repo is
    FreeSynergy/fs-components (git origin when there is one, else package `repository`). A self-made Cargo.toml alone is not enough."""
    f = repo / "crates" / "fs-components" / "Cargo.toml"
    if not f.is_file(): return False
    try: pkg = tomllib.loads(f.read_text(encoding="utf-8")).get("package", {})
    except tomllib.TOMLDecodeError: return False
    if pkg.get("name") != "fs-components": return False
    origin = _origin_url(repo)
    if origin: return bool(COMPONENTS_GIT.search(origin))       # a real origin decides, `repository` is only a claim
    repository = pkg.get("repository")
    return isinstance(repository, str) and bool(COMPONENTS_GIT.search(repository))

def _forbidden_text(*parts) -> bool:
    """Blinc or fs-components named anywhere in a patch/replace/source entry."""
    t = " ".join(str(p) for p in parts).lower()
    return "blinc" in t or "fs-components" in t

def _patch_errors(rel, doc):
    """In a migrated program EVERY [patch]/[replace] on blinc or fs-components is forbidden (path, git, branch alike)."""
    for source, entries in ((doc.get("patch") or {}).items()):
        for name, spec in (entries or {}).items():
            if _forbidden_text(source, name, spec):
                yield f"{rel}: [patch.{source}] `{name}`: Blinc/fs-components are pinned only by the fs-components tag, a patch is forbidden"
    for name, spec in (doc.get("replace") or {}).items():
        if _forbidden_text(name, spec):
            yield f"{rel}: [replace] `{name}`: Blinc/fs-components are pinned only by the fs-components tag"

def _cargo_config_errors(rel, doc):
    yield from _patch_errors(rel, doc)
    if doc.get("paths"):
        yield f"{rel}: `paths` override: forbidden in a migrated program (it can replace fs-components/Blinc unseen)"
    for name, spec in (doc.get("source") or {}).items():
        if _forbidden_text(name, spec):
            yield f"{rel}: [source.{name}] names Blinc/fs-components: forbidden"

def _config_docs(f: Path, repo: Path, seen: set):
    """(rel, doc, error) of a cargo config and of every file it pulls in with `include = [...]` (recursively)."""
    f = f.resolve()
    if f in seen or not f.is_file(): return
    seen.add(f)
    try: rel = f.relative_to(repo.resolve()).as_posix()
    except ValueError: rel = str(f)
    try: doc = tomllib.loads(f.read_text(encoding="utf-8"))
    except tomllib.TOMLDecodeError as e:
        yield rel, None, f"{rel}: not valid TOML ({e})"; return
    yield rel, doc, None
    inc = doc.get("include") or []
    for i in ([inc] if isinstance(inc, (str, dict)) else inc):
        path = i.get("path") if isinstance(i, dict) else i
        if isinstance(path, str): yield from _config_docs(f.parent / path, repo, seen)

REV_HEX = re.compile(r"^[0-9a-f]{7,40}$", re.I)

def _fixed_version(spec) -> bool:
    """A tag, or a rev that is a commit hash (`rev = "main"` / `refs/heads/…` would hide a branch)."""
    return isinstance(spec, dict) and ("tag" in spec or bool(REV_HEX.match(str(spec.get("rev", "")))))

def check_blinc(repo: Path):
    """Only when `.fs-rules.toml` says blinc = "components-only" (the repo is migrated); fs-components is exempt.
    A program then has no blinc dependency, no blinc [patch]/[replace] (Cargo.toml or .cargo/config.toml) and
    one single fs-components tag/rev in all its Cargo.toml."""
    mode, errors = blinc_mode(repo)
    if mode != "components-only" or is_components_repo(repo): return errors
    pins = {}
    for f in _walk(repo, "Cargo.toml"):
        rel = f.relative_to(repo).as_posix()
        try: doc = tomllib.loads(f.read_text(encoding="utf-8"))
        except tomllib.TOMLDecodeError as e:
            errors.append(f"{rel}: not valid TOML ({e})"); continue
        for table in _dep_tables(doc):
            for name, spec in table.items():
                real = spec.get("package", name) if isinstance(spec, dict) else name
                git = spec.get("git", "") if isinstance(spec, dict) else ""
                if "blinc" in f"{name} {real} {git}".lower():
                    errors.append(f"{rel}: dependency `{name}`: programs take Blinc through fs_components::blinc")
                if "fs-components" in (name, real):
                    if isinstance(spec, dict) and spec.get("workspace") is True: pass      # resolved in [workspace.dependencies]
                    elif not isinstance(spec, dict) or not COMPONENTS_GIT.search(str(git)) or not _fixed_version(spec):
                        errors.append(f"{rel}: dependency `{name}`: fs-components must be `git = \"https://github.com/FreeSynergy/fs-components\"` (or the same repo under FreeSynergy-Net) with `tag = \"…\"` or `rev = \"<commit hex>\"` (no path, registry, other url, branch)")
                elif COMPONENTS_ANY.search(str(git)) and not COMPONENTS_GIT.search(str(git)):
                    errors.append(f"{rel}: dependency `{name}`: git url {git} is not github.com/FreeSynergy/fs-components")
                elif COMPONENTS_GIT.search(str(git)) and not _fixed_version(spec):
                    errors.append(f"{rel}: dependency `{name}`: fs-components by git needs `tag` or a commit hex `rev` (no branch)")
                if COMPONENTS_GIT.search(str(git)):
                    # the url form is part of the pin: FreeSynergy/ and FreeSynergy-Net/ are two sources for cargo = two Blinc
                    url = "net" if "-net/" in str(git).lower().replace(":", "/") else "org"
                    pins.setdefault(next((f"{k} {spec[k]} ({url} url)" for k in ("tag", "rev", "branch") if k in spec), "unpinned"), []).append(rel)
        errors.extend(_patch_errors(rel, doc))
    for name in ("config.toml", "config"):
        for f in _walk(repo, f".cargo/{name}"):
            for rel, doc, err in _config_docs(f, repo, set()):
                errors.extend([err] if err else _cargo_config_errors(rel, doc))
    if len(pins) > 1:
        errors.append("two fs-components versions in one program (two Blinc): " +
                      "; ".join(f"{k} in {', '.join(sorted(set(v)))}" for k, v in sorted(pins.items())))
    return errors

def folder_hash(d: Path) -> str:
    """Same value as scripts/hash-folder.sh: sha256 over `<relpath>\\0<sha256 of content>\\n` per regular file, sorted by path bytes."""
    rows = sorted((f.relative_to(d).as_posix().encode(), hashlib.sha256(f.read_bytes()).hexdigest())
                  for f in d.rglob("*") if f.is_file() and not f.is_symlink())
    return hashlib.sha256(b"".join(n + b"\0" + h.encode() + b"\n" for n, h in rows)).hexdigest()

def frozen_folders(repo: Path):
    """Folders (repo-relative, posix) with a valid `locks/<name>.sha256`: `folder:` exists, its last part is <name>, `sha256:` matches the hash."""
    out = set()
    for lock in sorted((repo / "locks").glob("*.sha256")):
        kv = dict(l.split(":", 1) for l in lock.read_text(encoding="utf-8").splitlines() if re.match(r"^(folder|sha256):", l))
        rel, want = kv.get("folder", "").strip().strip("/"), kv.get("sha256", "").strip()
        d = (repo / rel).resolve()
        if rel and Path(rel).name == lock.stem and not rel.startswith(("..", "/")) and d.is_dir() \
                and d.is_relative_to(repo.resolve()) and folder_hash(d) == want:
            out.add(rel)
    return out

def check(repo: Path):
    errors, warns = check_blinc(repo) + _blinc_lock_errors(repo), []
    frozen = frozen_folders(repo)
    for f in _walk(repo, "*.rs"):
        p = f.as_posix()
        if "/generated/" in p or f.name.endswith("_capnp.rs"):
            continue
        lines = f.read_text(encoding="utf-8").splitlines()
        rel = f.relative_to(repo).as_posix()
        if len(lines) > HARD: errors.append(f"{rel}: {len(lines)} lines (> {HARD})")
        elif len(lines) > SOFT: warns.append(f"{rel}: {len(lines)} lines (> {SOFT})")
        if "/src/" in "/" + rel:
            if not lines or not lines[0].startswith("//!"):
                errors.append(f"{rel}: missing //! module doc on line 1")
            elif f.name not in ("lib.rs", "mod.rs", "main.rs"):
                head = "\n".join(l for l in lines[:30] if l.startswith("//!"))
                if "Pattern:" not in head and not any(rel.startswith(d + "/") for d in frozen):
                    errors.append(f"{rel}: module doc has no 'Pattern:' line")
            if f.name in ("lib.rs", "mod.rs") and re.search(r"^\s*(pub\s+)?(async\s+)?fn\s+\w+.*\{", "\n".join(lines), re.M):
                errors.append(f"{rel}: logic in {f.name} (only modules/re-exports allowed)")
    return errors, warns

def main():
    global BLINC_APPROVED
    args = sys.argv[1:]
    if args[:1] == ["--blinc-approved"] and len(args) >= 2: BLINC_APPROVED, args = Path(args[1]), args[2:]
    repos = [Path(a) for a in args] or [Path.cwd()]
    total = 0
    for r in repos:
        e, w = check(r)
        print(f"== {r}: {len(e)} errors, {len(w)} warnings")
        for x in e: print("  ERROR", x)
        for x in w: print("  warn ", x)
        total += len(e)
    return 1 if total else 0

if __name__ == "__main__":
    sys.exit(main())
