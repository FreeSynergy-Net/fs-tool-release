#!/usr/bin/env bash
here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
# newest-no.sh repo sha: prints what BLOCKS a landing from the rows of this repo and head, nothing when nothing blocks.
# Per advisor the NEWEST row on the head decides and it passes only when it is a landable YES (gate-lib.awk: the one reading of a row, shared with
# land-security.sh). A head of a row is a full 40-hex sha at parenthesis depth 0 of the head cell (several heads in one cell all count). A row that names
# only a prefix of the head, a row with an unclosed ( in the head cell, a row without a verdict cell refuse (never skipped). The marker `[by AdvisorN]` is read from the whole line.
r=$1; s=$2; V=${NEWEST_NO_FILE:-${FS_LAND_SCRATCH:-/srv/FreeSynergy/.scratch}/fable/release/VERDICTS-2026-12-09.md}
awk -F'|' -v s="$s" -v r="$r" -f "$here/gate-lib.awk" -f /dev/stdin "$V" <<'AWK' | sed 's/; $//'
  !repo_hit($2, r) { next }
  unclosed($3) { bad["a row has an unclosed ( in its head cell (line " NR ")"]=1; next }
  { hit=head_hit($3, s) }
  !hit && g_pre { bad["a row names only a prefix of the head (line " NR ")"]=1; next }
  !hit { next }
  {
    v=$4; gsub(/^[ `*]+/,"",v)
    if (v=="") { bad["a row has no verdict (line " NR ")"]=1; next }
    if (match($0,/\[by Advisor[0-9]+\]/)==0) next
    a=substr($0,RSTART+4,RLENGTH-5)
    st[a]= landable($4) ? "OK" : "BLOCK"
  }
  END { for (k in bad) printf "%s; ", k; for (k in st) if (st[k]=="BLOCK") printf "newest row of %s is not a landable YES; ", k }
AWK
