"""The registry index as input of the stage 2 tool: which old names are PUBLISHED (the `published` marks of the map are checked against it, a
wrong mark means a pointer is missing and its users break), and the last version and the features of each published old crate (the input of the
pointer generator, `--last`). Pattern: Adapter - one reader per source (a checkout of fs-crates, or its pinned snapshot) behind `read_*`.

`--index DIR` = a checkout of https://github.com/FreeSynergy-Net/fs-crates (crates.io index layout: `fs/-a/fs-actor-kinds`); `--snapshot FILE` = the
same facts as a small TSV `crate<TAB>last version<TAB>features (comma, or -)` checked in as data/crates-index-snapshot.tsv, so a test and a dry run
need no network. Modes: `index marks` (red on a mismatch), `index last` (prints the `--last` file), `index snapshot` (writes the snapshot).
"""
import json
import os
import re

from .common import BadInput
from .pointer import VERSION, patch_of

PLAIN = re.compile(r"\d+\.\d+\.\d+")


def _path(root, name):
    return os.path.join(root, name[:2], name[2:4], name) if len(name) > 3 else os.path.join(root, "3", name[0], name)


def read_index(root, names):
    """{crate: (last version, [features])} for the names the index has; the last version is the highest non-yanked plain x.y.z."""
    found = {}
    for name in names:
        path = _path(root, name)
        if not os.path.isfile(path):
            continue
        rows = [json.loads(line) for line in open(path, encoding="utf-8") if line.strip()]
        live = [r for r in rows if not r.get("yanked") and PLAIN.fullmatch(r["vers"])]
        if live:
            last = max(live, key=lambda r: tuple(int(x) for x in r["vers"].split(".")))
            found[name] = (last["vers"], sorted({*last.get("features", {}), *last.get("features2", {})}))
    return found


def read_snapshot(path):
    found = {}
    try:
        lines = open(path, encoding="utf-8").read().split("\n")
    except OSError as e:
        raise BadInput(f"--snapshot is not readable ({e})")
    for n, line in enumerate(lines, 1):
        parts = line.split("#", 1)[0].split("\t")
        if len(parts) == 1 and not parts[0].strip():
            continue
        if len(parts) != 3 or not VERSION.fullmatch(parts[1]):
            raise BadInput(f"--snapshot line {n}: need `crate<TAB>x.y.z<TAB>features or -`")
        found[parts[0]] = (parts[1], [] if parts[2] == "-" else parts[2].split(","))
    return found


def load(a, s2):
    names = [p["old"] for p in s2.data.get("pair", [])]
    if a.index:
        return read_index(a.index, names)
    if a.snapshot:
        return read_snapshot(a.snapshot)
    raise BadInput("index modes need --index DIR (a checkout of fs-crates) or --snapshot FILE")


def marks(s2, found):
    """Red line per pair whose `published` mark disagrees with the index (a row marked unpublished that the registry has loses its users)."""
    lines = []
    for p in s2.data.get("pair", []):
        if p.get("manual"):
            continue
        if bool(p.get("published")) != (p["old"] in found):
            lines.append(f"red: {p['old']}: the map says published = {bool(p.get('published'))}, the index says {p['old'] in found}")
    return lines


def last_rows(s2, found):
    """The `--last` file for the published pairs: old, last old version, version of the new crate (the next patch of the line), features."""
    rows = []
    for p in s2.pairs:
        if p["old"] in found:
            ver, feats = found[p["old"]]
            rows.append(f"{p['old']}\t{ver}\t{patch_of(ver)}\t{','.join(feats) or '-'}")
    return rows


def snapshot_rows(s2, found):
    return [f"{o}\t{v}\t{','.join(f) or '-'}" for o, (v, f) in sorted(found.items())]


def retired_rows(s2, found):
    """`data/retired-crate-names.tsv` (the old names of the name wave, for the gate `crate-names`): old, new, version of the pointer (or -)."""
    def column(p):  # the version of the pointer: `pointer_version` of the row (a pointer first published in a BREAKING line takes that line's version, a patch of the last version would be a break in a patch), else the patch after the last old version
        if "pointer_version" in p:
            return p["pointer_version"]
        return patch_of(found[p["old"]][0]) if p["old"] in found else "-"
    return [f"{p['old']}\t{p['new']}\t{column(p)}" for p in s2.pairs]
