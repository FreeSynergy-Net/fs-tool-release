"""The compile PROBE of a pointer crate (advisor T2, round b). Pattern: Specification by example - the public API of the OLD crate is the spec, a generated
crate that compiles against it is the proof.

`cargo semver-checks` cannot prove a pointer (it does not follow `pub use <other crate>::*`, see chain_pointers.py) but it does print, for a crate that lacks them, of the public
items of the old crate it misses, with kind, path and the source line of the old tree. That list is the path list of the probe. For every item the
probe has a line that must compile against the pointer:
  - every item: `use <old>::<path> as _pN;` (the path still resolves through the pointer);
  - struct, enum, union (no type or const parameters): `fn _idN(x: <old>::T) -> <new>::T { x }` - ONE type identity, not only a name;
  - trait without generics: both directions of `fn _tN<X: <old>::T>() { fn n<Y: <new>::T>() {} n::<X>() }` - one trait identity.
A generic type with type or const parameters is proven by its name only (listed as `name only`). Lifetime parameters are filled with `'static`.
The probe crate is generated into `<work>/.probes/<old>/` (never into a repo), depends on the pointer and on the new crate by PATH (the pointer reaches the
new crate through the registry patch, so both are one package) and is checked with `cargo check`. Red = it does not compile (a missing path, a different
type) or the list is empty although semver-checks failed (nothing to prove). The list comes from an EMPTY stub crate of the old name (not from the pointer: a pointer with its own type of the same name would not be listed).
"""
import os
import re
import shutil
import subprocess

from .common import snake

ITEM = re.compile(r"^\s+(mod|struct|enum|union|trait|function|constant|static|type alias|macro) (\w+(?:::\w+)+), previously in file (.+):(\d+)$")
DECL = re.compile(r"\bpub\s+(struct|enum|union|trait)\s+(\w+)\s*")
KINDS_ID = ("struct", "enum", "union")


def removed_items(text):
    """[(kind, path, file, line)] from the output of `cargo semver-checks` ('Failed in:' blocks), first occurrence only."""
    seen, out = set(), []
    for line in text.split("\n"):
        m = ITEM.match(line)
        if m and m.group(2) not in seen:
            seen.add(m.group(2))
            out.append((m.group(1), m.group(2), m.group(3), int(m.group(4))))
    return out


def generics_of(file, line, kind):
    """None = no generics, a string = the lifetime arguments to write (`<'static>`), False = type or const parameters (name only)."""
    try:
        decl = open(file, encoding="utf-8").read().split("\n")[line - 1]
    except (OSError, IndexError):
        return False
    m = DECL.search(decl)
    if not m or m.group(1) != kind:
        return False
    rest = decl[m.end():]
    if not rest.startswith("<"):
        return None
    depth, end = 0, 0
    for i, ch in enumerate(rest):  # the balanced `<...>` (defaults like `M = ()` and bounds can nest)
        depth += (ch == "<") - (ch == ">")
        if depth == 0:
            end = i
            break
    if not end:
        return False  # the parameters go over several lines: name only
    params = rest[:end + 1]
    parts = [p.strip() for p in params[1:-1].split(",") if p.strip()]
    if all(p.startswith("'") and ":" not in p for p in parts):
        return "<" + ", ".join("'static" for _ in parts) + ">"
    return False


def probe_source(items, old, new):
    """(lib.rs text, number of identity lines, [names proven by name only])."""
    o, n = snake(old), snake(new)
    lines, ids, named = ["#![allow(unused_imports, dead_code, unreachable_code)]"], 0, []
    for i, (kind, path, file, ln) in enumerate(items):
        rest = path.split("::", 1)[1]
        if path.split("::", 1)[0] != o:
            continue
        lines.append(f"use {o}::{rest} as _p{i};")
        if kind in KINDS_ID or kind == "trait":
            g = generics_of(file, ln, kind)
            if g is False:
                named.append(rest)
            elif kind in KINDS_ID:
                lines.append(f"fn _id{i}(x: {o}::{rest}{g or ''}) -> {n}::{rest}{g or ''} {{ x }}")
                ids += 1
            elif g is None:
                lines.append(f"fn _t{i}<X: {o}::{rest}>() {{ fn n<Y: {n}::{rest}>() {{}} n::<X>() }}")
                lines.append(f"fn _u{i}<X: {n}::{rest}>() {{ fn n<Y: {o}::{rest}>() {{}} n::<X>() }}")
                ids += 1
            else:
                named.append(rest)
    return "\n".join(lines) + "\n", ids, named


def run_probe(work, old, new, pointer, new_dir, baseline, features, env, slot=()):
    """(ok, [lines]). `pointer` = the generated pointer folder (its `.cargo/config.toml` carries the registry patch), `new_dir` = the sibling crate folder."""
    env = dict(env or os.environ)
    stub = os.path.join(work, ".probes", old + "-empty")  # the list must not depend on the pointer: an EMPTY crate of the old name misses every public item
    shutil.rmtree(stub, ignore_errors=True)
    os.makedirs(os.path.join(stub, "src"))
    with open(os.path.join(stub, "Cargo.toml"), "w", encoding="utf-8", newline="\n") as f:
        f.write(f'[package]\nname = "{old}"\nversion = "0.0.1"\nedition = "2021"\npublish = false\n\n[workspace]\n')
    open(os.path.join(stub, "src", "lib.rs"), "w", encoding="utf-8").close()
    r = subprocess.run(["cargo", "semver-checks", "--manifest-path", os.path.join(stub, "Cargo.toml"), "--baseline-root", baseline,
                        "--release-type", "patch"],  # patch = every removal is a failure, whatever the versions say
                       capture_output=True, text=True, check=False, cwd=stub, env=env)
    text = r.stdout + r.stderr
    if r.returncode == 0:
        return False, [f"red: probe {old}: the old crate has no public item (or semver-checks saw none): nothing to prove"]
    items = removed_items(text)
    if not items:
        return False, [f"red: probe {old}: semver-checks failed without an item list, nothing to prove: " + ((text.strip().splitlines() or [""])[-1])[:200]]
    src, ids, named = probe_source(items, old, new)
    target = os.path.join(work, ".probes", old)
    shutil.rmtree(target, ignore_errors=True)
    os.makedirs(os.path.join(target, "src"))
    feats = "".join(f'"{f}", ' for f in features)
    with open(os.path.join(target, "Cargo.toml"), "w", encoding="utf-8", newline="\n") as f:
        f.write(f'[package]\nname = "probe-{old}"\nversion = "0.0.0"\nedition = "2021"\npublish = false\n\n[workspace]\n\n[dependencies]\n'
                f'{old} = {{ path = "{pointer}", features = [{feats}] }}\n{new} = {{ path = "{new_dir}", features = [{feats}] }}\n')
    with open(os.path.join(target, "src", "lib.rs"), "w", encoding="utf-8", newline="\n") as f:
        f.write(src)
    cfg = os.path.join(pointer, ".cargo", "config.toml")
    if os.path.isfile(cfg):
        os.makedirs(os.path.join(target, ".cargo"), exist_ok=True)
        shutil.copy(cfg, os.path.join(target, ".cargo", "config.toml"))
    c = subprocess.run([*slot, "cargo", "check"], capture_output=True, text=True, check=False, cwd=target, env=env)
    for junk in ("Cargo.lock",):
        if os.path.exists(os.path.join(target, junk)):
            os.remove(os.path.join(target, junk))
    head = f"probe {old}: {len(items)} paths, {ids} identity lines, {len(named)} name only"
    if c.returncode == 0:
        return True, [head + " - compiles"]
    errs = [ln for ln in c.stderr.split("\n") if ln.startswith("error")]
    return False, [f"red: {head} - does not compile: {errs[0][:200] if errs else c.stderr.strip()[-200:]}", *(f"  {e[:160]}" for e in errs[1:4])]
