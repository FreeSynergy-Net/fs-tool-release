#!/usr/bin/env bash
# Pattern: none (script). The build half of the two binary workflows of the tool, in ONE place: `.github/workflows/tool-bin.yml` (one asset per commit of main) and
# `.github/workflows/tool-release.yml` (one asset per release tag). It compiles the binaries the gates and the callers run, once, and packs them as
# `$RUNNER_TEMP/out/<asset-prefix>-<OS>.tar.gz` (a folder `bin/` inside; the same shape as `cargo install --root`). It signs, attests and uploads nothing: that is the job after it.
#   OS=linux-x86_64 bash scripts/tool-bin-pack.sh fs-tool-bin-<commit>
# rc 0 done; 1 a binary is missing; 2 a wrong input.
set -euo pipefail
prefix="${1:?usage: tool-bin-pack.sh <asset-prefix>}"
os="${OS:?OS names the system: linux-x86_64 or windows-x86_64}"
tmp="${RUNNER_TEMP:?RUNNER_TEMP is the folder of the job}"
case "$prefix" in *[!A-Za-z0-9._-]*|'') echo "::error::tool-bin-pack: the asset prefix is not a plain name" >&2; exit 2 ;; esac
case "$os" in linux-x86_64|windows-x86_64) ;; *) echo "::error::tool-bin-pack: unknown system $os" >&2; exit 2 ;; esac
CARGO_REGISTRIES_FREESYNERGY_INDEX=sparse+https://raw.githubusercontent.com/FreeSynergy-Net/Repository/main/crates/ cargo build --release --locked --message-format=json-render-diagnostics \
  -p fs-tool-ci -p fs-release-chain -p fs-neutral-check -p fs-blueprint -p fs-tool-program-data > "$tmp/build.json"
mkdir -p "$tmp/pack/bin" "$tmp/out"
python3 - "$tmp/build.json" "$tmp/pack/bin" <<'PY'
import json, shutil, sys
want = ("fs-tool-ci", "fs-release-chain", "fs-neutral-check", "fs-blueprint", "fs-tool-program-data")
n = 0
for line in open(sys.argv[1], encoding="utf-8"):
    try:
        m = json.loads(line)
    except ValueError:
        continue
    exe = m.get("executable")
    if m.get("reason") != "compiler-artifact" or not exe:
        continue
    pid = m["package_id"]
    frag = pid.split("#", 1)[1] if "#" in pid else ""
    name = frag.split("@", 1)[0] if "@" in frag else pid.split("#", 1)[0].rsplit("/", 1)[-1]
    if name in want:
        shutil.copy(exe, sys.argv[2]); n += 1
if n < len(want):
    sys.exit("expected a binary of each of %s, copied %d" % (want, n))
PY
name="$prefix-$os.tar.gz"
tar --force-local -czf "$tmp/out/$name" -C "$tmp/pack" bin
echo "built $name: $(cd "$tmp/pack/bin" && echo *)" | tee -a "${GITHUB_STEP_SUMMARY:-/dev/null}"
