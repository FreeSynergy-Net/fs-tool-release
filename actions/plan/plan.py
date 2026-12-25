#!/usr/bin/env python3
"""Turn the caller's release inputs into one validated JSON plan (pattern: Facade over inputs).

All values arrive as environment variables (see action.yml). Output: `plan` and
`version` on $GITHUB_OUTPUT. Fails on a tag that is not `vMAJOR.MINOR.PATCH[-pre][+build]`. `kind: library` (with empty `binaries`) = library mode (`library: true`, no platform job; a binary plan has no `library` key, which counts as false).
"""
import json
import os
import pathlib
import re
import subprocess
import sys
import tomllib

SEMVER = re.compile(
    r"^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)"
    r"(?:-((?:0|[1-9]\d*|\d*[a-zA-Z-][0-9a-zA-Z-]*)(?:\.(?:0|[1-9]\d*|\d*[a-zA-Z-][0-9a-zA-Z-]*))*))?"
    r"(?:\+([0-9a-zA-Z-]+(?:\.[0-9a-zA-Z-]+)*))?$"
)
LINUX = {
    "x86_64": ("ubuntu-24.04", "x86_64-unknown-linux-gnu"),
    "aarch64": ("ubuntu-24.04-arm", "aarch64-unknown-linux-gnu"),
}
WINDOWS = {
    "x86_64": ("windows-2022", "x86_64-pc-windows-msvc"),
    "aarch64": ("windows-11-arm", "aarch64-pc-windows-msvc"),
}
DEFAULT_FORMATS = {
    "linux": {"app": "tar.gz,deb,rpm,appimage,arch", "cli": "tar.gz,deb,rpm,arch", "daemon": "tar.gz,deb,rpm,arch", "module": "rpm", "data": "rpm"},
    # module/data: Linux RPM and, per machine, ONE Windows MSI (`fs-blueprint package msi`: modules\\<name>\\service.exe, programs\\<name>\\; x86_64 only, WiX 3 has no arm64). macOS is not built: no job, never a silent half release.
    # kind app: no NSIS setup.exe (decision B of the strategy, 22.12.: it installs to Program Files, not the FreeSynergy anchor); zip and MSI stay. `windows-formats: exe` is still an explicit override.
    "windows": {"app": "zip,msi", "cli": "zip,msi", "daemon": "zip,msi", "module": "msi", "data": "msi"},
    "macos": {"app": "dmg", "cli": "tar.gz", "daemon": "tar.gz", "module": "", "data": ""},
}
PACKAGE_KINDS = ("module", "data")  # built by `fs-blueprint package module|rpm`, not by the binary formats
MODULE_NAME = re.compile(r"^(?=[^a-z]*[a-z])[a-z0-9][a-z0-9]*(-[a-z0-9]+)*$")  # at least one letter: an all-digit name ("3") is refused (A1)


def env(name, default=""):
    return os.environ.get(name, default).strip()


def csv(value):
    return [v.strip() for v in re.split(r"[,\s]+", value) if v.strip()]


def fail(msg):
    print(f"::error::{msg}")
    sys.exit(1)


def matrix(kind, wanted, table):
    out = []
    for arch in csv(wanted):
        if arch not in table:
            fail(f"unknown {kind} target '{arch}' (known: {', '.join(table)})")
        runner, triple = table[arch]
        out.append({"arch": arch, "runner": runner, "triple": triple})
    return out


def msi_matrix():
    """The Windows jobs of kind module/data: x86_64 only (an MSI of WiX 3 has no arm64 story); a wish for another CPU is said out loud."""
    m = matrix("windows", env("WINDOWS_TARGETS"), WINDOWS)
    if any(j["arch"] != "x86_64" for j in m):
        print("::warning::kind module/data: the Windows MSI is built for x86_64 only; the other windows-targets are ignored")
    return [j for j in m if j["arch"] == "x86_64"]


def sheet_module(workdir):
    """Module data mode: ONE answer, the tool's: `fs-blueprint commands --sheet` (a pure sheet module: root commands.toml, no Cargo.toml) and, when that says no, `fs-blueprint commands --hybrid`
    (a HYBRID repo: root Cargo.toml for the natives, the sheet in `sheet/`). Returns `(version, hybrid)`: `(None, False)` = not a sheet module, else the <release> of metainfo.xml.
    A refused folder (no <release>, a carrier crate inside the sheet) fails here."""
    for flag, hybrid in (("--sheet", False), ("--hybrid", True)):
        try:
            r = subprocess.run(["fs-blueprint", "commands", flag, workdir], capture_output=True, text=True, check=False)
        except FileNotFoundError:
            fail("kind 'module' without binaries needs fs-blueprint on PATH to tell whether this is a sheet module (the plan action builds it)")
        if r.returncode == 1:
            continue
        if r.returncode != 0:
            fail(f"sheet module refused: {(r.stdout + r.stderr).strip()}")
        return json.loads(r.stdout)["version"], hybrid
    return None, False


def cargo_packages(workdir):
    raw = subprocess.run(
        ["cargo", "metadata", "--format-version", "1", "--no-deps"],
        cwd=workdir, check=True, capture_output=True, text=True,
    ).stdout
    return json.loads(raw)["packages"]


EXTRA_NAME = re.compile(r"^[a-z0-9][a-z0-9-]*$")
EXTRA_MAX_COUNT, EXTRA_MAX_LENGTH = 4, 48


def extra_binaries(workdir, name, service):
    """The `extra_binaries` of module.toml (a top-level list of names; no workflow input, so a caller cannot pass it): [] when the file or the key is missing.

    Red: the key under `[module]` (one place only), not a list of strings, a name outside `a-z 0-9 -` or longer than 48 characters, more than 4, a duplicate,
    the service itself, or a name that does not start with `<stem>-` (stem = `fs-<module name>`: `fs-capture-take` belongs to the module `capture`).
    """
    path = pathlib.Path(workdir) / "module.toml"
    if not path.is_file():
        return []
    try:
        data = tomllib.loads(path.read_text(encoding="utf-8"))
    except (OSError, tomllib.TOMLDecodeError) as e:
        fail(f"module.toml is not readable TOML: {e}")
    if "extra_binaries" in (data.get("module") or {}):
        fail("module.toml: `extra_binaries` stands at the top of the file (before the first table), not under [module]")
    names = data.get("extra_binaries", [])
    if not isinstance(names, list) or not all(isinstance(n, str) for n in names):
        fail("module.toml: `extra_binaries` must be a list of names (strings)")
    if len(names) > EXTRA_MAX_COUNT:
        fail(f"module.toml: `extra_binaries` lists {len(names)} names, at most {EXTRA_MAX_COUNT} are allowed")
    if len(set(names)) != len(names):
        fail("module.toml: `extra_binaries` names one binary twice")
    stem = f"fs-{name}-"
    for n in names:
        if not EXTRA_NAME.match(n) or len(n) > EXTRA_MAX_LENGTH:
            fail(f"module.toml: extra binary '{n}': only a-z 0-9 and '-', at most {EXTRA_MAX_LENGTH} characters")
        if n in service:
            fail(f"module.toml: extra binary '{n}' is the service binary itself")
        if not n.startswith(stem):
            fail(f"module.toml: extra binary '{n}' must start with '{stem}' (the stem of the module '{name}')")
    return names


def main():
    tag = env("TAG") or env("GITHUB_REF_NAME")
    # kind library: the tag may be per-crate, `<crate>-vX.Y.Z` (ONE crate, its own version; library-plan checks the crate by exact name); a binary release stays `vX.Y.Z`
    crate = None
    if env("KIND", "cli") == "library":
        m = re.match(r"^(?:([a-z0-9][a-z0-9_-]*)-)?v(.+)$", tag)
        if m:
            crate, version = m.group(1), m.group(2)
    if crate is None:
        if not tag.startswith("v") or not SEMVER.match(tag[1:]):
            fail(f"tag '{tag}' is not a SemVer release tag (expected vX.Y.Z[-pre][+build])")
        version = tag[1:]
    elif not SEMVER.match(version):
        fail(f"tag '{tag}' is not a SemVer release tag (expected <crate>-vX.Y.Z[-pre][+build])")
    core = ".".join(version.split("-")[0].split("+")[0].split(".")[:3])

    kind = env("KIND", "cli")
    extras = []
    if kind != "module" and (pathlib.Path(env("WORKDIR", ".")) / "module.toml").is_file():
        try:
            listed = "extra_binaries" in tomllib.loads((pathlib.Path(env("WORKDIR", ".")) / "module.toml").read_text(encoding="utf-8"))
        except (OSError, tomllib.TOMLDecodeError):
            listed = False
        if listed:
            fail(f"module.toml lists `extra_binaries`, but kind '{kind}' has no extra binaries (only kind 'module' does)")
    if kind != "library" and kind not in DEFAULT_FORMATS["linux"]:
        fail("kind must be cli, daemon, app, module, data or library")
    binaries = csv(env("BINARIES"))
    if kind == "data":
        # Data package (noarch RPM of `fs-blueprint package rpm scaffold.toml`, plus one noarch RPM per [[frontend]] from `package frontend`; the plan holds no RPM count): no binary, no cargo build.
        if binaries:
            fail("kind 'data' with a non-empty 'binaries': a data package has no binary (use kind 'module' for a module with a service)")
        name = env("NAME") or env("GITHUB_REPOSITORY").rsplit("/", 1)[-1]
        if not name:
            fail("kind 'data' needs the input 'name' (the program name)")
        wmatrix = msi_matrix()
        plan = {
            "tag": tag, "version": version, "version_core": core, "prerelease": "-" in version, "kind": "data",
            "name": name, "binaries": [], "workdir": env("WORKDIR", "."), "blueprint": "scaffold.toml",
            "linux_formats": "rpm", "windows_formats": DEFAULT_FORMATS["windows"]["data"], "macos_formats": "",
            # the RPM is noarch: ONE Linux job (x86_64) builds it, no aarch64 twin
            "linux_matrix": [{"arch": "x86_64", "runner": LINUX["x86_64"][0], "triple": LINUX["x86_64"][1]}], "windows_matrix": wmatrix,
            "has_linux": True, "has_windows": bool(wmatrix), "has_macos": False, "has_arch": False,
        }
        # Decided HERE, long before the approval of the signing job: no SBOM for a data package (see README "SBOM per kind"), said out loud, never silent.
        print("::notice::kind data: no SBOM (a data package has no Rust code; cargo sbom would list crates that are not in the RPM, so none is made). The release notes say so.")
        with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as out:
            out.write(f"plan={json.dumps(plan, separators=(',', ':'))}\nversion={version}\n")
        print(json.dumps(plan, indent=2))
        return
    sheet_version, hybrid = sheet_module(env("WORKDIR", ".")) if kind == "module" and not binaries else (None, False)
    if sheet_version:
        # Module data mode (a SHEET module: root commands.toml, no Cargo.toml): no binary, no cargo build; noarch RPM and one Windows MSI of `fs-blueprint package module`,
        # commands.json generated there; the tag must equal the <release> of metainfo.xml (one version source).
        name = env("NAME")
        if not MODULE_NAME.match(name) or name.startswith("fs-"):
            fail("kind 'module' (sheet) needs 'name' = the host module name (lowercase, e.g. movie, no 'fs-' prefix)")
        workdir = env("WORKDIR", ".")
        if sheet_version != core:
            fail(f"tag version {core} differs from the <release> of metainfo.xml ({sheet_version}): tag, metainfo and package say one version")
        wmatrix = msi_matrix()
        plan = {
            "tag": tag, "version": version, "version_core": core, "prerelease": "-" in version, "kind": "module", "sheet": True,
            "name": name, "binaries": [], "workdir": workdir, "blueprint": "sheet/commands.toml" if hybrid else "commands.toml", "hybrid": hybrid,
            "linux_formats": "rpm", "windows_formats": DEFAULT_FORMATS["windows"]["module"], "macos_formats": "",
            "linux_matrix": [{"arch": "x86_64", "runner": LINUX["x86_64"][0], "triple": LINUX["x86_64"][1]}], "windows_matrix": wmatrix,
            "has_linux": True, "has_windows": bool(wmatrix), "has_macos": False, "has_arch": False,
        }
        if hybrid:
            print("::notice::kind module (hybrid, sheet + natives library, no service binary): no SBOM (the natives are checked by the CI, not shipped), noarch RPM and one Windows MSI of the sheet. The release notes say so.")
        else:
            print("::notice::kind module (sheet): no SBOM (a sheet module has no Rust code), noarch RPM and one Windows MSI. The release notes say so.")
        with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as out:
            out.write(f"plan={json.dumps(plan, separators=(',', ':'))}\nversion={version}\n")
        print(json.dumps(plan, indent=2))
        return
    if kind == "module":
        # `name` is the HOST module name (planning), never the repo name; the RPM is fs-module-<name>. Exactly one service binary.
        if len(binaries) != 1:
            fail("kind 'module' needs exactly one binary (the service) in 'binaries'")
        if not MODULE_NAME.match(env("NAME")) or env("NAME").startswith("fs-"):
            fail("kind 'module' needs 'name' = the host module name (lowercase, e.g. planning, no 'fs-' prefix)")
        extras = extra_binaries(env("WORKDIR", "."), env("NAME"), binaries)
        repo = env("GITHUB_REPOSITORY").rsplit("/", 1)[-1]
        if extras and repo != f"fs-module-{env('NAME')}":
            fail(f"extra binaries need 'name' = the module of this repo: the repo is '{repo}', so the name must be '{repo.removeprefix('fs-module-')}' "
                 "(a repo may only claim the stem `fs-<its own module>-`)")
    if kind == "library" and binaries:
        fail("kind 'library' with a non-empty 'binaries': a library has no binaries to package (remove one of the two)")
    if kind != "library" and not binaries:
        # A forgotten or empty `binaries` of an app repo must not turn into a release without packages: library mode is asked for explicitly.
        fail("input 'binaries' is empty (a pure library must ask for it with `kind: library`)")
    if kind == "library":
        # Library mode: nothing to build, package or sign; the plan only carries the tag and every platform job stays off.
        # (tag = Cargo version = non-empty CHANGELOG section is checked by actions/library-release/notes.py in the plan action.)
        name = env("NAME") or env("GITHUB_REPOSITORY").rsplit("/", 1)[-1] or "library"
        plan = {
            "tag": tag, "version": version, "version_core": core, "prerelease": "-" in version, "library": True,
            "crate": crate or "", "name": name, "binaries": [], "workdir": env("WORKDIR", "."),
            "has_linux": False, "has_windows": False, "has_macos": False, "has_arch": False,
        }
        with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as out:
            out.write(f"plan={json.dumps(plan, separators=(',', ':'))}\nversion={version}\n")
        print(json.dumps(plan, indent=2))
        return

    workdir = env("WORKDIR", ".")
    pkgs = cargo_packages(workdir)
    wanted = env("CARGO_PACKAGE")
    chosen = [p for p in pkgs if not wanted or p["name"] == wanted]
    if not chosen:
        fail(f"cargo package '{wanted}' not found")
    owners = [p for p in chosen if any(t["name"] in binaries and "bin" in t["kind"] for t in p["targets"])]
    if not owners:
        fail(f"no cargo package provides the binaries {binaries}")
    # Binaries that cargo-package does not provide belong to other packages of the workspace (one deb/rpm per package).
    have = {t["name"] for p in owners for t in p["targets"] if "bin" in t["kind"]}
    for b in binaries:
        if b in have:
            continue
        extra = [p for p in pkgs if any(t["name"] == b and "bin" in t["kind"] for t in p["targets"])]
        if not extra:
            fail(f"no cargo package provides the binary '{b}'")
        owners += [p for p in extra[:1] if p not in owners]
        have.add(b)
    # Extra binaries (module.toml): each is a bin target of ANOTHER package than the service (its own cargo call: features of one must never reach the other).
    extra_packages = {}
    for b in extras:
        found = [p for p in pkgs if any(t["name"] == b and "bin" in t["kind"] for t in p["targets"])]
        if not found:
            fail(f"module.toml lists the extra binary '{b}', but no cargo package builds it")
        if len(found) > 1:
            fail(f"extra binary '{b}' is built by more than one cargo package ({', '.join(p['name'] for p in found)}): the name must be unique")
        if any(p["name"] == o["name"] for o in owners for p in found):
            fail(f"extra binary '{b}' is built by the same cargo package as the service: it needs its own package (a separate cargo call, never together)")
        extra_packages[b] = found[0]["name"]
    # A binary under crates/ that is not in `binaries` would silently never be packaged: fail unless explicitly ignored.
    ignore = set(csv(env("IGNORE_BINARIES")))
    if "*" not in ignore:
        root = pathlib.Path(json.loads(subprocess.run(
            ["cargo", "metadata", "--format-version", "1", "--no-deps"],
            cwd=workdir, check=True, capture_output=True, text=True).stdout)["workspace_root"])
        loose = sorted(
            f"{t['name']} ({p['name']})" for p in pkgs for t in p["targets"]
            if "bin" in t["kind"] and t["name"] not in binaries and t["name"] not in extras and t["name"] not in ignore
            and "crates" in pathlib.Path(p["manifest_path"]).relative_to(root).parts[:-1]
        )
        if loose:
            fail(f"binaries under crates/ are not packaged: {', '.join(loose)}. Add them to 'binaries' "
                 "or list them in 'ignore-binaries' (or '*') to skip them on purpose")
    # Packaging tools (cargo-deb, cargo-wix, rpm) need these; fail here, not after 20 minutes of builds.
    for p in owners:
        missing = [k for k in ("authors", "description", "license", "repository") if not p.get(k)]
        if missing:
            fail(f"{p['name']}: Cargo.toml lacks {', '.join(missing)} (needed for deb/rpm/msi metadata)")
    if not any(p["version"] == version for p in owners):
        fail(f"tag version {version} differs from Cargo.toml ({', '.join(p['version'] for p in owners)})")
    owner = owners[0]

    name = env("NAME") or owner["name"]
    formats = {
        os_: env(f"{os_.upper()}_FORMATS") or DEFAULT_FORMATS[os_][kind] for os_ in DEFAULT_FORMATS
    }
    linux, windows = matrix("linux", env("LINUX_TARGETS"), LINUX), matrix("windows", env("WINDOWS_TARGETS"), WINDOWS)
    if kind == "module":
        windows = msi_matrix()  # one MSI per machine into the anchor (WiX template of fs-blueprint)
        # Decided HERE, before the approval of the signing job: no SBOM for a module yet (cargo sbom lists all platforms and features, not the RPM), said out loud.
        print("::notice::kind module: no SBOM for now (cargo sbom would name crates that are not in the RPM; an exact SBOM comes later). The release notes say so.")
    plan = {
        "tag": tag, "version": version, "version_core": core, "prerelease": "-" in version,
        "name": name, "binaries": binaries, "cargo_package": wanted, "workdir": workdir,
        "features": env("FEATURES"), "kind": kind,
        "app_id": env("APP_ID"), "app_name": env("APP_NAME") or name,
        "description": env("DESCRIPTION") or owner.get("description") or name,
        "license": owner.get("license") or "MIT OR Apache-2.0",
        "homepage": owner.get("homepage") or owner.get("repository") or "",
        "linux_formats": formats["linux"], "windows_formats": formats["windows"],
        "macos_formats": formats["macos"],
        "linux_matrix": linux, "windows_matrix": windows,
        "has_linux": bool(linux), "has_windows": bool(windows),
        "has_macos": env("MACOS") == "true" and kind not in PACKAGE_KINDS,
        "has_arch": bool(linux) and "arch" in formats["linux"] and any(m["arch"] == "x86_64" for m in linux),
    }
    if extras:  # the key exists only for a module that lists extra binaries (the plan JSON of every other release stays as it was)
        plan["extra_binaries"] = [{"name": b, "package": extra_packages[b]} for b in extras]
    if plan["has_arch"] and "tar.gz" not in formats["linux"]:
        fail("the 'arch' format is built from the linux tar.gz; add tar.gz to linux-formats")
    with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as out:
        out.write(f"plan={json.dumps(plan, separators=(',', ':'))}\nversion={version}\n")
    print(json.dumps(plan, indent=2))


if __name__ == "__main__":
    main()
