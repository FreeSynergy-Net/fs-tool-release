#!/usr/bin/env bash
# Fake `gh` for the tests: answers from files in $FAKE_DIR and logs every call. Never talks to GitHub.
d="$FAKE_DIR"
echo "gh $*" >> "$d/calls.log"
repo=""
args=("$@")
for ((i = 0; i < ${#args[@]}; i++)); do [ "${args[$i]}" = "--repo" ] && repo="${args[$((i + 1))]}"; done
key="${repo//\//_}"
case "$1 $2" in
  "run list")
    f="$d/runs-$key.json"
    if [ -d "$f.seq" ] && [ -n "$(ls "$f.seq")" ]; then
      n="$(ls "$f.seq" | sort | head -1)"
      text="$(cat "$f.seq/$n")"
      [ "$(ls "$f.seq" | wc -l)" -gt 1 ] && rm "$f.seq/$n"
    else
      text="$(cat "$f" 2>/dev/null || echo '[]')"
    fi
    main="$(git --git-dir="$FAKE_CAT_ORIGIN" rev-parse main 2>/dev/null)"
    printf '%s\n' "${text//@MAIN@/$main}" ;;
  "run view") cat "$d/log-$3.txt" 2>/dev/null || echo "no log" ;;
  "run rerun")
    f="$d/runs-$key.json"
    [ -f "$f.rerun" ] && cp "$f.rerun" "$f" && rm -rf "$f.seq" ;;
  "release view")
    f="$d/release-$key-$3.json"
    if [ -f "$f" ]; then cat "$f"; else echo "release not found" >&2; exit 1; fi ;;
  "release edit")
    f="$d/release-$key-$3.json"
    if [[ " $* " == *" --prerelease "* ]]; then echo '{"isDraft":false,"isPrerelease":true}' > "$f"; else echo '{"isDraft":false,"isPrerelease":false}' > "$f"; fi ;;
  "workflow run")
    echo "https://github.com/FreeSynergy-Net/fs-crates/actions/runs/500"
    if [ -f "$d/index-enters" ]; then while read -r c v; do echo "[{\"name\":\"$c-$v.crate\"}]" > "$d/served-$c"; done < "$d/index-enters"; fi ;;
  "api repos/FreeSynergy-Net/fs-crates/contents/allowed-sources.txt") cat "$d/allow.txt" 2>/dev/null || echo "# empty" ;;
  "api repos/FreeSynergy-Net/fs-crates/contents/crates/"*)
    c="${2##*/}"; c="${c%%\?*}"
    if [ -f "$d/served-$c" ]; then cat "$d/served-$c"; else echo "gh: Not Found (HTTP 404)" >&2; exit 1; fi ;;
  "api repos/FreeSynergy-Net/fs-crates/contents/"[0-9a-z]*"/"*)
    # the sparse index file of a crate: `<a>/<b>/<name>?ref=main` (or 1/x, 2/xx, 3/a/xxx), answered from $d/index-<name> (404 when absent)
    n="${2##*/}"; n="${n%%\?*}"
    if [ -f "$d/index-$n" ]; then cat "$d/index-$n"; else echo "gh: Not Found (HTTP 404)" >&2; exit 1; fi ;;
  "api repos/FreeSynergy-Net/fs-crates/actions/runs/500")
    if [ -f "$d/run-500.first" ]; then cat "$d/run-500.first"; rm "$d/run-500.first"; exit 0; fi
    cat "$d/run-500.json" 2>/dev/null || echo '{"status":"completed","conclusion":"success"}' ;;
  "api -X")
    # PATCH repos/<slug> -f default_branch=<name>: the default branch of the fake repo changes
    [ -f "$d/patch-refused" ] && { echo "HTTP 403" >&2; exit 1; }
    [ -f "$d/patch-noop" ] && exit 0
    for a in "$@"; do case "$a" in default_branch=*) echo "${a#default_branch=}" > "$d/default-branch" ;; esac; done ;;
  "api repos/FreeSynergy-Net/fs-demo")
    if [[ " $* " == *default_branch* ]]; then [ -f "$d/default-read-fails" ] && { echo "HTTP 502" >&2; exit 1; }; cat "$d/default-branch" 2>/dev/null || echo main; else cat "$d/repo-facts" 2>/dev/null || echo "4242 false false FreeSynergy-Net"; fi ;;
  "api repos/FreeSynergy-Net/fs-demo/rules/branches/main") cat "$d/rules" 2>/dev/null || echo "non_fast_forward deletion required_status_checks" ;;
  "api repos/"*"/actions/runs/"*"/jobs"*)
    id="${2#*/actions/runs/}"; id="${id%%/*}"
    cat "$d/jobs-$id.txt" 2>/dev/null || echo 0 ;;
  *) echo "fake gh: not expected: $*" >&2; exit 2 ;;
esac
