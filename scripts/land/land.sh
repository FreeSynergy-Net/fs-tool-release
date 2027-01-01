#!/usr/bin/env bash
here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
# land.sh repo sha "note": ff main to sha only if ahead of main and every run at sha is success; writes PINS.md
O=FreeSynergy-Net; r=$1; s=$2
# 16.12. (strategy): land only on a row that PLAINLY says YES to land this head; the LAST row for repo+head decides. Checklist-only heads: ACK="sha8=checklist-only".
v=$(awk -F'|' -v s="$s" -v r="$r" '{h=$3; gsub(/^[ `*]+/,"",h)} index(h,s)==1 && $2 ~ ("(^|[^a-z0-9-])" r "([^a-z0-9-]|$)") {x=$4} END{print x}' ${FS_LAND_SCRATCH:-/srv/FreeSynergy/.scratch}/fable/release/VERDICTS-2026-12-09.md | cut -c1-300)
if [[ ";${ACK:-}" != *";${s:0:8}="* ]]; then
  grep -qiE '^[ *`]*YES\b.{0,60}\b(to land|land ff|to merge|to ff|create main)' <<<"$v" && ! grep -qiE 'not yet|no landing|landing waits|not to (land|merge)|do not (land|merge)|before landing|land( ff)? (only )?after' <<<"$v" || { echo "$r ${s:0:8} NOT landed: no plain YES-to-land row for this head: ${v:0:120}"; exit 1; }
fi
# 30.12. (strategy order after the shadow run; musts of the advisors): the NEWEST row of each advisor decides and it must be a landable YES, also in a repo that is not on the security list and also for an ACK head (the last row of the file alone let a later YES of one advisor hide the NO of another). Prints what blocks.
# 30.12. (advisor rows 14356): a head whose tree holds .fs/ci-patch.toml is a CI head, never a landing head (its CI twin or a later head lands); one read, fail closed: only a plain "Not Found" lets it pass.
cip=$(gh api "repos/$O/$r/contents/.fs/ci-patch.toml?ref=$s" --jq .name 2>&1); cip_rc=$?
if [ "$cip_rc" = 0 ]; then echo "$r ${s:0:8} NOT landed: the head holds .fs/ci-patch.toml (a CI head; land the head without it)"; exit 1; fi
grep -q "Not Found" <<<"$cip" || { echo "$r ${s:0:8} NOT landed: could not read .fs/ci-patch.toml of the head (fail closed): ${cip:0:100}"; exit 1; }
newno=$(unset NEWEST_NO_FILE; bash "$here/newest-no.sh" "$r" "$s")
[ -z "$newno" ] || { echo "$r ${s:0:8} NOT landed: $newno"; exit 1; }
# 29.12. (strategy): a repo on the security list lands only on YES rows of two different advisors and no newest NO (CHECKLIST-only heads keep the one row).
if [[ ";${ACK:-}" != *";${s:0:8}="* ]]; then bash "$here/land-security.sh" "$r" "$s" || exit 3; else bash "$here/land-security.sh" "$r" "$s" ack || exit 3; fi
# 29.12. (strategy): a ff of fs-tool-release main lands only as the FIRST open line of the one order list; the line carries ONE field "head <sha8 or longer>" that names the head to land (owners update it on every carry); the line is struck after the ff.
Q=${FS_LAND_SCRATCH:-/srv/FreeSynergy/.scratch}/TOOL-MAIN-QUEUE.md
if [ "$r" = "fs-tool-release" ]; then
  first=$(grep -nE '^[0-9]+\. ' "$Q" | grep -vE 'DONE|\(struck' | head -1)
  tok=$(grep -oE '\bhead [0-9a-f]{8,40}\b' <<<"$first" | head -1 | cut -d' ' -f2)
  if [ -z "$tok" ] || [[ "$s" != "$tok"* ]]; then echo "$r ${s:0:8} NOT landed: not the first open line of $Q (its field is 'head <sha>'); first open line: ${first:-none}"; exit 2; fi
fi
cmp=$(gh api repos/$O/$r/compare/main...$s --jq '"\(.status) \(.behind_by)"')
runs=$(gh run list -R $O/$r --commit "$s" --json workflowName,status,conclusion --jq '[.[]|"\(.workflowName)=\(if .status=="completed" then .conclusion else .status end)"]|join(" ")')
# 1.1.2027 (shadow, prints only, NEVER changes the exit): the carry proof of a rebased head. Needs CARRY_OLD (the earlier rowed sha), CARRY_REPO (a checkout holding both shas and origin/main), CARRY_ROWS_YES / CARRY_ROWS_NEEDED / CARRY_NEWEST_NO (0|1), FS_CARRY_BIN (fs-carry-proof); without them nothing is printed.
# The guarded files come from the security list of fs-tool-release MAIN (never from the checkout of the repo that is landed: it has none, and for fs-tool-release the candidate must not judge itself); the whole call is bounded by a timeout so the shadow can never block a landing.
if [ -n "${CARRY_OLD:-}" ] && [ -n "${FS_CARRY_BIN:-}" ] && [ -n "${CARRY_REPO:-}" ]; then
  green=0; if [ -n "$runs" ] && ! tr ' ' '\n' <<<"$runs" | grep -qv '=success$'; then green=1; fi
  carry_list=$(mktemp "${FS_LAND_SCRATCH:-/srv/FreeSynergy/.scratch}/carry-list.XXXXXX")
  if gh api "repos/$O/fs-tool-release/contents/data/security-list.toml?ref=main" --jq .content 2>/dev/null | base64 -d > "$carry_list" 2>/dev/null && [ -s "$carry_list" ]; then
    echo "carry-proof (shadow): $(timeout 60 "$FS_CARRY_BIN" --repo "$CARRY_REPO" --old "$CARRY_OLD" --new "$s" --main origin/main --rows-yes "${CARRY_ROWS_YES:-0}" --rows-needed "${CARRY_ROWS_NEEDED:-1}" --newest-no "${CARRY_NEWEST_NO:-0}" --runs-green "$green" --guarded-from "$carry_list" --guarded-repo "$r" 2>&1 || echo "NOT-CARRIED the fs-carry-proof call failed or timed out")"
  else
    echo "carry-proof (shadow): NOT-CARRIED the security list of fs-tool-release main could not be read"
  fi
  rm -f "$carry_list"
fi
if [ "$cmp" = "ahead 0" ] && [ -n "$runs" ] && ! tr ' ' '\n' <<<"$runs" | grep -qv '=success$'; then
  if ! cov=$(bash "$here/land-covered.sh" "$r" "$s" main 2>&1); then echo "$r ${s:0:8} NOT landed: coverage=failure"; echo "$cov"; exit 1; fi
  gh api -X PATCH repos/$O/$r/git/refs/heads/main -f sha="$s" -F force=false --jq .object.sha >/dev/null && { echo "$r LANDED $s"; if [ "$r" = "fs-tool-release" ]; then if n=$(grep -nE "^[0-9]+\. .*\bhead ${s:0:8}[0-9a-f]*\b" "$Q" | grep -vE 'DONE|\(struck' | head -1 | cut -d: -f1) && [ -n "$n" ]; then sed -i "${n}s/\$/  DONE $s/" "$Q"; echo "tool main free $s: message the owner of the next open line of $Q"; else echo "WARNING: landed, but the queue line of head ${s:0:8} is gone: strike by hand"; fi; fi; echo "$(date '+%d.%m. %H:%M') · $r · $s · $3 · Hand-ff C5 ($runs)" >> ${FS_LAND_SCRATCH:-/srv/FreeSynergy/.scratch}/sonnet/PINS.md; }
else echo "$r ${s:0:8} NOT landed: $cmp | $runs"; fi
