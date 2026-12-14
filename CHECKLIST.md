# Open work – fs-tool-release

These are the open items for this repo, moved here from the program checklist.

- [ ] 14.12. Stage 2 of the name wave, round 2 of the tool (`scripts/rename`): version bump and pins in dependents, Cargo.lock regeneration and `cargo check` per repo in step order (`chain lock`/`chain check`), `--last` file read from the registry index, the gate (bare `fs-<name>` only in a `[program]` repo, keyword list as data, `data/retired-crate-names.tsv`, new use of an old name red, old-stock list only shrinks), CI step for `--semver`; round 1 (map, text files, pointer, chain clone/plan/write) is done (14.12.).
- [ ] Catalog row for module settings is missing (no bundle can be generated); settings service still on fs-rpc 0.5.
- [ ] Only the recommended frontend is installed with a program; decide that a second real frontend installs too and mark one in the people catalog.
- [ ] A format change of the scaffold file must bump its version; release gate compares the module settings version with the starter version.
- [ ] 14.12. When the `&EntryName` signatures of `StorageProvider` (interfaces 0.7.0, `write`, `create`, `rename`) are in a tag, update the gate stock entries that name the trait: data/gate-contracts.toml:136, data/gate-stock.toml:6650-6666 and data/ios-green.toml:126
- [ ] 14.12. SK-3 (signing purpose, FULL review): `actions/sign-files/sign.sh` gets a REQUIRED `purpose` input and passes `--sig-notation purpose@freesynergy.net=<purpose>` WITHOUT `!` (non-critical, so dnf, rpm and apt still verify the same `.asc`); callers name the purpose from declared data (release step = package, catalog tool = catalog). After the interfaces 0.7.0 tag, before the next release round. Decision: `.scratch/ideen/DECISION-SK3-signing-purpose.md`.
- [ ] 14.12. configs/doors/features.toml: list `conformance` of `fs-mcp` as a dev-dependency feature only, like the entry for `fs-kernel-signing` (b4db953f); K1/G-1 of the signing kit.
- [ ] 14.12. The error text in `actions/sign-files/sign.sh` ("Secrets fehlen …") is German: make it English.
- [ ] 14.12. Pin check: a machine check that reports internal references of the reusable workflows older than the newest allow row of main (this class of red was the pin rounds 2 and 3).
- [ ] 14.12. `fs-signing-openpgp` pins an old interfaces rev (1c94220f) and needs the new signatures when it moves to 0.7.0 (card of the repo `fs-signing-openpgp`, named here because the gate stock lives here).
- [x] 14.12. (done 14.12., MS-3b `[[parents]]` pins + `--parents-dir`) MS-3 follow-up: `package module` and the catalog build check `commands.toml` against `Object` and the own file only; a kind with a parent of another module needs the pinned parent catalog there (same `--parent` source, from the catalog data), decided with C1/C3 (module sheet cut D6).
- [x] 14.12. (done 14.12., 8f498a69, fs-types 0.1.10 served) When fs-types 0.1.10 is tagged: drop the DEV-ONLY `[patch.freesynergy]` in Cargo.toml (commit "DEV-ONLY patch") and bump the `fs-types` requirement.
- [ ] 14.12. MS-3 limit: a kind sheet has no commands, no `marks`/`targets` (inlineText) and a pinned parent comes back without its own `extends`; extend when fs-types offers a constructor and the cut needs it.
- [ ] 14.12. MS-3b: the CI step that fills the `--parents-dir` folder fresh from the tag of each pinned parent (`<module>/<version>/commands.json`) and the `[[parents]]` rows of the real modules are not written yet (this repo only reads them); owner C1/C4.
- [ ] 14.12. MS-3 N1: `PinnedKinds::pin` silently skips a catalog entry without `fields`; refuse it as `parent-invalid` ("catalog holds no published kind").
- [ ] 14.12. MS-5 gate line: kind sheets carry no commands, so D8 rebinding and "child redefines an inherited command" never run at emit; the MS-5 acceptance must show the set's commands of a kind that is only a `[[kinds]]` entry.
- [ ] 14.12. Toolchain: local clippy pedantic on rustc 1.100 reports 5 older `map_unwrap_or` errors (catalog_file.rs, emit/dirstore.rs, shape.rs, slot.rs, standalone.rs); CI on 1.99.1 decides; install the pinned toolchain locally or fix the five.
