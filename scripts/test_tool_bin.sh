#!/usr/bin/env bash
# Pattern: none (self test of actions/tool-bin/tool-bin.sh with stand-ins for curl, gh, cargo and tar-ball: no network).
# Rows: 1 asset ok -> extracted, attested with the exact arguments, no source build; 2 no asset (404) -> the source build with the exact old command; 3 sha256 mismatch -> rc 1, no build;
# 4 attestation fails -> rc 1, no build; 5 network error -> rc 1, no build; 6 bad revision -> rc 2; 7 no .sha256 file -> rc 1; 8 workflow_sha of another repo is not taken; 11 an ARM64 runner -> source build, no download, no attestation; 12 a Windows ARM64 runner -> source build; 13 no RUNNER_ARCH -> source build.
set -uo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
script="$here/../actions/tool-bin/tool-bin.sh"
fails=0
tmp="$(mktemp -d)"; trap 'rm -rf "$tmp"' EXIT
rev=0123456789abcdef0123456789abcdef01234567
mkdir -p "$tmp/pack/bin" "$tmp/stub"
echo hi > "$tmp/pack/bin/fs-ci"
tar -czf "$tmp/asset.tgz" -C "$tmp/pack" bin
good_sha="$(cd "$tmp" && sha256sum asset.tgz | cut -d' ' -f1)"
# stand-ins: curl serves $FAKE_HTTP for the tarball and $FAKE_SHA_HTTP for the sha file; gh and cargo only log
cat > "$tmp/stub/curl" <<'STUB'
#!/usr/bin/env bash
out=""; url=""
while [ $# -gt 0 ]; do case "$1" in --output) out="$2"; shift ;; --write-out) shift ;; https://*) url="$1" ;; esac; shift; done
echo "curl $url" >> "$FAKE_LOG"
case "$url" in
  *.sha256) [ "${FAKE_SHA_HTTP:-200}" = 200 ] || exit 22; printf '%s  %s\n' "${FAKE_SHA:-x}" "$(basename "${url%.sha256}")" > "$out" ;;
  *) [ "${FAKE_HTTP:-200}" = 200 ] && cp "$FAKE_TGZ" "$out"; printf '%s' "${FAKE_HTTP:-200}" ;;
esac
STUB
cat > "$tmp/stub/gh" <<'STUB'
#!/usr/bin/env bash
echo "gh $*" >> "$FAKE_LOG"; [ "${FAKE_ATTEST:-ok}" = ok ]
STUB
cat > "$tmp/stub/cargo" <<'STUB'
#!/usr/bin/env bash
echo "cargo $*" >> "$FAKE_LOG"
STUB
chmod +x "$tmp/stub/"*
run() { # name expected_rc extra_env... ; sets rc and log
  local name="$1" want="$2"; shift 2
  : > "$tmp/log"; rm -rf "$tmp/root"
  env PATH="$tmp/stub:$PATH" FAKE_LOG="$tmp/log" FAKE_TGZ="$tmp/asset.tgz" RUNNER_OS=Linux RUNNER_ARCH=X64 CRATE=fs-tool-ci ROOT="$tmp/root" GH_TOKEN=t INPUT_REV="$rev" JOB="" FAKE_SHA="$good_sha" "$@" bash "$script" >"$tmp/out" 2>&1
  local rc=$?
  if [ "$rc" = "$want" ]; then echo "ok   $name (rc $rc)"; else echo "FAIL $name: rc $rc, wanted $want"; sed 's/^/     /' "$tmp/out"; fails=$((fails + 1)); fi
}
has() { if grep -q -- "$2" "$tmp/log"; then echo "ok   $1"; else echo "FAIL $1: no '$2' in the log"; sed 's/^/     /' "$tmp/log"; fails=$((fails + 1)); fi; }
hasnt() { if grep -q -- "$2" "$tmp/log"; then echo "FAIL $1: found '$2'"; fails=$((fails + 1)); else echo "ok   $1"; fi; }
run "1 asset ok" 0
has "1 attested with the exact arguments" "gh attestation verify .* --repo FreeSynergy-Net/fs-tool-release --signer-workflow FreeSynergy-Net/fs-tool-release/.github/workflows/tool-bin.yml --source-digest $rev --source-ref refs/heads/main"
hasnt "1 no source build" "cargo install"
if [ -f "$tmp/root/bin/fs-ci" ]; then echo "ok   1 binary extracted"; else echo "FAIL 1 binary not extracted"; fails=$((fails + 1)); fi
run "2 no asset -> source build" 0 FAKE_HTTP=404
has "2 the old command" "cargo install --git https://github.com/FreeSynergy-Net/fs-tool-release --rev $rev --locked --root $tmp/root fs-tool-ci"
hasnt "2 no attestation asked" "gh attestation"
run "3 sha256 mismatch" 1 FAKE_SHA=deadbeef
hasnt "3 no build" "cargo install"
run "4 attestation fails" 1 FAKE_ATTEST=no
hasnt "4 no build" "cargo install"
run "5 network error" 1 FAKE_HTTP=503
hasnt "5 no build" "cargo install"
run "6 bad revision" 2 INPUT_REV=main
run "7 no sha256 file" 1 FAKE_SHA_HTTP=404
run "8 a job of another repo gives no revision" 2 INPUT_REV="" JOB='{"workflow_repository":"someone/else","workflow_sha":"'"$rev"'"}'
run "10 an explicit revision wins over the job" 0 INPUT_REV="$rev" JOB='{"workflow_repository":"FreeSynergy-Net/fs-tool-release","workflow_sha":"ffffffffffffffffffffffffffffffffffffffff"}'
has "10 the explicit revision was verified" "source-digest $rev"
run "9 the revision of a workflow of the tool" 0 INPUT_REV="" JOB='{"workflow_repository":"FreeSynergy-Net/fs-tool-release","workflow_sha":"'"$rev"'"}'
run "11 an arm runner builds from source" 0 RUNNER_ARCH=ARM64
has "11 the source build" "cargo install --git https://github.com/FreeSynergy-Net/fs-tool-release --rev $rev --locked --root $tmp/root fs-tool-ci"
hasnt "11 no attestation asked" "gh attestation"
hasnt "11 no download" "curl"
run "12 a Windows arm runner builds from source" 0 RUNNER_OS=Windows RUNNER_ARCH=ARM64
hasnt "12 no attestation asked" "gh attestation"
run "13 no architecture given builds from source" 0 RUNNER_ARCH=
hasnt "13 no attestation asked" "gh attestation"
if [ "$fails" = 0 ]; then echo "test_tool_bin: all ok"; else echo "test_tool_bin: $fails failed"; exit 1; fi
