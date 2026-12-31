#!/usr/bin/env python3
"""Lock check: every shared library appears in exactly ONE source in a Cargo.lock (ADR 0092 rule 2, ADR 0093 rule 3).

    python3 -I scripts/check_lock_sources.py [--config FILE] [--only-from] [--print-strict] <Cargo.lock | repo root | ->   (`-` = lock on stdin)

Pattern: none (checker; called by scripts/gates.sh, so every repo's `check` gate runs it; self test scripts/test_check_lock_sources.sh).
The libraries are listed in scripts/lock-sources.toml (`libraries`). Two [[package]] entries with the same name (two versions,
or the same version from two git URLs/tags/commits) are an error: the message names both sources and the packages that pull
each one (a package without a source is the workspace member itself). Exit codes: 0 green (or nothing to check: no Cargo.lock),
1 violation, 2 usage/read error. A repo root is searched for every Cargo.lock outside target/ and .git.
V1+ addition (`--only-from`, config `only_from_enabled`, env FS_LOCK_ONLY_FROM=1; default OFF): a library listed in `[only_from]`
(fs-types) must come from that repo only, also when it appears once (an entry without `source`, the workspace member itself, is fine).
K-3 addition (registry `freesynergy`, ENTSCHEID-kaskade B2): `[only_from]` may be a list; a registry source (`registry+URL`, `sparse+URL`) is normalised like a git source, so `[only_from]` can name an index URL, and the fix
message of two versions from a registry is `cargo update -p <lib>`. `strict` stays off until after the wave (K-5).
A repo's own `.fs-lock-sources.toml` can set only `strict` and `only_from_enabled`; anything else in it is ignored.
Whether a violation is a warning or red is decided by the caller (scripts/gates.sh, switch `strict`), not here.
"""
import os, re, sys, tomllib
from pathlib import Path

CONFIG = Path(__file__).resolve().parent / "lock-sources.toml"
DEP = re.compile(r"^(\S+)(?: (\S+))?(?: \((.*)\))?$")

def norm(url: str) -> str:
    """lower case, no `.git`, no trailing slash; the old GitHub org name (github.com/FreeSynergy/, GitHub redirects it) counts as FreeSynergy-Net."""
    u = re.sub(r"(\.git)?/*$", "", url.strip().lower())
    return re.sub(r"^(https?://github\.com)/freesynergy/", r"\1/freesynergy-net/", u)

def repo_of(source: str) -> str:
    """git+https://host/org/repo.git?tag=x#sha -> https://host/org/repo; registry+URL and sparse+URL -> the index URL (also normalised);
    path sources -> "(path)"."""
    if not source:
        return "(path)"
    for kind in ("git+", "registry+", "sparse+"):
        if source.startswith(kind):
            return norm(re.split(r"[?#]", source[len(kind):], maxsplit=1)[0])
    return norm(source)

def is_registry(source: str) -> bool:
    return source.startswith(("registry+", "sparse+"))

def load_config(path: Path, repo_root: Path | None, only_from: bool) -> dict:
    cfg = tomllib.loads(path.read_text(encoding="utf-8"))
    if repo_root is not None and (repo_root / ".fs-lock-sources.toml").is_file():
        own = tomllib.loads((repo_root / ".fs-lock-sources.toml").read_text(encoding="utf-8"))
        # a repo may flip only its two switches; the library list and [only_from] come ONLY from scripts/lock-sources.toml
        cfg.update({k: v for k, v in own.items() if k in ("strict", "only_from_enabled")})
    cfg["only_from_on"] = only_from or bool(cfg.get("only_from_enabled")) or os.environ.get("FS_LOCK_ONLY_FROM") == "1"
    return cfg

ADDRESSES = Path(__file__).resolve().parent.parent / "data" / "registry-address.toml"

def index_strings() -> tuple[str, str]:
    """(NEW, OLD) index strings from data/registry-address.toml, the ONE place of both (the gates accept exactly these two, no pattern; the OLD index still also matches loosely through `repo_of`, a `.git` form of fs-crates passes: that goes at R6, when the old index is deleted):
    NEW = `[[registry]] url` (the sparse index of Repository), OLD = `[[old-registry]] url` (fs-crates, until R6)."""
    data = tomllib.loads(ADDRESSES.read_text(encoding="utf-8"))
    return data["registry"][0]["url"].lower().rstrip("/"), data["old-registry"][0]["url"]

def is_new_index(source: str) -> bool:
    """The NEW index is accepted EXACTLY: a `registry+` or `sparse+` source whose address (lower case, one trailing slash cut) is the string of the data file.
    No `.git`, no `git+`/ssh/http form, no other branch or folder."""
    new, _ = index_strings()
    for kind in ("registry+", "sparse+"):
        if source.startswith(kind):
            return source[len(kind):].lower().rstrip("/") == new
    return False

def pullers(pkgs: list, name: str, entry: dict) -> list:
    """Who depends on this entry: `name`, `name version` or `name version (source)` in a dependency list."""
    out = []
    for p in pkgs:
        for d in p.get("dependencies", []):
            m = DEP.match(d)
            if not m or m.group(1) != name:
                continue
            ver, src = m.group(2), m.group(3)
            if (ver is None or ver == entry["version"]) and (src is None or src == entry.get("source", "")):
                out.append(p["name"] + " " + p["version"] + ("" if p.get("source") else " (workspace member)"))
    return sorted(set(out)) or ["(nobody in this lock: a root or a stale entry)"]

def check_lock(text: str, label: str, cfg: dict) -> list:
    pkgs = tomllib.loads(text).get("package", [])
    errors = []
    for lib in cfg["libraries"]:
        entries = [p for p in pkgs if p["name"] == lib]
        if len(entries) > 1:
            lines = [f"ERROR {label}: `{lib}` has {len(entries)} sources in the lock, it must have exactly ONE:"]
            for e in entries:
                lines.append(f"    {lib} {e['version']} from {e.get('source') or '(path)'}\n      pulled by: " + ", ".join(pullers(pkgs, lib, e)))
            if any(is_registry(e.get("source", "")) for e in entries):
                lines.append("  fix: `cargo update -p " + lib + "` (the dependents ask for a range of the registry, the lock still holds an older version).")
            else:
                lines.append("  fix: pin every dependent to the same tag of the same repo (`cargo update -p " + lib + "` after aligning the pins).")
            errors.append("\n".join(lines))
        want = cfg.get("only_from", {}).get(lib)
        wants = [want] if isinstance(want, str) else list(want or [])  # a list = several allowed sources (the transition until the wave K-5 is done)
        if cfg["only_from_on"] and wants:
            for e in entries:
                if not e.get("source"):  # a workspace member (e.g. fs-types inside the repo fs-types itself) is not a foreign source
                    continue
                if not is_new_index(e.get("source", "")) and repo_of(e.get("source", "")) not in [repo_of(w) for w in wants]:
                    errors.append(f"ERROR {label}: `{lib}` {e['version']} comes from {e.get('source') or '(path)'}, V1+ allows only {' or '.join(wants + ['sparse+' + index_strings()[0]])}\n"
                                  f"      pulled by: " + ", ".join(pullers(pkgs, lib, e)))
    return errors

def locks_of(arg: str):
    if arg == "-":
        yield "<stdin>", sys.stdin.read(), None
        return
    p = Path(arg)
    if p.is_file():
        yield str(p), p.read_text(encoding="utf-8"), p.parent
    elif p.is_dir():
        for d, dirs, files in os.walk(p):
            dirs[:] = [x for x in dirs if x not in ("target", ".git")]
            if "Cargo.lock" in files:
                f = Path(d) / "Cargo.lock"
                yield str(f), f.read_text(encoding="utf-8"), p
    else:
        raise OSError(f"cannot read {arg}")

def main(argv: list) -> int:
    cfg_path, only_from, target, print_strict = CONFIG, False, None, False
    it = iter(argv)
    for a in it:
        if a == "--print-strict":
            print_strict = True
        elif a == "--config":
            cfg_path = Path(next(it, ""))
        elif a == "--only-from":
            only_from = True
        elif target is None:
            target = a
        else:
            print(__doc__, file=sys.stderr)
            return 2
    if target is None:
        print(__doc__, file=sys.stderr)
        return 2
    if print_strict:  # for scripts/gates-lock.sh: the switch of this repo (its .fs-lock-sources.toml, env FS_LOCK_STRICT=1)
        try:
            cfg = load_config(cfg_path, Path(target) if Path(target).is_dir() else None, False)
        except (OSError, tomllib.TOMLDecodeError) as e:
            print(f"ERROR cannot read the configuration: {e}", file=sys.stderr)
            return 2
        print("true" if cfg.get("strict") or os.environ.get("FS_LOCK_STRICT") == "1" else "false")
        return 0
    try:
        bad = []
        for label, text, root in locks_of(target):
            bad += check_lock(text, label, load_config(cfg_path, root, only_from))
    except (OSError, tomllib.TOMLDecodeError, KeyError) as e:
        print(f"ERROR cannot check {target}: {e}", file=sys.stderr)
        return 2
    for b in bad:
        print(b)
    return 1 if bad else 0

if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
