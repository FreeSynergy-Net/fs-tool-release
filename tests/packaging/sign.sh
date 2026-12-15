#!/usr/bin/env bash
# Pattern: none (test). actions/sign-files/sign.sh signs and leaves NOTHING behind: no GNUPGHOME, no passphrase file, no agent.
TS="$T/sign"; mkdir -p "$TS/rt" "$TS/dist" "$TS/gen"
if ! command -v gpg >/dev/null; then pass "sign: gpg missing, skipped"; else
  export GNUPGHOME_GEN="$TS/gen"; chmod 700 "$TS/gen"
  printf 'Key-Type: EDDSA\nKey-Curve: ed25519\nName-Real: t\nName-Email: t@example.org\nExpire-Date: 0\nPassphrase: secret-pass\n%%commit\n' > "$TS/gen/spec"
  GNUPGHOME="$TS/gen" gpg --batch --quiet --generate-key "$TS/gen/spec" 2>/dev/null
  KEY=$(GNUPGHOME="$TS/gen" gpg --batch --armor --pinentry-mode loopback --passphrase secret-pass --export-secret-keys 2>/dev/null)
  GNUPGHOME="$TS/gen" gpgconf --kill gpg-agent 2>/dev/null || true
  echo data > "$TS/dist/file.txt"
  S() { RUNNER_TEMP="$TS/rt" GPG_PRIVATE_KEY="$KEY" GPG_PASSPHRASE=secret-pass "$ROOT/actions/sign-files/sign.sh" "$@" >"$TS/out" 2>&1; }
  S detached "$TS/dist" catalog && [[ -s "$TS/dist/file.txt.asc" ]] && pass "sign: detached signature written" || fail "sign: detached run failed: $(cat "$TS/out")"
  [[ -z "$(ls -A "$TS/rt")" ]] && pass "sign: nothing left in RUNNER_TEMP after a run (GNUPGHOME and passphrase file gone)" || fail "sign: left in RUNNER_TEMP: $(ls -A "$TS/rt")"
  S nonsense "$TS/dist" package && fail "sign: a bad mode must fail" || pass "sign: a bad mode fails"
  [[ -z "$(ls -A "$TS/rt")" ]] && pass "sign: nothing left after a FAILED run either" || fail "sign: left after failure: $(ls -A "$TS/rt")"
  RUNNER_TEMP="$TS/rt" GPG_PRIVATE_KEY="not a key" "$ROOT/actions/sign-files/sign.sh" detached "$TS/dist" package >/dev/null 2>&1 && fail "sign: a broken key must fail" || pass "sign: a broken key fails"
  [[ -z "$(ls -A "$TS/rt")" ]] && pass "sign: nothing left after a broken key" || fail "sign: left after broken key: $(ls -A "$TS/rt")"
  grep -q 'trap cleanup EXIT' "$ROOT/actions/sign-files/sign.sh" && pass "sign: sign.sh has the EXIT trap" || fail "sign: EXIT trap missing"

  # SK-3: the purpose is a HASHED, NON-critical notation of the detached signature.
  SGN="$ROOT/actions/sign-files/sign.sh"
  pk() { gpg --list-packets "$1" 2>/dev/null; }
  pk "$TS/dist/file.txt.asc" > "$TS/pk"
  grep -q 'hashed subpkt 20 .*notation: purpose@freesynergy.net=catalog' "$TS/pk" && ! grep -q 'unhashed subpkt 20 .*purpose@freesynergy.net' "$TS/pk" \
    && pass "sign: purpose: the detached signature carries the HASHED notation purpose@freesynergy.net=catalog" || fail "sign: purpose notation not in the hashed area: $(cat "$TS/pk")"
  grep -q 'critical hashed subpkt 20' "$TS/pk" && fail "sign: purpose: the notation is CRITICAL (dnf/rpm/apt would refuse the .asc)" || pass "sign: purpose: the notation is non-critical (N1)"
  grep -q -- '--sig-notation "\$notation_name=\$purpose"' "$SGN" && ! grep -q -- 'sig-notation "!' "$SGN" && ! grep -q -- 'sig-notation .*=!' "$SGN" \
    && pass "sign: purpose: the gpg call has --sig-notation purpose@freesynergy.net=<purpose> without !" || fail "sign: purpose: gpg call wrong or has !"
  grep -q '^notation_name="purpose@freesynergy.net"$' "$SGN" && pass "sign: purpose: notation name is purpose@freesynergy.net" || fail "sign: notation name changed"
  S detached "$TS/dist" package && pk "$TS/dist/file.txt.asc" | grep -q 'hashed subpkt 20 .*purpose@freesynergy.net=package' && pass "sign: purpose: another purpose (package) is carried too" || fail "sign: purpose package not carried"
  # a refused purpose never writes a signature and exits 2
  rm -f "$TS/dist/file.txt.asc"
  for bad in "" "Catalog" "has space" "-x" "x-" "a_b" "unlisted-word" "catalog;"; do
    rc=0; S detached "$TS/dist" "$bad" || rc=$?
    [[ $rc -eq 2 && ! -e "$TS/dist/file.txt.asc" ]] && pass "sign: purpose: refused with exit 2: '$bad'" || fail "sign: purpose '$bad' not refused (rc $rc)"
  done
  rc=0; S detached "$TS/dist" || rc=$?; [[ $rc -eq 2 ]] && pass "sign: purpose: missing purpose argument refused (exit 2)" || fail "sign: missing purpose accepted"
  rc=0; S packages "$TS/dist" catalog || rc=$?; [[ $rc -eq 2 ]] && grep -q "always 'package'" "$TS/out" && pass "sign: purpose: mode packages with purpose catalog refused" || fail "sign: packages accepted a purpose other than package"
  S packages "$TS/dist" package && [[ -s "$TS/dist/FreeSynergy-release-key.pgp" ]] && pass "sign: purpose: mode packages with package works" || fail "sign: packages/package failed: $(cat "$TS/out")"
  # the data file is the only list: every listed purpose has a meaning line
  grep -c '^\[purpose\.' "$ROOT/data/signing-purposes.toml" | grep -qx "$(grep -c '^meaning = ".' "$ROOT/data/signing-purposes.toml")" && pass "sign: purpose: every listed purpose has a meaning" || fail "sign: a purpose has no meaning"
  # mutant: without the notation flag the hashed-notation check must go red
  sed 's/ --sig-notation "\$notation_name=\$purpose"//' "$SGN" > "$ROOT/actions/sign-files/sign-mutant.sh"; chmod +x "$ROOT/actions/sign-files/sign-mutant.sh"
  rm -f "$TS/dist/file.txt.asc"
  RUNNER_TEMP="$TS/rt" GPG_PRIVATE_KEY="$KEY" GPG_PASSPHRASE=secret-pass "$ROOT/actions/sign-files/sign-mutant.sh" detached "$TS/dist" catalog >/dev/null 2>&1
  rm -f "$ROOT/actions/sign-files/sign-mutant.sh"
  pk "$TS/dist/file.txt.asc" | grep -q 'hashed subpkt 20 .*purpose@freesynergy.net=catalog' && fail "sign: MUTANT (no notation flag) is still green" || pass "sign: mutant without the notation flag is caught (no hashed notation)"
fi

# Missing key: a tag run and mode check are RED with the clear message; a non-tag run only warns (rc 0). With dummy secrets (no real key) check is green.
# (No gpg needed: the check stops before any gpg call.)
TC="$T/signcheck"; mkdir -p "$TC/rt" "$TC/dist"
N() { env -u GPG_PRIVATE_KEY -u GPG_PASSPHRASE -u GITHUB_REF_TYPE RUNNER_TEMP="$TC/rt" "$@" >"$TC/out" 2>&1; }
SC="$ROOT/actions/sign-files/sign.sh"
N "$SC" check && fail "signing-check: no secrets must be red" || { grep -q 'release refused: no signing key in the environment release-signing' "$TC/out" && pass "signing-check: no secrets is red with the clear message" || fail "signing-check: red but wrong message: $(cat "$TC/out")"; }
N env GITHUB_REF_TYPE=tag "$SC" detached "$TC/dist" package && fail "sign: tag run without key must be red" || pass "sign: tag run without key is red (was only a warning)"
N env GITHUB_REF_TYPE=tag "$SC" packages "$TC/dist" package && fail "sign: tag run without key (packages) must be red" || pass "sign: tag run without key (packages) is red"
N env GITHUB_REF_TYPE=branch "$SC" detached "$TC/dist" package && grep -q '::warning::' "$TC/out" && pass "sign: non-tag run without key only warns (rc 0)" || fail "sign: non-tag run must warn and pass: $(cat "$TC/out")"
N env GPG_PRIVATE_KEY=dummy-not-a-key GPG_PASSPHRASE=dummy "$SC" check && pass "signing-check: dummy secrets are green (no real key, value not printed)" || fail "signing-check: dummy secrets must be green: $(cat "$TC/out")"
grep -q 'dummy-not-a-key' "$TC/out" && fail "signing-check: the secret value was printed" || pass "signing-check: the secret value is not printed"
