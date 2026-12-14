"""Stage 2 (G7): the files that are not Cargo.toml or Rust - scripts, CI and workflow files, JSON, packaging, lists. Pattern: Strategy -
one rewriter (`TextFiles`) behind the same `takes`/`rewrite` as the manifest and the Rust source (rename.py).

A bare word replace cannot tell the PACKAGE `fs-release` from the BINARY `fs-release` (decision 2: binaries keep their names), so only
lines in a package context are written: `-p <old>`, `--package <old>` / `--package=<old>`, a key `package`/`crate`/`crates` with the
exact name (YAML, JSON, TOML-like), and, in a list file (`.txt`, `.tsv`), a line that is exactly the name. Every other line that names
an old name stays and is listed (the hand list; `classify` in stage2.py says why). NOT covered here: `*.md` (docs-follow, the docs
flow), `*.capnp` (read only: ids and comments are never written), `Cargo.lock` (cargo), `-p <old>-*` wildcards and `cargo install`.
"""
import os
import re

TEXT_EXT = (".sh", ".py", ".yml", ".yaml", ".json", ".txt", ".tsv", ".spec", ".service", ".in", ".ini", ".cfg", ".ps1", ".wxs", ".mk",
            ".env", ".nix", ".toml")
TEXT_NAMES = ("Dockerfile", "Containerfile", "Makefile", "justfile")
LISTS = (".txt", ".tsv")


def _flag(old):
    return re.compile(rf"((?:^|[\s\"'(\[])(?:-p|--package)(?:\s+|=)[\"']?){re.escape(old)}(?![\w-])")


def _key(old):
    return re.compile(rf"((?<![\w-])\"?(?:package|crate|crate_name|crates)\"?\s*[:=]\s*[\"']?){re.escape(old)}(?![\w-])")


class TextFiles:
    """Pattern: Strategy - scripts, CI, workflows, JSON, packaging and list files: package contexts only."""

    def takes(self, rel):
        base = os.path.basename(rel)
        if base == "Cargo.toml":  # the manifest has its own rewriter
            return False
        return rel.endswith(TEXT_EXT) or base in TEXT_NAMES or rel.startswith("packaging/")

    def rewrite(self, a, rel, text, aliases, paths):
        listing = rel.endswith(LISTS)
        for old, new in a.renames.items():
            flag, key = _flag(old), _key(old)
            lines = []
            for line in text.split("\n"):
                line = flag.sub(lambda m: m.group(1) + new, line)
                line = key.sub(lambda m: m.group(1) + new, line)
                if listing and line.rstrip("\r").strip() == old:
                    line = line.replace(old, new)
                lines.append(line)
            text = "\n".join(lines)
        return text
