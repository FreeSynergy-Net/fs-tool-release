# fs-blueprint

Makes the data package of a program from a blueprint (`scaffold.toml`, schema 2, ADR 0099) and checks that a repo is still what its blueprint says. The package holds data and CI, no code.

1. Install: `export CARGO_REGISTRIES_FREESYNERGY_INDEX=https://github.com/FreeSynergy-Net/fs-crates` (fs-settings comes from our registry), then `cargo install --git https://github.com/FreeSynergy-Net/fs-tool-release fs-blueprint` (needs the Rust toolchain of `RUST_VERSION`).
2. Call: `fs-blueprint new scaffold.toml --out fs-myprogram`. It checks the blueprint (and the folder `forms/` next to it, which comes along) and writes the data package only when the check is clean; on an error nothing is written. `new` writes:
   - the CI: `.github/workflows/check.yml`, `.github/workflows/windows.yml`, and `.gitattributes`;
   - `packaging/`: the desktop file, the frontend manifest, the package layout (`packaging/layout/<name>-layout.toml`: table `[layout]` with `format = 2`, `name`, `program`, `version`, `host`, then `[[file]]`; format 1 was the unnumbered `[package]` shape, which the program-code gate rightly calls Cargo under another name; readers take 2 and, for one release, 1 with a visible note);
   - the layout seed `forms/<layout>.toml`, only when the author's `forms/` does not have that file (an existing file is never overwritten; a minimal description: head, contract range, title in en and de, no page yet);
   - for the program's own types: `schema/<name>.capnp` (the contract text) and `schema/<name>.sql` (the tables);
   - `catalog/settings.toml` (the empty declaration of the settings, made once, then the program's), `packaging/help.toml` when the blueprint has `[[help]]`.

   It writes NO `Cargo.toml`, no Rust source and no `crates/` folder (finding `code-in-program`). The example `examples/leer` in the fs-release checkout (one file, `scaffold.toml`) gives the line `made leer (written 7, kept 0)`; the tree then holds 8 files, because the blueprint itself is copied in as well.

   `fs-blueprint check --repo . [--drift]` checks a repo; `--talks DIR` names the folder of the talk records, `--lang de` gives the messages in German, `--catalog FILE` adds your own capabilities.
3. Next: `cd fs-myprogram` and commit the data package. The program runs through the modules and the host `fs-starter` (a separate repository, see its README), which opens the data package; no `-bin` crate is generated (ADR 0105). No code, no exception (CLAUDE.md section 12, finding `code-in-program`).

## The parts of a blueprint

- `[contract] provides` is a list of `{ contract = "dependency.evaluate", version = "0.1" }`. It only NAMES contracts of fs-interfaces (checked against the catalog rows `[[contract]]`: `contract-unknown`, `contract-version-invalid`). No `interface` is generated; a program without own types has no contract text.
- Every field of an own type names exactly one of `kit`, `basic`, `nested` or `reference` (`field-kind-both`, `field-kind-missing`).
- `nested = "<OwnType>"`: a child table `<parent>_<field>` with the columns `id`, `owner`, `pos`. A single value gets `UNIQUE (owner)`, a list `UNIQUE (owner, pos)`. In the contract text the child is a struct inside the parent, `List(Child)` when the field is `multiple`. Cycles and a type nested twice are findings (`nested-cycle`, `nested-twice`).
- `reference = "<OwnType>|IRI"`: a column when single; when `multiple` a link table with `owner`, `pos` and `target` (`INTEGER` referencing the own table, or `TEXT` for an IRI). In the contract text `List(Int64)` for an own type, `List(Text)` for an IRI. A reference to a type that is only nested is refused (`reference-to-nested`); two types or fields that would make the same table are refused (`table-collides`); `column-collides` refuses a field `id` in a top-level type, and in a nested type a field `id`, `owner` or `pos`; only fields that are neither `multiple` nor `nested` are checked.
- A type that is only nested needs no standard, envelope or media type.
- Tables are typed (`INTEGER`, `TEXT`, snake_case columns); there is no JSON or blob column. Every table and column name is quoted in the SQL.
- The contract text is append-only against the one already in the target: a field, method or type may only be added at the end. Inserting, reordering, deleting or changing a type is `contract-append-only`; nothing is written then. Nested structs count as well.
- The settings are NOT in `scaffold.toml` (`[[setting]]` there is `setting-moved`): they are declared in `catalog/settings.toml` (`version = "0.1"`, `[[setting]]` with owner `program.<name>`, key, schema, group; an empty list `setting = []` is valid), read by fs-settings (one reader). `check` says `settings-missing`, passes a refusal of the reader on as `catalog-invalid{file, cause}` (a foreign owner is `cause=owner`) and wants `setting-label-<key>` in `texts/en.mf2` and `texts/de.mf2` (`text-pair`). `new` makes the empty file once.
- `[[help]]` (topic, text in en and de) is written to `packaging/help.toml`. A text missing in one language is a visible finding (`text-pair`), never a silent gap; the variables of en and de must match (`text-vars`).

## The generated CI

The generated `check.yml` is ONE call of the reusable fs-release `check.yml` (`blueprint: warn`); the workflow decides by itself: a repo with a `Cargo.toml` gets the code gates, a data package (no `Cargo.toml`) the data mode and `fs-blueprint check --drift`. The generated `windows.yml` does the same for Windows: a data package installs `fs-blueprint` with `cargo install --git https://github.com/FreeSynergy-Net/fs-tool-release --rev <sha>` and runs `check --drift`, a code repo calls `_windows-check.yml` at the same SHA. The `<sha>` is a VALUE OF THE MANIFEST, `[ci] release = "<40 lower case hex digits>"` in `scaffold.toml` (a full commit SHA of fs-release on the org FreeSynergy-Net, never a tag; code `ci-release-invalid` otherwise): the generator writes exactly this value into both files and the data job installs the tool from the same value, so the tool at `<sha>` writes `@<sha>` only if it is the generator that reads this manifest, and the drift check is an exact comparison (no exception). `[ci] release` is MANDATORY: a manifest without it is refused by `check` and `new` (code `ci-release-missing`; there is no silent default, because the default of the tool at commit X is always older than X and the drift check would be red). Existing programs enter the value ONCE with the small tool of fs-release: `scripts/set-ci-release [--dry-run] <40 hex> <repo-dir>...` (one call over all program repos; it writes or replaces only the `[ci] release` lines of `scaffold.toml`, at the canonical place, idempotent). `fs-blueprint new` writes `[ci] release` into the copy of the manifest it makes (the value of `--release SHA`, else the start value `skeleton::DEFAULT_RELEASE`, so the value always stands in the repo); in the folder of the manifest itself nothing is written: the value must already be there, and `--release` there is refused. KNOWN LIMIT until the first pin round after landing: `DEFAULT_RELEASE` names the main commit before this feature exists, and the tool there does not know `[ci]` (unknown key) nor the new templates, so `windows/package` of every package written with that start value stays red until `DEFAULT_RELEASE` is set to the landing head (one one-line commit after the fast-forward, which also removes the `ignore` of `tests/default_release_in_history.rs`); a program whose `[ci] release` names a commit that contains this feature is green at once.

## Findings

Every finding is a code with named parameters; the sentence comes from the message catalog (`src/messages.rs`, en and de). A finding is an error, except `skeleton-part-pending` (a warning) and a finding of a rule set to `Warn` (a warning as well); the generated CI runs the check with `blueprint: warn`.

Schema, names and versions:

- `schema-unsupported`: the blueprint schema is not one this tool reads.
- `schema-newer`: the blueprint schema is newer than the one this tool knows.
- `parse-error`: the blueprint is not readable TOML (line and column are given).
- `blueprint-unserializable`: the blueprint cannot be written in its canonical form.
- `unknown-key`: a key the schema does not know.
- `field-missing`: a mandatory key is missing in a table.
- `ci-release-missing`: the manifest has no `[ci] release` (run in the program repo `scripts/set-ci-release <sha> .` of fs-release, or let `new` write it into its copy; the message shows the start value of the tool as the suggestion).
- `ci-release-invalid`: `[ci] release` is not a full commit SHA (exactly 40 lower case hex digits; no tag, no branch, no abbreviation).
- `field-empty`: a key that needs at least one entry has none.
- `duplicate`: the same name appears twice in one table.
- `name-rule`: the program name breaks the naming rule (lower case, digits and hyphen, no `fs-` prefix).
- `name-case`: a value has the wrong letter case for its key.
- `semver-invalid`: a version is not `major.minor.patch`.
- `skeleton-unknown`: the skeleton version does not exist.
- `skeleton-part-pending`: a skeleton part (session, update, mcp-switch in this version) does not exist yet; a warning.
- `capability-unknown`: the capability is not in the list of capabilities.
- `category-main-missing`: at least one main category of the desktop menu is missing.

Catalog (modules, bundles, contracts):

- `contract-version-invalid`: a contract version is not `major.minor`.
- `contract-id-invalid`: a file id is not `0x` and 16 hexadecimal digits.
- `contract-unknown`: a provided contract at that level is not in the catalog (the contract lives in fs-interfaces).
- `module-unknown`: the module is not in the catalog.
- `bundle-unknown`: the bundle is not in the catalog.
- `version-unknown`: the module has no such tag: the catalog does not list it and, for a module with `repo`, `git ls-remote` shows no tag `v<version>` there (a repo that cannot be asked is refused too, with a line saying why).
- `kind-unknown`: the kind of the module is unknown.
- `kind-mismatch`: the module is declared as one kind, the catalog says another.
- `kind-wrong-role`: the module has the wrong kind for this use.
- `bundle-part-unknown`: the bundle has no such part.
- `module-in-bundle`: a part of a bundle may not also be a module.

Types, fields and standards:

- `type-unknown`: the type is not declared.
- `owned-by-module`: the type belongs to a module and carries no own key of its own.
- `standard-missing`: a field has no standard reference.
- `standard-invalid`: the standard address has no section.
- `media-type-invalid`: the value is not a media type.
- `field-kind-both`: a field names more than one of kit, basic type, nested type and reference.
- `field-kind-missing`: a field names none of kit, basic type, nested type and reference.
- `kit-unknown`: the data kit does not exist.
- `basic-unknown`: the basic type does not exist.
- `words-unknown`: the word list does not exist or is not allowed here.
- `ruleset-source-unknown`: the source of a rule set is no module or bundle of this blueprint.
- `ruleset-default-missing`: the default of a rule set is not one of its presets.
- `preset-unknown`: a rule set names an unknown preset.
- `envelope-invalid`: the value is neither a type of the ActivityStreams 2.0 vocabulary nor a full IRI.

Nested types, references and tables:

- `nested-cycle`: a type is nested inside itself, directly or through other types.
- `nested-twice`: a type is nested by more than one field; a nested type has exactly one parent.
- `reference-to-nested`: a reference names a type that is only nested and has no table of its own.
- `column-collides`: a field `id` would be a second id column next to the key column.
- `table-collides`: two types or fields would make the same table.
- `contract-append-only`: the contract text would break the earlier one (numbers and types are append-only); nothing is written.

Forms description and talk records:

- `layout-not-found`: the layout file does not exist.
- `layout-outside-forms`: the forms description must lie in `forms/` in the root of the repo, next to `scaffold.toml`.
- `layout-unreadable`: the forms host cannot read the description (the cause is given).
- `covers-invalid`: the value is neither `all` nor an entry `Interface.method` or `Type.field`.
- `talk-not-found`: the talk record of an exception does not exist.

Paths, exceptions and code:

- `path-invalid`: not a valid repo path (relative, with slash, no `..`, no wildcard).
- `path-not-found`: the path of an exception does not exist.
- `path-generated`: the path covers a generated file.
- `path-overlap`: a path is covered by two exceptions.
- `file-unowned`: a file has no generator head and no exception.
- `main-reserved`: the path covers a `main.rs`; the entry point is generated and exchangeable.
- `exception-undeclared`: a path is marked as exception but no exception of the blueprint names it.
- `code-in-program`: any code file (Rust source, any Cargo file, Rust text under another name) is code in the program; no exception covers it (rule of the crate `fs-program-rule`, the same as `fs-release check-program-code`).
- `path-symlink`: a part of the path is a symbolic link; nothing is written.
- `header-unsupported`: the file kind has no comment form for the head line.
- `artifact-duplicate`: two emitters write the same path.

Generated files and writing:

- `generated-changed`: a generated file differs from what the blueprint generates (changed by hand, or the blueprint changed).
- `generated-missing`: a generated file is missing.
- `seed-missing`: a seed file is missing.
- `slot-unknown`: a template names an unknown slot.
- `slot-open`: a template has an open or unfilled slot.
- `write-failed`: a file could not be written.
- `file-unreadable`: a file is there but cannot be read as text; nothing is written.
- `line-ending`: the output has a carriage return; generated files have LF only.
- `fmt-changed`: the file is not in the canonical form (`fmt --check`).
- `fmt-unsafe`: the canonical form would change the blueprint; nothing is written.

Texts:

- `text-pair`: a text lacks a language (the parameter `missing` names it).
- `text-vars`: a text has different variables in en and de.
- `text-syntax`: a text is not a simple MF2 message (plain text and variable placeholders only).

## Standalone program

`fs-blueprint standalone <program>/scaffold.toml --out <workspace>` writes `crates/fs-bundle-<name>/Cargo.toml` and `src/main.rs`: the binary `fs-<name>`, the host with the modules linked in. Linked are the `[[module]]` rows of kind `standard` or `toolkit`, with `person` always added and first. A module needs `repo` and `crate` in the catalog and exports `maker()` behind its feature `maker`; the host is the `[host]` table. `--drift` writes nothing and compares.

## Packages (rpm)

`fs-blueprint package rpm BAUPLAN` makes the noarch RPM `fs-<name>` of a program: its data, the command `/usr/bin/fs-<name>` (a link to `fs-starter`, which reads the name it was called by; so `Requires: fs-starter >= 0.0.14` at least) and a `.desktop` entry with `Exec=fs-<name>`; `fs-blueprint package release --key F --fingerprint HEX40 --pages-url https://...` makes `freesynergy-release` (dnf source with ONE channel `[freesynergy]` that holds pre-releases too, plus the public key). Nothing is signed here: signing is the CI. The version of `freesynergy-release` follows the fs-blueprint version; when the key or the URL changes, `--pkg-version` MUST be raised, otherwise dnf sees no update. The rpm tests run on Linux only and need `rpm` and `cpio` (a missing tool is a red test).

`fs-blueprint package bundle BAUPLAN --binary FILE` makes `fs-<name>-bundle` of a standalone program (see `standalone`): the files of `package rpm` (same code) with `/usr/bin/fs-<name>` as the linked binary instead of the link (the same path, so the two packages conflict), `Requires` only `freesynergy-filesystem`, `Conflicts: fs-<name>`. CPU: `--arch`, default the one of the build machine. The shipped binary is built by the CI only.

`fs-blueprint package module FOLDER` packs the whole tree `catalog/` of a module. New: when the module folder has `texts/` with `<lang>.mf2` sources (`en.mf2` AND `de.mf2` are both required), they are checked and packed with the library of `fs-release pack-texts` (`fs-texts-pack`, no sub-process) into `catalog/texts/` of the package (`manifest.mf2m`, `<tag>.<hash>.mf2b`; no `dates/`, those are language packages). No `texts/`: nothing changes. A missing language, a pair gap or a broken source stops the package. / `package module`: liegt im Modul ein Ordner `texts/` (`en.mf2` und `de.mf2` Pflicht), wird er mit `pack-texts` nach `catalog/texts/` gepackt (ohne `dates/`); ohne `texts/` bleibt alles wie vorher, eine Lücke stoppt das Paket.

Versions in `Requires` (additive, a missing field changes nothing): in `catalog/commands.json` a `requires` row may carry `at_least` (`x.y.z`, gives `Requires: fs-module-<module> >= x.y.z`), and the catalog may carry `form_source_level` (whole number >= 1, gives `Requires: freesynergy-form-source >= <level>`). A host program (fs-starter) says `form_source_level = <level>` in the `[contract]` table of `scaffold.toml`; `package rpm` then writes `Provides: freesynergy-form-source = <level>`. Only `>=`, no upper bound (a higher level only appends; a break raises `FORM_SOURCE_MIN_LEVEL`). A bad value (0, text, `1.x`) stops the package. The packager cannot check the number against fs-interfaces, so every module and host repo keeps a test such as `assert_eq!(declared_level, fs_interfaces::forms::FORM_SOURCE_LEVEL);` / Versionen in `Requires`: `at_least` je `requires`-Zeile, `form_source_level` im Modul-Katalog (`Requires: freesynergy-form-source >= <Stufe>`) und `[contract] form_source_level` beim Host (`Provides: freesynergy-form-source = <Stufe>`); nur `>=`, keine Obergrenze; jedes Repo prüft den Wert mit einem Test gegen `fs_interfaces::forms::FORM_SOURCE_LEVEL`.
