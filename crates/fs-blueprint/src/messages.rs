//! Pattern: Message catalog (MF2 messages `blueprint-error-<code>` in en and de, one per code; ADR 0057; the variables are the parameters of the code).

use crate::error::Coded;

/// The German texts: translation data (`texts/de.mf2`, one `blueprint-error-<code> = <text>` line per code).
const GERMAN: &str = include_str!("../texts/de.mf2");

/// `(code, en)`: the English source; the message id is `blueprint-error-<code>`; the other languages are text files.
pub const MESSAGES: &[(&str, &str)] = &[
    ("schema-unsupported", "Blueprint schema {$found} is not supported; this tool reads schema {$known} only"),
    ("schema-newer", "Blueprint schema {$found} is newer than the known schema {$known}"),
    ("parse-error", "The blueprint cannot be read at line {$line}, column {$column}"),
    ("field-missing", "Table {$table} lacks the mandatory key {$field}"),
    ("field-empty", "Key {$field} of table {$table} needs at least one entry"),
    ("unknown-key", "Unknown key {$path}"),
    ("duplicate", "The name {$name} appears twice in table {$table}"),
    ("name-rule", "The program name {$name} breaks the naming rule (lower case, digits and hyphen, no fs- prefix)"),
    ("name-case", "{$found} has the wrong letter case for {$key}"),
    ("semver-invalid", "{$found} is no version major.minor.patch ({$key})"),
    ("skeleton-unknown", "The skeleton version {$found} does not exist"),
    ("skeleton-part-pending", "The skeleton part {$part} does not exist yet in this skeleton version"),
    ("capability-unknown", "The capability {$key} is not in the list of capabilities"),
    ("category-main-missing", "At least one main category of the desktop menu is needed"),
    ("contract-version-invalid", "{$found} is no contract version major.minor"),
    ("contract-unknown", "The contract {$key} at level {$version} is not in the catalog (the contract lives in fs-interfaces)"),
    ("contract-id-invalid", "{$found} is no file id (0x and 16 hexadecimal digits)"),
    ("module-unknown", "The module {$name} is not in the catalog"),
    ("bundle-unknown", "The bundle {$name} is not in the catalog"),
    ("version-unknown", "{$module} has no tag {$version}"),
    ("kind-unknown", "The kind {$found} of module {$module} is unknown"),
    ("kind-mismatch", "Module {$module} is declared as {$declared} but the catalog says {$catalog}"),
    ("kind-wrong-role", "Module {$module} has the wrong kind for this use, expected {$expected}"),
    ("bundle-part-unknown", "The bundle {$bundle} has no part {$part}"),
    ("module-in-bundle", "{$module} is a part of bundle {$bundle} and may not be a module as well"),
    ("type-unknown", "The type {$name} is not declared"),
    ("owned-by-module", "The type {$type} belongs to a module and carries no {$key} of its own"),
    ("standard-missing", "Field {$field} of type {$type} has no standard reference"),
    ("standard-invalid", "{$found} is no standard address with a section (type {$type})"),
    ("media-type-invalid", "{$found} is no media type (type {$type})"),
    ("field-kind-both", "Field {$field} names more than one of kit, basic type, nested type and reference; exactly one is allowed"),
    ("field-kind-missing", "Field {$field} names none of kit, basic type, nested type and reference"),
    ("kit-unknown", "The data kit {$name} does not exist"),
    ("basic-unknown", "The basic type {$name} does not exist"),
    ("words-unknown", "The word list {$ref} does not exist or is not allowed here"),
    ("ruleset-source-unknown", "The source {$name} of the rule set is no module or bundle of this blueprint"),
    ("ruleset-default-missing", "The default of rule set {$ruleset} is not one of its presets"),
    ("preset-unknown", "Rule set {$ruleset} names the unknown preset {$preset}"),
    ("layout-not-found", "The layout file {$path} does not exist"),
    ("layout-outside-forms", "The forms description {$path} must lie in the folder forms/ in the root of the repo, next to scaffold.toml"),
    ("covers-invalid", "{$found} is not all and not an entry of the form Interface.method or Type.field"),
    ("path-invalid", "{$path} is no valid repo path (relative, with slash, no .. and no wildcard)"),
    ("path-not-found", "The path {$path} of the exception does not exist"),
    ("path-generated", "The path {$path} covers a generated file"),
    ("path-overlap", "The path {$path} is covered by exceptions {$first} and {$second}"),
    ("file-unowned", "The file {$path} has no generator head and no exception"),
    ("main-reserved", "The path {$path} covers a main.rs: the entry point is generated and exchangeable, nothing program-specific may live there"),
    ("talk-not-found", "The talk record {$path} of the exception does not exist"),
    ("envelope-invalid", "{$found} is neither a type of the ActivityStreams 2.0 vocabulary nor a full IRI (type {$type})"),
    ("generated-changed", "The generated file {$path} differs from what the blueprint generates (changed by hand, or the blueprint changed)"),
    ("generated-missing", "The generated file {$path} is missing"),
    ("seed-missing", "The seed file {$path} is missing"),
    ("slot-unknown", "The template names the unknown slot {$name}"),
    ("slot-open", "The template of {$path} has an open or unfilled slot"),
    ("header-unsupported", "The file {$path} is of a kind that has no comment form for a head line"),
    ("artifact-duplicate", "Two emitters write the same path {$path}"),
    ("exception-undeclared", "The path {$path} is marked as an exception but no exception of the blueprint names it"),
    ("write-failed", "The file {$path} could not be written"),
    ("file-unreadable", "The file {$path} is there but cannot be read as text; nothing was written"),
    ("path-symlink", "A part of the path {$path} is a symbolic link; nothing was written"),
    ("line-ending", "The output for {$path} has a carriage return; generated files have LF only"),
    ("blueprint-unserializable", "The blueprint cannot be written in its canonical form"),
    ("text-pair", "The text {$key} lacks the language {$missing}"),
    ("text-vars", "The text {$key} has different variables in en and de"),
    ("text-syntax", "The text {$key} in {$lang} is not a simple MF2 message (plain text and variable placeholders only)"),
    ("fmt-changed", "The file {$path} is not in the canonical form"),
    ("fmt-unsafe", "The canonical form of {$path} would change the blueprint ({$reason}); nothing was written"),
    ("code-in-program", "The file {$path} is code in the program: a program is data, code belongs to the modules; no exception counts"),
    ("contract-append-only", "The contract text {$path} would break the earlier one ({$what}): numbers and types are append-only, a field, method or type only at the end; nothing was written"),
    ("column-collides", "The field {$field} of the type {$type} would be a second column id next to the key column"),
    ("nested-cycle", "The type {$type} is nested inside itself, directly or through other types"),
    ("reference-to-nested", "A reference names the type {$name}, which is only nested into another type and has no table of its own; reference a top-level type"),
    ("nested-twice", "The type {$type} is nested by more than one field; a nested type has exactly one parent"),
    ("table-collides", "Two types or fields would make the same table {$table}"),
    ("layout-unreadable", "The forms description {$path} cannot be read by the forms host: {$cause}"),
    ("replaces-self", "The program {$name} lists itself in replaces; it can only replace another package"),
    ("replaces-id-invalid", "The id {$found} in replaces is no package name (lower case letters, digits and . _ + - only, no space, not starting with a symbol)"),
    ("starter-min-too-low", "starter_min {$found} is below {$floor}, the first fs-starter that can be started as the command of a program (the package links fs-<name> to it); name {$floor} or higher, or leave the field out"),
    ("replaces-duplicate", "The package {$name} is listed twice in replaces"),
    ("ci-release-invalid", "The value {$found} of [ci] release is no commit SHA of fs-release (exactly 40 lower case hex digits; no tag, no branch)"),
    ("ci-release-missing", "The manifest has no [ci] release; run in the program repo, with the tool of fs-release: scripts/set-ci-release {$release} .   ({$release} is only the start value of this tool; use the full commit SHA of the fs-release your templates are built from; `fs-blueprint new` writes it into the copy it makes)"),
    ("frontend-recommended-twice", "More than one [[frontend]] has recommended = true ({$names}); at most one frontend per program is recommended (the program package asks dnf for it)"),
    ("module-recommended-kind", "[[module]] {$module} has recommended = true but kind {$kind}; only a module of kind standard can be recommended"),
    ("module-recommended-feeds-place", "{$path}: a place reads source {$source}, which comes from the recommended module {$module}; a recommended module may feed only also sources, so its absence never empties a place"),
    ("replaces-kind-invalid", "The kind {$found} in replaces is none of app, module, data"),
    ("setting-moved", "[[setting]] is no longer part of scaffold.toml: declare the settings in catalog/settings.toml (version = \"0.1\", [[setting]] with owner, key, schema, group)"),
    ("settings-missing", "The declaration of the settings {$path} is missing (an empty list is valid: version = \"0.1\", setting = [])"),
    ("catalog-invalid", "The settings file {$file} is not valid, cause: {$cause}"),
    ("settings-json-refused", "{$path} is refused: the settings are declared in catalog/settings.toml (TOML, read by fs-settings)"),
    ("module-not-linkable", "The module {$module} cannot be linked into a standalone program: the catalog names no crate, repo or version for it"),
    ("host-unknown", "The catalog names no host for a standalone program"),
    ("caller-target-missing", "A workflow calls {$repo}/{$path}@{$sha}, but that file does not exist at that commit (the run would be invalid; check the path and the commit)"),
    ("caller-target-unverified", "The file {$repo}/{$path} at {$sha} called by a workflow could not be verified: {$cause}"),
];

/// The German text of a code, read from the translation data.
fn german(code: &str) -> Option<&'static str> {
    let id = format!("blueprint-error-{code}");
    GERMAN
        .lines()
        .filter(|l| !l.starts_with('#'))
        .find_map(|l| l.strip_prefix(id.as_str())?.strip_prefix(" = "))
}

/// The message of a code in `en` or `de`; `None` for an unknown code or language.
#[must_use]
pub fn message(code: &str, lang: &str) -> Option<&'static str> {
    let (_, en) = MESSAGES.iter().find(|(c, _)| *c == code)?;
    match lang {
        "en" => Some(en),
        "de" => german(code),
        _ => None,
    }
}

/// The message with its variables filled from the parameters of the finding.
#[must_use]
pub fn render(c: &Coded, lang: &str) -> Option<String> {
    let mut text = message(c.code, lang)?.to_string();
    for (name, value) in &c.params {
        text = text.replace(&format!("{{${name}}}"), value);
    }
    Some(text)
}
