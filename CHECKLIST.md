# Open work – fs-tool-release

These are the open items for this repo, moved here from the program checklist.

- [ ] Catalog row for module settings is missing (no bundle can be generated); settings service still on fs-rpc 0.5.
- [ ] Only the recommended frontend is installed with a program; decide that a second real frontend installs too and mark one in the people catalog.
- [ ] A format change of the scaffold file must bump its version; release gate compares the module settings version with the starter version.
- [ ] 14.12. When the `&EntryName` signatures of `StorageProvider` (interfaces 0.7.0, `write`, `create`, `rename`) are in a tag, update the gate stock entries that name the trait: data/gate-contracts.toml:136, data/gate-stock.toml:6650-6666 and data/ios-green.toml:126
- [ ] 14.12. SK-3 (signing purpose, FULL review): `actions/sign-files/sign.sh` gets a REQUIRED `purpose` input and passes `--sig-notation purpose@freesynergy.net=<purpose>` WITHOUT `!` (non-critical, so dnf, rpm and apt still verify the same `.asc`); callers name the purpose from declared data (release step = package, catalog tool = catalog). After the interfaces 0.7.0 tag, before the next release round. Decision: `.scratch/ideen/DECISION-SK3-signing-purpose.md`.
- [ ] 14.12. configs/doors/features.toml: list `conformance` of `fs-mcp` as a dev-dependency feature only, like the entry for `fs-kernel-signing` (b4db953f); K1/G-1 of the signing kit.
- [ ] 14.12. The error text in `actions/sign-files/sign.sh` ("Secrets fehlen …") is German: make it English.
- [ ] 14.12. Pin check: a machine check that reports internal references of the reusable workflows older than the newest allow row of main (this class of red was the pin rounds 2 and 3).
- [ ] 14.12. `fs-signing-openpgp` pins an old interfaces rev (1c94220f) and needs the new signatures when it moves to 0.7.0 (card of the repo `fs-signing-openpgp`, named here because the gate stock lives here).
