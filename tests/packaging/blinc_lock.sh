#!/usr/bin/env bash
# Pattern: none (test). scripts/check_blinc_lock.py + the hook in check_rust_rules.py: Cargo.lock may carry Blinc only from the approved fs-blinc tag.
TB="$T/blinc"; mkdir -p "$TB/repo/src"
S3=8a0251b2105a070626ad8390cd14d7ef7483c0f5; S2=1111111111111111111111111111111111111111; SX=2222222222222222222222222222222222222222
printf 'fs-blinc-3 %s\n' "$S3" > "$TB/approved.txt"
TD=2026-11-12  # a fixed test day, see below
B="git+https://github.com/FreeSynergy-Net/Blinc"   # the mirror URL: the fixtures never depend on the calendar
OB="git+https://github.com/FreeSynergy/Blinc"     # the old URL: only its own cases below run on a test day
# lock NAME SOURCE... -> Cargo.lock text with a serde package and one package per NAME=SOURCE pair
lock() { printf '[[package]]\nname = "serde"\nversion = "1.0.0"\nsource = "registry+https://github.com/rust-lang/crates.io-index"\n\n'
  for p in "$@"; do printf '[[package]]\nname = "%s"\nversion = "0.6.0"\nsource = "%s"\n\n' "${p%%=*}" "${p#*=}"; done; }
LK() { python3 -I "$ROOT/scripts/check_blinc_lock.py" ${TD:+--test-today "$TD"} --approved "$TB/approved.txt" - >"$TB/out" 2>&1; }
lk_ok()  { lock "${@:2}" | LK && pass "blinc-lock: $1" || fail "blinc-lock: $1 (must pass): $(cat "$TB/out")"; }
lk_bad() { if lock "${@:2}" | LK; then fail "blinc-lock: $1 (must fail)"; else pass "blinc-lock: $1"; fi; }
lk_ok  "only fs-blinc-3 is green" "blinc_app=$B?tag=fs-blinc-3#$S3" "blinc_layout=$B?tag=fs-blinc-3#$S3"
lk_bad "blinc-app-fix is red" "blinc_app=git+https://github.com/FreeSynergy/blinc-app-fix#$SX"
lk_bad "blinc-layout-fix with rev is red" "blinc_layout=git+https://github.com/FreeSynergy/blinc-layout-fix?rev=$SX#$SX"
lk_bad "crates.io blinc_app is red" "blinc_app=registry+https://github.com/rust-lang/crates.io-index"
lk_bad "path blinc package (no source) is red" "blinc_core="
lk_bad "two Blinc tags (fs-blinc-2 + fs-blinc-3) are red" "blinc_app=$B?tag=fs-blinc-2#$S2" "blinc_layout=$B?tag=fs-blinc-3#$S3"
lk_bad "fs-blinc-3 at another sha (tag moved) is red" "blinc_app=$B?tag=fs-blinc-3#$SX"
lk_bad "Blinc by branch is red" "blinc_app=$B?branch=main#$S3"
lk_bad "a fork under a non-blinc name with a blinc source is red" "other=git+https://github.com/someone/blinc#$SX"
lk_ok  "our own crate fs-engine-blinc by git rev from its own org repo is no Blinc package" "fs-engine-blinc=git+https://github.com/FreeSynergy-Net/fs-engine-blinc?rev=$SX#$SX"
lk_bad "a package fs-engine-blinc from another org's repo is still red" "fs-engine-blinc=git+https://github.com/someone/fs-engine-blinc?rev=$SX#$SX"
lk_bad "a blinc-named package from the org repo is still red" "blinc_app=git+https://github.com/FreeSynergy-Net/blinc_app?rev=$SX#$SX"
lk_bad "the org repo name must be the package's own name (other crate from fs-engine-blinc repo is red)" "other=git+https://github.com/FreeSynergy-Net/fs-engine-blinc?rev=$SX#$SX"
lk_ok  "a lock without Blinc is green"
if printf '' | LK; then pass "blinc-lock: an empty lock is green"; else fail "blinc-lock: empty lock must pass"; fi
mkdir -p "$TB/nolock"
if python3 -I "$ROOT/scripts/check_blinc_lock.py" ${TD:+--test-today "$TD"} --approved "$TB/approved.txt" "$TB/nolock" >"$TB/out" 2>&1; then pass "blinc-lock: a repo directory without Cargo.lock is green (nothing to check)"; else fail "blinc-lock: no Cargo.lock must pass, got: $(cat "$TB/out")"; fi
check_lacks "blinc-lock: no Cargo.lock gives no traceback" "$(cat "$TB/out")" "Traceback"
if python3 -I "$ROOT/scripts/check_blinc_lock.py" ${TD:+--test-today "$TD"} --approved "$TB/approved.txt" "$TB/nolock/Cargo.lock" >"$TB/out" 2>&1; then fail "blinc-lock: a named missing lock file must fail"; else pass "blinc-lock: a named missing lock file fails"; fi
check_in "blinc-lock: a named missing lock file fails with a message" "$(cat "$TB/out")" "ERROR cannot read"
check_lacks "blinc-lock: a named missing lock file fails without a traceback" "$(cat "$TB/out")" "Traceback"
lock "blinc_app=git+https://github.com/FreeSynergy/blinc-app-fix#$SX" | LK || true; check_in "blinc-lock: the error names package, source and approved tag" "$(cat "$TB/out")" "package \`blinc_app\`"
check_in "blinc-lock: the error names fs-components and the approve script for maintainers" "$(cat "$TB/out")" "only through fs-components"
check_in "blinc-lock: the error counts the packages" "$(cat "$TB/out")" "1 Blinc package(s)"
check_in "blinc-lock: the error names approve-blinc.sh" "$(cat "$TB/out")" "approve-blinc.sh"
check_in "blinc-lock: the error names the approved tag" "$(cat "$TB/out")" "fs-blinc-3"
# the real approved file is one full-sha line for the current tag
if python3 -I "$ROOT/scripts/check_blinc_lock.py" ${TD:+--test-today "$TD"} --approved "$ROOT/scripts/blinc-approved.txt" - </dev/null >/dev/null; then pass "blinc-lock: real blinc-approved.txt parses"; else fail "blinc-lock: real blinc-approved.txt broken"; fi
# the gate: check_rust_rules.py reads <repo>/Cargo.lock without any switch
printf '//! Entry.\n//! Pattern: none\nfn main() {}\n' > "$TB/repo/src/main.rs"
# the checked repo is a copy of the scripts themselves (own checkout: reads its own approved file, no network); the main source has its own cases below
mkdir -p "$TB/repo/scripts"; cp "$ROOT/scripts/check_rust_rules.py" "$ROOT/scripts/check_blinc_lock.py" "$ROOT/scripts/blinc-approved.txt" "$TB/repo/scripts/"
RRL() { python3 -I "$TB/repo/scripts/check_rust_rules.py" "$TB/repo" >/dev/null 2>&1; }
APPROVED_REAL=$(grep -E '^fs-blinc-[0-9.]+ [0-9a-f]{40}$' "$ROOT/scripts/blinc-approved.txt" | head -1)   # a line without expiry comment
tag=${APPROVED_REAL% *}; sha=${APPROVED_REAL#* }
lock "blinc_app=$B?tag=$tag#$sha" > "$TB/repo/Cargo.lock"; RRL && pass "rules: lock with the approved Blinc passes the gate" || fail "rules: approved lock must pass"
lock "blinc_app=git+https://github.com/FreeSynergy/blinc-app-fix#$SX" > "$TB/repo/Cargo.lock"; RRL && fail "rules: blinc-app-fix in Cargo.lock must fail the gate" || pass "rules: blinc-app-fix in Cargo.lock fails the gate"
lock "blinc_app=$B?tag=fs-blinc-2#$S2" > "$TB/repo/Cargo.lock"; RRL && fail "rules: unapproved tag must fail the gate" || pass "rules: unapproved tag fails the gate"
lock > "$TB/repo/Cargo.lock"; RRL && pass "rules: lock without Blinc passes the gate" || fail "rules: lock without Blinc must pass"
# bypass: a replacement hidden in .cargo/config, only when the lock has Blinc (always on, no .fs-rules.toml)
lock "blinc_app=$B?tag=$tag#$sha" > "$TB/repo/Cargo.lock"; mkdir -p "$TB/repo/.cargo"
printf 'paths = ["../blinc-fork"]\n' > "$TB/repo/.cargo/config.toml"; RRL && fail "rules: paths override with Blinc in the lock must fail" || pass "rules: paths override with Blinc in the lock fails"
printf '[source.crates-io]\nreplace-with = "vendored"\n[source.vendored]\ndirectory = "vendor"\n' > "$TB/repo/.cargo/config.toml"; RRL && fail "rules: [source] replace-with with Blinc in the lock must fail" || pass "rules: [source] replace-with with Blinc in the lock fails"
printf '[net]\nretry = 3\n' > "$TB/repo/.cargo/config.toml"; RRL && pass "rules: a harmless .cargo/config passes" || fail "rules: harmless .cargo/config must pass"
lock > "$TB/repo/Cargo.lock"; printf 'paths = ["../x"]\n' > "$TB/repo/.cargo/config.toml"; RRL && pass "rules: paths in a repo without Blinc in the lock is not this rule's business" || fail "rules: no Blinc in lock: paths must not fail here"
rm -rf "$TB/repo/.cargo"
rm -f "$TB/repo/Cargo.lock"; RRL && pass "rules: no Cargo.lock passes" || fail "rules: no Cargo.lock must pass"
# approve-blinc.sh against a local Blinc repo
git init -q -b main "$TB/bl"; git -C "$TB/bl" -c user.name=t -c user.email=t@example.org commit -q --allow-empty -m x; git -C "$TB/bl" tag fs-blinc-9
export FS_UPSTREAM_URL="$TB/bl"      # no network: the local Blinc repo is its own "upstream"
mkdir -p "$TB/s"; cp "$ROOT/scripts/approve-blinc.sh" "$TB/s/"; cp "$ROOT/scripts/blinc-approved.txt" "$TB/s/"
FS_BLINC_URL="$TB/bl" bash "$TB/s/approve-blinc.sh" fs-blinc-9 >/dev/null; want="fs-blinc-9 $(git -C "$TB/bl" rev-parse HEAD)"
check_has "approve-blinc.sh writes tag and full sha" "$(cat "$TB/s/blinc-approved.txt")" "$want"
check_lacks "approve-blinc.sh replaces the old tag" "$(cat "$TB/s/blinc-approved.txt")" "fs-blinc-3"
printf 'fs-blinc-3.1 %s\nbad line\n' "$S3" > "$TB/approved2.txt"
if python3 -I "$ROOT/scripts/check_blinc_lock.py" ${TD:+--test-today "$TD"} --approved "$TB/approved2.txt" - </dev/null >/dev/null 2>&1; then fail "blinc-lock: malformed approved file must fail"; else pass "blinc-lock: malformed approved file fails"; fi
printf 'fs-blinc-3.1 %s\n' "$S3" > "$TB/approved2.txt"
lock "blinc_app=$B?tag=fs-blinc-3.1#$S3" | python3 -I "$ROOT/scripts/check_blinc_lock.py" ${TD:+--test-today "$TD"} --approved "$TB/approved2.txt" - >/dev/null && pass "blinc-lock: tag fs-blinc-3.1 is a valid shape (same as approve-blinc.sh)" || fail "blinc-lock: fs-blinc-3.1 must load"
printf '' > "$TB/s/blinc-approved.txt"; FS_BLINC_URL="$TB/bl" bash "$TB/s/approve-blinc.sh" fs-blinc-9 >/dev/null && pass "approve-blinc.sh: a file without comment lines does not abort" || fail "approve-blinc.sh: file without # lines must work"
if FS_BLINC_URL="$TB/bl" bash "$TB/s/approve-blinc.sh" fs-blinc-8 >/dev/null 2>&1; then fail "approve-blinc.sh: missing tag must fail"; else pass "approve-blinc.sh: missing tag fails"; fi
# Transition: two approved tags at once (fs-blinc-3 and fs-blinc-3.1); a lock still holds exactly ONE of them
S31=3333333333333333333333333333333333333333
printf '# transition\nfs-blinc-3 %s  # expires 2026-12-31 until all programs are lifted\nfs-blinc-3.1 %s\n' "$S3" "$S31" > "$TB/approved.txt"
TD=2026-11-12
lk_ok  "two approved tags: a lock with only fs-blinc-3 is green" "blinc_app=$B?tag=fs-blinc-3#$S3" "blinc_layout=$B?tag=fs-blinc-3#$S3"
lk_ok  "two approved tags: a lock with only fs-blinc-3.1 is green" "blinc_app=$B?tag=fs-blinc-3.1#$S31" "blinc_layout=$B?tag=fs-blinc-3.1#$S31"
lk_bad "two approved tags: a lock mixing 3 and 3.1 is red" "blinc_app=$B?tag=fs-blinc-3#$S3" "blinc_layout=$B?tag=fs-blinc-3.1#$S31"
lk_bad "two approved tags: an unapproved tag is red" "blinc_app=$B?tag=fs-blinc-2#$S2"
lk_bad "two approved tags: fs-blinc-3.1 at the sha of fs-blinc-3 is red" "blinc_app=$B?tag=fs-blinc-3.1#$S3"
lock "blinc_app=$B?tag=fs-blinc-3#$S3" | LK && pass "blinc-lock: expiry date not reached stays green" || fail "blinc-lock: not yet expired must pass"
TD=2026-12-31; lock "blinc_app=$B?tag=fs-blinc-3#$S3" | LK && pass "blinc-lock: the expiry day itself is still green" || fail "blinc-lock: expiry day must pass"
TD=2027-01-01
if lock "blinc_app=$B?tag=fs-blinc-3#$S3" | LK; then fail "blinc-lock: an expired entry must be red"; else pass "blinc-lock: an expired entry is red"; fi
check_in "blinc-lock: the expired error names tag and date" "$(cat "$TB/out")" "approval of fs-blinc-3 expired on 2026-12-31"
lock "blinc_app=$B?tag=fs-blinc-3.1#$S31" | LK && fail "blinc-lock: a lock is red while ANY approval is expired" || pass "blinc-lock: any expired entry makes the gate red (forces the cleanup)"
lock | LK && fail "blinc-lock: a lock without Blinc is also red once an entry expired" || pass "blinc-lock: expiry is red for every repo, also without Blinc"
TD=2026-11-12  # a fixed test day (never the real date: the old URL and the approvals have real expiry days)
printf 'fs-blinc-3 %s\nfs-blinc-3 %s\n' "$S3" "$S31" > "$TB/approved2.txt"
if python3 -I "$ROOT/scripts/check_blinc_lock.py" ${TD:+--test-today "$TD"} --approved "$TB/approved2.txt" - </dev/null >/dev/null 2>&1; then fail "blinc-lock: a tag listed twice must fail"; else pass "blinc-lock: a tag listed twice fails"; fi
printf 'fs-blinc-3 %s # expires 2026-13-45\n' "$S3" > "$TB/approved2.txt"
if python3 -I "$ROOT/scripts/check_blinc_lock.py" ${TD:+--test-today "$TD"} --approved "$TB/approved2.txt" - </dev/null >/dev/null 2>&1; then fail "blinc-lock: a bad expiry date must fail"; else pass "blinc-lock: a bad expiry date fails"; fi
# approve-blinc.sh add / remove / list / replace
git -C "$TB/bl" -c user.name=t -c user.email=t@example.org tag -a -m annotated fs-blinc-9.1
A() { FS_BLINC_URL="$TB/bl" bash "$TB/s/approve-blinc.sh" "$@"; }
SHA9=$(git -C "$TB/bl" rev-parse HEAD); printf '# header\nfs-blinc-3 %s\n' "$S3" > "$TB/s/blinc-approved.txt"
A add fs-blinc-9.1 --expires 2099-12-31 >/dev/null; F=$(cat "$TB/s/blinc-approved.txt")
check_has "approve-blinc.sh add keeps the old entry" "$F" "fs-blinc-3 $S3"
check_has "approve-blinc.sh add writes the commit an annotated tag peels to, with expiry" "$F" "fs-blinc-9.1 $SHA9  # expires 2099-12-31"
check_has "approve-blinc.sh add keeps the comment line" "$F" "# header"
check_in "approve-blinc.sh list shows both" "$(A list)" "fs-blinc-9.1 $SHA9"
A add fs-blinc-9.1 >/dev/null; check_lacks "approve-blinc.sh add again replaces the entry (no expiry now)" "$(cat "$TB/s/blinc-approved.txt")" "expires"
A remove fs-blinc-3 >/dev/null; check_lacks "approve-blinc.sh remove takes the entry out" "$(cat "$TB/s/blinc-approved.txt")" "fs-blinc-3 "
check_in "approve-blinc.sh remove leaves the other entry" "$(cat "$TB/s/blinc-approved.txt")" "fs-blinc-9.1 $SHA9"
if A remove fs-blinc-3 >/dev/null 2>&1; then fail "approve-blinc.sh: removing an unapproved tag must fail"; else pass "approve-blinc.sh: removing an unapproved tag fails"; fi
if A add fs-blinc-x >/dev/null 2>&1; then fail "approve-blinc.sh: a bad tag must fail"; else pass "approve-blinc.sh: a bad tag fails"; fi
if A add fs-blinc-9 --expires 2026-02-31 >/dev/null 2>&1; then fail "approve-blinc.sh: an impossible date must fail"; else pass "approve-blinc.sh: an impossible date fails"; fi
if A add fs-blinc-8 >/dev/null 2>&1; then fail "approve-blinc.sh: add of a missing tag must fail"; else pass "approve-blinc.sh: add of a missing tag fails"; fi
A replace fs-blinc-9 >/dev/null; check_lacks "approve-blinc.sh replace leaves only that tag" "$(cat "$TB/s/blinc-approved.txt")" "fs-blinc-9.1"
python3 -I "$ROOT/scripts/check_blinc_lock.py" ${TD:+--test-today "$TD"} --approved "$TB/s/blinc-approved.txt" - </dev/null >/dev/null && pass "approve-blinc.sh output is read by the loader" || fail "approve-blinc.sh output must load"
# ---- class EXTRA: the four fork crates (blinc_noise, blinc_canvas_kit, blinc_portal_ui, blinc_node_editor) from FreeSynergy-Net ----
# Fixtures only (made-up shas); the real file blinc-approved.txt is checked separately below.
XO="git+https://github.com/FreeSynergy-Net"
SN=aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa; SC=bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb; SB=cccccccccccccccccccccccccccccccccccccccc
printf 'fs-blinc-3.2 %s\nextra blinc_noise fs-blinc_noise-0.1.0-1 %s  # base %s\nextra blinc_canvas_kit fs-blinc_canvas_kit-0.5.1-1 %s  # base %s\n' "$S3" "$SN" "$SB" "$SC" "$SB" > "$TB/approved.txt"
# lockx "NAME VERSION SOURCE"... -> lock with one package per argument (empty source = path dependency)
lockx() { printf '[[package]]\nname = "serde"\nversion = "1.0.0"\nsource = "registry+https://github.com/rust-lang/crates.io-index"\n\n'
  local p n v u; for p in "$@"; do read -r n v u <<<"$p"; printf '[[package]]\nname = "%s"\nversion = "%s"\n' "$n" "$v"; [ -z "$u" ] || printf 'source = "%s"\n' "$u"; echo; done; }
lx_ok()  { lockx "${@:2}" | LK && pass "blinc-extra: $1" || fail "blinc-extra: $1 (must pass): $(cat "$TB/out")"; }
lx_bad() { if lockx "${@:2}" | LK; then fail "blinc-extra: $1 (must fail)"; else pass "blinc-extra: $1"; fi; }
N_OK="blinc_noise 0.1.0 $XO/blinc_noise?tag=fs-blinc_noise-0.1.0-1#$SN"
C_OK="blinc_canvas_kit 0.5.1 $XO/blinc_canvas_kit?tag=fs-blinc_canvas_kit-0.5.1-1#$SC"
CORE_OK="blinc_core 0.6.0 $B?tag=fs-blinc-3.2#$S3"
lx_ok  "CORE plus two approved EXTRA packages is green" "$CORE_OK" "$N_OK" "$C_OK"
lx_ok  "an approval without a package in the lock is fine (canvas_kit only approved)" "$CORE_OK" "$N_OK"
lx_ok  "CORE regression: a lock with only CORE is green" "$CORE_OK"
lx_ok  "a lock without any Blinc is green"
lx_bad "EXTRA from the old upstream URL (project-blinc, rev) is red" "$CORE_OK" "blinc_noise 0.1.0 git+https://github.com/project-blinc/blinc_noise.git?rev=$SN#$SN"
lx_bad "EXTRA from the wrong org (FreeSynergy/<name>) is red" "$CORE_OK" "blinc_noise 0.1.0 git+https://github.com/FreeSynergy/blinc_noise?tag=fs-blinc_noise-0.1.0-1#$SN"
lx_bad "EXTRA with .git in the URL is red" "$CORE_OK" "blinc_noise 0.1.0 $XO/blinc_noise.git?tag=fs-blinc_noise-0.1.0-1#$SN"
lx_bad "EXTRA by rev instead of tag is red" "$CORE_OK" "blinc_noise 0.1.0 $XO/blinc_noise?rev=$SN#$SN"
lx_bad "EXTRA by branch instead of tag is red" "$CORE_OK" "blinc_noise 0.1.0 $XO/blinc_noise?branch=main#$SN"
lx_bad "EXTRA with a short sha is red" "$CORE_OK" "blinc_noise 0.1.0 $XO/blinc_noise?tag=fs-blinc_noise-0.1.0-1#${SN:0:12}"
lx_bad "EXTRA tag moved (other sha) is red" "$CORE_OK" "blinc_noise 0.1.0 $XO/blinc_noise?tag=fs-blinc_noise-0.1.0-1#$SB"
lx_bad "EXTRA tag version does not match the lock version is red" "$CORE_OK" "blinc_canvas_kit 0.5.2 $XO/blinc_canvas_kit?tag=fs-blinc_canvas_kit-0.5.1-1#$SC"
lx_bad "EXTRA with the tag of another name is red" "$CORE_OK" "blinc_canvas_kit 0.1.0 $XO/blinc_canvas_kit?tag=fs-blinc_noise-0.1.0-1#$SN"
lx_bad "EXTRA with a tag that is not approved (-2) is red" "$CORE_OK" "blinc_noise 0.1.0 $XO/blinc_noise?tag=fs-blinc_noise-0.1.0-2#$SN"
lx_bad "two sources for the same EXTRA name is red" "$CORE_OK" "$N_OK" "blinc_noise 0.1.0 $XO/blinc_noise?tag=fs-blinc_noise-0.1.0-2#$SB"
lx_bad "a blinc_* package not in the fixed list (blinc_foo) from FreeSynergy-Net is red" "$CORE_OK" "blinc_foo 0.1.0 $XO/blinc_foo?tag=fs-blinc_foo-0.1.0-1#$SN"
lx_bad "blinc_core from a fork URL is red" "blinc_core 0.6.0 $XO/blinc_core?tag=fs-blinc_core-0.6.0-1#$SN"
lx_bad "an EXTRA name from the CORE URL is red" "$CORE_OK" "blinc_noise 0.1.0 $B?tag=fs-blinc-3.2#$S3"
lx_bad "a second blinc_core from project-blinc next to EXTRA is red" "$CORE_OK" "$N_OK" "blinc_core 0.6.0 git+https://github.com/project-blinc/Blinc.git?rev=$SX#$SX"
lx_bad "two CORE sources next to EXTRA stay red" "$CORE_OK" "$N_OK" "blinc_app 0.6.0 $B?tag=fs-blinc-3.1#$SX"
lx_bad "EXTRA path dependency (no source) is red" "$CORE_OK" "blinc_noise 0.1.0 "
# rule "one source per EXTRA name" itself: -1 AND -2 are both approved here, so only the rule can turn the lock red
printf 'fs-blinc-3.2 %s\nextra blinc_noise fs-blinc_noise-0.1.0-1 %s  # base %s\nextra blinc_noise fs-blinc_noise-0.1.0-2 %s  # base %s\n' "$S3" "$SN" "$SB" "$SB" "$SB" > "$TB/approved.txt"
N_OK2="blinc_noise 0.1.0 $XO/blinc_noise?tag=fs-blinc_noise-0.1.0-2#$SB"
lx_ok  "two approved tags of one EXTRA name: the lock holds one (-1) is green" "$CORE_OK" "$N_OK"
lx_ok  "two approved tags of one EXTRA name: the lock holds the other (-2) is green" "$CORE_OK" "$N_OK2"
lx_bad "two approved tags of one EXTRA name: the lock holds both is red" "$CORE_OK" "$N_OK" "$N_OK2"
check_in "blinc-extra: the two-sources error names the package" "$(cat "$TB/out")" "two sources for blinc_noise"
# the approval is missing
printf 'fs-blinc-3.2 %s\n' "$S3" > "$TB/approved.txt"
lx_bad "EXTRA package without any approval is red" "$CORE_OK" "$N_OK"
check_in "blinc-extra: the error names class EXTRA and the allowed form" "$(cat "$TB/out")" "class EXTRA allows only"
lx_ok  "a lock without EXTRA stays green when no extra line exists" "$CORE_OK"
# malformed / duplicate / expired extra lines
EL() { printf '%s\n' "$1" > "$TB/approved2.txt"; python3 -I "$ROOT/scripts/check_blinc_lock.py" ${TD:+--test-today "$TD"} --approved "$TB/approved2.txt" - </dev/null >/dev/null 2>&1; }
if EL "extra blinc_noise fs-blinc_noise-0.1.0-1 $SN"; then fail "blinc-extra: a line without # base must fail"; else pass "blinc-extra: a line without # base fails"; fi
if EL "extra blinc_noise fs-blinc_noise-0.1.0-1 ${SN:0:12} # base $SB"; then fail "blinc-extra: a short sha in the approved line must fail"; else pass "blinc-extra: a short sha in the approved line fails"; fi
if EL "extra blinc_foo fs-blinc_foo-0.1.0-1 $SN # base $SB"; then fail "blinc-extra: a name outside the fixed list must fail"; else pass "blinc-extra: a name outside the fixed list in the file fails"; fi
if EL "extra blinc_noise fs-blinc_canvas_kit-0.5.1-1 $SN # base $SB"; then fail "blinc-extra: a tag of another name must fail"; else pass "blinc-extra: a tag of another name in the file fails"; fi
if EL "extra blinc_noise fs-blinc_noise-0.1.0-1 $SN # base $SB expires 2026-13-45"; then fail "blinc-extra: a bad expiry must fail"; else pass "blinc-extra: a bad expiry date fails"; fi
if EL "extra blinc_noise fs-blinc_noise-0.1.0-1 $SN # base $SB"; then pass "blinc-extra: a correct line loads"; else fail "blinc-extra: a correct line must load"; fi
printf 'extra blinc_noise fs-blinc_noise-0.1.0-1 %s # base %s\nextra blinc_noise fs-blinc_noise-0.1.0-1 %s # base %s\n' "$SN" "$SB" "$SC" "$SB" > "$TB/approved2.txt"
if python3 -I "$ROOT/scripts/check_blinc_lock.py" ${TD:+--test-today "$TD"} --approved "$TB/approved2.txt" - </dev/null >/dev/null 2>&1; then fail "blinc-extra: the same extra line twice must fail"; else pass "blinc-extra: the same extra line twice fails"; fi
printf 'extra blinc_noise fs-blinc_noise-0.1.0-1 %s # base %s expires 2026-12-31\nextra blinc_noise fs-blinc_noise-0.1.0-2 %s # base %s\n' "$SN" "$SB" "$SC" "$SB" > "$TB/approved.txt"
TD=2026-12-31; lockx "$N_OK" | LK && pass "blinc-extra: the expiry day itself is green (two -1/-2 approvals, the lock holds -1)" || fail "blinc-extra: expiry day must pass: $(cat "$TB/out")"
TD=2027-01-01
if lockx "$N_OK" | LK; then fail "blinc-extra: an expired EXTRA approval must be red"; else pass "blinc-extra: an expired EXTRA approval is red"; fi
check_in "blinc-extra: the expired error names name, tag and date" "$(cat "$TB/out")" "approval of extra blinc_noise fs-blinc_noise-0.1.0-1 expired on 2026-12-31"
if lockx "blinc_noise 0.1.0 $XO/blinc_noise?tag=fs-blinc_noise-0.1.0-2#$SC" | LK; then fail "blinc-extra: any expired entry makes the gate red"; else pass "blinc-extra: any expired entry makes the gate red, also for the other tag"; fi
if lockx | LK; then fail "blinc-extra: expiry is red also for a lock without Blinc"; else pass "blinc-extra: expiry is red for every repo"; fi
TD=2026-11-12  # a fixed test day (never the real date: the old URL and the approvals have real expiry days)
# the real file carries exactly the four fork approvals (blinc_noise -1 and the three unchanged upstream pins -2: tag, full sha, base; the -1 kit pins expired on 2026-12-31 and are removed) and loads
RA="$ROOT/scripts/blinc-approved.txt"
[ "$(grep -c '^extra ' "$RA")" = 4 ] && pass "blinc-extra: real blinc-approved.txt has exactly four extra lines" || fail "blinc-extra: real blinc-approved.txt must have exactly four extra lines"
for l in "blinc_noise fs-blinc_noise-0.1.0-1 38e109ac11845699e6537b8ed0170f44fe451fad  # base 38e109ac11845699e6537b8ed0170f44fe451fad" \
  "blinc_node_editor fs-blinc_node_editor-0.1.0-2 248be85d54d2c0b1b02e872a02a1e43a962373e0  # base 248be85d54d2c0b1b02e872a02a1e43a962373e0" \
  "blinc_canvas_kit fs-blinc_canvas_kit-0.5.1-2 09031aa934328313ed4488060b56f58897ae73bb  # base 09031aa934328313ed4488060b56f58897ae73bb" \
  "blinc_portal_ui fs-blinc_portal_ui-0.1.0-2 41c40a9e3da33148eb789e096debbd8ac9eb56a8  # base 41c40a9e3da33148eb789e096debbd8ac9eb56a8"; do
  grep -qxF "extra $l" "$RA" && pass "blinc-extra: real file has extra ${l%% *}" || fail "blinc-extra: real file lacks the line of extra ${l%% *}"
done
python3 -I "$ROOT/scripts/check_blinc_lock.py" ${TD:+--test-today "$TD"} --approved "$RA" - </dev/null >/dev/null && pass "blinc-extra: real blinc-approved.txt loads" || fail "blinc-extra: real blinc-approved.txt must load"
# the gate through check_rust_rules.py: EXTRA without approval is red, with approval green
printf '//! Entry.\n//! Pattern: none\nfn main() {}\n' > "$TB/repo/src/main.rs"
lockx "$CORE_OK" "$N_OK" > "$TB/repo/Cargo.lock"; if RRL; then fail "rules: EXTRA package without approval must fail the gate"; else pass "rules: EXTRA package without approval fails the gate"; fi
# approve-blinc.sh add-extra / remove-extra against local fork repos (directory = <base>/<name>)
XB="$TB/forks"; mkdir -p "$XB"; G() { git -C "$XB/blinc_noise" -c user.name=t -c user.email=t@example.org "$@"; }
git init -q "$XB/blinc_noise"; G commit -q --allow-empty -m upstream; UP=$(G rev-parse HEAD)
G tag fs-blinc_noise-0.1.0-1                                  # tag directly on the upstream sha
G commit -q --allow-empty -m deps; FORK=$(G rev-parse HEAD); G tag -a -m x fs-blinc_noise-0.1.0-2   # annotated tag on a child of upstream
G commit -q --allow-empty -m more; G commit -q --allow-empty -m more2; DEEP=$(G rev-parse HEAD); G tag fs-blinc_noise-0.1.0-3
G tag fs-blinc_noise-0.1.0-9 "$UP"
G tag fs-blinc_noise-0.1-1 "$UP"                              # tag of a wrong form: only write_checked refuses it
cp "$ROOT/scripts/check_blinc_lock.py" "$TB/s/"
AX() { FS_BLINC_EXTRA_URL="$XB" bash "$TB/s/approve-blinc.sh" "$@"; }
printf '# header\nfs-blinc-3.2 %s\n' "$S3" > "$TB/s/blinc-approved.txt"
AX add-extra blinc_noise fs-blinc_noise-0.1.0-1 "$UP" "$UP" >/dev/null && pass "approve-blinc.sh add-extra: tag on the base sha itself" || fail "approve-blinc.sh add-extra: tag on base must work"
AX add-extra blinc_noise fs-blinc_noise-0.1.0-2 "$FORK" "$UP" --expires 2099-12-31 >/dev/null && pass "approve-blinc.sh add-extra: annotated tag on a child of base, with expiry" || fail "approve-blinc.sh add-extra: child of base must work"
F=$(cat "$TB/s/blinc-approved.txt")
check_has "approve-blinc.sh add-extra writes name, tag, full sha and base" "$F" "extra blinc_noise fs-blinc_noise-0.1.0-2 $FORK  # base $UP expires 2099-12-31"
check_has "approve-blinc.sh add-extra keeps the CORE entry and the comment" "$F" "fs-blinc-3.2 $S3"
python3 -I "$ROOT/scripts/check_blinc_lock.py" ${TD:+--test-today "$TD"} --approved "$TB/s/blinc-approved.txt" - </dev/null >/dev/null && pass "approve-blinc.sh add-extra output is read by the loader" || fail "approve-blinc.sh add-extra output must load"
AX add-extra blinc_noise fs-blinc_noise-0.1.0-1 "$UP" "$UP" >/dev/null; [ "$(grep -c "fs-blinc_noise-0.1.0-1" "$TB/s/blinc-approved.txt")" = 1 ] && pass "approve-blinc.sh add-extra again replaces (one line per tag)" || fail "approve-blinc.sh add-extra again must replace, not duplicate"
if AX add-extra blinc_foo fs-blinc_foo-0.1.0-1 "$UP" "$UP" >/dev/null 2>&1; then fail "approve-blinc.sh add-extra: a name outside the list must fail"; else pass "approve-blinc.sh add-extra: a name outside the list fails"; fi
if AX add-extra blinc_noise fs-blinc_noise-0.1.0-3 "$DEEP" "$UP" >/dev/null 2>&1; then fail "approve-blinc.sh add-extra: more than one commit above base must fail"; else pass "approve-blinc.sh add-extra: more than one commit above base fails"; fi
if AX add-extra blinc_noise fs-blinc_noise-0.1.0-2 "$UP" "$UP" >/dev/null 2>&1; then fail "approve-blinc.sh add-extra: a sha the tag does not peel to must fail"; else pass "approve-blinc.sh add-extra: a sha the tag does not peel to fails"; fi
if AX add-extra blinc_noise fs-blinc_noise-0.1.0-7 "$UP" "$UP" >/dev/null 2>&1; then fail "approve-blinc.sh add-extra: a missing tag must fail"; else pass "approve-blinc.sh add-extra: a missing tag fails"; fi
if AX add-extra blinc_noise fs-blinc_noise-0.1.0-1 "${UP:0:12}" "$UP" >/dev/null 2>&1; then fail "approve-blinc.sh add-extra: a short sha must fail"; else pass "approve-blinc.sh add-extra: a short sha fails"; fi
if AX add-extra blinc_noise fs-blinc_canvas_kit-0.5.1-1 "$UP" "$UP" >/dev/null 2>&1; then fail "approve-blinc.sh add-extra: a tag of another name must fail"; else pass "approve-blinc.sh add-extra: a tag of another name fails"; fi
cp "$TB/s/blinc-approved.txt" "$TB/s/before.txt"
if AX add-extra blinc_noise fs-blinc_noise-0.1-1 "$UP" "$UP" >/dev/null 2>&1; then fail "approve-blinc.sh add-extra: a tag of a wrong form must be refused"; else pass "approve-blinc.sh add-extra: a tag of a wrong form is refused (write_checked)"; fi
cmp -s "$TB/s/before.txt" "$TB/s/blinc-approved.txt" && pass "approve-blinc.sh add-extra: the refused write leaves the old file" || fail "approve-blinc.sh add-extra: a refused write must leave the old file"
AX remove-extra blinc_noise fs-blinc_noise-0.1.0-2 >/dev/null; check_lacks "approve-blinc.sh remove-extra takes the line out" "$(cat "$TB/s/blinc-approved.txt")" "0.1.0-2"
check_in "approve-blinc.sh remove-extra leaves the other extra line" "$(cat "$TB/s/blinc-approved.txt")" "fs-blinc_noise-0.1.0-1"
if AX remove-extra blinc_noise fs-blinc_noise-0.1.0-2 >/dev/null 2>&1; then fail "approve-blinc.sh remove-extra: an unapproved line must fail"; else pass "approve-blinc.sh remove-extra: an unapproved line fails"; fi
FS_BLINC_URL="$TB/bl" bash "$TB/s/approve-blinc.sh" replace fs-blinc-9 >/dev/null; check_in "approve-blinc.sh replace keeps the extra lines" "$(cat "$TB/s/blinc-approved.txt")" "extra blinc_noise fs-blinc_noise-0.1.0-1"
# --- the approval as DATA from fs-release main (default source): head sha once, then the file at exactly that sha ---
# A local repo stands in for GitHub (--approved-from); an HTTP server on a local port for raw.githubusercontent.com (--raw-base). No network.
MS="$TB/main-src"; git init -q -b main "$MS"; mkdir -p "$MS/scripts"
printf 'fs-blinc-3 %s\n' "$S3" > "$MS/scripts/blinc-approved.txt"
GM() { git -C "$MS" -c user.name=t -c user.email=t@example.org "$@"; }
GM add -A; GM commit -q -m approved; HEAD1=$(GM rev-parse HEAD)
export FS_BLINC_RETRY_WAIT=0
MAIN() { python3 -I "$ROOT/scripts/check_blinc_lock.py" "$@" - >"$TB/out" 2>&1; }
LOCKOK=$(lock "blinc_app=$B?tag=fs-blinc-3#$S3"); LOCKBAD=$(lock "blinc_app=$B?tag=fs-blinc-2#$S2")
printf '%s\n' "$LOCKOK" | MAIN --approved-from "$MS" && pass "main-data: local source repo is green" || fail "main-data: local source must be green: $(cat "$TB/out")"
check_in "main-data: the log names the head sha" "$(cat "$TB/out")" "blinc-approved: read from $MS @ $HEAD1"
printf '%s\n' "$LOCKBAD" | MAIN --approved-from "$MS" && fail "main-data: an unapproved tag must be red" || pass "main-data: an unapproved tag is red with the main source"
# the real gate has no test clock: --test-today is refused with the approval of main, and the old environment variable moves nothing
printf '%s\n' "$LOCKOK" | MAIN --test-today 2020-01-01 && fail "main-data: --test-today with the approval of main must be refused" || check_in "main-data: --test-today is refused with the approval of main" "$(cat "$TB/out")" "refused with the approval of fs-release main"
printf 'fs-blinc-3 %s # expires 2026-12-31\n' "$S3" > "$TB/approved3.txt"
printf '%s\n' "$LOCKOK" | BLINC_TODAY=2026-11-12 python3 -I "$ROOT/scripts/check_blinc_lock.py" --approved "$TB/approved3.txt" - >"$TB/out" 2>&1 && fail "blinc-lock: BLINC_TODAY must not move the clock (an entry expired on 2026-12-31 is red today)" || pass "blinc-lock: the environment variable BLINC_TODAY moves no clock"
# every failure is RED (exit 1, an ERROR line naming the cause), never "empty and go on"
red() { local what=$1 want=$2; shift 2; if printf '%s\n' "$LOCKOK" | MAIN "$@"; then fail "main-data: $what must be red (was green)"; else [ $? = 1 ] && pass "main-data: $what is red" || fail "main-data: $what: exit code not 1"; check_in "main-data: $what names the cause" "$(cat "$TB/out")" "$want"; fi; }
red "unreachable source" "cannot read the head of main" --approved-from "$TB/does-not-exist"
GM mv scripts/blinc-approved.txt scripts/x.txt; GM commit -q -m gone
red "approved file missing at the head" "no scripts/blinc-approved.txt at" --approved-from "$MS"
GM mv scripts/x.txt scripts/blinc-approved.txt; : > "$MS/scripts/blinc-approved.txt"; GM add -A; GM commit -q -m empty
red "empty file" "has no entry" --approved-from "$MS"
printf '# only a comment\n' > "$MS/scripts/blinc-approved.txt"; GM add -A; GM commit -q -m comment
red "file with comments only" "has no entry" --approved-from "$MS"
printf 'fs-blinc-3 %s\nbad line\n' "$S3" > "$MS/scripts/blinc-approved.txt"; GM add -A; GM commit -q -m broken
red "unparsable line" "expected" --approved-from "$MS"
check_in "main-data: an error names the head sha" "$(cat "$TB/out")" "fs-release main head $(GM rev-parse HEAD)"
printf 'fs-blinc-3 %s\n' "$S3" > "$MS/scripts/blinc-approved.txt"; GM add -A; GM commit -q -m fixed
# head not 40-hex / ls-remote failing: a stub git first in PATH
mkdir -p "$TB/fakegit"; printf '#!/usr/bin/env bash\ncase "$*" in *ls-remote*) printf "%%s\\trefs/heads/main\\n" "$FAKE_HEAD";; *) exec /usr/bin/env -i PATH="%s" git "$@";; esac\n' "$PATH" > "$TB/fakegit/git"; chmod +x "$TB/fakegit/git"
PATH="$TB/fakegit:$PATH" FAKE_HEAD=abc123 red "head sha not 40-hex" "is not 40-hex" --approved-from "$MS"
PATH="$TB/fakegit:$PATH" FAKE_HEAD="" red "empty ls-remote answer" "unexpected ls-remote answer" --approved-from "$MS"
# HTTP path: raw.githubusercontent.com stand-in (python3 -m http.server on a free local port); 200 green, 404 / refused / empty body red
HEAD2=$(GM rev-parse HEAD); WS="$TB/web"; mkdir -p "$WS/$HEAD2/scripts"; cp "$MS/scripts/blinc-approved.txt" "$WS/$HEAD2/scripts/"
PORT=$((20000 + RANDOM % 20000)); (cd "$WS" && exec python3 -I -m http.server "$PORT" --bind 127.0.0.1 >/dev/null 2>&1) & SRV=$!
for _ in 1 2 3 4 5 6 7 8 9 10; do (exec 3<>"/dev/tcp/127.0.0.1/$PORT") 2>/dev/null && break; sleep 0.3; done
printf '%s\n' "$LOCKOK" | MAIN --approved-from "$MS" --raw-base "http://127.0.0.1:$PORT" && pass "main-data: HTTP 200 for <head>/scripts/blinc-approved.txt is green" || fail "main-data: HTTP source must be green: $(cat "$TB/out")"
printf '%s\n' "$LOCKBAD" | MAIN --approved-from "$MS" --raw-base "http://127.0.0.1:$PORT" && fail "main-data: HTTP source, unapproved tag must be red" || pass "main-data: HTTP source, unapproved tag is red"
mkdir -p "$WS/empty"; red "HTTP 404 (not 200)" "HTTP Error 404" --approved-from "$MS" --raw-base "http://127.0.0.1:$PORT/empty"
: > "$WS/$HEAD2/scripts/blinc-approved.txt"; red "HTTP 200 with an empty body" "has no entry" --approved-from "$MS" --raw-base "http://127.0.0.1:$PORT"
kill "$SRV" 2>/dev/null; wait "$SRV" 2>/dev/null || true
red "HTTP source not reachable (connection refused)" "cannot read http://127.0.0.1:$PORT" --approved-from "$MS" --raw-base "http://127.0.0.1:$PORT"
# the default without any option reads GitHub, and an option mix is refused
if printf '%s\n' "$LOCKOK" | MAIN --approved "$TB/approved.txt" --approved-from "$MS"; then fail "main-data: --approved together with --approved-from must be refused"; else pass "main-data: --approved together with --approved-from is refused"; fi
# check_rust_rules.py on a foreign repo takes the main source: unreachable = red, never skipped (Cargo.lock present)
mkdir -p "$TB/foreign/src" "$TB/foreign/scripts"; printf '//! Entry.\n//! Pattern: none\nfn main() {}\n' > "$TB/foreign/src/main.rs"; printf '%s\n' "$LOCKOK" > "$TB/foreign/Cargo.lock"
cp "$ROOT/scripts/check_rust_rules.py" "$ROOT/scripts/check_blinc_lock.py" "$TB/"
out=$(env -u FS_BLINC_RETRY_WAIT PATH="$TB/fakegit:$PATH" FAKE_HEAD=abc123 python3 -I "$TB/check_rust_rules.py" "$TB/foreign" 2>&1) && fail "main-data: rules on a foreign repo with an unreadable main source must be red" || pass "main-data: rules on a foreign repo with an unreadable main source is red"
check_in "main-data: the rules error names blinc-approved" "$out" "blinc-approved:"
# MUTANT: "error -> empty, go on" (the retry helper returns "" instead of raising) must make the unreachable-source case NOT red, i.e. the cases above would fail
sed 's|raise ApprovedError(f"{what}: {err}")|return ""|' "$ROOT/scripts/check_blinc_lock.py" > "$TB/mutant.py"
if cmp -s "$TB/mutant.py" "$ROOT/scripts/check_blinc_lock.py"; then fail "main-data mutant: the mutation did not apply (pattern gone)"; else
  printf '%s\n' "$LOCKOK" | python3 -I "$TB/mutant.py" --approved-from "$TB/does-not-exist" - >"$TB/out" 2>&1 || true
  if grep -q "cannot read the head" "$TB/out"; then fail "main-data mutant: the mutant still reports the cause; the red cases above prove nothing: $(cat "$TB/out")"; else pass "main-data mutant: error -> empty-and-go-on loses the cause (the red cases above fail on it; only the empty-file check still holds it red): $(head -c 120 "$TB/out")"; fi
fi

# S0 mirror: FreeSynergy-Net/Blinc is the source; the old URL is accepted only until its expiry; no mix, no other host
printf 'fs-blinc-3 %s\n' "$S3" > "$TB/approved.txt"
NB="git+https://github.com/FreeSynergy-Net/Blinc"
lk_ok  "mirror URL FreeSynergy-Net/Blinc is green" "blinc_app=$NB?tag=fs-blinc-3#$S3" "blinc_layout=$NB?tag=fs-blinc-3#$S3"
lk_ok  "old URL is green before its expiry" "blinc_app=$OB?tag=fs-blinc-3#$S3"
lk_bad "foreign host is red" "blinc_app=git+https://github.com/someone/Blinc?tag=fs-blinc-3#$S3"
lk_bad "foreign org on gitlab is red" "blinc_app=git+https://gitlab.com/FreeSynergy-Net/Blinc?tag=fs-blinc-3#$S3"
lk_bad "mirror URL by rev is red" "blinc_app=$NB?rev=$S3#$S3"
lk_bad "mirror and old URL in one lock are red" "blinc_app=$NB?tag=fs-blinc-3#$S3" "blinc_layout=$OB?tag=fs-blinc-3#$S3"
if lock "blinc_app=$OB?tag=fs-blinc-3#$S3" | TD=2027-01-01 LK; then fail "blinc-lock: old URL after 2026-12-31 must be red"; else pass "blinc-lock: old URL after 2026-12-31 is red"; fi
check_in "blinc-lock: expired old URL error names the mirror" "$(cat "$TB/out")" "FreeSynergy-Net/Blinc"
lock "blinc_app=$OB?tag=fs-blinc-3#$S3" | TD=2026-12-31 LK && pass "blinc-lock: old URL on its last day is green" || fail "blinc-lock: old URL on 2026-12-31 must be green"
lock "blinc_app=$NB?tag=fs-blinc-3#$S3" | TD=2027-01-01 LK && pass "blinc-lock: mirror URL after 2026-12-31 is green" || fail "blinc-lock: mirror URL stays green: $(cat "$TB/out")"
# approve-blinc.sh: the sha must come from upstream main (local repos, no network)
git init -q -b main "$TB/up"; git -C "$TB/up" -c user.name=t -c user.email=t@example.org commit -q --allow-empty -m u
git clone -q "$TB/up" "$TB/mir"; git -C "$TB/mir" tag fs-blinc-7
git -C "$TB/mir" -c user.name=t -c user.email=t@example.org commit -q --allow-empty -m own; git -C "$TB/mir" tag fs-blinc-8
AM() { FS_UPSTREAM_URL="$TB/up" FS_BLINC_URL="$TB/mir" bash "$TB/s/approve-blinc.sh" "$@"; }
AM add fs-blinc-7 >/dev/null 2>&1 && pass "approve-blinc.sh: an upstream sha is accepted" || fail "approve-blinc.sh: upstream sha must be accepted"
if AM add fs-blinc-8 >"$TB/out" 2>&1; then fail "approve-blinc.sh: an own (non-upstream) commit must be refused"; else pass "approve-blinc.sh: an own (non-upstream) commit is refused"; fi
check_in "approve-blinc.sh: the refusal names upstream" "$(cat "$TB/out")" "not reachable from upstream main"
check_lacks "approve-blinc.sh: the refused tag is not written" "$(cat "$TB/s/blinc-approved.txt")" "fs-blinc-8 "
if FS_UPSTREAM_URL="$TB/none" FS_BLINC_URL="$TB/mir" bash "$TB/s/approve-blinc.sh" add fs-blinc-7 >/dev/null 2>&1; then fail "approve-blinc.sh: unreadable upstream must be refused"; else pass "approve-blinc.sh: unreadable upstream is refused"; fi
