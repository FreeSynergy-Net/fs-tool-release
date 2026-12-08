//! Pattern: Message catalog (MF2 messages `blueprint-error-<code>` in en and de, one per code; ADR 0057; the variables are the parameters of the code).

use crate::error::Coded;

/// `(code, en, de)`: the message id is `blueprint-error-<code>`.
pub const MESSAGES: &[(&str, &str, &str)] = &[
    ("schema-unsupported", "Blueprint schema {$found} is not supported; this tool reads schema {$known} only", "Bauplan-Schema {$found} wird nicht unterstützt; dieses Werkzeug liest nur Schema {$known}"),
    ("schema-newer", "Blueprint schema {$found} is newer than the known schema {$known}", "Bauplan-Schema {$found} ist neuer als das bekannte Schema {$known}"),
    ("parse-error", "The blueprint cannot be read at line {$line}, column {$column}", "Der Bauplan ist in Zeile {$line}, Spalte {$column} nicht lesbar"),
    ("field-missing", "Table {$table} lacks the mandatory key {$field}", "Tabelle {$table} fehlt der Pflichtschlüssel {$field}"),
    ("field-empty", "Key {$field} of table {$table} needs at least one entry", "Schlüssel {$field} der Tabelle {$table} braucht mindestens einen Eintrag"),
    ("unknown-key", "Unknown key {$path}", "Unbekannter Schlüssel {$path}"),
    ("duplicate", "The name {$name} appears twice in table {$table}", "Der Name {$name} steht zweimal in Tabelle {$table}"),
    ("name-rule", "The program name {$name} breaks the naming rule (lower case, digits and hyphen, no fs- prefix)", "Der Programmname {$name} verstößt gegen die Namensregel (klein, Ziffern und Bindestrich, ohne Vorsatz fs-)"),
    ("name-case", "{$found} has the wrong letter case for {$key}", "{$found} hat für {$key} die falsche Schreibweise"),
    ("semver-invalid", "{$found} is no version major.minor.patch ({$key})", "{$found} ist keine Version Haupt.Neben.Patch ({$key})"),
    ("skeleton-unknown", "The skeleton version {$found} does not exist", "Die Gerüst-Version {$found} gibt es nicht"),
    ("skeleton-part-pending", "The skeleton part {$part} does not exist yet in this skeleton version", "Der Gerüst-Teil {$part} gibt es in dieser Gerüst-Version noch nicht"),
    ("capability-unknown", "The capability {$key} is not in the list of capabilities", "Die Fähigkeit {$key} steht nicht in der Liste der Fähigkeiten"),
    ("category-main-missing", "At least one main category of the desktop menu is needed", "Mindestens eine Hauptkategorie des Desktop-Menüs fehlt"),
    ("contract-version-invalid", "{$found} is no contract version major.minor", "{$found} ist keine Vertragsversion Haupt.Neben"),
    ("contract-unknown", "The contract {$key} at level {$version} is not in the catalog (the contract lives in fs-interfaces)", "Der Vertrag {$key} in Stufe {$version} steht nicht im Katalog (der Vertrag liegt in fs-interfaces)"),
    ("contract-id-invalid", "{$found} is no file id (0x and 16 hexadecimal digits)", "{$found} ist keine Datei-ID (0x und 16 Hexadezimalziffern)"),
    ("module-unknown", "The module {$name} is not in the catalog", "Das Modul {$name} steht nicht im Katalog"),
    ("bundle-unknown", "The bundle {$name} is not in the catalog", "Der Bausatz {$name} steht nicht im Katalog"),
    ("version-unknown", "{$module} has no tag {$version}", "{$module} hat keinen Tag {$version}"),
    ("kind-unknown", "The kind {$found} of module {$module} is unknown", "Die Art {$found} des Moduls {$module} ist unbekannt"),
    ("kind-mismatch", "Module {$module} is declared as {$declared} but the catalog says {$catalog}", "Modul {$module} ist als {$declared} angegeben, der Katalog sagt {$catalog}"),
    ("kind-wrong-role", "Module {$module} has the wrong kind for this use, expected {$expected}", "Modul {$module} hat für diese Verwendung die falsche Art, erwartet wird {$expected}"),
    ("bundle-part-unknown", "The bundle {$bundle} has no part {$part}", "Der Bausatz {$bundle} hat keinen Teil {$part}"),
    ("module-in-bundle", "{$module} is a part of bundle {$bundle} and may not be a module as well", "{$module} ist ein Teil des Bausatzes {$bundle} und darf nicht zusätzlich ein Modul sein"),
    ("type-unknown", "The type {$name} is not declared", "Der Typ {$name} ist nicht angegeben"),
    ("owned-by-module", "The type {$type} belongs to a module and carries no {$key} of its own", "Der Typ {$type} gehört einem Modul und hat kein eigenes {$key}"),
    ("standard-missing", "Field {$field} of type {$type} has no standard reference", "Feld {$field} des Typs {$type} hat keinen Standardbeleg"),
    ("standard-invalid", "{$found} is no standard address with a section (type {$type})", "{$found} ist keine Standard-Adresse mit Abschnitt (Typ {$type})"),
    ("media-type-invalid", "{$found} is no media type (type {$type})", "{$found} ist kein Medientyp (Typ {$type})"),
    ("field-kind-both", "Field {$field} names more than one of kit, basic type, nested type and reference; exactly one is allowed", "Feld {$field} nennt mehr als eins von Bausatz, Grundtyp, verschachteltem Typ und Verweis; erlaubt ist genau eins"),
    ("field-kind-missing", "Field {$field} names none of kit, basic type, nested type and reference", "Feld {$field} nennt weder Bausatz, Grundtyp, verschachtelten Typ noch Verweis"),
    ("kit-unknown", "The data kit {$name} does not exist", "Den Datenbausatz {$name} gibt es nicht"),
    ("basic-unknown", "The basic type {$name} does not exist", "Den Grundtyp {$name} gibt es nicht"),
    ("words-unknown", "The word list {$ref} does not exist or is not allowed here", "Die Wortliste {$ref} gibt es nicht oder sie ist hier nicht erlaubt"),
    ("ruleset-source-unknown", "The source {$name} of the rule set is no module or bundle of this blueprint", "Die Quelle {$name} des Regelwerks ist kein Modul und kein Bausatz dieses Bauplans"),
    ("ruleset-default-missing", "The default of rule set {$ruleset} is not one of its presets", "Die Voreinstellung des Regelwerks {$ruleset} steht nicht unter seinen Sätzen"),
    ("preset-unknown", "Rule set {$ruleset} names the unknown preset {$preset}", "Regelwerk {$ruleset} nennt den unbekannten Satz {$preset}"),
    ("layout-not-found", "The layout file {$path} does not exist", "Die Layout-Datei {$path} gibt es nicht"),
    ("layout-outside-forms", "The forms description {$path} must lie in the folder forms/ in the root of the repo, next to scaffold.toml", "Die forms-Beschreibung {$path} muss im Ordner forms/ im Wurzelordner des Repos liegen, neben scaffold.toml"),
    ("covers-invalid", "{$found} is not all and not an entry of the form Interface.method or Type.field", "{$found} ist weder all noch ein Eintrag der Form Schnittstelle.Methode oder Typ.Feld"),
    ("path-invalid", "{$path} is no valid repo path (relative, with slash, no .. and no wildcard)", "{$path} ist kein gültiger Repo-Pfad (relativ, mit Schrägstrich, ohne .. und ohne Platzhalter)"),
    ("path-not-found", "The path {$path} of the exception does not exist", "Der Pfad {$path} der Ausnahme existiert nicht"),
    ("path-generated", "The path {$path} covers a generated file", "Der Pfad {$path} deckt eine erzeugte Datei"),
    ("path-overlap", "The path {$path} is covered by exceptions {$first} and {$second}", "Der Pfad {$path} wird von den Ausnahmen {$first} und {$second} gedeckt"),
    ("file-unowned", "The file {$path} has no generator head and no exception", "Die Datei {$path} hat keinen Erzeuger-Kopf und keine Ausnahme"),
    ("main-reserved", "The path {$path} covers a main.rs: the entry point is generated and exchangeable, nothing program-specific may live there", "Der Pfad {$path} deckt eine main.rs: der Einstieg ist erzeugt und austauschbar, nichts Programmspezifisches darf dort stehen"),
    ("talk-not-found", "The talk record {$path} of the exception does not exist", "Das Gesprächsprotokoll {$path} der Ausnahme gibt es nicht"),
    ("envelope-invalid", "{$found} is neither a type of the ActivityStreams 2.0 vocabulary nor a full IRI (type {$type})", "{$found} ist weder ein Typ des ActivityStreams-2.0-Vokabulars noch eine volle IRI (Typ {$type})"),
    ("generated-changed", "The generated file {$path} differs from what the blueprint generates (changed by hand, or the blueprint changed)", "Die erzeugte Datei {$path} weicht von dem ab, was der Bauplan erzeugt (von Hand geändert oder der Bauplan hat sich geändert)"),
    ("generated-missing", "The generated file {$path} is missing", "Die erzeugte Datei {$path} fehlt"),
    ("seed-missing", "The seed file {$path} is missing", "Die Anlage-Datei {$path} fehlt"),
    ("slot-unknown", "The template names the unknown slot {$name}", "Die Vorlage nennt den unbekannten Platzhalter {$name}"),
    ("slot-open", "The template of {$path} has an open or unfilled slot", "Die Vorlage von {$path} hat einen offenen oder ungefüllten Platzhalter"),
    ("header-unsupported", "The file {$path} is of a kind that has no comment form for a head line", "Die Datei {$path} ist von einer Art, die keine Kommentarform für eine Kopfzeile hat"),
    ("artifact-duplicate", "Two emitters write the same path {$path}", "Zwei Erzeuger schreiben denselben Pfad {$path}"),
    ("exception-undeclared", "The path {$path} is marked as an exception but no exception of the blueprint names it", "Der Pfad {$path} ist als Ausnahme gekennzeichnet, aber keine Ausnahme des Bauplans nennt ihn"),
    ("write-failed", "The file {$path} could not be written", "Die Datei {$path} konnte nicht geschrieben werden"),
    ("file-unreadable", "The file {$path} is there but cannot be read as text; nothing was written", "Die Datei {$path} ist da, aber nicht als Text lesbar; es wurde nichts geschrieben"),
    ("path-symlink", "A part of the path {$path} is a symbolic link; nothing was written", "Ein Teil des Pfades {$path} ist ein symbolischer Link; es wurde nichts geschrieben"),
    ("line-ending", "The output for {$path} has a carriage return; generated files have LF only", "Die Ausgabe für {$path} hat ein Wagenrücklauf-Zeichen; erzeugte Dateien haben nur LF"),
    ("blueprint-unserializable", "The blueprint cannot be written in its canonical form", "Der Bauplan lässt sich nicht in seiner kanonischen Form schreiben"),
    ("text-pair", "The text {$key} lacks the language {$missing}", "Dem Text {$key} fehlt die Sprache {$missing}"),
    ("text-vars", "The text {$key} has different variables in en and de", "Der Text {$key} hat in en und de verschiedene Variablen"),
    ("text-syntax", "The text {$key} in {$lang} is not a simple MF2 message (plain text and variable placeholders only)", "Der Text {$key} in {$lang} ist keine einfache MF2-Nachricht (nur Text und Variablen-Platzhalter)"),
    ("fmt-changed", "The file {$path} is not in the canonical form", "Die Datei {$path} ist nicht in der kanonischen Form"),
    ("fmt-unsafe", "The canonical form of {$path} would change the blueprint ({$reason}); nothing was written", "Die kanonische Form von {$path} würde den Bauplan ändern ({$reason}); es wurde nichts geschrieben"),
    ("code-in-program", "The file {$path} is code in the program: a program is data, code belongs to the modules; no exception counts", "Die Datei {$path} ist Code im Programm: ein Programm besteht aus Daten, Code gehört in die Module; keine Ausnahme gilt"),
    ("contract-append-only", "The contract text {$path} would break the earlier one ({$what}): numbers and types are append-only, a field, method or type only at the end; nothing was written", "Der Vertragstext {$path} würde den früheren brechen ({$what}): Nummern und Typen gelten nur anhängend, ein Feld, eine Methode oder ein Typ nur am Ende; es wurde nichts geschrieben"),
    ("column-collides", "The field {$field} of the type {$type} would be a second column id next to the key column", "Das Feld {$field} des Typs {$type} wäre eine zweite Spalte id neben der Schlüsselspalte"),
    ("nested-cycle", "The type {$type} is nested inside itself, directly or through other types", "Der Typ {$type} steckt in sich selbst, direkt oder über andere Typen"),
    ("reference-to-nested", "A reference names the type {$name}, which is only nested into another type and has no table of its own; reference a top-level type", "Eine Referenz nennt den Typ {$name}, der nur in einen anderen Typ verschachtelt ist und keine eigene Tabelle hat; verweise auf einen Typ der obersten Ebene"),
    ("nested-twice", "The type {$type} is nested by more than one field; a nested type has exactly one parent", "Der Typ {$type} wird von mehr als einem Feld verschachtelt; ein verschachtelter Typ hat genau einen Elternteil"),
    ("table-collides", "Two types or fields would make the same table {$table}", "Zwei Typen oder Felder würden dieselbe Tabelle {$table} ergeben"),
    ("layout-unreadable", "The forms description {$path} cannot be read by the forms host: {$cause}", "Die forms-Beschreibung {$path} kann der forms-Host nicht lesen: {$cause}"),
    ("replaces-self", "The program {$name} lists itself in replaces; it can only replace another package", "Das Programm {$name} nennt sich selbst in replaces; es kann nur ein anderes Paket ersetzen"),
    ("replaces-id-invalid", "The id {$found} in replaces is no package name (lower case letters, digits and . _ + - only, no space, not starting with a symbol)", "Die id {$found} in replaces ist kein Paketname (nur kleine Buchstaben, Ziffern und . _ + -, kein Leerzeichen, nicht mit einem Zeichen beginnend)"),
    ("starter-min-too-low", "starter_min {$found} is below {$floor}, the first fs-starter that can be started as the command of a program (the package links fs-<name> to it); name {$floor} or higher, or leave the field out", "starter_min {$found} liegt unter {$floor}, dem ersten fs-starter, der als Befehl eines Programms startet (das Paket verlinkt fs-<name> darauf); nenne {$floor} oder höher oder lass das Feld weg"),
    ("replaces-duplicate", "The package {$name} is listed twice in replaces", "Das Paket {$name} steht zweimal in replaces"),
    ("ci-release-invalid", "The value {$found} of [ci] release is no commit SHA of fs-release (exactly 40 lower case hex digits; no tag, no branch)", "Der Wert {$found} von [ci] release ist kein Commit-SHA von fs-release (genau 40 kleine Hex-Ziffern; kein Tag, kein Branch)"),
    ("ci-release-missing", "The manifest has no [ci] release; run in the program repo, with the tool of fs-release: scripts/set-ci-release {$release} .   ({$release} is only the start value of this tool; use the full commit SHA of the fs-release your templates are built from; `fs-blueprint new` writes it into the copy it makes)", "Dem Manifest fehlt [ci] release; im Programm-Repo mit dem Werkzeug von fs-release ausführen: scripts/set-ci-release {$release} .   ({$release} ist nur der Startwert dieses Werkzeugs; nimm den vollen Commit-SHA des fs-release, aus dem deine Vorlagen gebaut sind; `fs-blueprint new` schreibt ihn in die Kopie, die es macht)"),
    ("frontend-recommended-twice", "More than one [[frontend]] has recommended = true ({$names}); at most one frontend per program is recommended (the program package asks dnf for it)", "Mehr als ein [[frontend]] hat recommended = true ({$names}); höchstens ein frontend je Programm wird empfohlen (das Programm-Paket bittet dnf darum)"),
    ("module-recommended-kind", "[[module]] {$module} has recommended = true but kind {$kind}; only a module of kind standard can be recommended", "[[module]] {$module} hat recommended = true, aber die Art {$kind}; nur ein Modul der Art standard kann empfohlen sein"),
    ("module-recommended-feeds-place", "{$path}: a place reads source {$source}, which comes from the recommended module {$module}; a recommended module may feed only also sources, so its absence never empties a place", "{$path}: ein Platz liest die Quelle {$source} aus dem empfohlenen Modul {$module}; ein empfohlenes Modul darf nur also-Quellen speisen, damit sein Fehlen nie einen Platz leert"),
    ("replaces-kind-invalid", "The kind {$found} in replaces is none of app, module, data", "Die Art {$found} in replaces ist weder app, module noch data"),
    ("setting-moved", "[[setting]] is no longer part of scaffold.toml: declare the settings in catalog/settings.toml (version = \"0.1\", [[setting]] with owner, key, schema, group)", "[[setting]] gehört nicht mehr in scaffold.toml: die Einstellungen stehen in catalog/settings.toml (version = \"0.1\", [[setting]] mit owner, key, schema, group)"),
    ("settings-missing", "The declaration of the settings {$path} is missing (an empty list is valid: version = \"0.1\", setting = [])", "Die Deklaration der Einstellungen {$path} fehlt (eine leere Liste ist gültig: version = \"0.1\", setting = [])"),
    ("catalog-invalid", "The settings file {$file} is not valid, cause: {$cause}", "Die Einstellungs-Datei {$file} ist nicht gültig, Ursache: {$cause}"),
    ("settings-json-refused", "{$path} is refused: the settings are declared in catalog/settings.toml (TOML, read by fs-settings)", "{$path} wird abgelehnt: die Einstellungen stehen in catalog/settings.toml (TOML, gelesen von fs-settings)"),
    ("module-not-linkable", "The module {$module} cannot be linked into a standalone program: the catalog names no crate, repo or version for it", "Das Modul {$module} kann nicht in ein eigenständiges Programm eingebunden werden: Der Katalog nennt dafür keine Crate, kein Repo oder keine Version"),
    ("host-unknown", "The catalog names no host for a standalone program", "Der Katalog nennt keinen Host für ein eigenständiges Programm"),
];

/// The message of a code in `en` or `de`; `None` for an unknown code or language.
#[must_use]
pub fn message(code: &str, lang: &str) -> Option<&'static str> {
    let (_, en, de) = MESSAGES.iter().find(|(c, _, _)| *c == code)?;
    match lang {
        "en" => Some(en),
        "de" => Some(de),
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
