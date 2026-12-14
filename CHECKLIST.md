# Open work – fs-tool-release

These are the open items for this repo, moved here from the program checklist.

- [ ] Catalog row for module settings is missing (no bundle can be generated); settings service still on fs-rpc 0.5.
- [ ] Only the recommended frontend is installed with a program; decide that a second real frontend installs too and mark one in the people catalog.
- [ ] A format change of the scaffold file must bump its version; release gate compares the module settings version with the starter version.
- [ ] 14.12. When the `&EntryName` signatures of `StorageProvider` (interfaces 0.7.0, `write`, `create`, `rename`) are in a tag, update the gate stock entries that name the trait: data/gate-contracts.toml:136, data/gate-stock.toml:6650-6666 and data/ios-green.toml:126
