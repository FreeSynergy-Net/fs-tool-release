#!/usr/bin/env python3
# ONE-OFF MIGRATION TOOL: deleted at the end of step 4 of the english-names bundle, like rename-ids.py (the TSV data files may stay).
"""rename-workflows.py - rename the workflow FILES to English names and fix every reference (English-names bundle, step 3).

Small tool (CLAUDE.md section 7, "small tools"): the names come from DATA, nothing is hard-coded here.
  data/rename-workflows.tsv   old name<TAB>new name[<TAB>path prefixes (comma list) where the bare forms stay] (a name with an extension is a file of workflows/, e.g. a `.txt`)
Per pair: `git mv workflows/<old>.yaml workflows/<new>.yaml`, then in every tracked text file (not CHANGELOG.md, not the data/script
files of the migration) the references, in these forms only (a bare word in prose is step 4):
  <old>.yaml  |  <old>.txt-name  |  `<old>`  |  "<old>"  |  'old'  |  `workflow: <old>`  |  `Workflow <old>,`  |  `name: <old>` (own file)
Then: tests/support/workflows.rs FILES (sorted, with its length) is regenerated from the folder, and the renamed files are removed
from data/english-names-baseline.tsv (a stale entry is red).
Options: --group A:B (rows A..B of the TSV, 1-based, inclusive; default all), --dry-run (change nothing, print the counts per name and
form and every ambiguity), --root DIR.
"""
import argparse
import os
import re
import subprocess
import sys

SKIP_FILES = {
    "CHANGELOG.md",
    "Cargo.lock",
    "scripts/rename-ids.py",
    "scripts/rename-workflows.py",
    "data/rename-workflows.tsv",
    "data/workflow-aliases.tsv",
    "data/english-names-baseline.tsv",
    "data/english-names-glossary.tsv",
    "scripts/retired-names.txt",
}
SKIP_PREFIX = ("data/rename-ids", "docs/changelog-")
FILES_RS = "crates/fs-release/tests/support/workflows.rs"
BASELINE = "data/english-names-baseline.tsv"


def sh(root, *args):
    return subprocess.run(args, cwd=root, capture_output=True, text=True, check=True).stdout


def load_pairs(root, group):
    rows = []
    with open(os.path.join(root, "data/rename-workflows.tsv"), encoding="utf-8") as f:
        for line in f:
            line = line.rstrip("\n")
            if line and not line.startswith("#"):
                cols = line.split("\t")
                rows.append((cols[0], cols[1], tuple(cols[2].split(",")) if len(cols) > 2 else ()))
    if group:
        a, b = (int(x) for x in group.split(":"))
        rows = rows[a - 1 : b]
    return rows


def patterns(old, new):
    """(form, compiled regex, replacement) for one pair; `old`/`new` are stems (yaml) or full file names (txt)."""
    if "." in old:
        e = re.escape(old)
        return [("file", re.compile(r"(?<![\w-])" + e + r"(?![\w])"), new)]
    o = re.escape(old)
    b = r"(?<![\w-])"
    return [
        ("ext", re.compile(b + o + r"(?=\.yaml\b)"), new),
        ("tick", re.compile("`" + o + "`"), "`" + new + "`"),
        ("dq", re.compile('"' + o + '"'), '"' + new + '"'),
        ("sq", re.compile("'" + o + "'"), "'" + new + "'"),
        ("call", re.compile(r"(?m)^(\s*(?:- )?workflow:\s*)" + o + r"[ \t]*$"), r"\g<1>" + new),
        ("order", re.compile(r"(?<=Workflow )" + o + r"(?=,)"), new),
        ("botseat", re.compile(r"(?<=bot-seat: )" + o + r"(?=\.)"), new),
        ("inlist", re.compile(r"(?<=[\[,] )" + o + r"(?=[\],])"), new),
        ("prose", re.compile(r"(?<=[Ww]orkflow )" + o + r"(?![\w-])"), new),
        ("namekey", re.compile(r"(?<=name: )" + o + r"(?![\w-])"), new),
    ]


def text_files(root):
    out = []
    for f in sh(root, "git", "ls-files").splitlines():
        if f in SKIP_FILES or f.startswith(SKIP_PREFIX):
            continue
        p = os.path.join(root, f)
        if os.path.islink(p) or not os.path.isfile(p):
            continue
        try:
            open(p, encoding="utf-8").read()
        except (UnicodeDecodeError, OSError):
            continue
        out.append(f)
    return out


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--root", default=".")
    ap.add_argument("--group")
    ap.add_argument("--dry-run", action="store_true")
    ap.add_argument("--refs-only", action="store_true", help="the files are moved already: only the reference forms (a second pass after a form was added)")
    a = ap.parse_args()
    root = a.root
    triples = load_pairs(root, a.group)
    keep_bare = {o: skip for o, _, skip in triples}  # path prefixes where the bare forms (tick, dq, sq) are NOT rewritten
    pairs = [(o, n) for o, n, _ in triples]
    wf = os.path.join(root, "workflows")
    on_disk = set(os.listdir(wf))
    news = {n if "." in n else n + ".yaml" for _, n in pairs}
    for o, n in pairs:
        ofile = o if "." in o else o + ".yaml"
        nfile = n if "." in n else n + ".yaml"
        if not a.refs_only and ofile not in on_disk:
            print(f"AMBIGUITY: {ofile} is not on disk (already renamed?)")
        if nfile in on_disk:
            print(f"AMBIGUITY: target {nfile} exists already")
    counts = {}
    changed = {}
    compiled = [(o, n, patterns(o, n)) for o, n in pairs]
    for f in text_files(root):
        p = os.path.join(root, f)
        text = open(p, encoding="utf-8").read()
        new_text = text
        for o, n, pats in compiled:
            for form, rx, rep in pats:
                if form in ("tick", "dq", "sq", "prose", "inlist") and f.startswith(keep_bare[o]):
                    continue
                new_text, k = rx.subn(rep, new_text)
                if k:
                    counts[(o, form)] = counts.get((o, form), 0) + k
        if new_text != text:
            changed[f] = new_text
    for (o, form), k in sorted(counts.items()):
        print(f"{o:28} {form:6} {k}")
    print(f"files with references changed: {len(changed)}; pairs: {len(pairs)}")
    if a.dry_run:
        return 0
    for o, n in pairs:
        ofile = o if "." in o else o + ".yaml"
        nfile = n if "." in n else n + ".yaml"
        if not a.refs_only:
            sh(root, "git", "mv", f"workflows/{ofile}", f"workflows/{nfile}")
    for f, t in changed.items():
        # a renamed file keeps its content: write to the new path when the file itself was moved
        rel = f
        for o, n in pairs:
            ofile = o if "." in o else o + ".yaml"
            nfile = n if "." in n else n + ".yaml"
            if not a.refs_only and f == f"workflows/{ofile}":
                rel = f"workflows/{nfile}"
        open(os.path.join(root, rel), "w", encoding="utf-8").write(t)
    if a.refs_only:
        return 0
    # FILES list of the test support
    stems = sorted(x[:-5] for x in os.listdir(wf) if x.endswith(".yaml"))
    p = os.path.join(root, FILES_RS)
    t = open(p, encoding="utf-8").read()
    body = "".join(f'    "{s}",\n' for s in stems)
    t2 = re.sub(r"pub const FILES: \[&str; \d+\] = \[\n.*?\];", lambda m: f"pub const FILES: [&str; {len(stems)}] = [\n{body}];", t, flags=re.S)
    open(p, "w", encoding="utf-8").write(t2)
    # baseline: drop the entries of the renamed files
    gone = {f"file\tworkflows/{o if '.' in o else o + '.yaml'}" for o, _ in pairs}
    bp = os.path.join(root, BASELINE)
    lines = open(bp, encoding="utf-8").read().split("\n")
    kept = [l for l in lines if l not in gone]
    open(bp, "w", encoding="utf-8").write("\n".join(kept))
    print(f"baseline entries removed: {len(lines) - len(kept)}")
    return 0


sys.exit(main())
