#!/usr/bin/env python3
"""Pattern: Adapter (the crate list of the new registry -> the allow-list lines the index scan reads).

usage: python3 -I index_allow_from_sources.py <crate-sources.toml> <owner/repo> <version>

Prints one allow line `<owner/repo> <version> <crate name>` for every [[crate]] of the file whose repository is exactly https://github.com/<owner/repo>.
Exit 1 when no crate of that repo is listed (the dry run says so), 2 when the file or an argument is unusable.
"""
import re
import sys
import tomllib


def main(argv):
    if len(argv) != 4:
        print(__doc__, file=sys.stderr)
        return 2
    src, repo, version = argv[1:]
    if not re.fullmatch(r"[A-Za-z0-9._-]+/[A-Za-z0-9._-]+", repo):
        print("index_allow_from_sources: repo must be owner/name", file=sys.stderr)
        return 2
    if not re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?", version):
        print("index_allow_from_sources: version must be X.Y.Z (no leading v)", file=sys.stderr)
        return 2
    try:
        with open(src, "rb") as f:
            data = tomllib.load(f)
    except (OSError, tomllib.TOMLDecodeError) as err:
        print(f"index_allow_from_sources: {src}: {err}", file=sys.stderr)
        return 2
    url = f"https://github.com/{repo}"
    names = [c["name"] for c in data.get("crate", []) if c.get("repository", "").rstrip("/") == url and c.get("name")]
    for name in names:
        print(f"{repo} {version} {name}")
    return 0 if names else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv))
