# gate-lib.awk: the ONE reading of a verdict row for the land gates (newest-no.sh and land-security.sh).
# A head of a row = a full 40-hex sha at parenthesis depth 0 of the head cell (everything inside (...), also nested, is description and never a head).
function strip_parens(c,   i, ch, d, out) {
  d = 0; out = ""
  for (i = 1; i <= length(c); i++) {
    ch = substr(c, i, 1)
    if (ch == "(") d++
    else if (ch == ")") { if (d > 0) d-- }
    else if (d == 0) out = out ch
  }
  return out
}
# 1 when a ( of the cell is never closed: the rest of the cell cannot be told from a description, so the row is unreadable.
function unclosed(c,   i, ch, d) {
  d = 0
  for (i = 1; i <= length(c); i++) {
    ch = substr(c, i, 1)
    if (ch == "(") d++
    else if (ch == ")" && d > 0) d--
  }
  return d > 0
}
# 1 when the repository cell names `want` (a cell may list several repositories joined by commas; the name is the first word of each part).
function repo_hit(cell, want,   parts, k, np, w) {
  np = split(cell, parts, /,/)
  for (k = 1; k <= np; k++) {
    w = parts[k]; gsub(/^[ `*]+/, "", w); sub(/[ `*].*$/, "", w)
    if (w == want) return 1
  }
  return 0
}
# 1 when the head cell names the full sha `want` as a HEAD; g_pre is set when it names only a prefix of it. A cell that starts with TAG is a tag row,
# never a land row. A sha right after the word "twin" (the CI twin of a head) is the twin, not a head.
function head_hit(cell, want,   t, hit, run, before, pos) {
  g_pre = 0; hit = 0
  t = strip_parens(cell)
  if (t ~ /^[ `*]*TAG/) return 0
  pos = 0
  while (match(t, /[0-9a-f]+/)) {
    run = substr(t, RSTART, RLENGTH)
    before = substr(t, 1, RSTART - 1)
    t = substr(t, RSTART + RLENGTH)
    if (before ~ /[Tt]win[^0-9a-f]*$/) continue
    if (run == want) hit = 1
    else if (length(run) >= 7 && length(run) < 40 && index(want, run) == 1) g_pre = 1
  }
  return hit
}
# 1 when the verdict cell is a landable YES (starts with YES, says it lands, holds no holding phrase, only the first 200 characters count).
function landable(v) {
  gsub(/^[ `*]+/, "", v); v = substr(v, 1, 200)
  return (v ~ /^[Yy][Ee][Ss]([^A-Za-z]|$)/) && (v ~ /(to land|land ff|to merge|to ff|create main)/) && (v !~ /[Nn]ot yet|[Nn]o landing|[Ll]anding waits|[Nn]ot to (land|merge)|[Dd]o not (land|merge)|[Bb]efore landing|[Ll]and( ff)? (only )?after|NO to land|not landable|WITHDRAW|CONTENT YES/)
}
