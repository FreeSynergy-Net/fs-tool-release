"""Rust string literals: where they are, so a crate path inside one is never written (a string is data; comments and doc lines are)."""
import re

# What can hold or hide a quote in Rust, tried left to right; only the groups `raw` and `string` are string literals.
TOKEN = re.compile(r"""(?P<line>//[^\n]*)|(?P<block>/\*)|(?P<raw>(?<![A-Za-z0-9_])[bc]?r(?P<hashes>\#*)"[\s\S]*?"(?P=hashes))"""
                   r"""|(?P<string>"(?:\\[\s\S]|[^"\\])*")|(?P<char>'(?:\\[^\n]+?|[^\\'\n])')""")
BLOCK_EDGE = re.compile(r"/\*|\*/")


def _strings(text):
    """(start, end) of every string literal of a Rust source. A quote in a comment or a char literal opens none."""
    spans, at = [], 0
    while m := TOKEN.search(text, at):
        at = m.end()
        if m.lastgroup in ("raw", "string"):
            spans.append(m.span())
        elif m.lastgroup == "block":  # block comments nest
            depth = 1
            while depth and (edge := BLOCK_EDGE.search(text, at)):
                depth += 1 if edge.group(0) == "/*" else -1
                at = edge.end()
    return spans


def _outside_strings(pattern, replace, text):
    """`re.sub` that leaves every match inside a string literal as it is (the hand list shows its line)."""
    spans = _strings(text)
    return re.sub(pattern, lambda m: m.group(0) if any(a <= m.start() < b for a, b in spans) else replace(m), text)
