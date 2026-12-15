"""Stage 2 of the name wave (crate names) - the mapping table as DATA and what follows from it. Pattern: Registry - one row per crate in
data/rename-stage2-map.toml; `--map` replaces the pair `--old/--new` and the prefix rule: a name that is not a row is never touched.

`--map FILE` with `--repo R` (repeatable) or `--step N` selects the rows to run (default: all). Also here: the default `allow` for
history files (G4), the skip of fixtures and kept paths (G2/G3/G10), the class of every hit that is NOT written (`classify`), the list
of `FS_<X>_*` environment variables (G9, listed, never renamed) and the move of fixture crate folders.
"""
import fnmatch
import os
import re
import tomllib

from .common import NAME, CRATE, BadInput, file_lists, git, kinds, olds, snake, text_of

SOURCE_FIELDS = ("step", "repo", "old", "new")
BIN_CONTEXT = re.compile(r"--bin[ =]|\[\[bin\]\]|cargo\s+install|Exec(?:Start)?=|\bbinary\b|\bname\s*=\s*\"")


class Stage2:
    """The loaded map: `pairs` (rows that are written), `manual` (rows the tool never writes, with the reason) and the data tables."""

    def __init__(self, data, selected):
        self.data = data
        self.pairs = selected
        self.manual = [p for p in data.get("pair", []) if p.get("manual")]
        self.allow = list(data.get("defaults", {}).get("allow", []))
        self.fixtures = data.get("defaults", {}).get("fixtures", "skip")
        self.fixture_globs = list(data.get("defaults", {}).get("fixture_globs", []))
        self.keep_words = set(data.get("keep", {}).get("words", []))
        self.keep_paths = list(data.get("keep", {}).get("paths", []))
        self.env_prefix = data.get("defaults", {}).get("env_prefix", "FS_")

    def table(self):
        return {p["old"]: p["new"] for p in self.pairs}

    def table_for(self, repo):
        """The table as one checkout sees it: a row with `only_repo = true` counts only in the checkout named like its `repo`."""
        return {p["old"]: p["new"] for p in self.pairs if not p.get("only_repo") or p["repo"] == os.path.basename(os.path.normpath(repo))}

    def skip_globs(self):
        """(glob, why) of every file that is listed but never written."""
        out = [(g, "history") for g in self.allow] + [(g, "kept path") for g in self.keep_paths]
        if self.fixtures == "skip":
            out += [(g, "fixture") for g in self.fixture_globs]
        return out

    def is_fixture(self, rel):
        return any(fnmatch.fnmatch(rel, g) for g in self.fixture_globs)


def _row_problems(rows):
    seen_old, seen_new = {}, {}
    for i, p in enumerate(rows, 1):
        for k in SOURCE_FIELDS:
            if k not in p:
                raise BadInput(f"--map row {i}: field {k!r} missing")
        if not CRATE.fullmatch(p["old"]) or not NAME.fullmatch(p["new"]):
            raise BadInput(f"--map row {i}: need `old` (crate name) and `new` (fs-...) names, got {p['old']!r} -> {p['new']!r}")
        if p["old"] == p["new"]:
            raise BadInput(f"--map row {i}: old and new are equal ({p['old']})")
        key = (p["old"], p["repo"]) if p.get("only_repo") else (p["old"], None)  # an `only_repo` word may stand once per repo
        if key in seen_old or p["new"] in seen_new:
            raise BadInput(f"--map row {i}: a name stands twice ({p['old']} -> {p['new']})")
        if "pointer_version" in p and not re.fullmatch(r"\d+\.\d+\.\d+", str(p["pointer_version"])):
            raise BadInput(f"--map row {i}: `pointer_version` must be x.y.z, got {p['pointer_version']!r}")
        seen_old[key], seen_new[p["new"]] = i, i
    only = {k[0] for k in seen_old if k[1] is not None}
    both = sorted(only & {k[0] for k in seen_old if k[1] is None})
    if both:  # K2: the later row would win silently in table_for
        raise BadInput(f"--map: an old name has a global row AND an only_repo row ({', '.join(both)}): mark every row of it only_repo")
    if {k[0] for k in seen_old} & set(seen_new):
        raise BadInput("--map: a new name is also an old name (a chain or a swap is not one run)")


def load_map(path, repos=(), steps=()):
    """The map with the rows of the chosen repos and steps (all when none is chosen). A chosen repo or step without a row is bad input."""
    try:
        with open(path, "rb") as f:
            data = tomllib.load(f)
    except (OSError, tomllib.TOMLDecodeError) as e:
        raise BadInput(f"--map is not readable TOML ({e})")
    rows = data.get("pair", [])
    if not rows:
        raise BadInput("--map has no [[pair]] row")
    _row_problems([p for p in rows if not p.get("manual")])
    chosen = [p for p in rows if not p.get("manual") and (not repos or p["repo"] in repos) and (not steps or p["step"] in steps)]
    if not chosen:
        raise BadInput(f"--map: no row for repo {list(repos)} step {list(steps)}")
    return Stage2(data, chosen)


def classify(s2, rel, line, names):
    """Why a hit is not written (a short label) or '' for a line a person has to look at."""
    for glob, why in s2.skip_globs():
        if fnmatch.fnmatch(rel, glob):
            return why
    if rel.endswith(".capnp"):
        return "capnp (read only)"
    # `path = "../fs-x"` and `git = ".../fs-x"` name a FOLDER or a REPO (they stay; the pins step follows the repo rename), not the crate
    if kinds(names, line) and not kinds(names, re.sub(r'\b(?:path|git)\s*=\s*"[^"]*"', "", line)):
        return "path or url (folder or repo name, stays)"
    if kinds(names, line) == ["env"]:
        return "env var (listed, not renamed)"
    if any(re.search(rf"(?<![\w-]){re.escape(w)}(?![\w-])", line) for w in s2.keep_words) and BIN_CONTEXT.search(line):
        return "kept name (binary, program)"
    return ""


def env_vars(a, s2):
    """{variable: number of files} of every FS_<X>_* variable that starts with the env form of an old name (G9)."""
    forms = [snake(o).upper() for o in olds(a)]
    rx = re.compile(rf"(?<![A-Za-z0-9_])(?:{'|'.join(map(re.escape, sorted(forms, key=len, reverse=True)))})(?:_[A-Z0-9_]*)?(?![A-Za-z0-9])")
    found = {}
    for repo in a.repos:
        for rel in file_lists(repo)[0]:
            text = text_of(os.path.join(repo, rel))
            for var in set(rx.findall(text)) if text else ():
                found[var] = found.get(var, 0) + 1
    return dict(sorted(found.items()))


def move_fixture_folders(a, repo, tracked, out):
    """`fixtures = "rewrite"`: a folder of a fixture named exactly like an old crate is moved (git mv) so `path =` still points at it."""
    s2 = a.stage2
    if s2.fixtures != "rewrite":
        return
    done = set()
    for rel in tracked:
        if not s2.is_fixture(rel):
            continue
        parts = rel.split("/")[:-1]
        for i, part in enumerate(parts):
            if part in a.renames:
                src = "/".join(parts[:i + 1])
                if src not in done:
                    done.add(src)
                    dst = "/".join(parts[:i] + [a.renames[part]])
                    r = git(repo, "mv", src, dst)
                    out.append(f"moved: {repo}/{src} -> {dst}" if r is not None and r.returncode == 0 else f"red: git mv {src} failed")
                break
