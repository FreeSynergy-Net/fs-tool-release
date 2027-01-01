#!/usr/bin/env python3
"""Central Blinc lock: Cargo.lock may carry Blinc ONLY from an approved fs-blinc tag (exit 1 otherwise).

    python3 -I scripts/check_blinc_lock.py [--test-today YYYY-MM-DD] [--approved FILE | --approved-from <git-url-or-path> [--raw-base URL]] <Cargo.lock | repo root | ->     (`-` reads the lock from stdin)

Pattern: Specification - one rule per class (CORE, EXTRA), each answering "is this package allowed from this source?"; the gate
ANDs them plus "one source per key" (CORE: one source per lock; EXTRA: one source per name). Deviation: two functions, no trait object.
(checker; called by check_rust_rules.py, so every repo's `check` gate runs it.)
A package counts as Blinc when its name starts with `blinc` or its source mentions blinc (any case, any fork such as
blinc-app-fix / blinc-layout-fix). Each one must have exactly
`source = "git+https://github.com/FreeSynergy-Net/Blinc?tag=<tag>#<sha>"` (the unchanged mirror of project-blinc/Blinc; the old
URL github.com/FreeSynergy/Blinc is still accepted until OLD_URL_EXPIRES = 2026-12-31, red afterwards) with `<tag> <sha>` a line of scripts/blinc-approved.txt
(full sha, so a moved tag is caught). crates.io, path, rev/branch sources and forks are errors, and so is a lock that
mixes two Blinc sources, even when both are approved (during a transition two tags are approved, a lock still holds ONE).
Class EXTRA: exactly the four names in EXTRA_NAMES (fixed in this file, a fifth needs a code change with review) may instead
come from `git+https://github.com/FreeSynergy-Net/<name>?tag=fs-<name>-<version>-<n>#<sha>` (no `.git`, `<version>` = the version
in the lock, one source per name). Approved by a line `extra <name> <tag> <40-hex sha> # base <40-hex upstream sha> [expires YYYY-MM-DD]`.
A lock with EXTRA packages but without a matching approval is red. An approval without a package in the lock is fine.
A lock without Blinc packages passes. Missing Cargo.lock = nothing to check.
Approved file: one entry per line `<tag> <40-hex sha>`, optionally followed by a comment; a comment containing
`expires YYYY-MM-DD` makes the entry expire: from the day AFTER that date it is an error (red for every repo) and no longer
approves anything, so a transition cannot stay forever. Whole-line comments are ignored. `--test-today YYYY-MM-DD` (command line only, tests) replaces
today's date; it is refused together with the approval of fs-release main, and no environment variable moves the clock.

Source of the approval (data, not pin chain): WITHOUT an option the approved file is read from fs-release MAIN, not from the pinned
checkout of the gate. Once per run `git ls-remote https://github.com/FreeSynergy-Net/fs-tool-release.git refs/heads/main` gives the full
head sha, then `https://raw.githubusercontent.com/FreeSynergy-Net/fs-tool-release/<head>/scripts/blinc-approved.txt` is read (the sha, never the
name `main`: one run = one state). The head sha is printed (`blinc-approved: ... @ <sha>`) and named in every error. Every failure is RED,
never empty and never "go on": ls-remote fails, fetch fails / times out / not HTTP 200, file empty (no entry) or not parsable, head not
40-hex. One short retry, no cache of an earlier run. Security: approvals enter only through main of fs-release (ff-only, reviewed); an
expired line stays red. `--approved FILE` = local file (tests, approve-blinc.sh, and fs-release's own CI through check_rust_rules.py, so a
change is testable before it lands). `--approved-from` / `--raw-base` replace GitHub, `FS_BLINC_RETRY_WAIT` (seconds, default 2) shortens the retry pause (tests only).
"""
import datetime, os, re, subprocess, sys, tempfile, time, tomllib, urllib.request
from pathlib import Path

APPROVED = Path(__file__).resolve().parent / "blinc-approved.txt"
URL = "https://github.com/FreeSynergy-Net/Blinc"          # unchanged mirror (fork) of project-blinc/Blinc
OLD_URL = "https://github.com/FreeSynergy/Blinc"          # dead org (redirect only): transitional, see OLD_URL_EXPIRES
OLD_URL_EXPIRES = datetime.date(2026, 12, 31)             # from the day AFTER this date the old URL is red
RELEASE_GIT = "https://github.com/FreeSynergy-Net/fs-tool-release.git"
RAW_BASE = "https://raw.githubusercontent.com/FreeSynergy-Net/fs-tool-release"
APPROVED_REL = "scripts/blinc-approved.txt"
TIMEOUT = 30
RETRY_WAIT = float(os.environ.get("FS_BLINC_RETRY_WAIT", "2"))
FIX = ("programs take Blinc only through fs-components (tag as approved in scripts/blinc-approved.txt; bump with "
       "scripts/bump-components.sh, then `cargo update`). scripts/approve-blinc.sh <tag> is for maintainers approving a NEW tag")
TAG_RE = r"fs-blinc-[0-9]+(?:\.[0-9]+)?"          # the same shape approve-blinc.sh accepts
EXTRA_NAMES = ("blinc_noise", "blinc_canvas_kit", "blinc_portal_ui", "blinc_node_editor")     # class EXTRA, fixed in code
EXTRA_URL = "https://github.com/FreeSynergy-Net"      # + "/<name>"
EXTRA_TAG_RE = r"fs-({names})-([0-9]+\.[0-9]+\.[0-9]+)-[0-9]+".format(names="|".join(EXTRA_NAMES))

TEST_TODAY = None   # set ONLY by `--test-today DATE` on the command line (tests), never from the environment; refused with the approval of fs-release main

def today() -> datetime.date:
    return TEST_TODAY or datetime.date.today()

def _expiry(f: Path, n: int, comment: str):
    e = re.search(r"\bexpires\s+(\d{4}-\d{2}-\d{2})\b", comment)
    try: return datetime.date.fromisoformat(e.group(1)) if e else None
    except ValueError: raise ValueError(f"{f}:{n}: bad expiry date {e.group(1)!r}") from None

def load_approved(f: Path):
    return parse_approved(f.read_text(encoding="utf-8"), str(f))

def parse_approved(text: str, f):
    """(core, extra) from the approved file. core = {tag: (sha, expires or None)}; extra = {(name, tag): (sha, base, expires or None)}.
    ValueError on a malformed line, a name outside EXTRA_NAMES or a duplicate."""
    core, extra = {}, {}
    for n, line in enumerate(text.splitlines(), 1):
        entry, _, comment = line.partition("#")
        entry = entry.strip()
        if not entry: continue
        if entry.split()[0] == "extra":
            m = re.fullmatch(rf"extra\s+(\w+)\s+({EXTRA_TAG_RE})\s+([0-9a-f]{{40}})", entry)
            b = re.search(r"\bbase\s+([0-9a-f]{40})\b", comment)
            if not m or not b or m.group(1) not in EXTRA_NAMES or m.group(3) != m.group(1):
                raise ValueError(f"{f}:{n}: expected `extra <{'|'.join(EXTRA_NAMES)}> fs-<name>-<x.y.z>-<n> <40-hex sha> # base <40-hex sha> [expires YYYY-MM-DD]`, got {line.strip()!r}")
            key = (m.group(1), m.group(2))
            if key in extra: raise ValueError(f"{f}:{n}: extra {key[0]} {key[1]} listed twice")
            extra[key] = (m.group(5), b.group(1), _expiry(f, n, comment))
            continue
        m = re.fullmatch(rf"({TAG_RE})\s+([0-9a-f]{{40}})", entry)
        if not m: raise ValueError(f"{f}:{n}: expected `<tag> <40-hex sha> [# expires YYYY-MM-DD ...]`, got {entry!r}")
        exp = _expiry(f, n, comment)
        if m.group(1) in core: raise ValueError(f"{f}:{n}: tag {m.group(1)} listed twice")
        core[m.group(1)] = (m.group(2), exp)
    return core, extra

class ApprovedError(Exception):
    """The approval could not be read from main (always red)."""

def _twice(what: str, fn):
    """One short retry, then ApprovedError(what: reason)."""
    err = ""
    for attempt in (1, 2):
        try: return fn()
        except Exception as e: err = str(e) or type(e).__name__
        if attempt == 1: time.sleep(RETRY_WAIT)
    raise ApprovedError(f"{what}: {err}")

def read_head(repo: str = RELEASE_GIT) -> str:
    """Full head sha of refs/heads/main of the approval repo, read ONCE per run."""
    def go():
        r = subprocess.run(["git", "ls-remote", repo, "refs/heads/main"], capture_output=True, text=True, timeout=TIMEOUT,
                           env={**os.environ, "GIT_TERMINAL_PROMPT": "0"})
        if r.returncode != 0: raise RuntimeError(f"git ls-remote exit {r.returncode}: {r.stderr.strip()[:200]}")
        lines = [l.split() for l in r.stdout.splitlines() if l.strip()]
        if len(lines) != 1 or len(lines[0]) != 2 or lines[0][1] != "refs/heads/main": raise RuntimeError(f"unexpected ls-remote answer {r.stdout.strip()[:200]!r}")
        if not re.fullmatch(r"[0-9a-f]{40}", lines[0][0]): raise RuntimeError(f"head {lines[0][0]!r} is not 40-hex")
        return lines[0][0]
    return _twice(f"cannot read the head of main from {repo}", go)

def fetch_text(head: str, repo: str = RELEASE_GIT, raw_base: str | None = None, from_git: bool = False) -> str:
    """The approved file at exactly <head>: raw.githubusercontent.com by default; from_git (tests) = git fetch of a repo."""
    if from_git and raw_base is None:
        def go():
            with tempfile.TemporaryDirectory() as d:
                env = {**os.environ, "GIT_TERMINAL_PROMPT": "0"}
                for cmd in (["init", "-q", "--bare", d], ["-C", d, "fetch", "-q", "--depth", "1", repo, "refs/heads/main"]):
                    r = subprocess.run(["git", *cmd], capture_output=True, text=True, timeout=TIMEOUT, env=env)
                    if r.returncode != 0: raise RuntimeError(f"git {cmd[0] if cmd[0] != '-C' else cmd[2]}: {r.stderr.strip()[:200]}")
                got = subprocess.run(["git", "-C", d, "rev-parse", "FETCH_HEAD"], capture_output=True, text=True, timeout=TIMEOUT).stdout.strip()
                if got != head: raise RuntimeError(f"main moved during the run ({head[:12]} -> {got[:12]})")
                r = subprocess.run(["git", "-C", d, "show", f"{head}:{APPROVED_REL}"], capture_output=True, text=True, timeout=TIMEOUT)
                if r.returncode != 0: raise RuntimeError(f"no {APPROVED_REL} at {head[:12]}: {r.stderr.strip()[:200]}")
                return r.stdout
        return _twice(f"cannot read {APPROVED_REL} at {head} from {repo}", go)
    url = f"{raw_base or RAW_BASE}/{head}/{APPROVED_REL}"
    def get():
        with urllib.request.urlopen(url, timeout=TIMEOUT) as resp:
            if resp.status != 200: raise RuntimeError(f"HTTP {resp.status}")
            return resp.read().decode("utf-8")
    return _twice(f"cannot read {url}", get)

def load_main_approved(repo: str | None = None, raw_base: str | None = None):
    """(approved, head, where): the approval from main, ONE head per run. ApprovedError (always red) on any failure."""
    head = read_head(repo or RELEASE_GIT)
    try:
        text = fetch_text(head, repo or RELEASE_GIT, raw_base, from_git=repo is not None)
        approved = parse_approved(text, f"fs-release@{head[:12]}/{APPROVED_REL}")
    except ApprovedError as e: raise ApprovedError(f"{e} (fs-release main head {head})") from None
    except ValueError as e: raise ApprovedError(f"{e} (fs-release main head {head})") from None
    if not approved[0] and not approved[1]: raise ApprovedError(f"{APPROVED_REL} at fs-release main head {head} has no entry (empty file)")
    print(f"blinc-approved: read from {repo or RAW_BASE} @ {head}", file=sys.stderr)
    return approved, head

def own_git_crate(pkg: dict) -> bool:
    """Our own crate taken by git from its own repository of the org (`git+https://github.com/FreeSynergy-Net/<name>?...`, the repo carries the name of the package, which does not start with `blinc`): `fs-engine-blinc` is such a crate and no Blinc package, only its name has the word in it."""
    name, src = str(pkg.get("name", "")), str(pkg.get("source", ""))
    return not name.lower().startswith("blinc") and re.match(re.escape(f"git+{EXTRA_URL}/{name}") + r"([?#].*)?\Z", src) is not None

def is_blinc(pkg: dict) -> bool:
    if own_git_crate(pkg): return False
    return pkg.get("name", "").lower().startswith("blinc") or "blinc" in str(pkg.get("source", "")).lower()

def lock_has_blinc(text: str) -> bool:
    try: return any(is_blinc(p) for p in tomllib.loads(text).get("package", []))
    except tomllib.TOMLDecodeError: return False

def extra_ok(pkg: dict, extra: dict):
    """Class EXTRA: (ok, source). ok only for the fixed URL of this name, a tag of this name whose version is the lock's version,
    and an approved (name, tag) with exactly this full sha."""
    name, src = pkg.get("name", "?"), pkg.get("source") or ""
    m = re.fullmatch(re.escape(f"git+{EXTRA_URL}/{name}") + r"\?tag=([^#&]+)#([0-9a-f]{40})", src)
    if not m: return False
    t = re.fullmatch(EXTRA_TAG_RE, m.group(1))
    return bool(t and t.group(1) == name and t.group(2) == pkg.get("version") and extra.get((name, m.group(1)), ("",))[0] == m.group(2))

def core_match(src: str | None):
    """Pattern: Specification helper - (url, tag, sha) when src is a tag source of the mirror URL or of the (transitional) old URL, else None."""
    m = re.fullmatch(r"git\+(" + re.escape(URL) + "|" + re.escape(OLD_URL) + r")\?tag=([^#&]+)#([0-9a-f]{40})", src or "")
    return m.groups() if m else None

def core_ok(pkg: dict, core: dict):
    """Class CORE: the FreeSynergy-Net/Blinc tag URL (old URL only until OLD_URL_EXPIRES) with an approved `<tag> <sha>`."""
    m = core_match(pkg.get("source"))
    return bool(m and (m[0] != OLD_URL or today() <= OLD_URL_EXPIRES) and core.get(m[1]) == m[2])

def lock_errors(text: str, approved, label: str = "Cargo.lock"):
    try: doc = tomllib.loads(text)
    except tomllib.TOMLDecodeError as e: return [f"{label}: not valid TOML ({e})"]
    core, extra = approved
    errors, used, used_extra, bad = [], set(), {}, 0
    now = today()
    for t, (_, exp) in sorted(core.items()):
        if exp is not None and exp < now:
            errors.append(f"{label}: approval of {t} expired on {exp}: finish the transition and run scripts/approve-blinc.sh remove {t} (or renew with add --expires)")
    for (nm, t), (_, _, exp) in sorted(extra.items()):
        if exp is not None and exp < now:
            errors.append(f"{label}: approval of extra {nm} {t} expired on {exp}: finish the transition and run scripts/approve-blinc.sh remove-extra {nm} {t} (or renew with add-extra --expires)")
    core = {t: s for t, (s, exp) in core.items() if exp is None or exp >= now}              # expired entries approve nothing
    extra = {k: (s, b) for k, (s, b, exp) in extra.items() if exp is None or exp >= now}
    want = ", ".join(f"{t} ({s[:12]})" for t, s in sorted(core.items())) or "none"
    want_x = ", ".join(f"{n} {t} ({s[0][:12]})" for (n, t), s in sorted(extra.items())) or "none"
    for pkg in doc.get("package", []):
        if not is_blinc(pkg): continue
        name, src = pkg.get("name", "?"), pkg.get("source")
        if name in EXTRA_NAMES:
            if extra_ok(pkg, extra): used_extra.setdefault(name, set()).add(src); continue
            errors.append(f"{label}: package `{name}` {pkg.get('version', '')}: class EXTRA allows only git+{EXTRA_URL}/{name}?tag=fs-{name}-{pkg.get('version', '<version>')}-<n>#<sha>, "
                          f"approved: {want_x}; source is {src or 'none (a path dependency)'}")
            bad += 1
            continue
        if core_ok(pkg, core): used.add(src); continue
        m = core_match(src)
        why = ("no source (a path dependency)" if src is None else
               f"old URL {OLD_URL} expired on {OLD_URL_EXPIRES}: use {URL}" if m and m[0] == OLD_URL and today() > OLD_URL_EXPIRES else
               f"tag {m[1]} is at {m[2][:12]}, approved is {core.get(m[1], 'not approved')}" if m else
               f"source {src}")
        errors.append(f"{label}: package `{name}` {pkg.get('version', '')}: {why}")
        bad += 1
    if bad:
        errors.append(f"{label}: {bad} Blinc package(s) not from the approved source; allowed only as git+{URL}?tag=<approved>#<sha>, "
                      f"approved: {want} (class EXTRA, only {', '.join(EXTRA_NAMES)}: approved: {want_x}). Fix: {FIX}")
    if len(used) > 1:
        errors.append(f"{label}: two Blinc sources in one lock: {', '.join(sorted(used))}")
    for nm, srcs in sorted(used_extra.items()):
        if len(srcs) > 1: errors.append(f"{label}: two sources for {nm} in one lock: {', '.join(sorted(srcs))}")
    return errors

def check_repo_lock(repo: Path, approved_file: Path | None = None):
    """Errors for `<repo>/Cargo.lock` (none when it does not exist). approved_file None = the approval of fs-release main (data, see top)."""
    lock = repo / "Cargo.lock"
    if not lock.is_file(): return []
    try: approved = load_approved(approved_file) if approved_file else load_main_approved()[0]
    except (OSError, ValueError, ApprovedError) as e: return [f"blinc-approved: {e}"]
    return lock_errors(lock.read_text(encoding="utf-8"), approved)

def main(argv):
    args, approved_file, frm, raw = argv[1:], None, None, None
    global TEST_TODAY
    test_today = None
    while args[:1] and args[0] in ("--approved", "--approved-from", "--raw-base", "--test-today") and len(args) >= 2:
        if args[0] == "--approved": approved_file = Path(args[1])
        elif args[0] == "--approved-from": frm = args[1]
        elif args[0] == "--test-today": test_today = args[1]
        else: raw = args[1]
        args = args[2:]
    if len(args) != 1 or (approved_file and (frm or raw)): print(__doc__, file=sys.stderr); return 2
    if test_today:
        if not (approved_file or frm or raw): print("ERROR --test-today is refused with the approval of fs-release main (the real gate has no test clock)", file=sys.stderr); return 2
        try: TEST_TODAY = datetime.date.fromisoformat(test_today)
        except ValueError: print(f"ERROR bad --test-today date {test_today!r}", file=sys.stderr); return 2
    try: approved = load_approved(approved_file) if approved_file else load_main_approved(frm, raw)[0]
    except (OSError, ValueError, ApprovedError) as e: print(f"ERROR blinc-approved: {e}", file=sys.stderr); return 1
    a = args[0]
    if a == "-": text, label = sys.stdin.read(), "Cargo.lock"
    else:
        p = Path(a)
        if p.is_dir():
            p = p / "Cargo.lock"
            if not p.is_file(): print(f"blinc lock ok (no Cargo.lock in {a}: nothing to check)"); return 0
        try: text, label = p.read_text(encoding="utf-8"), str(p)
        except OSError as e: print(f"ERROR cannot read {p}: {e.strerror or e}", file=sys.stderr); return 1
    errors = lock_errors(text, approved, label)
    for e in errors: print("ERROR", e)
    if not errors: print(f"blinc lock ok ({label})")
    return 1 if errors else 0

if __name__ == "__main__":
    sys.exit(main(sys.argv))
