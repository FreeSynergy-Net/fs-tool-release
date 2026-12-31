#!/usr/bin/env bash
here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
# land-security.sh repo fullsha: for a repo on the security list (data/security-list.toml of fs-tool-release main) the verdict file must hold
# a YES-to-land row from TWO different advisors on the full sha and no newest NO from any advisor. Prints the rows it read. Exit 0 = pass or not listed.
r=$1; s=$2; ack=${3:-}; V=${FS_LAND_SCRATCH:-/srv/FreeSynergy/.scratch}/fable/release/VERDICTS-2026-12-09.md
list=$(gh api repos/FreeSynergy-Net/fs-tool-release/contents/data/security-list.toml --jq .content 2>/dev/null | base64 -d 2>/dev/null)
[ -n "$list" ] || { echo "$r ${s:0:8} NOT landed: the security list could not be read (fail closed)"; exit 1; }
sec=no
while IFS= read -r n; do [ "$n" = "$r" ] && sec=yes; done < <(awk '/^\[\[approval\.(repo|crate)\]\]/{f=1;next} /^\[/{f=0} f&&/^name *=/{gsub(/^name *= *"|" *(#.*)?$/,"");print}' <<<"$list")
while IFS= read -r p; do [[ "$r" == "$p"* ]] && sec=yes; done < <(awk '/^\[\[approval\.prefix\]\]/{f=1;next} /^\[/{f=0} f&&/^name *=/{gsub(/^name *= *"|" *(#.*)?$/,"");print}' <<<"$list")
[ "$sec" = yes ] || exit 0
if [ "$ack" = ack ]; then
  files=$(gh api "repos/FreeSynergy-Net/$r/compare/main...$s" --jq '[.files[].filename]|join(",")' 2>/dev/null)
  [ "$files" = "CHECKLIST.md" ] && { echo "  security list: checklist-only head (only CHECKLIST.md differs from main)"; exit 0; }
  echo "$r ${s:0:8} NOT landed: ACK is for a head whose only changed file is CHECKLIST.md; changed: ${files:-unknown}"; exit 1
fi
[ "${#s}" = 40 ] || { echo "$r ${s:0:8} NOT landed: a security-list repo needs the FULL 40-hex sha"; exit 1; }
# 30.12. v4: the rows and their class come from gate-lib.awk (the ONE reading shared with newest-no): a head is a full 40-hex sha at parenthesis depth 0 of the head cell
# (several heads in one cell all count, a sha only mentioned inside (...) never does); YES = a landable YES by the shared exclusion list; NO = a verdict that starts with NO.
declare -A last
while IFS=$'\t' read -r a cls shown; do
  [ -n "$a" ] || continue
  last[$a]=$cls
  echo "  read: Advisor$a: ${shown:0:90}"
done < <(awk -F'|' -v s="$s" -v r="$r" -f "$here/gate-lib.awk" -f /dev/stdin "$V" <<'AWK'
  repo_hit($2, r) && !unclosed($3) && head_hit($3, s) {
    if (match($0,/\[by Advisor[0-9]+\]/)==0) next
    a=substr($0,RSTART+11,RLENGTH-12)
    v=$4; gsub(/^[ `*]+/,"",v)
    cls = landable($4) ? "YES" : (v ~ /^NO([^A-Za-z]|$)/ ? "NO" : "OTHER")
    printf "%s\t%s\t%s\n", a, cls, substr(v,1,200)
  }
AWK
)
yes=0; no=0; for a in "${!last[@]}"; do [ "${last[$a]}" = YES ] && yes=$((yes+1)); [ "${last[$a]}" = NO ] && no=$((no+1)); done
if [ "$yes" -ge 2 ] && [ "$no" = 0 ]; then echo "  security list: $yes advisors YES, no NO (newest per advisor)"; exit 0; fi
echo "$r ${s:0:8} NOT landed: security-list repo needs YES from two different advisors and no newest NO; found YES=$yes NO=$no"; exit 1
