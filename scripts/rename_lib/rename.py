"""Write mode. Pattern: Strategy - one rewriter per kind of file (manifest, Rust source) behind `takes`/`rewrite`; every other file
is only read and listed.

The crate table (`a.renames`) is the only source. Written are: `[package] name`, dependency keys, `package =`, and Rust crate paths
(`old_name::`, `use old_name`, `extern crate old_name`). NEVER written: anything inside a Rust string literal (plain, byte, raw, over
several lines: a string is data; comments and doc lines are written), a `[[bin]]` name, a folder, a command word in a script, CI file
or document, a CHANGELOG, Cargo.lock (cargo rewrites it). Every line that still names an old name is printed as the hand list of its
repository. Only in a worktree branch (never main/master), refuses on a dirty tree, idempotent, `keep` lines and `--allow` files are
skipped, no network. `--pins` (after the GitHub rename) changes only the `git =` URLs of dependencies in Cargo.toml.
A `[lib] name` seen in ANY given repository keeps the Rust paths of that crate everywhere: give the crate's own repository too.
All or nothing: every given repository is checked first (branch, clean tree, binary names); one red one and NOTHING is written in any.
Red is also a package of the table whose binary gets its name from the package name (add `[[bin]]` first).
"""
import fnmatch
import os
import re

from .common import SECTION, file_lists, git, keep_for, kinds, lines_of, longer_names, olds, snake, text_of
from .rust_strings import _outside_strings
from .stage2 import classify, move_fixture_folders
from .textfiles import TextFiles

DEPS = r"(?:target\..+\.)?(?:workspace\.)?(?:dev-|build-)?dependencies|patch\.(?:\"[^\"]*\"|'[^']*'|[\w-]+)"
DEP_SECTION = re.compile(rf"\[(?:{DEPS})\]")
DEP_TABLE = re.compile(rf"(\s*\[(?:{DEPS})\.\"?)([\w-]+)(\"?\].*)")
DEP_KEY = re.compile(r"(\s*\"?)([\w-]+)(\"?\s*(?:\.\s*[\w-]+\s*)?=.*)")
PACKAGE = re.compile(r"(?<![\w-])(package\s*=\s*\")([\w-]+)(\")")
FEATURE_REF = re.compile(r'(["\'])(dep:)?([\w-]+)(\??/[^"\']*)?(["\'])')
NAME_LINE = re.compile(r"(\s*name\s*=\s*\")([\w-]+)(\".*)")


def _branch(repo):
    r = git(repo, "rev-parse", "--abbrev-ref", "HEAD")
    return r.stdout.decode().strip() if r is not None and r.returncode == 0 else ""


def _dirty(repo):
    r = git(repo, "status", "--porcelain")
    return r is None or r.returncode != 0 or bool(r.stdout.strip())


def _manifest(rel):
    return os.path.basename(rel) == "Cargo.toml" and not rel.startswith(".github/")


def _rows(text):
    """(number, line, section, dependency): `dependency` is the key a line of a dependency section or table belongs to."""
    section, table = "", None
    for n, line in enumerate(text.split("\n"), 1):
        m = SECTION.match(line)
        if m:
            section = m.group(1)
            t = DEP_TABLE.fullmatch(line)
            table = t.group(2) if t else None
        key = table
        if not m and not key and DEP_SECTION.fullmatch(section):
            k = DEP_KEY.fullmatch(line)
            key = k.group(2) if k else None
        yield n, line, section, key


def _libraries(a):
    """Over ALL given repositories: (old crates whose `[lib] name` fixes the crate path for every user, crates seen as a package)."""
    paths, seen = {}, set()
    table = {snake(o): o for o in a.renames}
    for repo in a.repos:
        for rel in filter(_manifest, file_lists(repo)[0]):
            for _, line, section, _ in _rows(text_of(os.path.join(repo, rel)) or ""):
                m = NAME_LINE.fullmatch(line)
                if section == "[package]" and m:
                    seen.add(m.group(2))
                if section == "[lib]" and m and m.group(2) in table and not a.stage2:  # stage 2: the lib follows its package (Manifest)
                    paths[table[m.group(2)]] = f"{repo}/{rel}: [lib] name = {m.group(2)!r} fixes the crate path (change it by hand, commit, run again)"
    return paths, seen


def _aliases(a, repo, tracked):
    """(dependency keys of this repository that are never renamed, old crates whose Rust paths are never renamed here)."""
    aliases, paths = set(), {}
    table = {snake(o): o for o in a.renames}
    for rel in filter(_manifest, tracked):
        for _, line, _, key in _rows(text_of(os.path.join(repo, rel)) or ""):
            p = PACKAGE.search(line)
            if key and p and p.group(2) != key and snake(key) in table:
                aliases.add(key)
                paths[table[snake(key)]] = f"{rel}: {key!r} is an alias of package {p.group(2)!r}"
    return aliases, paths


def _uncovered(a, repo, tracked):
    """(manifest, package) of every table package whose binary gets its name from the package (a `src/main.rs` without its own `[[bin]]`)."""
    found = []
    for rel in filter(_manifest, tracked):
        text = text_of(os.path.join(repo, rel)) or ""
        main = os.path.normpath(os.path.join(os.path.dirname(rel), "src/main.rs"))
        if main not in tracked or re.search(r"^\s*autobins\s*=\s*false", text, re.M):
            continue
        package, bins = "", []
        for _, line, section, _ in _rows(text):
            m = NAME_LINE.fullmatch(line)
            if section == "[package]" and m:
                package = m.group(2)
            if section == "[[bin]]":
                if SECTION.match(line):
                    bins.append("")
                else:
                    bins[-1] += line + "\n"
        covered = any(re.search(r'path\s*=\s*"(?:\./)?src/main\.rs"', b) or re.search(rf'name\s*=\s*"{re.escape(package)}"', b) for b in bins)
        if package in a.renames and not covered:
            found.append((rel, package))
    return found


def _binary_problems(a, repo, tracked):
    """Binary names stay: a `src/main.rs` without its own `[[bin]]` is named after the package and would change with it."""
    return [f"red: {repo}/{rel}: the binary {package!r} gets its name from the package; binary names stay, "
            f"add [[bin]] name = {package!r}, path = \"src/main.rs\" first" for rel, package in _uncovered(a, repo, tracked)]


# what ties `src/main.rs` to its folder: a `mod x;` file next to it, an include macro, a `#[path]`: moving the file would break it
SIDE_FILES = re.compile(r"^\s*(?:pub(?:\([^)]*\))?\s+)?mod\s+\w+\s*;|\binclude(?:_str|_bytes)?!|#\[path\s*=", re.M)


def _add_bins(a, repo, tracked, out):
    """Stage 2 (decision 2: binaries keep their names): a renamed package whose `src/main.rs` would change the binary name. Preferred (R-1 round c, found by the
    fs-kernel-types run: a repo gate rejects a `[[bin]] path`): the file moves to the DEFAULT layout `src/bin/<binary>.rs` (cargo finds it, no `[[bin]]` block, no
    path). A main.rs that cannot move (a `mod x;` file, an include macro, `#[path]`, a file already there) keeps the explicit `[[bin]] name + path` block, said in the report."""
    for rel, package in _uncovered(a, repo, tracked):
        folder = os.path.dirname(rel)
        main, moved = os.path.join(folder, "src", "main.rs"), os.path.join(folder, "src", "bin", package + ".rs")
        text = text_of(os.path.join(repo, main)) or ""
        if SIDE_FILES.search(text) or moved in tracked or os.path.exists(os.path.join(repo, moved)):
            with open(os.path.join(repo, rel), "a", encoding="utf-8", newline="") as f:
                f.write(f'\n[[bin]]\nname = "{package}"\npath = "src/main.rs"\n')
            out.append(f"added: {repo}/{rel}: [[bin]] name = {package!r}, path = src/main.rs (main.rs cannot move: side files, include or a file in src/bin; check the repo's gates)")
            continue
        os.makedirs(os.path.dirname(os.path.join(repo, moved)), exist_ok=True)
        r = git(repo, "mv", main, moved)
        if r is None or r.returncode != 0:
            os.rename(os.path.join(repo, main), os.path.join(repo, moved))
        (tracked.remove(main), tracked.append(moved)) if isinstance(tracked, list) else (tracked.discard(main), tracked.add(moved))
        out.append(f"moved: {repo}/{main} -> {moved} (default layout, the binary {package!r} keeps its name, no [[bin]] block)")


class Manifest:
    """Pattern: Strategy - Cargo.toml: `[package] name`, dependency keys and `package =`."""

    def takes(self, rel):
        return _manifest(rel)

    def rewrite(self, a, rel, text, aliases, paths):
        def new_of(name):
            return a.renames.get(name, name)

        libs = {snake(o): snake(n) for o, n in a.renames.items()}

        out = []
        for _, line, section, key in _rows(text):
            if section == "[package]":
                line = NAME_LINE.sub(lambda m: m.group(1) + new_of(m.group(2)) + m.group(3), line)
            t = DEP_TABLE.fullmatch(line)
            k = t or (DEP_KEY.fullmatch(line) if DEP_SECTION.fullmatch(section) else None)
            if k and k.group(2) not in aliases:
                line = k.group(1) + new_of(k.group(2)) + k.group(3)
            if key:
                line = PACKAGE.sub(lambda m: m.group(1) + new_of(m.group(2)) + m.group(3), line)
            if a.stage2 and section == "[lib]":  # stage 2: a `[lib] name` that is the snake form of an old crate follows it, so no Rust path is fixed any more
                line = NAME_LINE.sub(lambda m: m.group(1) + libs.get(m.group(2), m.group(2)) + m.group(3), line)
            if a.stage2 and section == "[features]":  # stage 2: `dep:old`, `old/f` and `old?/f` name the dependency key that was renamed
                line = FEATURE_REF.sub(lambda m: m.group(1) + (m.group(2) or "") + new_of(m.group(3)) + (m.group(4) or "") + m.group(5)
                                       if m.group(3) not in aliases else m.group(0), line)
            out.append(line)
        return "\n".join(out)


DOC_FILES = (".md", ".rst", ".adoc")
TEST_FILE = re.compile(r"(?:^|/)tests?/|(?:^|/)tests?\.rs$|_tests?\.rs$")
FOLDER_LINE = re.compile(r"(?i)folder|dir|path|join\(|format!")  # a folder key (`crates/<folder>`) keeps its name: a line that speaks of folders and paths is not written


def _test_names(a, text):
    """Stage 2, Rust test files: a string literal that is EXACTLY an old crate name (`const NAME: &str = "fs-types";`, an `ALLOWED_OWN` list) follows the rename (R-1 round c,
    found by the fs-kernel-types run). Not on a line about folders or paths (those are keys of the layout), not a kept word, never a longer string (`"fs-types = 1"`)."""
    names = {o: n for o, n in a.renames.items() if o not in a.stage2.keep_words}
    if not names:
        return text
    literal = re.compile(r'"(' + "|".join(map(re.escape, sorted(names, key=len, reverse=True))) + r')"')
    return "\n".join(line if FOLDER_LINE.search(line) else literal.sub(lambda m: f'"{names[m.group(1)]}"', line) for line in text.split("\n"))


class RustSource:
    """Pattern: Strategy - *.rs: crate paths only, never inside a string literal (except an exact crate name in a test file, `_test_names`) and never a module of the same name."""

    def takes(self, rel):
        return rel.endswith(".rs")

    def rewrite(self, a, rel, text, aliases, paths):
        if a.stage2 and TEST_FILE.search(rel):
            text = _test_names(a, text)
        for old, new in a.renames.items():
            if snake(old) not in text:  # a table of ~100 rows: most files name none of them, skip the costly string scan
                continue
            s = re.escape(snake(old))
            if old in paths or re.search(rf"\bmod\s+{s}\b|\w::\s*{s}\s*[;,}}]|\bas\s+{s}\b(?!\s*::)", text):
                continue

            def path(m):
                before = m.string[max(0, m.start() - 80):m.start()].rstrip()
                inner = re.search(r"[\w>]::$", before)  # `a::old::`, never the leading `-> ::old::`
                return m.group(0) if inner else snake(new)

            text = _outside_strings(rf"(?<![A-Za-z0-9_]){s}(?=\s*::)", path, text)
            text = _outside_strings(rf"\b((?:use|extern\s+crate)\s+(?:::)?){s}(?![A-Za-z0-9_])", lambda m: m.group(1) + snake(new), text)
        return text


class PinUrls:
    """Pattern: Strategy - `--pins`: only the `git =` URL of a dependency, for the one renamed repository."""

    def takes(self, rel):
        return _manifest(rel)

    def rewrite(self, a, rel, text, aliases, paths):
        # the two known owners, exactly; the old one stays until part 2 of the address wave is done
        url = re.compile(r'(\bgit\s*=\s*"https://github\.com/(?:FreeSynergy-Net|FreeSynergy)/)' + re.escape(a.old) + r'(?=(?:\.git)?["/])')
        return "\n".join(url.sub(lambda m: m.group(1) + a.new, line) if key else line for _, line, _, key in _rows(text))


def _rewrite(a, repo, keep, tracked, libraries, out):
    if a.stage2:
        _add_bins(a, repo, tracked, out)
    aliases, paths = _aliases(a, repo, tracked)
    paths = {**libraries, **paths}
    rewriters = (PinUrls(),) if a.pins else (Manifest(), RustSource(), *((TextFiles(),) if a.stage2 else ()))
    skip = [g for g, _ in a.stage2.skip_globs()] if a.stage2 else []
    for rel in tracked:
        takers = [r for r in rewriters if r.takes(rel)]
        if not takers or any(fnmatch.fnmatch(rel, g) for g in [*(a.allow or []), *skip]):
            continue
        if text_of(os.path.join(repo, rel)) is None:
            continue
        with open(os.path.join(repo, rel), encoding="utf-8", newline="") as f:
            text = f.read()  # line ends as they are: a CRLF file stays CRLF
        new = text
        for r in takers:
            new = r.rewrite(a, rel, new, aliases, paths)
        lines, changed = text.split("\n"), 0
        for (n, line, hay), after in zip(lines_of(rel, text), new.split("\n")):
            if after != line and keep_for(keep, hay) is None:
                lines[n - 1] = after
                changed += 1
        if changed:
            with open(os.path.join(repo, rel), "w", encoding="utf-8", newline="") as f:
                f.write("\n".join(lines))
            out.append(f"changed: {repo}/{rel} ({changed} lines)")
    if a.stage2:
        move_fixture_folders(a, repo, tracked, out)
    return [f"not renamed (Rust paths of {old!r}): {why}" for old, why in sorted(paths.items())]


def _hand_list(a, repo, tracked, notes):
    """Everything that still names an old name, after the writing. A person decides each line."""
    names, rows, longer = olds(a), list(notes), set()
    folders = sorted({part for rel in tracked for part in os.path.dirname(rel).split("/") if part in a.renames})
    rows += [f"folder {f!r} keeps its name (not moved)" for f in folders]
    for rel in tracked:
        text = text_of(os.path.join(repo, rel))
        if text is None:
            continue
        longer |= longer_names(names, text)
        hits = [(n, line) for n, line in enumerate(text.split("\n"), 1) if kinds(names, line)]
        if not hits:
            continue
        base = os.path.basename(rel)
        if a.stage2:
            classes = [classify(a.stage2, rel, line, names) for _, line in hits]
            for why in sorted({c for c in classes if c}):
                rows.append(f"{rel}: {classes.count(why)} lines ({why})")
            hits = [h for h, c in zip(hits, classes) if not c]
            if not hits:
                continue
        if a.stage2 and rel.endswith(DOC_FILES) and not base.upper().startswith("CHANGELOG"):
            rows.append(f"docs-follow: {rel}: {len(hits)} lines name an old crate (listed for the docs flow, scripts/docs-follow; the tool never writes docs)")
        elif base == "Cargo.lock":
            rows.append(f"{rel}: {len(hits)} lines (cargo rewrites the lock)")
        elif base.upper().startswith("CHANGELOG"):
            rows.append(f"{rel}: {len(hits)} lines (history, stays)")
        else:
            rows += [f"{rel}:{n}: {line.strip()[:200]}" for n, line in hits]
    if longer:
        rows.append("not in the table, left alone: " + ", ".join(sorted(longer)))
    return [f"hand list {repo}: {len(rows)}", *(f"  {r}" for r in rows)]


def rename(a, keep):
    out, bad, hand = [], 0, []
    libraries, seen = _libraries(a)
    unseen = [] if a.pins else sorted(o for o, n in a.renames.items() if o not in seen and n not in seen)
    checked = []
    for repo in a.repos:  # all checks of all repositories before the first write
        branch = _branch(repo)
        if branch in ("", "HEAD", "main", "master"):
            out.append(f"red: {repo} is on {branch or 'no branch'!r}; the rename runs only in a worktree branch")
            bad += 1
            continue
        if _dirty(repo):
            out.append(f"red: {repo} has uncommitted changes; commit or clean the tree first")
            bad += 1
            continue
        tracked = file_lists(repo)[0]
        problems = [] if a.pins or a.stage2 else _binary_problems(a, repo, tracked)
        if problems:
            out += problems
            bad += 1
            continue
        checked.append((repo, tracked))
    full = a.renames
    for repo, tracked in [] if bad else checked:
        a.renames = a.stage2.table_for(repo) if a.stage2 else full  # `only_repo` rows count in their own checkout only
        notes = _rewrite(a, repo, keep, tracked, libraries, out)
        hand += _hand_list(a, repo, tracked, notes)
    a.renames = full
    print("\n".join(out) or "nothing to do")
    if unseen:
        print("warn: no given repository holds the crate, so a fixed [lib] name cannot be seen: " + ", ".join(unseen))
    if hand:
        print("\n".join(hand))
    print("red" if bad else "green")
    return 1 if bad else 0
