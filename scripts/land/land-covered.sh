#!/usr/bin/env bash
# land-covered.sh <repo> <head-full-sha> [<target branch or base sha, default main>]
# Exit 0 only if EVERY commit in target..head is covered by a review line and no "do not land" mark exists.
#   ACK="sha8=reason;sha8=reason"  names uncovered commits on purpose (e.g. version-only). Never lifts a mark.
# Covered: the commit is the SUBJECT of a YES line (table: cells before the verdict; text after "on" is the base,
#   not the subject), or lies in a declared range ("N commits on <base>" with matching count, or "a..b").
# Marks: "do not land / nicht landen" on any .scratch/*.md line naming the commit, or in its message; lifted only
#   by a YES that covers that commit. "NOT YET" on its review line: lifted by a YES for a later commit of the
#   range, or a later YES line in the same file.
# WHAT IT CANNOT KNOW: whether a non-table YES line means the sha it mentions (every sha before "on" counts); how much a reviewer really read (a "stat only" YES counts); whether conditions (K1...) are
#   met or CI is green; which of two lines in different files is newer; marks that name only a branch, or no sha,
#   or are not in a .md file or unreadable; free wording of a verdict or a mark; merges (range is read as linear).
exec python3 -I - "$@" <<'PY'
import sys, os, re, json, glob, subprocess
S = os.environ.get('FS_LAND_SCRATCH', '/srv/FreeSynergy/.scratch')
if len(sys.argv) < 3 or not re.fullmatch('[0-9a-f]{40}', sys.argv[2]):
    sys.exit('usage: land-covered.sh <repo> <head-full-sha> [<target>]')
repo, head = sys.argv[1:3]
target = sys.argv[3] if len(sys.argv) > 3 else 'main'

def compare(base, top):
    for attempt in (1, 2):
        r = subprocess.run(['gh', 'api', f'repos/FreeSynergy-Net/{repo}/compare/{base}...{top}?per_page=250'],
                           capture_output=True, text=True)
        if not r.returncode:
            break
        # only a TRANSIENT failure is retried (timeout, 5xx, rate limit); a 404/422 (a base sha that is not on GitHub) is an answer
        transient = not any(w in r.stderr for w in ('HTTP 404', 'HTTP 422', 'Not Found', 'No common ancestor'))
        if attempt == 1 and transient:
            print(f'land-covered: gh compare {base}...{top[:8]} failed ({r.stderr.strip()[:120]}); retrying once in 20 s', file=sys.stderr)
            import time
            time.sleep(20)
    if r.returncode:
        return None
    d = json.loads(r.stdout)
    return d if d['total_commits'] == len(d['commits']) else None

d = compare(target, head)
if d is None:
    sys.exit(f'RED cannot read {target}...{head} (gh error or more than 250 commits)')
commits = d['commits']
shas = [c['sha'] for c in commits]
if not shas or shas[-1] != head:
    sys.exit(f'RED {target}...{head[:8]} is empty or does not end at head')

HEX = r'(?<![0-9a-zA-Z])[0-9a-f]{7,40}(?![0-9a-zA-Z])'
NUM = dict(one=1, two=2, three=3, four=4, five=5, six=6, seven=7, eight=8, nine=9)
LAND = re.compile(r'(?i)\b(do not|do n.t|does not|not to) land\b|nicht\s+(zu\s+)?landen')
YES = re.compile(r'(?<![A-Za-z])YES(?![A-Za-z])')

def idx(token):
    return [i for i, s in enumerate(shas) if s.startswith(token)]

def parse(line):
    """-> (kind 'YES'|'NOTYET'|None, subject text before the verdict)"""
    if line.startswith('|'):
        cells = line.split('|')
        for n, c in enumerate(cells):
            v = c.strip().lstrip('*` ')
            if v.startswith('YES'):
                return 'YES', ' | '.join(cells[1:n])
            if v.startswith('NOT YET'):
                return 'NOTYET', ' | '.join(cells[1:n])
        return None, ''
    if 'NOT YET' in line:
        return 'NOTYET', line
    return ('YES', line) if YES.search(line) else (None, '')

def subjects(text):
    """indexes of range commits that this verdict text is about"""
    out = set()
    for a, b in re.findall(rf'({HEX})\.\.\.?({HEX})', text):
        r = compare(a, b)
        for c in (r['commits'] if r else []):
            out.update(i for i, s in enumerate(shas) if s == c['sha'])
    text_nr = re.sub(rf'{HEX}\.\.\.?', '', text)
    own = re.split(r'(?<![A-Za-z])on(?![A-Za-z])', text_nr)[0]
    own = re.sub(rf'\b(main|replaces|base|Base|than|from)\s+(is now\s+)?`?{HEX}', '', own)
    tokens = re.findall(HEX, own)
    for t in tokens:
        out.update(idx(t))
    m = re.search(rf'(?i)\b(\d+|{"|".join(NUM)})\s+(?:\w+\s+)?commits?\b[^;|()]*?\bon\b[^;|()]*?({HEX})', text)
    if m:
        # the range top may be ANY sha named before the range phrase (a description cell can name an older head first, or contain "on" words)
        for t in re.findall(HEX, text_nr[:m.start()]) or tokens:
            if not idx(t):
                continue
            r = compare(m[2], shas[idx(t)[0]])
            if r and len(r['commits']) == int(NUM.get(m[1].lower(), m[1])):
                got = {c['sha'] for c in r['commits']}
                out.update(i for i, s in enumerate(shas) if s in got)
                break
    return out

yes, notyet = {}, {}   # index -> [(file, line number)]
files = glob.glob(f'{S}/fable/release/VERDICTS-*.md') + glob.glob(f'{S}/fable/release/REVIEW-*.md') \
      + glob.glob(f'{S}/sonnet/**/*REVIEW*.md', recursive=True)
short = [s[:7] for s in shas]
for f in files:
    for n, line in enumerate(open(f, errors='replace'), 1):
        if not any(p in line for p in short) and '..' not in line:
            continue
        kind, text = parse(line)
        if kind and re.search(HEX, text):
            if '..' in text and not any(p in line for p in short) and not re.search(rf'{HEX}\.\.', text):
                continue
            for i in subjects(text):
                (yes if kind == 'YES' else notyet).setdefault(i, []).append((f, n))

pat = '|'.join(short)
g = subprocess.run(['grep', '-rIHnE', pat, S, '--include=*.md', '--exclude-dir=target', '--exclude-dir=.git',
                    '--exclude-dir=node_modules'], capture_output=True, text=True, errors='replace').stdout
marks = {}
for hit in g.splitlines():
    f, n, line = hit.split(':', 2)
    if LAND.search(line):
        for t in re.findall(HEX, line):
            for i in idx(t):
                marks.setdefault(i, f'{f.removeprefix(S + "/")}:{n}')

ack = dict(a.strip().split('=', 1) for a in os.environ.get('ACK', '').split(';') if '=' in a)
at = lambda p: f'{p[0].removeprefix(S + "/")}:{p[1]}'
red = 0
for i, c in enumerate(commits):
    msg = c['commit']['message']
    name = f'{shas[i][:8]} {msg.splitlines()[0][:60]}'
    why = None
    reason = next((v for k, v in ack.items() if len(k) >= 7 and shas[i].startswith(k) and v.strip()), None)
    if i not in yes:
        if i in marks:
            why = f'do-not-land mark at {marks[i]}'
        elif LAND.search(msg) or 'NOT YET' in msg:
            why = 'mark in the commit message'
    if not why and i in notyet:
        later = any(j > i for j in yes) or any(f == g_ and m > n for f, n in notyet[i] for g_, m in yes.get(i, []))
        if not later:
            why = f'NOT YET at {at(notyet[i][-1])}'
    if why:
        red += 1; print(f'BLOCKED   {name} | {why}' + ('' if i in yes else ' | no covering YES'))
    elif i in yes:
        print(f'covered   {name} | {at(yes[i][-1])}')
    elif reason:
        print(f'ACK       {name} | {reason}')
    else:
        red += 1; print(f'UNCOVERED {name}')
print(f'{"RED" if red else "GREEN"} {repo} {target[:8]}..{head[:8]}: {len(shas)} commits, {red} stopping')
sys.exit(1 if red else 0)
PY
