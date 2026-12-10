#!/usr/bin/env bash
# Pattern: Adapter - gives taiki-e/install-action the `unzip` it calls (`unzip -q tmp`) on a Windows runner whose Git-Bash has none,
# by wrapping what the runner image already has (7-Zip, else the bsdtar of Windows). No-op on other systems or when unzip exists.
# Called by a plain step before every taiki-e/install-action use (path of this repo's checkout, so no extra action and no moving ref).
set -euo pipefail
[[ "${RUNNER_OS:-}" == Windows ]] || { echo "ensure-unzip: not a Windows runner, nothing to do"; exit 0; }
if type -P unzip >/dev/null; then echo "ensure-unzip: unzip is already there"; exit 0; fi
sevenzip=""
for c in "/c/Program Files/7-Zip/7z.exe" "/c/Program Files (x86)/7-Zip/7z.exe"; do [[ -x "$c" ]] && { sevenzip=$c; break; }; done
[[ -n "$sevenzip" ]] || sevenzip=$(type -P 7z 2>/dev/null || true)
bsdtar="/c/Windows/System32/tar.exe"
[[ -n "$sevenzip" || -x "$bsdtar" ]] || { echo "::error::ensure-unzip: the runner has neither 7-Zip nor tar.exe to stand in for unzip"; exit 1; }
dir="${RUNNER_TEMP:?}/fs-unzip-shim"
mkdir -p "$dir"
cat > "$dir/unzip" <<SHIM
#!/usr/bin/env bash
# unzip stand-in: understands \`unzip [-q|-o|-qq] ARCHIVE [-d DIR]\`, which is all install-action uses.
set -euo pipefail
archive=""; out="."
while [[ \$# -gt 0 ]]; do
  case "\$1" in -d) out=\$2; shift ;; -*) ;; *) archive=\$1 ;; esac
  shift
done
[[ -n "\$archive" ]] || { echo "unzip: no archive given" >&2; exit 1; }
mkdir -p "\$out"
if [[ -n "$sevenzip" ]]; then exec "$sevenzip" x -y -bso0 -bsp0 "-o\$out" "\$archive"; fi
exec "$bsdtar" -xf "\$archive" -C "\$out"
SHIM
chmod +x "$dir/unzip"
echo "$dir" >> "$GITHUB_PATH"
PATH="$dir:$PATH" type -P unzip >/dev/null || { echo "::error::ensure-unzip: shim not found on PATH"; exit 1; }
echo "ensure-unzip: installed a unzip stand-in in $dir"
