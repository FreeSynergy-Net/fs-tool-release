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


# ---- step 2b: case labels, gate values, `with:` keys of calls, subfields ----------------------------------------------------

LABEL = re.compile(r"^( {4,}- )([A-Za-z0-9_-]+)(:\s*)$")
GATE = re.compile(r"(freesynergy\.net:gate: )([A-Za-z0-9_-]+)")
FIELD = re.compile(r"(?<![\w$\-])(\.)([a-z][a-z0-9_]*)\b")
CTXFIELD = re.compile(r"(\$context\.[A-Za-z0-9_-]+)((?:\.[A-Za-z0-9_-]+)+)")


def script_words(root):
    """Words the Rust sources of this repo use as data keys (they parse them): their yaml side stays. Scripts follow the yaml in step 4."""
    seen = set()
    for pat in ("crates/fs-release/src/**/*.rs",):
        for pth in glob.glob(os.path.join(root, pat), recursive=True):
            if os.path.isfile(pth) and not pth.endswith("rename-ids.py"):
                try:
                    seen |= set(re.findall(r"[A-Za-z0-9_]+", open(pth, encoding="utf-8").read()))
                except UnicodeDecodeError:
                    pass
    return seen


def mode_names2(root, dry):
    words = Words(root)
    protected = file_names(root)
    sw = script_words(root)
    files = sorted(glob.glob(os.path.join(root, "workflows", "*.yaml")))
    out = []  # (stem, kind, old, new)
    tr = lambda kind, stem, n: words.translate(kind, stem, n)
    # global sets
    fields, gates = set(), set()
    for f in files:
        text = open(f, encoding="utf-8").read()
        for ln in text.split("\n"):
            for m in GATE.finditer(ln):
                gates.add(m.group(2))
            if "${" in ln or ln.strip().startswith("when:"):
                for m in FIELD.finditer(ln):
                    fields.add(m.group(2))
            for m in CTXFIELD.finditer(ln):
                fields |= {x for x in m.group(2).split(".") if x}
    fmap = {}
    for fld in sorted(fields):
        new = tr("ctx", "*", fld)
        if new and new != fld and fld not in sw:
            fmap[fld] = new
    kept_fields = sorted(x for x in fields if tr("ctx", "*", x) and x in sw)
    gmap = {g: tr("step", "*", g) for g in gates if tr("step", "*", g)}
    total = collections.Counter()
    problems = 0
    for f in files:
        stem = os.path.basename(f)[:-5]
        lines = open(f, encoding="utf-8").read().split("\n")
        # labels of this file
        labels = {m.group(2) for ln in lines for m in [LABEL.match(ln)] if m}
        lmap = {}
        for lb in labels:
            new = tr("step", stem, lb)
            if new and new != lb:
                lmap[lb] = new
        groups, cur = collections.defaultdict(list), -1
        for i, ln in enumerate(lines):
            if ln.strip() == "switch:":
                cur = i
            m = LABEL.match(ln)
            if m and cur >= 0 and m.group(2) != "with":
                groups[cur].append(m.group(2))
        for gi, gl in groups.items():
            fin = [lmap.get(x, x) for x in gl]
            if len(set(fin)) != len(fin):
                print(f"COLLISION {stem}: switch at line {gi + 1}: {gl} -> {fin}")
                problems += 1
        # with-keys: key lines directly under `with:` of a call
        wmap, in_with, ind_with, callname = {}, False, 0, None
        for ln in lines:
            m = re.match(r"^(\s+)call: ([A-Za-z0-9_-]+):", ln)
            if m:
                callname = m.group(2)
            m = re.match(r"^(\s+)with:\s*$", ln)
            if m:
                in_with, ind_with = True, len(m.group(1))
                continue
            if in_with:
                ind = len(ln) - len(ln.lstrip())
                if ln.strip() and ind <= ind_with:
                    in_with = False
                else:
                    km = re.match(r"^\s+([A-Za-z0-9_]+):", ln)
                    if km and ind == ind_with + 2 and callname not in protected:
                        new = tr("key", stem, km.group(1))
                        if new and new != km.group(1):
                            wmap[km.group(1)] = new
        if problems:
            continue
        res = []
        in_with, ind_with, callname = False, 0, None
        for ln in lines:
            m = LABEL.match(ln)
            if m and m.group(2) in lmap:
                ln = m.group(1) + lmap[m.group(2)] + m.group(3)
                total["label"] += 1
            ln = GATE.sub(lambda m: m.group(1) + gmap.get(m.group(2), m.group(2)), ln)
            m = re.match(r"^(\s+)call: ([A-Za-z0-9_-]+):", ln)
            if m:
                callname = m.group(2)
            m = re.match(r"^(\s+)with:\s*$", ln)
            if m:
                in_with, ind_with = True, len(m.group(1))
            elif in_with:
                ind = len(ln) - len(ln.lstrip())
                if ln.strip() and ind <= ind_with:
                    in_with = False
                else:
                    km = re.match(r"^(\s+)([A-Za-z0-9_]+)(:.*)$", ln)
                    if km and ind == ind_with + 2 and km.group(2) in wmap and callname not in protected:
                        ln = km.group(1) + wmap[km.group(2)] + km.group(3)
                        total["with"] += 1
            if "${" in ln or ln.strip().startswith("when:"):
                ln = FIELD.sub(lambda m: m.group(1) + fmap.get(m.group(2), m.group(2)), ln)
            ln = CTXFIELD.sub(lambda m: m.group(1) + "".join("." + fmap.get(x, x) for x in m.group(2).split(".")[1:]), ln)
            res.append(ln)
        new_text = "\n".join(res)
        # names quoted in back-ticks follow
        flat = {}
        flat.update(wmap)
        flat.update(lmap)
        flat.update(fmap)

        def tick(m):
            inner = m.group(1)
            if "/" in inner or "<" in inner:
                return m.group(0)
            return "`" + TOKEN.sub(lambda t: flat.get(t.group(0), t.group(0)) if t.group(0) not in protected else t.group(0), inner) + "`"
        new_text = TICK.sub(tick, new_text)
        for o, n in lmap.items():
            out.append((stem, "label", o, n))
        for o, n in wmap.items():
            out.append((stem, "with", o, n))
        if not dry:
            open(f, "w", encoding="utf-8").write(new_text)
    for o, n in fmap.items():
        out.append(("*", "field", o, n))
    for o, n in gmap.items():
        out.append(("*", "gate", o, n))
    print("kept (used by scripts/src):", kept_fields)
    print("gates:", gmap)
    print(f"collisions: {problems}; renamed lines: {dict(total)}; field names: {len(fmap)}", file=sys.stderr)
    if not dry:
        with open(os.path.join(root, "data", "rename-ids-2b.tsv"), "w", encoding="utf-8") as fh:
            fh.write("# file<TAB>kind<TAB>old<TAB>new (step 2b: label, with, field, gate); file * = every file\n")
            for r in sorted(set(out)):
                fh.write("\t".join(r) + "\n")
    return 1 if problems else 0


def mode_names2b(root, dry):
    """Second pass of 2b from data/rename-ids-2b.tsv: `set:` block keys, jq object keys `{ key: ... }` and `.field:` style keys follow the field map."""
    fmap = {r[2]: r[3] for r in tsv(os.path.join(root, "data", "rename-ids-2b.tsv")) if r[1] == "field"}
    n = 0
    for f in sorted(glob.glob(os.path.join(root, "workflows", "*.yaml"))):
        lines = open(f, encoding="utf-8").read().split("\n")
        in_set, ind_set = False, 0
        for i, ln in enumerate(lines):
            m = re.match(r"^(\s+)set:\s*$", ln)
            if m:
                in_set, ind_set = True, len(m.group(1))
                continue
            if in_set:
                ind = len(ln) - len(ln.lstrip())
                if ln.strip() and ind <= ind_set:
                    in_set = False
                else:
                    km = re.match(r"^(\s+)([A-Za-z0-9_]+)(:.*)$", ln)
                    if km and ind == ind_set + 2 and km.group(2) in fmap:
                        lines[i] = km.group(1) + fmap[km.group(2)] + km.group(3)
                        n += 1
                        continue
            if "${" in ln:
                new = re.sub(r"([{,(]\s*)([a-z][a-z0-9_]*)(\s*:)", lambda m: m.group(1) + fmap.get(m.group(2), m.group(2)) + m.group(3), ln)
                if new != ln:
                    lines[i] = new
                    n += 1
        if not dry:
            open(f, "w", encoding="utf-8").write("\n".join(lines))
    print(f"set/object keys renamed: {n}", file=sys.stderr)
    return 0


def mode_refs2(root, dry):
    """Step 2b references in the workflow tests: labels and with-keys per workflow named in the chunk, fields and gate values everywhere."""
    per = collections.defaultdict(lambda: collections.defaultdict(dict))  # stem -> kind -> old -> new
    glob_f, glob_g = {}, {}
    for r in tsv(os.path.join(root, "data", "rename-ids-2b.tsv")):
        if r[0] == "*":
            (glob_f if r[1] == "field" else glob_g)[r[2]] = r[3]
        else:
            per[r[0]][r[1]][r[2]] = r[3]
    names = sorted(per)
    stems_all = {os.path.basename(x)[:-5] for x in glob.glob(os.path.join(root, "workflows", "*.yaml"))}
    gl = collections.defaultdict(set)
    for n in names:
        for o, nw in per[n]["label"].items():
            gl[o].add(nw)
    gl = {o: next(iter(v)) for o, v in gl.items() if len(v) == 1}
    changed = 0
    for pat in REF_GLOBS[:4] + ["crates/fs-release/tests/workflows*.rs", "crates/fs-release/tests/support/kaskade*.rs", "crates/fs-release/tests/support/workflows.rs"]:
        for path in sorted(set(glob.glob(os.path.join(root, pat), recursive=True))):
            if not path.endswith(".rs") or not os.path.isfile(path):
                continue
            text = open(path, encoding="utf-8").read()
            filescope = [n for n in names if re.search(r"(?<![A-Za-z0-9_-])" + re.escape(n) + r"(?![A-Za-z0-9_-])", text)] or names
            parts = re.split(r"(?m)^(?=(?:pub(?:\([a-z]+\))? )?(?:fn|const|static) |#\[test\])", text)
            res = []
            for c in parts:
                sc = [n for n in names if re.search(r"(?<![A-Za-z0-9_-])" + re.escape(n) + r"(?![A-Za-z0-9_-])", c)] or filescope
                maps = {}
                for kind in ("label", "with"):
                    cand = collections.defaultdict(set)
                    for n in sc:
                        for o, nw in per[n][kind].items():
                            cand[o].add(nw)
                    maps[kind] = {o: next(iter(v)) for o, v in cand.items() if len(v) == 1}
                maps["label"] = {**gl, **maps["label"]}

                def lit(m):
                    body = m.group(0)[1:-1]
                    if re.fullmatch(r"[A-Za-z0-9_-]+", body):
                        if body in stems_all:
                            return m.group(0)  # a workflow name
                        for mp in (maps["label"], glob_g):
                            if body in mp:
                                return '"' + mp[body] + '"'
                        return m.group(0)
                    body = re.sub(r"(- )([A-Za-z0-9_-]+)(:)", lambda x: x.group(1) + maps["label"].get(x.group(2), x.group(2)) + x.group(3), body)
                    body = re.sub(r"(?<![\w.-])()([a-z_]+)(: )", lambda x: maps["with"].get(x.group(2), glob_f.get(x.group(2), x.group(2))) + x.group(3), body) if False else body
                    body = re.sub(r"(?<=[\w)\]])\.([a-z][a-z0-9_]*)\b", lambda x: "." + glob_f.get(x.group(1), x.group(1)), body)
                    body = re.sub(r"(?<![\w.$-])([a-z][a-z0-9_]*)(: |\.[a-z]| // | == | != | >= | \| )", lambda x: glob_f.get(x.group(1), x.group(1)) + x.group(2), body)
                    body = re.sub(r"`([A-Za-z0-9_-]+)`", lambda x: "`" + maps["label"].get(x.group(1), glob_f.get(x.group(1), x.group(1))) + "`", body)
                    for g, n in glob_g.items():
                        body = body.replace(g, n)
                    return '"' + body + '"'
                res.append(STRUCT_STR.sub(lit, c))
            new = "".join(res)
            if new != text:
                changed += 1
                if not dry:
                    open(path, "w", encoding="utf-8").write(new)
    print(f"files changed: {changed}", file=sys.stderr)
    return 0


def mode_names2c(root, dry):
    """Field names quoted in the summaries and comments (`runde`, `befunde`, ...) follow the field map (the old words are German, so a whole-word replacement is safe)."""
    fmap = {r[2]: r[3] for r in tsv(os.path.join(root, "data", "rename-ids-2b.tsv")) if r[1] == "field" and r[2] not in ("art", "ki")}
    rx = re.compile(r"(?<![A-Za-z0-9_./$-])(" + "|".join(sorted(map(re.escape, fmap), key=len, reverse=True)) + r")(?![A-Za-z0-9_/-])")
    n = 0
    for f in sorted(glob.glob(os.path.join(root, "workflows", "*.yaml"))):
        lines = open(f, encoding="utf-8").read().split("\n")
        for i, ln in enumerate(lines):
            if "freesynergy.net:summary:" in ln or ln.lstrip().startswith("#"):
                new = rx.sub(lambda m: fmap[m.group(1)], ln)
                if new != ln:
                    lines[i] = new
                    n += 1
        if not dry:
            open(f, "w", encoding="utf-8").write("\n".join(lines))
    print(f"summary/comment lines changed: {n}", file=sys.stderr)
    return 0


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("mode", choices=["workflows", "refs", "names2", "names2b", "refs2", "names2c"])
    ap.add_argument("--root", default=".")
    ap.add_argument("--dry-run", action="store_true")
    a = ap.parse_args()
    sys.exit({"workflows": mode_workflows, "refs": mode_refs, "names2": mode_names2, "names2b": mode_names2b, "refs2": mode_refs2, "names2c": mode_names2c}[a.mode](a.root, a.dry_run))


if __name__ == "__main__":
    main()
