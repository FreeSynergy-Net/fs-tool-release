#!/usr/bin/env bash
# The one measure, as one command with a real exit code (ADR 0043, coding rules). This file is the ONLY definition
# of the checks and their flags: .github/workflows/check.yml runs it through actions/gates, so CI and local cannot
# drift (tests/packaging/gates.sh enforces that). The toolchain is the one in RUST_VERSION (pinned; see DESIGN.md);
# --like-ci and --tuev fail when it is not installed ([PINNED-TOOLCHAIN], scripts/lib_gates_list.sh).
#   scripts/gates.sh <repo root> && git push ... && git tag ...
# --no-test ([VOR-JEDEM-PUSH]): --like-ci without the test steps (test, doctest, landing runs, self tests); clippy stays on the WHOLE workspace. Listed in the Beleg as not run.
# Run it on a fresh clone. Do not rely on `set -e` in a tool call: the shell wrapper runs commands inside an
# `&&` list, where bash ignores it. Inside this script it works.
set -euo pipefail
# Every gate prints its rc; a failing one prints its line and rc on stderr (the ERR trap). Never cut a gate output with `tail`/`head`
# (a pipe into them hides the exit code of the gate): rule [GATE-PIPEFAIL], pinned by crates/fs-release/tests/workflows_pflege12.rs.
trap 'echo "gates FAILED: line $LINENO: rc=$?" >&2' ERR
like_ci=""; tuev=""; no_test=""; repo_arg=""; gates_run_tmp=""; want_library="${FS_GATES_LIBRARY:-}"
for a in "$@"; do # [GATE-BELEG] --like-ci (anywhere) also runs the lint job of CI, its self tests and MSRV; the Beleg (a "ja" verdict does not exist) is printed in every mode
  case "$a" in --like-ci) like_ci=1 ;; --tuev) tuev=1; like_ci=1 ;; --no-test) no_test=1; like_ci=1 ;; --library) want_library=1 ;; -*) echo "gates FAILED: unknown option $a" >&2; exit 2 ;; *) [ -z "$repo_arg" ] || { echo "gates FAILED: second path $a" >&2; exit 2; }; repo_arg="$a" ;; esac
done
if [ -n "$no_test" ] && [ -n "$tuev" ]; then echo "gates FAILED: --no-test and --tuev exclude each other" >&2; exit 2; fi
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd "${repo_arg:?usage: gates.sh [--like-ci|--tuev|--no-test] <repo root>}" && pwd)"
rules="$here/check_rust_rules.py"
RUSTUP_TOOLCHAIN="$(tr -d '[:space:]' < "$here/../RUST_VERSION")"
export RUSTUP_TOOLCHAIN
cd "$root"
# N1b: GATES_ONLY_GUARD skips EVERY gate (identity included); it is only the test switch of scripts/test_gates_guard.sh. GITHUB_ACTIONS is set by Actions itself (a caller cannot unset it
# through test-env): there the switch is refused, rc 2, whatever else is set (CI alone does not count: the self test runs in CI with CI=1 and GITHUB_ACTIONS removed).
if [ -n "${GATES_ONLY_GUARD:-}" ] && [ -n "${GITHUB_ACTIONS:-}" ]; then echo "gates FAILED: GATES_ONLY_GUARD must not be set in CI (it skips every gate)" >&2; exit 2; fi
if [ -z "${CI:-}" ]; then
  export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-4}"
  # [GATES-TMP] The tests (tempfile) write to TMPDIR. A folder of its own per run, removed by the EXIT trap below, so what a test
  # leaves behind (killed run, process::exit, a panic in a Drop) goes with the run and not into the shared base. The base is not
  # /tmp (RAM) and is not changed here. A run killed by SIGKILL leaves its folder; the next run sweeps folders of dead PIDs
  # (kill -0: a live run of ANOTHER user or PID namespace would look dead; not the case today, a flock per folder would be the robust form).
  # A removal that fails (a folder a test made read-only, a foreign owner) is only a warning, never a red gate; the base must be absolute (the folder would land in the working tree).
  gates_rm_tmp() { rm -rf "$1" 2>/dev/null || echo "gates: warning: could not remove $1" >&2; return 0; }
  gates_tmp_base="${TMPDIR_GATES:-/srv/FreeSynergy/.scratch}"
  case "$gates_tmp_base" in /*) ;; *) echo "gates FAILED: TMPDIR_GATES must be an absolute path (got $gates_tmp_base)" >&2; exit 2 ;; esac
  for old in "$gates_tmp_base"/gates-run.*; do
    [ -d "$old" ] || continue
    old_pid="${old##*/gates-run.}"; old_pid="${old_pid%%.*}"
    case "$old_pid" in ''|*[!0-9]*) continue ;; esac
    kill -0 "$old_pid" 2>/dev/null || gates_rm_tmp "$old"
  done
  gates_run_tmp="$(mktemp -d "$gates_tmp_base/gates-run.$$.XXXXXX")"
  trap 'if [ -n "$gates_run_tmp" ]; then gates_rm_tmp "$gates_run_tmp"; fi' EXIT # at once: the exits below (uncommitted changes, lock held) must not leave the folder
  export TMPDIR="$gates_run_tmp"
  if [ -n "$(git status --porcelain --untracked-files=no)" ]; then
    echo "gates FAILED: uncommitted changes in $root" >&2
    exit 1
  fi
fi
# Guard (rule [GATES-WAECHTER], scripts/lib_gates_guard.sh): lock `.gates.lock` + hash of the working tree at start and end.
# shellcheck source=scripts/lib_gates_guard.sh
. "$here/lib_gates_guard.sh"
# shellcheck source=scripts/lib_gates_list.sh
. "$here/lib_gates_list.sh"
caller_path="$PATH" # for the MSRV step only: it needs the rustup proxies of the caller, not the pinned folder
gates_pin_toolchain "$RUSTUP_TOOLCHAIN" "$like_ci" || exit 1 # before the first cargo call (lock mode below)
gates_guard_lock "$root" || exit 1
guard_snap=""
finding_work="$(mktemp -d "${TMPDIR:-/tmp}/gates-list.XXXXXX")"
trap 'gates_guard_unlock "$root"; if [ -n "$guard_snap" ]; then rm -f "$guard_snap" "$guard_snap.end"; fi; rm -rf "$finding_work"; if [ -n "$gates_run_tmp" ]; then gates_rm_tmp "$gates_run_tmp"; fi' EXIT
# The snapshot lives in <git dir>/gates-guard/ (inside the worktree's own .git: not in /tmp = RAM, invisible to the tree hash).
# A run killed by SIGKILL leaves its snapshot there; the next run sweeps snapshots of dead PIDs (own folder only).
guard_dir="$(gates_guard_snapdir "$root")"
gates_guard_sweep "$guard_dir"
guard_snap="$guard_dir/snap.$$"
gates_guard_snapshot "$root" "$guard_snap"
# [BIBLIOTHEKS-MODUS] lock rule, decided ONCE here (gates_lock_mode, scripts/lib_gates_list.sh): `library` = no TRACKED Cargo.lock and no binary target; then every cargo call below runs WITHOUT --locked (cargo makes the lock
# in the run, it is removed again at the end and never committed), the gate `lock` checks no lock file and the supply-chain rule comes from `fs-ci check-sources --kind library --mode block` (step `sources`).
# Anything else (a committed lock, a program, no manifest) keeps --locked exactly as before; --library (or FS_GATES_LIBRARY=1) only DEMANDS the mode and is red when the repo is not one. The variable is always set here (a value from outside is overwritten).
lock_mode_rc=0; lock_mode_out="$(gates_lock_mode "$root")" || lock_mode_rc=$?
if [ "$lock_mode_rc" != 0 ]; then echo "gates FAILED: the file list of $root could not be read (git ls-files), so the lock rule is unknown" >&2; exit 1; fi
export FS_GATES_LOCK_MODE=locked; lib_lock_made=""
if [ "$lock_mode_out" = library ]; then
  FS_GATES_LOCK_MODE=library; [ -e "$root/Cargo.lock" ] || lib_lock_made=1
  echo "gates: LIBRARY MODE (no committed Cargo.lock, no binary target): cargo runs without --locked, the lock check is skipped, the supply-chain rule runs as step sources"
elif [ -n "$want_library" ]; then
  echo "gates FAILED: --library was asked for, but this repo is not a library without a lock ($lock_mode_out); a committed lock keeps --locked, a program must commit its lock" >&2; exit 1
fi
cargo() { if [ "$FS_GATES_LOCK_MODE" = library ]; then local a=(); mapfile -t a < <(gates_unlock_args "$@"); command cargo "${a[@]}"; else command cargo "$@"; fi; } # the one place that drops --locked (library mode only)

# --- [GATES-SAMMELLISTE] ---------------------------------------------------------------------------------------------------------------------
# step <name> <severity> <command...>: runs the command, passes its WHOLE output on (never cut), prints `gate <name>: rc=<rc>` and, when red, remembers the finding.
# It never stops the run. The rc is taken from the command itself (not from tee): pipefail does not help here, a pipe would hide it.
findings=()
finding_names=()
step_rcs=()
tuev_notrun=() # [TUEV-DURCHGAENGIG] "stage|place|rc|art" of what did not run under --tuev (never green; printed in the block `tuev-maengel:`)
step_secs=() # [GATES-ZEIT] "name=seconds=nextest-run-seconds" per step (measure before optimising); table printed by gates_timing_table
step() {
  local name="$1" severity="$2"
  shift 2
  local out="$finding_work/$name.out" rc=0 t0="${EPOCHREALTIME:-0}" t1 run=-
  { rc=0; "$@" 2>&1 || rc=$?; echo "$rc" > "$out.rc"; } | tee "$out" || true
  rc="$(gates_read_rc "$out.rc")"
  t1="${EPOCHREALTIME:-0}"
  run="$(awk '/^ *Summary \[ *[0-9.]+s\]/ { s = $0; sub(/^ *Summary \[ */, "", s); sub(/s\].*/, "", s); t += s; n++ } END { if (n) printf "%.1f", t }' "$out" 2>/dev/null || true)"
  step_secs+=("$name=$(awk -v a="${t0//,/.}" -v b="${t1//,/.}" 'BEGIN { printf "%.1f", b - a }')=${run:--}")
  echo "gate $name: rc=$rc"
  step_rcs+=("$name=$rc")
  if [ "$rc" != 0 ]; then
    findings+=("$name|$severity|$rc|$*")
    finding_names+=("$name")
  fi
}
# nachpruefung_of <step> <output file>: the EXACT commands that check this finding again, one per line (the TUeV principle: the builder works through the list with
# `gates-complete --nur-fehlerliste` until it is empty). `{ROOT}` and `{SCRIPTS}` are filled by that mode. Only plain words: a name taken from the output that has
# any other character is dropped (the broad command stays), so an error text can never put a command into the list.
nachpruefung_raw() {
  local name="$1" out="$2" crates spec
  case "$name" in
    fmt) echo "cargo fmt --check" ;;
    clippy)
      crates="$(grep -oE -- '--> crates/[A-Za-z0-9_-]+' "$out" 2>/dev/null | sed 's|--> crates/||' | sort -u | awk '{ printf " -p %s", $0 }' || true)"
      echo "cargo clippy$crates --all-targets --all-features --locked -- ${GATES_CLIPPY_TAIL[*]}"
      ;;
    test|doctest|test-*)
      spec="$(awk '
        # nextest: `FAIL [ 1.2s] [( 1/818)] <package>[::<test binary>] <test name>`, one per failed test (printed twice: as it fails and in the summary); lib = no `::`
        /^ +FAIL +\[ *[0-9.]+s\] +(\( *[0-9]+\/[0-9]+\) +)?[A-Za-z0-9_-]+(::[A-Za-z0-9_]+)? +[A-Za-z0-9_:]+$/ {
          line = $0; sub(/^ +FAIL +\[ *[0-9.]+s\] +(\( *[0-9]+\/[0-9]+\) +)?/, "", line); split(line, f, " "); nm = f[2]
          if (index(f[1], "::")) { split(f[1], id, "::"); tgt = "-p " id[1] " --test " id[2] } else { tgt = "-p " f[1] " --lib" }
          if (!((tgt SUBSEP nm) in seen)) { seen[tgt SUBSEP nm] = 1; order[++n] = tgt; list[tgt] = list[tgt] " " nm; if (!(tgt in first)) first[tgt] = 1 }
        }
        /^test [A-Za-z0-9_:]+ \.\.\. FAILED$/ { names = names " " $2 }
        /^error: test failed, to rerun pass `-p [A-Za-z0-9_-]+ (--lib|--bin [A-Za-z0-9_-]+|--test [A-Za-z0-9_-]+|--doc)`$/ {
          s = $0; sub(/^[^`]*`/, "", s); sub(/`$/, "", s)
          print "cargo test " s " --all-features --locked" (names == "" ? "" : " -- " substr(names, 2)); names = ""; found = 1
        }
        END {
          for (i = 1; i <= n; i++) { t = order[i]; if (t in done) continue; done[t] = 1; print "cargo test " t " --all-features --locked -- " substr(list[t], 2); found = 1 }
          if (!found) print "cargo test --workspace --all-features --locked --no-fail-fast"
        }' "$out" 2>/dev/null || true)"
      echo "$spec"
      ;;
    rust-rules) echo "python3 -I {SCRIPTS}/check_rust_rules.py {ROOT}" ;;
    lock) echo "bash {SCRIPTS}/gates-lock.sh {ROOT}" ;;
    sources) echo "bash {SCRIPTS}/sources-gate.sh {ROOT}" ;;
    package-line) echo "bash {SCRIPTS}/package-line.sh {ROOT}" ;;
    files) echo "bash {SCRIPTS}/gates-files.sh {ROOT}" ;;
    licence) echo "bash {SCRIPTS}/licence-gate.sh {ROOT}" ;;
    doors) echo "bash {SCRIPTS}/doors-gate.sh {ROOT}" ;;
    commands) echo "bash {SCRIPTS}/commands-gate.sh {ROOT}" ;;
    bin-build) echo "bash {SCRIPTS}/bin-build-gate.sh {ROOT}" ;;
    identity) echo "bash {SCRIPTS}/identity-check {ROOT}" ;;
    *) ;; # guard: no local check (a change of the tree while the gates run is only found by the full run)
  esac
}
# library mode: the commands of the list carry no --locked either (the same rule as the run itself)
nachpruefung_of() { if [ "${FS_GATES_LOCK_MODE:-locked}" = library ]; then nachpruefung_raw "$@" | sed "s/ --locked//g"; else nachpruefung_raw "$@"; fi; }
# gates_findings_write: the list of ALL findings of this run as a Markdown checklist `fehlerliste-<branch>[-<run>].md` (step, severity, rc, command, `nachpruefung:` lines, first
# error lines) in $FS_GATES_FEHLERLISTE_DIR (default: the scratch folder; in CI $RUNNER_TEMP); NEVER inside the repo tree. It is also appended to $GITHUB_STEP_SUMMARY when that
# is set, and every finding is printed as a `gates-finding:` line (read by gates-complete). No finding: the list says so (0 findings) and the run is green.
# gates_timing_table: [GATES-ZEIT] "Phase | Sekunden" of every step of this run (+ the sum of the nextest `Summary` times = the pure test run; the rest of a test step is the build) to stdout and $GITHUB_STEP_SUMMARY.
gates_timing_table() {
  local e n s r tot=0
  {
    echo "### Gates: Phase | Sekunden"; echo; echo "| Phase | Sekunden | davon nextest-Lauf |"; echo "|---|---:|---:|"
    for e in "${step_secs[@]}"; do IFS="=" read -r n s r <<< "$e"; echo "| $n | $s | $r |"; tot="$(awk -v a="$tot" -v b="$s" 'BEGIN { printf "%.1f", a + b }')"; done
    echo "| **sum of steps** | $tot | |"
  } | tee -a "${GITHUB_STEP_SUMMARY:-/dev/null}"
}
findings_file=""
gates_findings_write() {
  local dir branch safe f name severity rc cmd lines
  dir="${FS_GATES_FEHLERLISTE_DIR:-}"
  if [ -z "$dir" ]; then
    if [ -n "${CI:-}" ]; then dir="${RUNNER_TEMP:-${TMPDIR:-/tmp}}"; else dir="${TMPDIR_GATES:-/srv/FreeSynergy/.scratch}"; fi
  fi
  mkdir -p "$dir"
  case "$(cd "$dir" && pwd)/" in "$root"/*) dir="${TMPDIR:-/tmp}" ;; esac
  branch="$(git rev-parse --abbrev-ref HEAD 2>/dev/null || echo unknown)"
  if [ "$branch" = HEAD ]; then branch="$(git rev-parse --short HEAD 2>/dev/null || echo unknown)"; fi
  safe="$(printf '%s' "$branch" | tr -c 'A-Za-z0-9._-' '-')"
  findings_file="$dir/fehlerliste-$safe${FS_GATES_RUN:+-$FS_GATES_RUN}.md"
  {
    echo "# Fehlerliste $branch ($(git rev-parse --short HEAD 2>/dev/null || echo '?'))"
    echo
    echo "${#findings[@]} findings, $((${#step_rcs[@]} - ${#findings[@]})) of ${#step_rcs[@]} steps green (steps and rcs: see the gates-evidence lines)."
    for f in "${findings[@]}"; do
      IFS='|' read -r name severity rc cmd <<< "$f"
      echo
      echo "- [ ] **$name** (severity $severity, rc $rc): \`$cmd\`"
      nachpruefung_of "$name" "$finding_work/$name.out" | awk 'NF { printf "  - nachpruefung: %s\n", $0 }'
      if [ -z "$(nachpruefung_of "$name" "$finding_work/$name.out")" ]; then echo "  - nachpruefung: (none: only the full run checks this)"; fi
      lines="$(grep -E 'error|FAILED|panicked|Diff in|^warning|gates FAILED' "$finding_work/$name.out" 2>/dev/null | awk 'NR<=6 { printf "%s%s", (NR > 1 ? " // " : ""), $0 }' || true)"
      echo "  - first error lines: $lines"
    done
  } > "$findings_file"
  if [ -n "${GITHUB_STEP_SUMMARY:-}" ]; then cat "$findings_file" >> "$GITHUB_STEP_SUMMARY"; fi
  for f in "${findings[@]}"; do echo "gates-finding: $f"; done
}
# Test mode (scripts/test_gates_guard.sh) skips ONLY the cargo and check steps (the if-block below); GATES_GUARD_MIDDLE stands in
# for them. The end of the run (snapshot + compare + rc line) is the SAME code as in the real run: no second compare.
if [ -n "${GATES_ONLY_GUARD:-}" ]; then
  if [ -n "${GATES_GUARD_MIDDLE:-}" ]; then bash -c "$GATES_GUARD_MIDDLE"; fi
else
  echo "gates: rustc $(rustc --version)"
  # N1c: identity is the FIRST gate, before any cargo call: build.rs, proc macros and tests of the caller run in this job and could move refs/remotes/origin/main (the range of the gate) otherwise.
  # author AND committer of every commit of origin/main..HEAD = FS_ALLOWED_IDENTITY; own file, own self test (scripts/test_identity_check.sh, order: same file)
  step identity error bash "$here/identity-check" "$root"
  # [GATES-SAMMELLISTE] every gate runs to its end, whatever an earlier one did: `step` keeps the rc of each (never lost, never cut) and the run collects ALL findings in ONE
  # list (see the end of this file). The gate stays HARD: one red step makes the exit code 1; only the stop at the first red is gone.
  # --locked: the gate builds exactly the committed Cargo.lock (a repo WITH a lock or a binary target and no current lock is red; `cargo update` is a visible commit). Only a library without a tracked lock runs without it (library mode, scripts/lock-mode.sh)
  # FS_GATES_SKIP_TEST: set ONLY by scripts/gates-complete for its named exception (flat clone without tags of fs-release); never in CI. Visible, never silent.
  skip=()
  if [ -n "${FS_GATES_SKIP_TEST:-}" ]; then
    # only the ONE named exception (the entry of AUSNAHMEN in scripts/gates-complete); any other value is refused, never skipped
    if [ "$FS_GATES_SKIP_TEST" != released_changelog_sections_equal_their_tags ]; then
      echo "gates FAILED: FS_GATES_SKIP_TEST=$FS_GATES_SKIP_TEST has no exception entry" >&2
      exit 2
    fi
    skip=(-E "not test(=$FS_GATES_SKIP_TEST)")
    echo "gates: test $FS_GATES_SKIP_TEST SKIPPED (FS_GATES_SKIP_TEST, named exception of gates-complete; not green for this test)"
  fi
  # [DATA-MODE] A pure data repo (kind data: scaffold.toml, NO Cargo.toml) has nothing for the Cargo gates. Said out loud (step `data-mode`, its `gates-skipped:` lines end up in the Beleg as
  # "lokal NICHT gelaufen"), never silently green. A repo with scaffold.toml and no Cargo.toml in the root but ANY Cargo.toml (any case), Cargo.lock or *.rs file anywhere (git ls-files) is RED (no way to dodge the gates by losing the manifest); without scaffold.toml nothing changes (the Cargo gates run and are red by themselves).
  data_mode=""
  # A MODULE repo of the data kind has `commands.toml` as its only source (no crate around data, no committed generated file): the same mode, plus the step `commands`.
  if [ ! -f Cargo.toml ] && { [ -f scaffold.toml ] || [ -f commands.toml ]; }; then
    step data-mode error gates_data_mode_check "$root"
    if found_rs="$(gates_rust_files "$root")" && [ -z "$found_rs" ]; then data_mode=1; fi # a failed listing (rc 2) is never data mode
  # [DOCS-ONLY] No Cargo.toml, no scaffold.toml, no commands.toml: a repo that holds only text (README, CHECKLIST, licences, a program repo before its first description). Same rule as data mode: said out loud,
  # and RED when a Cargo.toml / Cargo.lock / *.rs exists anywhere in the tree (losing the manifest never switches the gates off). Self test: scripts/test_gates_docs_only.sh.
  elif [ ! -f Cargo.toml ]; then
    step docs-only error gates_docs_only_check "$root"
    if found_rs="$(gates_rust_files "$root")" && [ -z "$found_rs" ]; then data_mode=1; fi
  fi
  if [ -z "$data_mode" ]; then
  step fmt style cargo fmt --check
  # FS_GATES_DIFF_BASE: set ONLY by CI on `unreviewed/*` branches (actions/gates input diff-base, never on main or a tag; locally only for the one test run at the end of an order, base named in the report; ignored with --no-test): the TEST and CLIPPY gates then run the crates that own a changed
  # file plus their dependants (scripts/affected_crates.py); fmt, rust-rules, lock and files stay on the whole workspace. Anything unclear (error, global file, every crate) = whole workspace, said below.
  testsel=(--workspace)
  if [ -n "${FS_GATES_DIFF_BASE:-}" ] && [ -z "$no_test" ]; then
    sel_rc=0
    sel_out="$(python3 -I "$here/affected_crates.py" "$root" "$FS_GATES_DIFF_BASE")" || sel_rc=$?
    if [ "$sel_rc" = 0 ] && [[ "$sel_out" == "PACKAGES "* ]]; then
      read -ra sel_names <<<"${sel_out#PACKAGES }"
      testsel=()
      for sel_name in "${sel_names[@]}"; do testsel+=(-p "$sel_name"); done
      echo "gates: test NARROWED to the crates changed against $FS_GATES_DIFF_BASE and their dependants: ${sel_names[*]} (clippy uses the same selection; fmt, rules, lock, files stay full)"
    else
      echo "gates: test runs the WHOLE workspace (${sel_out:-affected_crates.py rc=$sel_rc})"
    fi
  fi
  # clippy: the SAME selection as the test gate ([CI-TEMPO]: measured 49 s of the whole run; on `unreviewed/*` only the changed crates and their dependants, `main`/tags/unclear = --workspace).
  step clippy lint cargo clippy "${testsel[@]}" --all-targets --all-features --locked --keep-going -- "${GATES_CLIPPY_TAIL[@]}"
  if [ -n "$no_test" ]; then
    for what in test doctest selftests; do echo "gates-skipped: $what (--no-test)"; done | tee "$finding_work/no-test.out"
  else
  # test: cargo nextest (scripts/test-gate.sh: all test binaries in parallel, configs/nextest.toml, pin scripts/nextest.pin); nextest does not run doc tests, they are the step `doctest`. Both keep --no-fail-fast, --locked, the same selection.
  # FS_GATES_PROFILE: the nextest profile of the caller (input `profile` of check.yml); the name is checked and a missing profile falls back to default INSIDE test-gate.sh (visible in the log). Doc tests ignore it.
  profsel=()
  if [ -n "${FS_GATES_PROFILE:-}" ]; then profsel=(--profile "$FS_GATES_PROFILE"); fi
  thensel=()
  if [ -n "${FS_GATES_ALSO_PROFILE:-}" ]; then thensel=(--then-profile "$FS_GATES_ALSO_PROFILE"); fi
  step test error bash "$here/test-gate.sh" ${thensel[@]+"${thensel[@]}"} ${profsel[@]+"${profsel[@]}"} "${testsel[@]}" --all-features --locked "${skip[@]}"
  step doctest error bash "$here/test-gate.sh" --doc "${testsel[@]}" --all-features --locked --no-fail-fast
  # per-repo test cfg (data/test-cfg.toml, `fs-ci test-cfg`, caller scripts/test-cfg-gate.sh): a repo the tool data lists runs the test leg and clippy once more with `--cfg <name>` appended to RUSTFLAGS (own
  # target dir, FS_TEST_CFG set); any other repo and every tag run prints a `gates-skipped:` line. The normal test and clippy legs above stay byte-identical. Rows: crates/fs-tool-ci/tests/test_cfg.rs.
  cfglock=(--locked); [ "$FS_GATES_LOCK_MODE" = library ] && cfglock=()
  step test-cfg error bash "$here/test-cfg-gate.sh" run "$root" -- bash "$here/test-gate.sh" "${testsel[@]}" --all-features --locked "${skip[@]}"
  step clippy-cfg lint bash "$here/test-cfg-gate.sh" run "$root" -- cargo clippy "${testsel[@]}" --all-targets --all-features "${cfglock[@]}" --keep-going -- "${GATES_CLIPPY_TAIL[@]}"
  # landing head (push on main; FS_GATES_LAND_PROFILES / FS_GATES_LAND_BASE from check.yml): picture and platform once more, for the changed crates and their dependants (own steps `test-<profile>`)
  gates_land_steps
  fi
  fi
  step rust-rules rule python3 -I "$rules" "$root"
  # lock check: one source per shared library in every Cargo.lock (warning first, error later: switch `strict`); own file, so it has a test.
  step lock error bash "$here/gates-lock.sh" "$root"
  if [ "$FS_GATES_LOCK_MODE" = library ]; then step sources error bash "$here/sources-gate.sh" "$root"; step package-line error bash "$here/package-line.sh" "$root"; fi
  # yaml-check and the workflows/ schema check: own file, so the evaluation of their exit codes has a test.
  step files error bash "$here/gates-files.sh" "$root"
  step test-cfg-clean error bash "$here/test-cfg-gate.sh" clean "$root"   # a listed test cfg that the repo sets itself (cargo config, build.rs, rustflags, workflow) is red: the fake never reaches a release build
  if [ -n "$data_mode" ] && [ -f commands.toml ]; then step commands error bash "$here/commands-gate.sh" "$root"; fi
  # a HYBRID module repo (Cargo crates at the root, the sheet module in sheet/): every cargo gate runs, and the sheet is checked like a pure sheet module (`fs-blueprint commands --check`)
  if [ -z "$data_mode" ] && [ -f Cargo.toml ] && [ -f sheet/commands.toml ]; then step commands error bash "$here/commands-gate.sh" "$root"; fi
  if [ -z "$data_mode" ]; then
  # licence: cargo-deny `check licenses bans sources` with the ONE policy configs/deny.toml and the cargo-deny pinned in scripts/cargo-deny.pin (version + sha256). Own file, so it has a self test
  # (scripts/test_licence_gate.sh). NOT RUN (no binary, wrong version, no policy) is red with its own line, never green and never skipped.
  step licence error bash "$here/licence-gate.sh" "$root"
  # doors: the settings write doors and the run seat only where configs/doors/allow.toml says so (clippy, ONE central list; the caller cannot allow itself). Whole workspace always, never narrowed. Own file, tool crates/fs-door-check.
  step doors error bash "$here/doors-gate.sh" "$root"
  # bin-build: every binary crate builds with default features only (no dev or test feature), one row per platform in data/platforms.toml. Own file, tool crates/fs-tool-bin-build.
  step bin-build error bash "$here/bin-build-gate.sh" "$root"
  fi
  # --like-ci: the lint job of CI (the tool missing = "NICHT GEPRUEFT" in the Beleg, never silently skipped) and, with rustup, the MSRV job
  if [ -n "$like_ci" ]; then
    if command -v shellcheck >/dev/null 2>&1; then step shellcheck lint gates_lint_shell "$root"; fi
    if [ -d .github/workflows ] && command -v actionlint >/dev/null 2>&1; then step actionlint lint gates_lint_actions "$root"; fi
    # Windows cfg code: clippy for the windows target when it is installed (no linker needed); not installed = "NICHT GEPRUEFT" in the Beleg (gates_ci_diff), never silently skipped
    wintarget="$(gates_windows_target)"
    if [ -z "$data_mode" ] && [ -n "$wintarget" ] && gates_has_windows_cfg "$root"; then step clippy-windows lint cargo clippy --workspace --all-targets --all-features --locked --keep-going --target "$wintarget" -- "${GATES_CLIPPY_TAIL[@]}"; fi
    if [ -z "$no_test" ] && [ -f .github/workflows/lint.yml ]; then step selftests error gates_lint_selftests "$root"; fi
    msrv="$(grep -m1 -E '^rust-version[[:space:]]*=' Cargo.toml 2>/dev/null | sed 's/[^"]*"\([0-9.]*\)".*/\1/' || true)"
    # the floor is ONE data value (data/msrv.toml): a lower rust-version in Cargo.toml is red (step msrv-floor) and the msrv step then builds with the floor
    msrv_floor="$(sed -n 's/^floor[[:space:]]*=[[:space:]]*"\([0-9.]*\)".*/\1/p;T;q' "$here/../data/msrv.toml" 2>/dev/null || true)"
    if [ -n "$msrv" ] && [ -n "$msrv_floor" ]; then
      if [ "$(printf '%s\n%s\n' "$msrv_floor" "$msrv" | sort -V | sed -n 1p)" != "$msrv_floor" ]; then step msrv-floor error bash -c 'echo "rust-version '"$msrv"' is below the floor '"$msrv_floor"' (data/msrv.toml): raise it"; exit 1'; msrv="$msrv_floor"; fi
    fi
    if [ -n "$msrv" ] && command -v rustup >/dev/null 2>&1; then step msrv error env PATH="$caller_path" RUSTUP_TOOLCHAIN="$msrv" bash -c 'if [ "$FS_GATES_LOCK_MODE" = library ]; then exec cargo check --all-targets; else exec cargo check --all-targets --locked; fi'; fi
  fi
  # [TUEV-DURCHGAENGIG] --tuev: the profiles quick security picture platform time, each its own step on the WHOLE workspace; one that is not defined = `nicht-gelaufen` (lib_gates_list.sh)
  if [ -n "$tuev" ]; then gates_tuev_steps "$root" "$data_mode"; fi
fi
if [ -n "$lib_lock_made" ]; then rm -f "$root/Cargo.lock"; fi # library mode: the lock cargo made in this run is not a result (the guard compares the tree)
gates_guard_snapshot "$root" "$guard_snap.end"
if [ -n "${GATES_ONLY_GUARD:-}" ]; then
  gates_guard_compare "$guard_snap" "$guard_snap.end"
  echo "gate guard: rc=0"
else
  step guard error gates_guard_compare "$guard_snap" "$guard_snap.end"
  gates_findings_write
  gates_timing_table
  gates_beleg "$root" "$RUSTUP_TOOLCHAIN" "$(rustc --version)" "$like_ci" "${step_rcs[@]}" | tee -a "$findings_file"
  tuev_bad=0
  if [ -n "$tuev" ]; then
    tuev_block="$(gates_tuev_block)"
    printf '%s\n' "$tuev_block" | tee -a "$findings_file" "${GITHUB_STEP_SUMMARY:-/dev/null}"
    tuev_bad="$(grep -c '^  - stufe=' <<<"$tuev_block" || true)"
  fi
  if [ "${#findings[@]}" -ne 0 ] || [ "$tuev_bad" -ne 0 ]; then
    echo "gates FAILED: ${#findings[@]} step(s) red: $(printf '%s ' "${finding_names[@]}")(tuev-maengel: $tuev_bad; list: $findings_file)" >&2
    exit 1
  fi
fi
echo "gates ok: $root at $(git rev-parse --short HEAD 2>/dev/null || echo '?')"
