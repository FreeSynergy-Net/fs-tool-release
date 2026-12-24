#!/usr/bin/env bash
# Pattern: none (test). The reusable Windows gate (_windows-check.yml) and its caller example keep their rules: explicit runner (no *-latest),
# no moving internal ref (@main), same flags as check.yml, caller without secrets. Each rule has a counter-test on a mutated copy.
WF="$ROOT/.github/workflows/_windows-check.yml"
EX="$ROOT/examples/callers/windows.yml"
SA="$ROOT/actions/setup-rust/action.yml"
TW="$T/windows_check"; mkdir -p "$TW"

rules_ok() { # <workflow> <example>: 0 when every rule holds
  local wf=$1 ex=$2 sa=${3:-$SA} cwf cex
  cwf=$(grep -vE '^[[:space:]]*#' "$wf"); cex=$(grep -vE '^[[:space:]]*#' "$ex") # comments may name the forbidden words
  grep -q 'workflow_call:' "$wf" || return 1
  grep -qE 'runner: \{ type: string, default: windows-2022' "$wf" || return 1
  grep -qF 'runs-on: ${{ inputs.runner }}' "$wf" || return 1
  if grep -qE '[-]latest' <<< "$cwf$cex"; then return 1; fi
  if grep -qE 'uses:[[:space:]]*(FreeSynergy-Net|FreeSynergy)/fs-(tool-)?release/[^ ]*@main' <<< "$cwf$cex"; then return 1; fi
  grep -qF 'cargo fmt -p "$p" --check' "$wf" || return 1 # fmt runs per package (one rustfmt command line holds at most 32767 characters on Windows)
  grep -qF -- '-D warnings -A deprecated $CLIPPY_EXTRA' "$wf" || return 1
  grep -q -- '--locked' "$wf" || return 1
  grep -qF "git -C \"\$root\" ls-files -- Cargo.lock" "$wf" || return 1 # library mode: only without a tracked lock
  grep -qF 'LOCK_FLAG=--locked' "$wf" || return 1 # and a tracked lock or a program keeps --locked
  grep -qF '$LOCK_FLAG' "$wf" || return 1 # the cargo calls use the flag
  grep -q 'no-fail-fast' "$wf" || return 1
  grep -qE '_windows-check.yml@v[0-9]+\.[0-9]+\.[0-9]+' "$ex" || return 1
  if grep -q 'secrets:' <<< "$cex"; then return 1; fi
  grep -qE '^permissions:' "$wf" && grep -qF 'contents: read' "$wf" || return 1
  grep -qF 'Inputs are plain words' "$wf" && grep -qF '=~ ^windows-[0-9]+$' "$wf" || return 1
  grep -qE '^    timeout-minutes:' "$wf" || return 1 # on the job (4 spaces), not only the input line
  grep -qF 'cache: ${{ inputs.cache }}' "$wf" || return 1 # the input `cache` must reach setup-rust
  # no `${{ inputs.` inside a run block (a `run: |` line and the lines indented deeper than it)
  if awk '/^[[:space:]]+run: \|[[:space:]]*$/ { match($0, /^[[:space:]]+/); ind = RLENGTH; inrun = 1; next } inrun { match($0, /^[[:space:]]*/); if (RLENGTH <= ind && $0 !~ /^[[:space:]]*$/) inrun = 0 } inrun && /\$\{\{ *inputs\./ { bad = 1 } /^[[:space:]]+run: [^|]/ && /\$\{\{ *inputs\./ { bad = 1 } END { exit bad ? 0 : 1 }' <<< "$cwf"; then return 1; fi
  grep -qF "if: inputs.cache != 'false'" "$sa" || return 1 # setup-rust: the input really skips the cache step
  grep -qF "cache: \${{ github.event_name != 'workflow_dispatch' || inputs.cache }}" "$ex" || return 1 # the caller passes `cache` on
  grep -qE '^    inputs:' "$ex" && grep -qE '^      cache: \{ type: boolean' "$ex" || return 1 # workflow_dispatch offers `cache`
  return 0
}
if rules_ok "$WF" "$EX"; then pass "windows_check: real files keep every rule"; else fail "windows_check: real files break a rule"; fi

mutant() { # <name> <sed expression> <wf|ex|sa>: the mutated file must break a rule
  local f="$TW/$1.yml" wf=$WF ex=$EX sa=$SA
  case $3 in
    ex) sed -E "$2" "$EX" > "$f"; ex=$f ;;
    sa) sed -E "$2" "$SA" > "$f"; sa=$f ;;
    *) sed -E "$2" "$WF" > "$f"; wf=$f ;;
  esac
  if rules_ok "$wf" "$ex" "$sa"; then fail "windows_check: mutant '$1' stays green"; else pass "windows_check: mutant '$1' is red"; fi
}
mutant runner-latest 's/windows-2022/windows-latest/' wf
# any pinned SHA (a pin round moves it; a fixed SHA here made the mutant a no-op after every round)
mutant moving-ref 's#setup-rust@[0-9a-f]{7,40}#setup-rust@main#' wf
mutant no-locked 's/--locked//g' wf
mutant lib-mode-always 's/git -C "\$root" ls-files -- Cargo.lock/true/' wf
mutant flag-unused 's/\$LOCK_FLAG//g' wf
mutant caller-main 's#@v0\.0\.11#@main#' ex
mutant caller-secrets 's#^permissions:#secrets: inherit\npermissions:#' ex
mutant no-permissions 's/^permissions:/xpermissions:/' wf
mutant no-check-step 's/Inputs are plain words/Inputs/' wf
mutant no-runner-check 's/\^windows-\[0-9\]\+\$/^windows.*$/' wf
mutant no-timeout 's/^([[:space:]]+)timeout-minutes:/\1xtimeout:/' wf
mutant inputs-in-run 's#^( +)set -euo pipefail#\1set -euo pipefail ${{ inputs.packages }}#' wf
mutant cache-no-effect 's/cache: \$\{\{ inputs\.cache \}\}/cache: true/' wf
mutant job-timeout-gone '/^    timeout-minutes:/d' wf
mutant inputs-in-oneline-run 's#cargo fmt -p "\$p" --check \|\|#cargo fmt -p "$p" --check ${{ inputs.packages }} ||#' wf
mutant fmt-whole-workspace 's#cargo fmt -p "\$p" --check#cargo fmt --check#' wf
mutant setup-rust-if-gone "/^    - if: inputs.cache != 'false'/d" sa
mutant caller-no-cache 's#^      cache: \$\{\{.*$#      x: 1#' ex
mutant caller-no-dispatch-input '/^      cache: \{ type: boolean/d' ex

# data mode (scaffold.toml, no Cargo.toml): the step exists, and fmt/clippy/test/lock/setup-rust are skipped by it (never silently: the step says "windows-skipped")
dm_ok() { local wf=$1; grep -q 'id: datamode' "$wf" && grep -q 'windows-skipped:' "$wf" && [ "$(grep -c "steps.datamode.outputs.data != 'true'" "$wf")" -ge 5 ]; }
if dm_ok "$WF"; then pass "windows_check: data mode skips the Cargo steps, said out loud"; else fail "windows_check: data mode missing or incomplete"; fi
sed -E "s/^( +)- if: steps\.datamode\.outputs\.data != 'true'/\1- if: true/" "$WF" > "$TW/no-skip.yml"
if dm_ok "$TW/no-skip.yml"; then fail "windows_check: mutant 'data-no-skip' stays green"; else pass "windows_check: mutant 'data-no-skip' is red"; fi

# mutant: the guard "tracked Rust files = red" removed must be red; umlaut file names must not be a false red (core.quotePath=false)
dm_guard_ok() { grep -q 'Rust files are tracked' "$1"; }
if dm_guard_ok "$WF"; then pass "windows_check: data mode keeps the tracked-Rust-files guard"; else fail "windows_check: data mode lost the tracked-Rust-files guard"; fi
grep -v 'Rust files are tracked' "$WF" > "$TW/no-guard.yml"
if dm_guard_ok "$TW/no-guard.yml"; then fail "windows_check: mutant 'data-no-rust-guard' stays green"; else pass "windows_check: mutant 'data-no-rust-guard' is red"; fi
dm_quote_ok() { [ "$(grep -c 'core.quotePath=false' "$1")" -ge 2 ]; }
if dm_quote_ok "$WF"; then pass "windows_check: data mode lists paths unquoted (umlaut names)"; else fail "windows_check: data mode quotes non-ASCII paths (false red)"; fi
sed 's/-c core.quotePath=false //' "$WF" > "$TW/quoted.yml"
if dm_quote_ok "$TW/quoted.yml"; then fail "windows_check: mutant 'data-quoted-paths' stays green"; else pass "windows_check: mutant 'data-quoted-paths' is red"; fi
# behaviour: the extracted step accepts an umlaut file name and rejects a Rust file
T2="$TW/umlaut"; rm -rf "$T2"; mkdir -p "$T2"
python3 -I -c "
import yaml,sys
d=yaml.safe_load(open(sys.argv[1]))
print([s for s in d['jobs']['windows']['steps'] if s.get('id')=='datamode'][0]['run'])" "$WF" > "$TW/dm-step.sh"
( cd "$T2" && git init -q . && touch scaffold.toml "Übersicht.md" && git add -A && GITHUB_OUTPUT="$T2/out" bash "$TW/dm-step.sh" >/dev/null 2>&1 ) && grep -q 'data=true' "$T2/out" && pass "windows_check: data mode accepts an umlaut file name" || fail "windows_check: data mode rejects an umlaut file name (false red)"
( cd "$T2" && touch lib.rs && git add -A && GITHUB_OUTPUT="$T2/out2" bash "$TW/dm-step.sh" >/dev/null 2>&1 ) && fail "windows_check: data mode accepts a tracked Rust file" || pass "windows_check: data mode rejects a tracked Rust file"

# set mode (packaging/sets.list, no scaffold.toml, no Cargo.toml): the same path as data mode, so a set repository needs no hand-written windows job
sm_ok() { grep -qF '[ -f packaging/sets.list ]' "$1" && grep -qF 'packaging/sets.list present' "$1"; }
if sm_ok "$WF"; then pass "windows_check: set mode (packaging/sets.list) takes the data mode path"; else fail "windows_check: set mode missing"; fi
sed -E 's#\|\| \[ -f packaging/sets.list \]##' "$WF" > "$TW/no-set-mode.yml"
if sm_ok "$TW/no-set-mode.yml"; then fail "windows_check: mutant 'no-set-mode' stays green"; else pass "windows_check: mutant 'no-set-mode' is red"; fi

# behaviour of the fmt step (os error 206 on a big repo): per package, every package runs, one red package fails the job, an empty list fails
python3 -I -c "
import yaml,sys
d=yaml.safe_load(open(sys.argv[1]))
print([s for s in d['jobs']['windows']['steps'] if s.get('id')=='fmt'][0]['run'])" "$WF" > "$TW/fmt-step.sh"
FB="$TW/fakebin"; rm -rf "$FB"; mkdir -p "$FB"
cat > "$FB/cargo" <<'FAKE'
#!/usr/bin/env bash
case "$1" in
  metadata) printf '{"packages":[%s],"workspace_members":[]}\n' "$FAKE_PACKAGES" ;;
  fmt) echo "fmt $3" >> "$FAKE_LOG"; [ "${FAKE_RED:-}" != "$3" ] ;;
esac
FAKE
chmod +x "$FB/cargo"
pk() { printf '{"name":"%s","version":"0.1.0","id":"x","targets":[{"kind":["lib"],"name":"%s"}]}' "$1" "$1"; }
fmt_run() { # <packages json> <red package or empty>: the exit code of the step, log in $TW/fmt.log
  : > "$TW/fmt.log"
  PATH="$FB:$PATH" FAKE_LOG="$TW/fmt.log" FAKE_PACKAGES="$1" FAKE_RED="$2" bash "$TW/fmt-step.sh" >/dev/null 2>&1
}
if fmt_run "$(pk a),$(pk b)" "" && [ "$(wc -l < "$TW/fmt.log")" -eq 2 ]; then pass "windows_check: fmt checks every package one by one"; else fail "windows_check: fmt did not check every package"; fi
if fmt_run "$(pk a),$(pk b),$(pk c)" "a"; then fail "windows_check: a red package does not fail the fmt step"; else
  [ "$(wc -l < "$TW/fmt.log")" -eq 3 ] && pass "windows_check: a red package fails the fmt step after all packages ran" || fail "windows_check: a red package stopped the other packages"; fi
if fmt_run "" ""; then fail "windows_check: an empty package list passes the fmt step"; else pass "windows_check: an empty package list fails the fmt step"; fi
