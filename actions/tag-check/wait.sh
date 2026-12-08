#!/usr/bin/env bash
# Pattern: Specification - one rule says whether a tag may be released: the newest check.yml run of exactly this tag push is green.
# Only that run counts (push, head_branch = tag, head_sha = tagged commit; the list shows its latest attempt): it runs the `release` test profile,
# a branch or main run of the same commit does not. Missing, running or API error: wait; any other end: no release. Check re-run green: re-run this job.
set -euo pipefail
: "${GITHUB_REPOSITORY:?}" "${GITHUB_SHA:?}" "${TAG:?}"
die() { echo "::error::tag-check: $*"; exit 1; }
if [ "${GITHUB_REF_TYPE:-}" != tag ]; then
  [ "${DRY_RUN:-false}" != true ] || { echo "tag-check: dry-run outside a tag run, nothing is published"; exit 0; }
  die "not a tag run: only the run of the pushed tag may publish"
fi
[ "$TAG" = "${GITHUB_REF_NAME:-}" ] || die "tag $TAG is released from the run of ${GITHUB_REF_NAME:-nothing}"
export TAG GITHUB_SHA
pick='[.workflow_runs[] | select(.event == "push" and .head_branch == env.TAG and .head_sha == env.GITHUB_SHA)]
  | max_by(.run_number) | if . == null then "missing" elif .status != "completed" then "open" else .conclusion // "unknown" end'
while (( SECONDS < ${WAIT_SECONDS:-3600} )); do
  # a branch of the same name has runs with the same head_branch: refuse; asked in every round, before a green run counts
  branch=$(gh api "repos/$GITHUB_REPOSITORY/git/matching-refs/heads/$TAG" --jq 'any(.[]; .ref == "refs/heads/" + env.TAG)') || branch=api-error
  [ "$branch" != true ] || die "a branch named $TAG exists, its check run cannot be told from the tag's - delete the branch"
  state=$(gh api -X GET "repos/$GITHUB_REPOSITORY/actions/workflows/check.yml/runs" -f event=push -f branch="$TAG" -f head_sha="$GITHUB_SHA" -f per_page=100 --jq "$pick") || state=api-error
  [ "$branch" = false ] || state=api-error
  case "$state" in
    success) echo "tag-check: check.yml of tag $TAG is green"; exit 0 ;;
    missing | open | api-error | "") echo "tag-check: check.yml of $TAG: ${state:-empty answer}, waiting"; sleep "${PAUSE_SECONDS:-30}" ;;
    *) die "check.yml of tag $TAG ended with '$state' - no release" ;;
  esac
done
die "no green check.yml run of tag $TAG for $GITHUB_SHA within the wait - no release (the repo needs .github/workflows/check.yml that runs on tag pushes)"
