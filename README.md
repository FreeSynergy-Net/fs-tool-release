# FreeSynergy Release — one way to ship, free of charge

**This is a building block. It is why you can check that a download really is ours.**

FreeSynergy Release holds the shared build and release recipes for all FreeSynergy repositories. One recipe checks the code, one packages it, signs it and describes it. Every program gets the same treatment, so we do not maintain twenty different pipelines.

What is different here: everything is free of charge for you and for us. A release comes with a list of checksums and an OpenPGP signature, a software bill of materials and build provenance, so you can see what is inside and who built it. We say openly where we cannot do something yet: macOS and Windows builds are not signed by the platform vendors, and the repo explains how to open them anyway.

## What it can do today

Releases are tagged (see the tags of this repo). The workflows are used by the repos through a caller file.

- CI: formatting, lints, tests, our own code-rules checker and a licence policy check.
- Windows gate: one reusable workflow (`_windows-check.yml`: fmt, clippy pedantic, tests on `windows-2022`) with a small caller file.
- Packages: Linux (tar.gz, deb, rpm, AppImage, Arch, optional Flatpak), Windows (zip, msi, exe), macOS (tar.gz, dmg), optional container image.
- Release kinds `module` (one Linux RPM `fs-module-<name>` from the built service, made by `fs-blueprint package module`) and `data` (one noarch RPM of `scaffold.toml`); Windows for these kinds is still a TODO (WIN-b). / Release-Arten `module` (ein Linux-RPM `fs-module-<name>` aus dem gebauten Dienst) und `data` (ein noarch-RPM aus `scaffold.toml`); Windows für diese Arten ist noch offen (WIN-b).
- A software bill of materials (SPDX), build provenance, checksums and OpenPGP signatures.
- A draft GitHub release, never published automatically.
- First real run was green on FreeSynergy-Net/fs-capnpc as a draft release: tar.gz for Linux and macOS, deb, rpm, Arch, msi and zip, SBOM and checksums.

## Virtual sessions

Tests and spikes that drive a desktop (typing test, KWin scripts, fake input) run in a virtual session with its own runtime directory and private D-Bus, never in the real one. Source `scripts/virtual-session.sh`, start with `scripts/typing-test.sh` or the pattern in DESIGN.md, and call tools only through `vs_run`/`vs_dbus`/`vs_qdbus`/`vs_gdbus`: they refuse to run against the real session.

## Make a new program (`fs-blueprint new`)

Install the command, copy the example blueprint, make the program. Start in a checkout of this repo (`git clone https://github.com/FreeSynergy-Net/fs-tool-release && cd fs-tool-release`; the example is in the checkout, the installed command does not carry it). CI runs the commands below word for word (`scripts/readme-run.sh`; it also checks that the install tag is the version of `crates/fs-blueprint`):

<!-- readme-run -->
```sh
export CARGO_REGISTRIES_FREESYNERGY_INDEX=https://github.com/FreeSynergy-Net/fs-crates
cargo install --git https://github.com/FreeSynergy-Net/fs-tool-release --tag v0.0.18 --locked fs-blueprint
cp -r examples/leer mein-plan
cd mein-plan
fs-blueprint new scaffold.toml --out fs-leer
fs-blueprint check --repo fs-leer
```

1. `cargo install` builds the command from the tag (`--locked` keeps the versions of the tag; the Rust toolchain of `RUST_VERSION`).
   Since the settings are read with fs-settings (our registry `freesynergy`), a `cargo install` outside of this repo needs `CARGO_REGISTRIES_FREESYNERGY_INDEX=https://github.com/FreeSynergy-Net/fs-crates` in its environment (the first line of the block above; the workflows of this repo set it).
2. `examples/leer/` (in this repo: the one file `scaffold.toml`) is the smallest valid blueprint, an empty program. Copy it and change it; the `capability` must be a key of the catalog that comes with the command.
3. `fs-blueprint new scaffold.toml --out fs-<name>` checks the blueprint first and writes the program only when it is clean; the catalog of the command is enough. The line `made leer (written 7, ...)` counts the files that the generator made (among them `forms/simple.toml`, a minimal forms description that `new` seeds because the example brings none); the blueprint itself is copied into the new repo in addition (the tree holds one file more than the count). `--catalog FILE` is only for your OWN capabilities (your own catalog file); without it a blueprint that names an unknown capability is refused and nothing is written.
4. `fs-blueprint check --repo fs-<name>` checks the made program (`--repo` names the folder; the three warnings `skeleton-part-pending` for session, update and mcp-switch are expected). `fs-blueprint --help` lists all words.

**SBOM per kind (INST-4b r3, decision).** A signed SBOM may only name what is in the package. `kind: data` and `kind: module`: **no SBOM for now**, on purpose and said out loud: for `data` the RPM holds data files only; for `module`, `cargo sbom` (0.10) reads `cargo metadata` with all features, for all platforms and for all workspace members, so on the first module (`fs-modules-planning`) it names 307 crates where the Linux RPM holds 244 (63 not in the RPM, e.g. `windows-sys`, `wasm-bindgen`). A signed SBOM that names crates that are not in the package would be false. This is decided by the plan job before the signing approval: `plan.py` prints `::notice::kind data|module: no SBOM ...`, the finalize job skips the SBOM action for both and says so, and `draft.sh` (given the kind) writes `SBOM: none for this release (kind <kind>: no exact package-level SBOM yet)` into the release notes. `cli`, `daemon`, `app`: `cargo sbom` of the workdir (SPDX 2.3 from `Cargo.lock`, without dev and build dependencies). **Honest limit:** this is a superset of what is shipped (all platforms and features, all workspace members), not exactly the package; it is open as a card for C4 (guard rail 1 for all kinds). The exact SBOM comes later with existing tools: build the binary with `cargo auditable` and read it with `syft` (or `cargo cyclonedx --target <triple>`), each a pinned tool in `install-tools` and its own order. If a data SBOM is wanted, it is `fs-blueprint` (Rust) writing SPDX from the RPM spec, not a script. For `data`, `setup-rust` runs without `rust-cache` (no `Cargo.toml` to read).

## What is not there yet

- Signing has not been shown in a real release run yet. AppImage, exe, dmg, Flatpak and containers have not been exercised either.
- Android and iOS are placeholders until the first Blinc app exists.
- macOS and Windows packages are unsigned by the vendors.
- A previous signing key was revoked on 2026-11-07, because an AI agent had created it and knew its passphrase. The current key and its fingerprint are in the repo. Do not trust the revoked one.

## Part of FreeSynergy

Release is the same pipeline for every repo. FreeSynergy is a family of programs that are free for everyone, forever, and that keep your data yours. The documentation, the manifesto and the overall plan live in [fs-documentation](https://github.com/FreeSynergy-Net/fs-documentation); the reading version is at <https://freesynergy.github.io/fs-documentation/>. Start with the [manifesto](https://freesynergy.github.io/fs-documentation/manifesto/) if you want to know why we do this.


## For developers

- No Rust workspace: GitHub Actions workflows (`ci.yml`, `release.yml`), composite actions with shell and Python packaging scripts, and golden tests in `tests/`.
- Call it from your repo; see [docs/usage.md](docs/usage.md) and the example callers in `examples/callers/`. Signing: `docs/signing.md`; formats: `docs/formats.md`.
- Verify a release: import `release-signing-key.asc`, then `gpg --verify` the file and run `sha256sum -c SHA256SUMS.txt`.
- Design: [DESIGN.md](DESIGN.md).
- Licence: MIT OR Apache-2.0.

## Reference

Shared CI and release workflows for all FreeSynergy repositories: one way to build, check, package, sign and describe our software.

- **CI** (`ci.yml`): fmt, clippy, tests, ADR 0043 rules checker, cargo-deny licence policy.
- **Check** (`check.yml`): the strict push gate - fmt, clippy with `clippy::pedantic`, workspace tests, ADR 0043 rules checker; no secrets.
- **Release** (`release.yml`): Linux (tar.gz, deb, rpm, AppImage, Arch, optional Flatpak), Windows (zip, msi, exe), macOS universal (tar.gz, dmg), optional OCI image,
  SPDX SBOM, SLSA provenance, SHA256SUMS and OpenPGP signatures, and a **draft** GitHub release (never published automatically).
  Android and iOS are placeholders until the first Blinc app.

Everything is free of charge for users and for us (ADR 0015/0016). macOS and Windows builds are unsigned; see [docs/formats.md](docs/formats.md).
On macOS: open the app once, then System Settings > Privacy & Security > "Open Anyway" (also shipped as `OPEN-ANYWAY.txt`).

| Doc | Content |
|-----|---------|
| [docs/usage.md](docs/usage.md) | calling the workflows, inputs, example callers |
| [DESIGN.md](DESIGN.md) | pattern map of the packaging scripts, state |
| [docs/signing.md](docs/signing.md) | OpenPGP key, secrets, verification |
| [docs/formats.md](docs/formats.md) | formats, tools, licences, free vs paid |
| [docs/standards.md](docs/standards.md) | OpenPGP, SPDX, SLSA, SemVer, Reproducible Builds |
| [docs/fdroid.md](docs/fdroid.md) | what an Android app repo must provide |
| [examples/callers/](examples/callers/) | ready callers for fs-capnpc and fs-registry |

Licence: MIT OR Apache-2.0.

### Who may sign

The signing job runs in the GitHub environment `release-signing` with a required reviewer (the owner, never an agent account); the key lives only in that
environment. Setup and the structure test: [docs/usage.md](docs/usage.md) ("Approval for the signing job"). **Every repo that calls `release.yml` must create its own environment `release-signing`** (otherwise GitHub creates it without protection rules and the release is signed without approval); the list of callers is in the same section.

### Verifying our releases

All release files and packages are signed with OpenPGP (RFC 9580):

- Key: `FreeSynergy Release <support@freesynergy.net>`, Ed25519, valid until 2029-11-05
- Fingerprint: `16A4 A3EE 563A EF51 FCF0  C55D ED7B 57C4 A190 4342` (since 2026-11-07, valid until 2029-11-07)
- Signing subkey (used by the workflows, the primary key stays offline): `372A 583D 05BF 8362 604C  F25D E26A 2347 F2B1 C097` (valid until 2027-11-07). Secrets are set as environment secrets of `release-signing` with `scripts/set-signing-secrets.sh --env` (see docs/usage.md).
- The earlier key `C40F 0FBA 5C4C F71D 7BEB  B5C6 5478 A473 8FFE EB69` must not be trusted: an AI agent created it and knew its passphrase. It was revoked on 2026-11-07; the revocation is in `revoked-release-key-C40F0FBA.asc` and on keys.openpgp.org.
- Public key: [`release-signing-key.asc`](release-signing-key.asc)

```sh
gpg --import release-signing-key.asc
gpg --verify capnp-compiler-<version>-linux-x86_64.tar.gz.asc capnp-compiler-<version>-linux-x86_64.tar.gz
sha256sum -c SHA256SUMS.txt
```

### Status (2026-11-06)

First real run green on `FreeSynergy-Net/fs-capnpc` (draft release, not public; version numbers count `0.0.N` since the reset, ADR 0064):
`.tar.gz` (Linux x86_64/aarch64, macOS universal), `.deb` (amd64/arm64), `.rpm` (x86_64/aarch64),
Arch `.pkg.tar.zst`, Windows `.msi` + `.zip`, SPDX SBOM, `SHA256SUMS.txt`. CI (`ci.yml`) green incl. MSRV.

Lessons fixed on the way: callers must grant `packages: write`; macOS runs bash 3.2 (no `mapfile`, empty
arrays under `set -u`); `cargo-deb`/`cargo-wix` need `authors`; `cargo-generate-rpm` needs an existing
metadata table; RPM versions use `~` for SemVer pre-releases.

Not yet exercised: OpenPGP signatures (no key yet), AppImage/`.exe`/`.dmg` (apps only), Flatpak,
container, Android/iOS (with the first Blinc app).
