#!/usr/bin/env bash
# Pattern: none (test). Every action file that calls taiki-e/install-action runs the ensure-unzip step BEFORE it (the Windows runner
# has no unzip in Git-Bash: fs-kernel-starter 0.0.21 release / windows, run 48527936517). A mutant without the step must go red.
# Second part: the script builds a working unzip stand-in from a (stub) 7z.
EU="$T/ensure_unzip"; mkdir -p "$EU"
STEP='ensure-unzip/ensure-unzip.sh'

prepared_ok() { # <file>: every install-action line has the step somewhere above it
  local f=$1 n_inst n_step
  n_inst=$(grep -cE '^[[:space:]]*-[[:space:]]+uses:[[:space:]]*taiki-e/install-action@' "$f" || true)
  n_step=$(grep -cF "$STEP" "$f" || true)
  [[ "$n_inst" -gt 0 && "$n_step" -ge "$n_inst" ]] || return 1
  awk -v s="$STEP" 'index($0, s) { seen++ } /uses:[[:space:]]*taiki-e\/install-action@/ { if (seen < ++need) bad = 1 } END { exit bad }' "$f"
}
all_ok() { # 0 when every action using install-action is prepared
  local f found=0
  for f in "$ROOT"/actions/*/action.yml; do
    grep -qE 'uses:[[:space:]]*taiki-e/install-action@' "$f" || continue
    found=1; prepared_ok "$f" || { echo "not prepared: $f" >&2; return 1; }
  done
  [[ $found -eq 1 ]]
}
if all_ok; then pass "ensure_unzip: every action with install-action runs the unzip step first"; else fail "ensure_unzip: an action calls install-action without the unzip step"; fi

mut="$EU/gates.yml"; grep -vF "$STEP" "$ROOT/actions/gates/action.yml" > "$mut"
if prepared_ok "$mut"; then fail "ensure_unzip: mutant without the step stayed green"; else pass "ensure_unzip: mutant without the step is red"; fi

# the script: Windows runner without unzip, with a stub 7z on PATH -> shim that calls 7z with the archive and the target dir
sb="$EU/sb"; mkdir -p "$sb/bin" "$sb/tmp"
for t in bash mkdir cat chmod; do ln -sf "$(command -v "$t")" "$sb/bin/$t"; done
printf '#!/usr/bin/env bash\necho "$@" > "%s/7z.args"\n' "$sb" > "$sb/bin/7z"; chmod +x "$sb/bin/7z"
if (cd "$sb" && env -i PATH="$sb/bin" RUNNER_OS=Windows RUNNER_TEMP="$sb/tmp" GITHUB_PATH="$sb/path" "$sb/bin/bash" "$ROOT/actions/ensure-unzip/ensure-unzip.sh" >/dev/null 2>&1) \
   && (cd "$sb" && env -i PATH="$sb/bin" "$sb/tmp/fs-unzip-shim/unzip" -q tmp >/dev/null 2>&1) \
   && grep -qF -- 'tmp' "$sb/7z.args" && grep -qF -- '-o.' "$sb/7z.args" && grep -qF "fs-unzip-shim" "$sb/path"; then
  pass "ensure_unzip: script builds a unzip stand-in that calls 7z"
else fail "ensure_unzip: script did not build a working unzip stand-in"; fi
if (cd "$sb" && env -i PATH="$sb/bin" RUNNER_OS=Linux "$sb/bin/bash" "$ROOT/actions/ensure-unzip/ensure-unzip.sh" >/dev/null 2>&1); then pass "ensure_unzip: no-op off Windows"; else fail "ensure_unzip: failed off Windows"; fi
