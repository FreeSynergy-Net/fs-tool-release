#!/usr/bin/env python3
"""Library mode of the release: check tag = workspace version = non-empty CHANGELOG section and write the notes of that section.

usage: python3 -I notes.py <working directory> <tag> [<notes file>]     (tag from $TAG / $GITHUB_REF_NAME when not given: use `-`)

Checks (every failure is one `::error::` line and exit 1; nothing is written then):
  1. the tag is `vMAJOR.MINOR.PATCH[-pre][+build]` (SemVer, as in the plan of binary releases);
  2. `Cargo.toml` of the working directory has `[workspace.package] version` (or `[package] version`) and it equals the tag version;
  3. CHANGELOG.md has the section `## X.Y.Z` or `## <name> X.Y.Z` and it is not empty (not only blank lines).
The notes are the text of that section (without the heading). GitHub refuses a release text over 125000 characters (HTTP 422): longer notes are cut
at a line boundary and end with one sentence that says so, with the link to CHANGELOG.md at the tag ($GITHUB_REPOSITORY). Pure library: no binaries, no packages, no signatures, no secrets.
"""
import json
import os
import pathlib
import posixpath
import re
import subprocess
import sys
import tomllib

SEMVER = re.compile(
    r"^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)"
    r"(?:-((?:0|[1-9]\d*|\d*[a-zA-Z-][0-9a-zA-Z-]*)(?:\.(?:0|[1-9]\d*|\d*[a-zA-Z-][0-9a-zA-Z-]*))*))?"
    r"(?:\+([0-9a-zA-Z-]+(?:\.[0-9a-zA-Z-]+)*))?$"
)

NOTES_LIMIT = 120_000  # characters; GitHub allows 125000, the rest is margin


def fail(msg):
    print(f"::error::{msg}")
    sys.exit(1)


def workspace_version(workdir):
    path = pathlib.Path(workdir) / "Cargo.toml"
    try:
        data = tomllib.loads(path.read_text(encoding="utf-8"))
    except (OSError, tomllib.TOMLDecodeError) as e:
        fail(f"{path}: cannot be read ({e})")
    v = data.get("workspace", {}).get("package", {}).get("version") or data.get("package", {}).get("version")
    if not isinstance(v, str) or not v:
        fail(f"{path}: no [workspace.package] version (or [package] version)")
    return v


TAG_FORM = re.compile(r"^(?:(?P<crate>[a-z0-9][a-z0-9_-]*)-)?v(?P<version>.+)$")


def split_tag(tag):
    """`vX.Y.Z` (lockstep: every crate at that version) or `<crate>-vX.Y.Z` (ONE crate, its own version and CHANGELOG): (crate or None, version)."""
    m = TAG_FORM.match(tag)
    if not m or not SEMVER.match(m.group("version")):
        fail(f"tag '{tag}' is not a SemVer release tag (expected vX.Y.Z[-pre][+build] or <crate>-vX.Y.Z[-pre][+build])")
    return m.group("crate"), m.group("version")


def crate_package(workdir, crate):
    """The package `crate` of the workspace, found by EXACT name in `cargo metadata` (never by prefix): (its version, its directory)."""
    try:
        raw = subprocess.run(
            ["cargo", "metadata", "--format-version", "1", "--no-deps"],
            cwd=workdir, check=True, capture_output=True, text=True,
        ).stdout
    except (OSError, subprocess.CalledProcessError) as e:
        fail(f"cargo metadata failed in {workdir}: {e}")
    for p in json.loads(raw)["packages"]:
        if p["name"] == crate:
            return p["version"], pathlib.Path(p["manifest_path"]).parent
    fail(f"the tag names the crate '{crate}', which is no package of the workspace (the name must match exactly)")


def section(changelog, version):
    """The text of `## <version>` or `## <name> <version>` up to the next `## ` heading."""
    head = re.compile(rf"^## (?:\S+ )?{re.escape(version)}$")
    out, on = [], False
    for line in changelog.splitlines():
        if on and line.startswith("## "):
            break
        if on:
            out.append(line)
        elif head.match(line):
            on = True
    return "\n".join(out).strip("\n") if on else None


def bounded(text, changelog_url):
    """`text` as it is when GitHub takes it; else its first whole lines (never ending inside a code block) and the sentence with the link."""
    if len(text) <= NOTES_LIMIT:
        return text
    end = (
        "\n\nThis text is shortened because GitHub limits the length of release notes; "
        f"the full text is in [CHANGELOG.md]({changelog_url}).\n"
    )
    head = text[: NOTES_LIMIT - len(end) + 1]
    lines = head[: max(head.rfind("\n"), 0)].split("\n")
    fences = [i for i, line in enumerate(lines) if line.lstrip().startswith("```")]
    if len(fences) % 2:
        lines = lines[: fences[-1]]
    return "\n".join(lines).rstrip("\n") + end


def main(argv):
    if len(argv) not in (2, 3):
        print("usage: notes.py <working directory> <tag|-> [<notes file>]", file=sys.stderr)
        return 2
    workdir, tag = argv[0], argv[1]
    if tag == "-":
        tag = os.environ.get("TAG") or os.environ.get("GITHUB_REF_NAME", "")
    crate, version = split_tag(tag)
    if crate is None:
        have = workspace_version(workdir)
        where = "the workspace version in Cargo.toml"
        path = pathlib.Path(workdir) / "CHANGELOG.md"
    else:
        have, folder = crate_package(workdir, crate)
        where = f"the version of the crate {crate}"
        path = folder / "CHANGELOG.md"
        if not path.is_file():
            path = pathlib.Path(workdir) / "CHANGELOG.md"
    if have != version:
        fail(f"tag version {version} differs from {where} ({have})")
    try:
        text = path.read_text(encoding="utf-8")
    except OSError as e:
        fail(f"{path}: cannot be read ({e})")
    notes = section(text, version)
    if notes is None or not notes.strip():
        fail(f"{path} has no non-empty section '## {version}' (or '## <name> {version}')")
    said = f"{len(notes.splitlines())} lines of notes"
    if len(argv) == 3:
        repo = os.environ.get("GITHUB_REPOSITORY", "")
        file = posixpath.normpath(posixpath.join(workdir, os.path.relpath(path, workdir)))
        if posixpath.isabs(file):
            file = "CHANGELOG.md"
        full = notes + "\n"
        body = bounded(full, f"https://github.com/{repo}/blob/{tag}/{file}")
        if body != full:
            if not repo:
                fail("GITHUB_REPOSITORY is not set: no link to CHANGELOG.md for the shortened notes")
            said += f", shortened from {len(full)} to {len(body)} characters"
        pathlib.Path(argv[2]).write_text(body, encoding="utf-8")
    print(f"library release {tag}: version and CHANGELOG section agree ({said})")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
