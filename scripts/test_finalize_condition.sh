#!/usr/bin/env bash
# Self test of the finalize condition (release.yml), the package selection of _release-finalize.yml and actions/draft-release/extra-targets.sh.
# 1. The REAL `if:` of the job finalize is translated into bash (only the few GitHub expression forms it uses; anything left over = red) and evaluated on a table of cases
#    (red/skipped additional target runs finalize; signing-check or linux red/cancelled, linux skipped, library, cancelled run, plan red do not).
# 2. Mutants of the condition (`!cancelled()` removed or `always()`, library check removed, `&&` -> `||`, linux or signing guard removed) must change a table result.
# 3. The select-dist block is EVALUATED (if: + pattern: of each step against EXTRA_TARGETS cases), fail closed on an empty input.
# 4. The probe carries the same `if:` and the same select-dist block as the real files; the notes section names the real result of each target.
#   bash scripts/test_finalize_condition.sh
set -uo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"; root="$(cd "$here/.." && pwd)"
fails=0; ok() { echo "ok   $1"; }; bad() { echo "FAIL $1"; fails=$((fails + 1)); }
rel="$root/.github/workflows/release.yml"; probe="$root/.github/workflows/win-finalize-probe.yml"; fwf="$root/.github/workflows/_release-finalize.yml"
block() { awk -v j="$2" '$0 ~ "^  "j":$" {f=1; next} f && /^  [a-z-]+:/ {exit} f' "$1"; }
ifline() { block "$1" "$2" | grep -m1 '^    if:'; }
fin=$(block "$rel" finalize)
grep -q "needs:.*signing-check, linux, windows, macos, flatpak, container, mobile" <<<"$fin" && ok "finalize still waits for every target" || bad "finalize needs changed"
grep -q "extra-targets: windows=\${{ needs.windows.result }} macos=\${{ needs.macos.result }} flatpak=\${{ needs.flatpak.result }} container=\${{ needs.container.result }} mobile=\${{ needs.mobile.result }}" <<<"$fin" && ok "finalize gets the results of all five targets" || bad "extra-targets not wired"
block "$rel" publish | grep -q "needs.finalize.result == 'success'" && ok "publish still needs finalize success" || bad "publish condition changed"

# --- evaluator: GitHub expression (the forms of this one condition) -> bash
declare -A R; PLAN_LIB=false; HAS_LINUX=true; HAS_WIN=true; CANC=0
cancelled() { [ "$CANC" = 1 ]; }
always() { true; }
inlist() { local x; for x in failure cancelled; do [ "$1" = "$x" ] && return 0; done; return 1; }
anyres() { local k; for k in "${!R[@]}"; do [ "${R[$k]}" = "$1" ] && return 0; done; return 1; }
translate() {
  local e=$1
  e=${e#*if: \$\{\{ }; e=${e% \}\}}
  e=$(sed -E \
    -e "s/contains\(fromJSON\('\[\"failure\",\"cancelled\"\]'\), needs\.([a-z-]+)\.result\)/inlist \"\${R[\1]}\"/g" \
    -e "s/contains\(needs\.\*\.result, '([a-z]+)'\)/anyres \1/g" \
    -e "s/needs\.([a-z-]+)\.result == '([a-z]+)'/[ \"\${R[\1]}\" = \2 ]/g" \
    -e "s/needs\.([a-z-]+)\.result != '([a-z]+)'/[ \"\${R[\1]}\" != \2 ]/g" \
    -e "s/fromJSON\(needs\.plan\.outputs\.plan\)\.library/[ \"\$PLAN_LIB\" = true ]/g" \
    -e "s/fromJSON\(needs\.plan\.outputs\.plan\)\.has_linux/[ \"\$HAS_LINUX\" = true ]/g" \
    -e "s/fromJSON\(needs\.plan\.outputs\.plan\)\.has_windows/[ \"\$HAS_WIN\" = true ]/g" \
    -e 's/!cancelled\(\)/! cancelled/g' -e 's/always\(\)/always/g' -e 's/!([a-z[])/! \1/g' <<<"$e")
  if grep -qE 'needs\.|fromJSON|contains\(|\$\{\{' <<<"$e"; then echo "UNTRANSLATED: $e" >&2; return 1; fi
  printf '%s' "$e"
}
# shellcheck disable=SC2034  # PLAN_LIB and HAS_LINUX are read by the translated expression (eval)
run_case() { # signing linux windows plan lib has_linux canc [has_windows=true] [macos=skipped] -> 0 = finalize runs
  R=([plan]=$4 [signing-check]=$1 [linux]=$2 [windows]=$3 [macos]=${9:-skipped} [flatpak]=skipped [container]=skipped [mobile]=skipped)
  PLAN_LIB=$5; HAS_LINUX=$6; CANC=$7; HAS_WIN=${8:-true}
  eval "$expr"
}
# name | signing linux windows plan lib has_linux canc [has_windows macos] | expect (1 runs, 0 not). A PLANNED windows leg must succeed (CLAUDE.md section 4); the other targets are optional.
cases='planned windows red, linux green: nothing is published|success success failure success false true 0|0
planned windows skipped (an upstream skip): nothing is published|success success skipped success false true 0|0
windows not planned and skipped: linux publishes|success success skipped success false true 0 false|1
optional macos red, windows green: linux publishes|success success success success false true 0 true failure|1
planned windows cancelled: nothing is published|success success cancelled success false true 0|0
no signing-check (not a tag), planned windows red|skipped success failure success false true 0|0
no signing-check (not a tag), windows green|skipped success success success false true 0|1
signing-check red|failure success success success false true 0|0
signing-check cancelled|cancelled success success success false true 0|0
linux red|success failure success success false true 0|0
linux cancelled|success cancelled success success false true 0|0
linux skipped, plan has linux|success skipped success success false true 0|0
plan red|success success success failure false true 0|0
library mode (no windows in the plan)|skipped skipped skipped success true false 0 false|0
run cancelled|success success success success false true 1|0
no linux in plan, windows green|success skipped success success false false 0|1
no linux in plan, windows red|success skipped failure success false false 0|0
no linux in plan, windows cancelled|success skipped cancelled success false false 0|0
no linux in plan, no windows planned, macos cancelled|success skipped skipped success false false 0 false cancelled|0
no linux in plan, no windows planned, macos green|success skipped skipped success false false 0 false success|1'
table() { # evaluates $expr on all cases; prints the results as one string
  local name args want out=""
  while IFS='|' read -r name args want; do
    # shellcheck disable=SC2086
    if run_case $args; then out+="1"; else out+="0"; fi
  done <<<"$cases"
  printf '%s' "$out"
}
want_all=$(while IFS='|' read -r _ _ want; do printf '%s' "$want"; done <<<"$cases")
expr=$(translate "$(ifline "$rel" finalize)") || bad "the real condition could not be translated"
got=$(table)
if [ "$got" = "$want_all" ]; then ok "the real condition gives the wanted result in all $(wc -l <<<"$cases") cases"; else
  bad "table differs (got $got, want $want_all)"
  i=0; while IFS='|' read -r name _ want; do [ "${got:$i:1}" = "$want" ] || echo "     case: $name (want $want)"; i=$((i + 1)); done <<<"$cases"
fi
# --- mutants of the real condition: each must change the table
base=$(ifline "$rel" finalize)
mut() { # name, sed expression
  local m e g
  m=$(sed -E "$2" <<<"$base")
  [ "$m" != "$base" ] || { bad "mutant '$1' did not change the line (test is stale)"; return; }
  e=$(translate "$m") || { bad "mutant '$1' not translatable"; return; }
  expr=$e; g=$(table)
  [ "$g" != "$want_all" ] && ok "mutant '$1' is caught" || bad "mutant '$1' stayed green"
}
mut "!cancelled() removed" 's/!cancelled\(\) && //'
mut "always() instead of !cancelled()" 's/!cancelled\(\)/always()/'
mut "library check removed" "s/ && !fromJSON\(needs.plan.outputs.plan\).library//"
mut "first && became ||" 's/ && needs.plan.result/ || needs.plan.result/'
mut "plan check removed" "s/ && needs.plan.result == 'success'//"
mut "signing-check guard removed" "s/ && !contains\(fromJSON\('\[\"failure\",\"cancelled\"\]'\), needs.signing-check.result\)//"
mut "linux must only be not-red (skipped passes)" "s/\(needs.linux.result == 'success' \|\| /(needs.linux.result != 'failure' || /"
mut "no-linux branch ignores cancelled" "s/ && !contains\\(needs\\.\\*\\.result, 'cancelled'\\)//"
mut "windows guard removed (a planned windows leg may be red again)" "s/ && \\(!fromJSON\\(needs.plan.outputs.plan\\).has_windows \\|\\| needs.windows.result == 'success'\\)//"
mut "windows guard: planned is ignored" "s/!fromJSON\\(needs.plan.outputs.plan\\).has_windows \\|\\| //"
mut "old rule: any failure stops" "s/ && !contains\(fromJSON.*/ \&\& !contains(needs.*.result, 'failure') }}/"
expr=$(translate "$base")
# --- probe and select-dist
norm() { sed 's/needs\.linux-neg\./needs.linux./g; s/needs\.windows-ok\./needs.windows./g'; }
[ "$(ifline "$rel" finalize)" = "$(ifline "$probe" finalize)" ] && ok "probe finalize has the same if: line" || bad "probe finalize if differs"
[ "$(ifline "$rel" finalize)" = "$(ifline "$probe" finalize-neg | norm)" ] && ok "probe finalize-neg has the same if: line (linux-neg = linux)" || bad "probe finalize-neg if differs"
[ "$(ifline "$rel" finalize)" = "$(ifline "$probe" finalize-opt | norm)" ] && ok "probe finalize-opt has the same if: line (windows-ok = windows)" || bad "probe finalize-opt if differs"
sel() { awk '/# >>> select-dist/ {f=1; next} /# <<< select-dist/ {f=0} f' "$1" | grep -v '^      # '; }
[ -n "$(sel "$fwf")" ] && [ "$(sel "$fwf")" = "$(sel "$probe")" ] && ok "probe carries the same select-dist block" || bad "select-dist block differs"
# select-dist evaluated: patterns downloaded for an EXTRA_TARGETS value
patterns() { # $1 = EXTRA_TARGETS; prints the patterns of the steps whose if: holds
  awk '/^      - name:/ {if (p != "") print c "|" p; c=""; p=""} /^        if:/ {c=$0; sub(/^        if: /, "", c)} /^          pattern:/ {p=$2} END {if (p != "") print c "|" p}' <<<"$(sel "$fwf")" | while IFS='|' read -r c p; do
    if [ -z "$c" ]; then echo "$p"; continue; fi
    c=$(sed -E "s/contains\(env\.EXTRA_TARGETS, '([a-z=]+)'\)/[[ \" \$1 \" == *\" \1 \"* ]]/g; s/env\.EXTRA_TARGETS/\"\$1\"/g" <<<"$c")
    if grep -q 'env\.' <<<"$c"; then echo "UNTRANSLATED"; continue; fi
    (set -- "$1"; eval "$c") && echo "$p"
  done | sort | tr '\n' ' '
}
chk() { [ "$(patterns "$1")" = "$2" ] && ok "select-dist for '${1:-<empty>}' downloads: $2" || bad "select-dist for '$1': got '$(patterns "$1")', want '$2'"; }
chk "" "dist-arch dist-linux-* "
chk "windows=failure macos=skipped flatpak=skipped container=skipped mobile=skipped" "dist-arch dist-linux-* "
chk "windows=success macos=skipped flatpak=skipped container=skipped mobile=skipped" "dist-arch dist-linux-* dist-windows-* "
chk "windows=cancelled macos=success flatpak=failure container=success mobile=failure" "dist-arch dist-container dist-linux-* dist-macos-* "
# --- no key, no publish: only a library may go unsigned. The REAL `if:` / `push:` lines of release.yml, evaluated.
holds() { # expression, ref type, library, signing-check result -> true|false
  local e=$1
  e=${e//github.ref_type == \'tag\'/[ $2 = tag ]}
  e=${e//fromJSON(needs.plan.outputs.plan).library/[ $3 = true ]}
  e=${e//needs.signing-check.result == \'success\'/[ $4 = success ]}
  e=${e//inputs.container-push/true}
  e=${e//![/! [}
  if eval "$e"; then echo true; else echo false; fi
}
inner() { sed -E 's/^[^$]*\$\{\{ //; s/ \}\}$//'; }
sc=$(ifline "$rel" signing-check | inner); lb=$(ifline "$rel" library | sed -E 's/^    if: //')
[ "$(holds "$sc" tag false -)" = true ] && ok "app tag run: signing-check runs (no key = refused)" || bad "app tag run: no signing-check"
[ "$(holds "$sc" tag true -)" = false ] && [ "$(holds "$lb" tag true -)" = true ] && ok "library: no signing-check, the library job releases without a key" || bad "library mode must not need a key"
block "$rel" library | grep -qE 'signing-check|GPG_' && bad "library job depends on the key" || ok "library job neither needs signing-check nor sees a secret"
push=$(block "$rel" container | grep -m1 '^      push:' | inner)
block "$rel" container | grep -q '^    needs: \[plan, signing-check, linux\]$' && ok "container sees the signing-check result" || bad "container does not need signing-check"
[ "$(holds "$push" tag false success)" = true ] && ok "container push with a proven key" || bad "container push with key"
for r in failure cancelled skipped; do
  [ "$(holds "$push" tag false $r)" = false ] && ok "no container push when signing-check is $r" || bad "container pushes although signing-check is $r"
done
# --- notes
out=$(EXTRA_TARGETS="windows=failure macos=success flatpak=skipped container=cancelled mobile=success" GITHUB_SERVER_URL=https://x GITHUB_REPOSITORY=o/r GITHUB_RUN_ID=7 bash "$root/actions/draft-release/extra-targets.sh")
grep -qx -- "- Windows: NOT built - the job failed: https://x/o/r/actions/runs/7" <<<"$out" && ok "windows red is named with the run URL" || bad "windows failure line"
grep -qx -- "- macOS: package built, unsigned (no paid certificate; see below)" <<<"$out" && ok "macos green: built, unsigned" || bad "macos success line"
grep -qx -- "- Flatpak: not part of this release (job skipped)" <<<"$out" && ok "skipped is said" || bad "skipped line"
grep -qx -- "- Container: NOT built - the job was cancelled: https://x/o/r/actions/runs/7" <<<"$out" && ok "cancelled is named" || bad "cancelled line"
grep -qx -- "- Mobile: built" <<<"$out" && ok "mobile green: built" || bad "mobile line"
[ -z "$(EXTRA_TARGETS="" bash "$root/actions/draft-release/extra-targets.sh")" ] && ok "empty input: no section" || bad "empty input printed something"
# draft.sh: a failing extra-targets.sh must stop the script (stub gh; the stub script fails)
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
mkdir -p "$tmp/a" "$tmp/dist" "$tmp/bin"; cp "$root"/actions/draft-release/{draft.sh,footer.md} "$tmp/a/"; printf '#!/usr/bin/env bash\nexit 3\n' > "$tmp/a/extra-targets.sh"; chmod +x "$tmp/a/extra-targets.sh"
printf '#!/usr/bin/env bash\nexit 0\n' > "$tmp/bin/gh"; chmod +x "$tmp/bin/gh"; echo f > "$tmp/dist/a.txt"
if PATH="$tmp/bin:$PATH" TAG=v1 REPO=o/r DIST="$tmp/dist" GH_TOKEN=x KIND=cli EXTRA_TARGETS="windows=failure" TMPDIR="$tmp" bash "$tmp/a/draft.sh" >/dev/null 2>&1; then bad "draft.sh swallowed the failure of extra-targets.sh"; else ok "draft.sh stops when extra-targets.sh fails"; fi
[ "$fails" -eq 0 ] && echo "test_finalize_condition: all ok" || { echo "test_finalize_condition: $fails failed"; exit 1; }
