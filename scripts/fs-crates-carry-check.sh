#!/usr/bin/env bash
# The standing carry check of the fs-crates carrier (ruling "standing carry rule for the fs-crates carrier", 24.12.2026; conditions J1-J7). READ ONLY.
# A head that was rowed YES may land after a rebase onto a newer main WITHOUT new advisor rows only when this command ends with RESULT=GREEN (rc 0). The strategy session greps the
# full new head and new base in the kept output and names the sha256 of THIS file in its land note: any change of this file or of data/fs-crates-entry-paths.regex voids the rule until
# it is rowed again (two rows). Fail closed: only exit 0 passes; any error, unknown option or unexpected state is red.
#   scripts/fs-crates-carry-check.sh <repo dir> <rowed base> <rowed head> <new base> <new head>     (full 40-hex shas)
# The output is also kept in $CARRY_OUT_DIR/carry-check-<new head>.log (default: the current folder).
set -uo pipefail
done=""; rc=0
trap 'rc=$?; [ -n "$done" ] || { echo "RESULT=RED (aborted, rc=$rc)"; }' EXIT
red() { echo "RESULT=RED"; done=1; exit 1; }
[ $# -eq 5 ] || { echo "usage: $0 <repo dir> <rowed base> <rowed head> <new base> <new head>" >&2; done=1; exit 2; }
repo=$1; rb=$2; rh=$3; nb=$4; nh=$5
for s in "$rb" "$rh" "$nb" "$nh"; do [[ $s =~ ^[0-9a-f]{40}$ ]] || { echo "carry-check: not a full 40-hex sha: $s" >&2; done=1; exit 2; }; done
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
regex_file="$here/../data/fs-crates-entry-paths.regex"
[ -f "$regex_file" ] || { echo "RESULT=RED (the path regex data file is missing: $regex_file)"; done=1; exit 1; }
remote_file="$here/../data/fs-crates-carry-remote.txt"
[ -f "$remote_file" ] || { echo "RESULT=RED (the remote data file is missing: $remote_file)"; done=1; exit 1; }
remote_url="$(sed -n '1p' "$remote_file")"
case "$remote_url" in https://*|file://*) ;; *) echo "RESULT=RED (the remote data file names no URL)"; done=1; exit 1 ;; esac
entry_re="$(sed -n '1p' "$regex_file")"
[ -n "$entry_re" ] || { echo "RESULT=RED (the path regex is empty)"; done=1; exit 1; }
out="${CARRY_OUT_DIR:-.}/carry-check-$nh.log"
body() {
# every git call: no replace objects, no system/global config, no GIT_CONFIG_COUNT/PARAMETERS from the caller (the clone's own config is refused below where it matters)
  g() { env -u GIT_CONFIG_COUNT -u GIT_CONFIG_PARAMETERS GIT_NO_REPLACE_OBJECTS=1 GIT_CONFIG_NOSYSTEM=1 GIT_CONFIG_GLOBAL=/dev/null git --no-replace-objects -C "$repo" "$@"; }
  trap 'rc=$?; [ -n "$done" ] || { echo "RESULT=RED (aborted, rc=$rc)"; }' EXIT
  bad=0
  fail() { echo "FAIL $*"; bad=1; }
  ok() { echo "ok   $*"; }
  echo "carry-check: output kept at $out"
  echo "carry-check: script sha256 $(sha256sum "$here/$(basename "${BASH_SOURCE[0]}")" | cut -d' ' -f1), regex sha256 $(sha256sum "$regex_file" | cut -d' ' -f1), remote sha256 $(sha256sum "$remote_file" | cut -d' ' -f1)"
  echo "carry-check: J1 remote (data): $remote_url"
  echo "carry-check: repo=$repo rowed=$rb..$rh new=$nb..$nh"
  if g config --local --get-regexp '^url\..*\.(push)?insteadof$' >/dev/null 2>&1; then fail "M3 the clone config has a url insteadOf (it could redirect a URL): $(g config --local --get-regexp '^url\..*\.(push)?insteadof$' | tr '\n' ' ')"; fi
  if [ -n "$(g for-each-ref refs/replace)" ]; then fail "M4 the clone has refs/replace/* (they change what the checks see)"; fi
  if [ -e "$(g rev-parse --git-path info/grafts)" ]; then fail "M4 the clone has info/grafts"; fi
  if [ "$(g rev-parse --is-shallow-repository)" != false ]; then fail "M4 the clone is shallow (or not readable as a repository)"; fi
  for s in "$rb" "$rh" "$nb" "$nh"; do g cat-file -e "$s^{commit}" 2>/dev/null || fail "commit $s is not in the repo"; done
  [ "$bad" = 0 ] || red
  # J1: the new base is GitHub main AT CHECK TIME
  clean_dir="$(mktemp -d)" || red
  clean_git() { ( cd "$clean_dir" && env -i PATH="$PATH" HOME="$clean_dir" GIT_CONFIG_NOSYSTEM=1 GIT_CONFIG_GLOBAL=/dev/null git "$@" ); }
  if [ "$(clean_git ls-remote --get-url "$remote_url")" != "$remote_url" ]; then fail "M3 the URL $remote_url is rewritten by a git configuration"; fi
  remote_main="$(clean_git ls-remote "$remote_url" refs/heads/main | cut -f1)"
  rm -rf "$clean_dir"
  echo "     GitHub main at check time (ls-remote $remote_url refs/heads/main): $remote_main"
  if [ "$remote_main" = "$nb" ]; then ok "J1 the new base $nb is GitHub main at check time"; else fail "J1 the new base is not GitHub main ($remote_main): rebase and check again"; fi
  # 1. same patches
  n_old="$(g rev-list --count "$rb..$rh")"; n_new="$(g rev-list --count "$nb..$nh")"
  rd="$(g range-diff --no-ext-diff --no-textconv "$rb..$rh" "$nb..$nh" 2>&1)"
  printf '%s\n' "$rd" | sed 's/^/     /'
  if [ "$n_old" = "$n_new" ] && [ "$n_old" -gt 0 ] && [ "$(printf '%s\n' "$rd" | grep -c '^[0-9]*:  [0-9a-f]* = ')" = "$n_old" ]; then ok "1 range-diff is = for all $n_old commits"; else fail "1 range-diff is not = for every commit ($n_old old, $n_new new)"; fi
  # 2. same change
  if [ "$(g diff --no-ext-diff --no-textconv "$rb" "$rh" | sha256sum | cut -d' ' -f1)" = "$(g diff --no-ext-diff --no-textconv "$nb" "$nh" | sha256sum | cut -d' ' -f1)" ]; then ok "2 git diff $rb $rh and git diff $nb $nh are byte-equal"; else fail "2 the two diffs differ"; fi
  # 3. only index runs in between
  g merge-base --is-ancestor "$rb" "$nb" || fail "3 the rowed base is not an ancestor of the new base"
  ident_name="$(g show --no-ext-diff --no-textconv "$nb:.github/workflows/index.yml" | sed -n 's/^ *git config user\.name //p' | sort -u)"
  ident_mail="$(g show --no-ext-diff --no-textconv "$nb:.github/workflows/index.yml" | sed -n 's/^ *git config user\.email //p' | sort -u)"
  if [ "$(printf '%s\n' "$ident_name" | grep -c .)" = 1 ] && [ "$(printf '%s\n' "$ident_mail" | grep -c .)" = 1 ]; then ok "3 index writer identity from the index workflow of the new base: $ident_name <$ident_mail>"; else fail "3 the index workflow of the new base names no single identity"; fi
  mid="$(g rev-list --reverse "$rb..$nb")"; n_mid=0
  for c in $mid; do
    n_mid=$((n_mid+1))
    an="$(g show -s --no-ext-diff --no-textconv --format=%an "$c")"; ae="$(g show -s --no-ext-diff --no-textconv --format=%ae "$c")"; cn="$(g show -s --no-ext-diff --no-textconv --format=%cn "$c")"; ce="$(g show -s --no-ext-diff --no-textconv --format=%ce "$c")"; sj="$(g show -s --no-ext-diff --no-textconv --format=%s "$c")"
    { [ "$an" = "$ident_name" ] && [ "$ae" = "$ident_mail" ] && [ "$cn" = "$ident_name" ] && [ "$ce" = "$ident_mail" ]; } || fail "3a $c author/committer is $an <$ae> / $cn <$ce>"
    case "$sj" in 'Updating crate `'*) ;; *) fail "3b $c title is not 'Updating crate ...': $sj" ;; esac
    paths="$(g diff --no-ext-diff --no-textconv --name-only "$c^" "$c")"
    [ -n "$paths" ] || fail "3c $c changes no file"
    stray="$(printf '%s\n' "$paths" | grep -Ev -e "$entry_re" || true)"
    [ -z "$stray" ] || fail "J2 $c touches a path outside the entry regex: $(printf '%s' "$stray" | tr '\n' ' ')"
    entries="$(printf '%s\n' "$paths" | grep -Ev '^crates/' || true)"
    crate_files="$(printf '%s\n' "$paths" | grep -E '^crates/' || true)"
    line="$(g diff --no-ext-diff --no-textconv "$c^" "$c" -- "$entries" 2>/dev/null | sed -n 's/^+\([^+].*\)$/\1/p' | tail -n1)"
    cname="$(printf '%s' "$line" | sed -n 's/^{"name":"\([^"]*\)".*/\1/p')"; cvers="$(printf '%s' "$line" | sed -n 's/^{"name":"[^"]*","vers":"\([^"]*\)".*/\1/p')"
    if [ -z "$cname" ] || [ -z "$cvers" ]; then fail "K1 $c: the changed entry line names no crate and version"; else
      case ${#cname} in 1) want="1/$cname" ;; 2) want="2/$cname" ;; 3) want="3/${cname:0:1}/$cname" ;; *) want="${cname:0:2}/${cname:2:2}/$cname" ;; esac
      [ "$entries" = "$want" ] || fail "K1 $c: the entry file is $entries, the crate $cname has $want"
      case "$sj" in "Updating crate \`$cname#"*) ;; *) fail "K1 $c: the title does not name the crate $cname" ;; esac
      if [ -n "$crate_files" ] && [ "$crate_files" != "crates/$cname/$cname-$cvers.crate" ]; then fail "K1 $c: the crate file is $crate_files, expected crates/$cname/$cname-$cvers.crate"; fi
    fi
    if [ "$(printf '%s\n' "$entries" | grep -c .)" != 1 ]; then fail "P1b $c changes $(printf '%s\n' "$entries" | grep -c .) index entry files (exactly one is allowed)"; else
      ns="$(g diff --no-ext-diff --no-textconv --numstat "$c^" "$c" -- "$entries" | cut -f1,2)"
      if [ "$ns" = "1	0" ]; then
        added="$(g diff --no-ext-diff --no-textconv "$c^" "$c" -- "$entries" | sed -n 's/^+\([^+].*\)$/\1/p')"
        [ "$(g show --no-ext-diff --no-textconv "$c:$entries" | tail -n1)" = "$added" ] || fail "P1b $c: the added line of $entries is not its last line (not an append)"
      elif [ "$ns" = "1	1" ]; then
        a="$(g diff --no-ext-diff --no-textconv "$c^" "$c" -- "$entries" | sed -n 's/^-\([^-].*\)$/\1/p' | sed 's/"yanked":[a-z]*/"yanked":X/')"
        b="$(g diff --no-ext-diff --no-textconv "$c^" "$c" -- "$entries" | sed -n 's/^+\([^+].*\)$/\1/p' | sed 's/"yanked":[a-z]*/"yanked":X/')"
        [ -n "$a" ] && [ "$a" = "$b" ] || fail "P1b $c: the one changed line of $entries differs in more than \"yanked\""
      else fail "P1b $c: $entries changed by $ns (only one appended line, or one line with only yanked flipped)"; fi
    fi
    if g diff --no-ext-diff --no-textconv --name-status "$c^" "$c" -- crates/ | grep -qv '^A'; then fail "P1b $c: a .crate file is changed or deleted, not only added"; fi
    [ "$(g rev-list --parents -n1 "$c" | wc -w)" = 2 ] || fail "4 $c is a merge or a root commit"
    echo "     index commit $c: $sj"
    echo "       author: $an <$ae>  committer: $cn <$ce>"
    g diff --no-ext-diff --no-textconv --stat "$c^" "$c" | sed 's/^/       /'
  done
  [ "$n_mid" -gt 0 ] || echo "     no commit between the bases (main did not move)"
  [ -z "$(g rev-list --merges "$rb..$rh" "$nb..$nh")" ] || fail "4 a merge commit is in a range"
  [ "$bad" = 0 ] || red
  ok "3 $n_mid index commits between the bases, each by the index writer, titled Updating crate, touching only entry paths (one entry file, one appended line or a yanked flip)"
  ok "4 no merge commit in either range"
  echo "RESULT=GREEN new head $nh on new base $nb carries rowed head $rh on rowed base $rb; index commits: $n_mid"
  done=1
  exit 0
}
( body ) >"$out" 2>&1; rc=$?
cat "$out"; done=1; exit "$rc"
