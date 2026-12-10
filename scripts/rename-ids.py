#!/usr/bin/env python3
# ONE-OFF MIGRATION TOOL: deleted at the end of step 4 of the english-names bundle (the TSV data files may stay).
"""rename-ids.py - data-driven rename of German workflow names to English (English-names bundle, step 2).

Small tool (CLAUDE.md section 7, "small tools"): the words come from DATA, nothing is hard-coded here.
  data/english-names-glossary.tsv   stem<TAB>English (the glossary of the gate `english-names`)
  data/rename-ids-overrides.tsv     kind<TAB>scope<TAB>old<TAB>new   (kind: step|key|ctx|call, or `protect` = a name refs mode never touches, e.g. a DSL word; scope: * or a workflow file stem)
  data/rename-ids-resolved.tsv      OUTPUT of `workflows` mode: file<TAB>kind<TAB>old<TAB>new (the input of `refs` mode)

Modes
  workflows  rewrite workflows/*.yaml: step ids (`  - id:` and `then: id`), `.input.<key>`, `$context` variables, `call:` targets,
             and the same tokens inside back-ticks of the text. Collisions are checked PER FILE against ALL names of the file
             (steps, keys, context variables, already English ones too); a file with an open collision is not touched.
  refs       rewrite references outside the workflows (tests, scripts, docs): whole-token replacement of the resolved names,
             only inside string literals / back-ticks / hyphenated ids; scoped to the workflow files the text names.
Options: --dry-run (change nothing, print every collision and the counts), --root DIR.
Python only for this one-off tool; the rule (Rust first) allows small tools.
"""
import argparse
import collections
import glob
import os
import re
import sys

TOKEN = re.compile(r"[A-Za-z0-9_-]+")


def tsv(path):
    rows = []
    if os.path.exists(path):
        for line in open(path, encoding="utf-8"):
            if line.startswith("#") or not line.strip():
                continue
            rows.append(line.rstrip("\n").split("\t"))
    return rows


class Words:
    def __init__(self, root):
        d = os.path.join(root, "data")
        self.g = {r[0]: r[1] for r in tsv(d + "/english-names-glossary.tsv")}
        self.ov = {}
        for r in tsv(d + "/rename-ids-overrides.tsv"):
            self.ov[(r[0], r[1], r[2])] = r[3]

    def translate(self, kind, stem, name):
        """New name or None when the name is already English."""
        for scope in (stem, "*"):
            if (kind, scope, name) in self.ov:
                return self.ov[(kind, scope, name)]
        parts = re.split(r"([-_])", name)
        under = kind in ("key", "ctx") or ("_" in name and "-" not in name)
        out, german = [], False
        for p in parts:
            low = p.lower()
            if low in self.g and self.g[low] != low:
                w = self.g[low].replace("-", "_") if under else self.g[low]
                out.append(w)
                german = True
            else:
                out.append(p)
        return "".join(out) if german else None


STEP = re.compile(r"^  - ([A-Za-z0-9_-]+):\s*$", re.M)
THEN = re.compile(r"(\bthen: )([A-Za-z0-9_-]+)")
INPUT = re.compile(r"(\.input\.)([A-Za-z0-9_]+)")
CTXREAD = re.compile(r"(\$context\.)([A-Za-z0-9_-]+)")
CTXSET = re.compile(r"(\$context \+ \{ )([A-Za-z0-9_-]+)(: )")
CALL = re.compile(r"(\bcall: )([A-Za-z0-9_-]+)(:)")
TICK = re.compile(r"`([^`\n]+)`")


def collect(text):
    steps = set(STEP.findall(text))
    keys = {m.group(2) for m in INPUT.finditer(text)}
    ctx = {m.group(2) for m in CTXREAD.finditer(text)} | {m.group(2) for m in CTXSET.finditer(text)}
    calls = {m.group(2) for m in CALL.finditer(text)}
    return steps, keys, ctx, calls


def file_names(root):
    """Stems of the files whose names are renamed in later steps (scripts, docs, workflow files): never renamed here."""
    out = set()
    for pat in ("scripts/*", "docs/*", "workflows/*"):
        for p in glob.glob(os.path.join(root, pat)):
            b = os.path.basename(p)
            out.add(b)
            out.add(b.rsplit(".", 1)[0])
    return out


def plan(words, stem, text, protected=frozenset()):
    """Return (maps, collisions): maps[kind] = {old: new}."""
    steps, keys, ctx, calls = collect(text)
    maps = {"step": {}, "key": {}, "ctx": {}, "call": {}}
    for kind, names in (("step", steps), ("key", keys), ("ctx", ctx), ("call", calls)):
        for n in names:
            new = words.translate(kind, stem, n)
            if kind == "call" and n in protected and new and new != n:
                print(f"KEPT call `{n}` in {stem}: it is a script/file name (renamed with the file in step 3/4)")
                continue
            if new and new != n:
                maps[kind][n] = new
    problems = []
    # one namespace per file for steps, keys and context variables (text refers to all of them by name)
    space = steps | keys | ctx
    renamed = collections.defaultdict(set)  # new -> set(old)
    for kind in ("step", "key", "ctx"):
        for o, n in maps[kind].items():
            renamed[n].add(o)
    for n, olds in renamed.items():
        if len(olds) > 1:
            problems.append(f"two names -> `{n}`: {sorted(olds)}")
        kept = n in space and n not in {o for k in ("step", "key", "ctx") for o in maps[k]}
        if kept:
            problems.append(f"`{sorted(olds)}` -> `{n}` but `{n}` already exists in the file")
    # same old name, different new name in two kinds: text refs are ambiguous
    for o in set(maps["step"]) | set(maps["key"]) | set(maps["ctx"]):
        news = {maps[k][o].replace("_", "-") for k in ("step", "key", "ctx") if o in maps[k]}
        kinds_present = [k for k, s in (("step", steps), ("key", keys), ("ctx", ctx)) if o in s]
        declared = any((k, sc, o) in words.ov for k in kinds_present for sc in (stem, "*"))
        if len(news) > 1 and declared:
            continue
        if len(news) > 1:
            problems.append(f"`{o}` renamed differently by kind: { {k: maps[k].get(o) for k in kinds_present} }")
        elif len(kinds_present) > 1 and any(o not in maps[k] for k in kinds_present):
            problems.append(f"`{o}` renamed only for some kinds {kinds_present}")
    return maps, problems


def apply(maps, text, stem, stems, report):
    def sub_in(pattern, kinds, grp=2):
        def f(m):
            old = m.group(grp)
            for k in kinds:
                if old in maps[k]:
                    report[k] += 1
                    return m.group(1) + maps[k][old] + "".join(m.group(i) for i in range(3, m.re.groups + 1))
            return m.group(0)
        return f

    text = STEP.sub(lambda m: m.group(0).replace(m.group(1), maps["step"].get(m.group(1), m.group(1)), 1)
                    if m.group(1) in maps["step"] else m.group(0), text)
    # count step ids once
    report["step"] += 0
    text = THEN.sub(sub_in(THEN, ["step"]), text)
    text = INPUT.sub(sub_in(INPUT, ["key"]), text)
    text = CTXREAD.sub(sub_in(CTXREAD, ["ctx"]), text)
    text = CTXSET.sub(sub_in(CTXSET, ["ctx"]), text)
    text = CALL.sub(sub_in(CALL, ["call"]), text)
    flat = {}
    for k in ("step", "ctx", "key", "call"):
        for o, n in maps[k].items():
            flat.setdefault(o, n)

    def tick(m):
        inner = m.group(1)
        if "/" in inner or "<" in inner:
            return m.group(0)  # a path or a template: real file names, never renamed here

        def tok(t):
            o = t.group(0)
            if o in flat:
                if o in stems and o != stem:
                    report["workflow-name-hit"].append((stem, o))
                    return o
                report["text"] += 1
                return flat[o]
            return o
        return "`" + TOKEN.sub(tok, inner) + "`"
    text = TICK.sub(tick, text)
    # comment lines: the input keys are named in plain words there too
    keys = maps["key"]

    def comment(m):
        return re.sub(r"(?<![A-Za-z0-9_.-])[a-z][a-z0-9_]+(?![A-Za-z0-9_-])",
                      lambda t: keys.get(t.group(0), t.group(0)), m.group(0))
    return re.sub(r"^\s*#.*$", comment, text, flags=re.M)


def mode_workflows(root, dry):
    words = Words(root)
    files = sorted(glob.glob(os.path.join(root, "workflows", "*.yaml")))
    stems = {os.path.basename(f)[:-5] for f in files}
    resolved, bad, total = [], 0, collections.Counter()
    protected = file_names(root)
    for f in files:
        stem = os.path.basename(f)[:-5]
        text = open(f, encoding="utf-8").read()
        maps, problems = plan(words, stem, text, protected)
        for kind in maps:
            for o, n in sorted(maps[kind].items()):
                resolved.append((stem, kind, o, n))
        if problems:
            bad += 1
            for p in problems:
                print(f"COLLISION {stem}: {p}")
            continue
        report = collections.Counter()
        report["workflow-name-hit"] = []
        new = apply(maps, text, stem, stems - {stem}, report)
        for k in maps:
            total[k] += len(maps[k])
        total["text"] += report["text"]
        for h in report["workflow-name-hit"]:
            print(f"NOTE {h[0]}: token `{h[1]}` in back-ticks is also a workflow name, left alone")
        if new != text and not dry:
            open(f, "w", encoding="utf-8").write(new)
    # second pass: renamed call targets are also named in plain text of other files (hyphenated names only)
    callmap = {o: n for (_, k, o, n) in resolved if k == "call" and "-" in o}
    if callmap and not dry:
        rx = re.compile(r"(?<![A-Za-z0-9_/.-])(" + "|".join(sorted(map(re.escape, callmap), key=len, reverse=True)) + r")(?![A-Za-z0-9_-])")
        for f in files:
            text = open(f, encoding="utf-8").read()
            new = rx.sub(lambda m: callmap[m.group(1)], text)
            if new != text:
                open(f, "w", encoding="utf-8").write(new)
    # third pass: `run: workflow:` calls hand the keys of the CALLED workflow in `input:`; they follow that workflow's key map
    keymaps = collections.defaultdict(dict)
    for (st, k, o, n) in resolved:
        if k == "key":
            keymaps[st][o] = n
    if not dry:
        for f in files:
            lines = open(f, encoding="utf-8").read().split("\n")
            callee, in_ind, changed = None, None, False
            for i, line in enumerate(lines):
                m = re.match(r"^(\s+)name: ([A-Za-z0-9_-]+)\s*$", line)
                if m and i and lines[i - 1].strip() == "namespace: freesynergy.net":
                    callee = m.group(2)
                    continue
                m = re.match(r"^(\s+)input:\s*$", line)
                if callee and m and not in_ind:
                    in_ind = len(m.group(1))
                    continue
                if in_ind is not None:
                    ind = len(line) - len(line.lstrip())
                    if line.strip() and ind <= in_ind:
                        callee, in_ind = None, None
                        continue
                    km = re.match(r"^(\s+)([A-Za-z0-9_]+)(:.*)$", line)
                    if km and ind == in_ind + 2 and km.group(2) in keymaps.get(callee, {}):
                        lines[i] = km.group(1) + keymaps[callee][km.group(2)] + km.group(3)
                        changed = True
            if changed:
                open(f, "w", encoding="utf-8").write("\n".join(lines))
    print(f"files with open collisions: {bad}; renamed per kind (distinct per file): {dict(total)}", file=sys.stderr)
    if not dry:
        out = os.path.join(root, "data", "rename-ids-resolved.tsv")
        with open(out, "w", encoding="utf-8") as fh:
            fh.write("# file<TAB>kind<TAB>old<TAB>new: written by scripts/rename-ids.py (mode workflows); input of mode refs.\n")
            for r in sorted(set(resolved)):
                fh.write("\t".join(r) + "\n")
    return 1 if bad else 0


REF_GLOBS = ["crates/fs-release/tests/workflows*.rs", "crates/fs-release/tests/workflows_*/**/*.rs", "crates/fs-release/tests/support/flowcheck.rs", "crates/fs-release/tests/support/flow.rs", "crates/fs-release/tests/support/kaskade*.rs", "crates/fs-release/tests/support/workflows.rs", "scripts/check_workflows.py", "scripts/check_chk_shape.py", "scripts/check_run_rules.py", "docs/**/*.md", "workflows/README.md", "workflows/STATES.md"]
QUOTED = re.compile(r'("[^"\n]*"|`[^`\n]*`|\'[^\'\n]*\')')


STRUCT_STR = re.compile(r'"(?:[^"\\\n]|\\.)*"')
STRUCTURAL = [(re.compile(x), ks) for x, ks in (
    (r"(  - )([A-Za-z0-9_-]+)(:)", ("step",)), (r"(\bthen: )([A-Za-z0-9_-]+)()", ("step",)),
    (r"(\.input\.)([A-Za-z0-9_]+)()", ("key",)), (r"(\$context\.)([A-Za-z0-9_-]+)()", ("ctx",)),
    (r"(\$context \+ \{ )([A-Za-z0-9_-]+)(: )", ("ctx",)), (r"(\{ )([A-Za-z0-9_-]+)(: \. \})", ("ctx",)),
    (r"(\bcall: )([A-Za-z0-9_-]+)(:)", ("call",)),
    (r"(?<![A-Za-z0-9_.-])()([a-z][a-z0-9_]+)(\.[a-z(])", ("ctx",)), (r"(?<![A-Za-z0-9_.-])()([a-z][a-z0-9_]+)( // )", ("key", "ctx")), (r"(`)([A-Za-z0-9_-]+)(`)", ("step", "ctx", "key", "call")))]


def literal_ref(lit, maps_for):
    """A Rust/Python string literal: replace the whole content when it is one id (step first), else only ids in structural places."""
    body = lit[1:-1]
    if TOKEN.fullmatch(body):
        return '"' + maps_for(("step", "ctx", "key", "call")).get(body, body) + '"'
    for rx, ks in STRUCTURAL:
        body = rx.sub(lambda m: m.group(1) + maps_for(ks).get(m.group(2), m.group(2)) + m.group(3), body)
    return '"' + body + '"'


def mode_refs(root, dry):
    res = collections.defaultdict(lambda: collections.defaultdict(set))  # stem -> old -> {new}
    reskind = collections.defaultdict(lambda: collections.defaultdict(set))  # (stem, kind) -> old -> {new}
    for r in tsv(os.path.join(root, "data", "rename-ids-resolved.tsv")):
        if r[1] in ("step", "key", "ctx", "call"):
            res[r[0]][r[2]].add(r[3])
            reskind[(r[0], r[1])][r[2]].add(r[3])
    names = sorted(res)
    protected = file_names(root) - {n + ".yaml" for n in names} - set(names) | {r[2] for r in tsv(os.path.join(root, "data", "rename-ids-overrides.tsv")) if r[0] == "protect"}
    skip = {"data/rename-ids-resolved.tsv"}
    changed = 0
    for pat in REF_GLOBS:
        for path in sorted(glob.glob(os.path.join(root, pat), recursive=True)):
            rel = os.path.relpath(path, root)
            if not os.path.isfile(path) or rel in skip or rel.startswith("data/"):
                continue
            try:
                text = open(path, encoding="utf-8").read()
            except UnicodeDecodeError:
                continue
            # workflows the file names: `workflows/<x>.yaml`, "<x>" literal or `<x>` in back-ticks
            def unique_for(chunk, fallback, kinds=("step", "ctx", "key", "call")):
                """Ids unique over the file's workflows; where they differ, the workflows named in the chunk decide. First kind wins."""
                sc = [n for n in names if re.search(r"(?<![A-Za-z0-9_-])" + re.escape(n) + r"(?![A-Za-z0-9_-])", chunk)]
                out = {}
                for kind in kinds:
                    fl = collections.defaultdict(set)
                    for n in fallback:
                        for o, ns in reskind[(n, kind)].items():
                            fl[o] |= ns
                    sl = collections.defaultdict(set)
                    for n in sc:
                        for o, ns in reskind[(n, kind)].items():
                            sl[o] |= ns
                    for o, ns in fl.items():
                        if o in protected or o in out:
                            continue
                        if len(ns) == 1:
                            out[o] = next(iter(ns))
                        elif len(sl.get(o, ())) == 1:
                            out[o] = next(iter(sl[o]))
                return out

            filescope = [n for n in names if re.search(r"(?<![A-Za-z0-9_-])" + re.escape(n) + r"(?![A-Za-z0-9_-])", text)]
            fallback = filescope if (os.path.basename(path).startswith("workflows_") and filescope) else names
            flat = collections.defaultdict(set)
            for n in fallback:
                for o, ns in res[n].items():
                    flat[o] |= ns
            unique = {o: next(iter(ns)) for o, ns in flat.items() if len(ns) == 1 and o not in protected}
            by_kind = lambda c, ks: unique_for(c, fallback, ks)

            def tok(t):
                o = t.group(0)
                s0, e0 = t.start(), t.end()
                st = t.string
                if s0 > 0 and st[s0 - 1] == "{" and e0 < len(st) and st[e0] in "}:":
                    return o  # a format placeholder `{name}`, not a workflow name
                return unique.get(o, o)

            def lit(m):
                return TOKEN.sub(tok, m.group(0))
            if path.endswith(".md"):
                # docs: per line, the maps of the workflows the LINE names (single words only there); other lines: ids with `-`/`_` that are unique
                lines = []
                for line in text.split("\n"):
                    here = [n for n in names if re.search(r"(?<![A-Za-z0-9_-])" + re.escape(n) + r"(?![A-Za-z0-9_-])", line)]
                    fl = collections.defaultdict(set)
                    for n in here:
                        for o, ns in res[n].items():
                            fl[o] |= ns
                    for o, ns in flat.items():
                        if ("-" in o or "_" in o) and o not in fl:
                            fl[o] |= ns
                    un = {o: next(iter(ns)) for o, ns in fl.items() if len(ns) == 1 and o not in protected}
                    line = QUOTED.sub(lambda m: TOKEN.sub(lambda t: un.get(t.group(0), t.group(0)), m.group(0)), line)
                    hy = {o: n for o, n in un.items() if "-" in o}
                    line = TOKEN.sub(lambda t: hy.get(t.group(0), t.group(0)), line) if hy else line
                    lines.append(line)
                new = "\n".join(lines)
            else:
                parts = re.split(r"(?m)^(?=(?:pub(?:\([a-z]+\))? )?(?:fn|const|static) |#\[test\])", text)
                new = "".join(c if re.match(r"(pub )?const FILES", c) else STRUCT_STR.sub(
                    lambda m, c=c: m.group(0) if re.search(r"\bread\(&?$", c[max(0, m.start() - 8):m.start()]) else literal_ref(m.group(0), lambda ks: by_kind(c, ks)), c)
                    for c in parts)
            if new != text:
                changed += 1
                print(f"{'would change' if dry else 'changed'} {rel}")
                if not dry:
                    open(path, "w", encoding="utf-8").write(new)
    print(f"files changed: {changed}", file=sys.stderr)
    return 0


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("mode", choices=["workflows", "refs"])
    ap.add_argument("--root", default=".")
    ap.add_argument("--dry-run", action="store_true")
    a = ap.parse_args()
    sys.exit(mode_workflows(a.root, a.dry_run) if a.mode == "workflows" else mode_refs(a.root, a.dry_run))


if __name__ == "__main__":
    main()
