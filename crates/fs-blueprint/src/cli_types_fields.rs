//! Pattern: Facade (the command `fs-blueprint types-fields`: read the catalog file `catalog/types.bin` of a package with the reader of fs-types and print the fields of every kind).

use fs_types::TypeRegistry;
use std::io::Write;
use std::path::Path;

/// `types-fields FILE`: one line per field of every type of the registry in `FILE`, `<KindName>\t<field>:<basic word>`, types in registry order, fields in declared order. The identity of a kind is its `KindName`, the name of the type description (case kept). Exit codes: 0 read (an empty registry prints nothing), 2 wrong words or a file that is damaged or cannot be read.
///
/// # Errors
/// A missing file word, a file that cannot be read or that is no catalog file.
pub(crate) fn run_types_fields(words: &[String], out: &mut dyn Write) -> Result<i32, String> {
    let [file] = words else {
        return Err("types-fields needs exactly one file (catalog/types.bin)".into());
    };
    let bytes = std::fs::read(file).map_err(|problem| format!("cannot read {file}: {problem}"))?;
    let registry = read_registry(&bytes, Path::new(file))?;
    for description in registry.iter() {
        for field in &description.fields {
            writeln!(
                out,
                "{}\t{}:{}",
                description.name,
                field.name,
                field.basic.word()
            )
            .map_err(|problem| problem.to_string())?;
        }
    }
    Ok(0)
}

/// The registry a catalog file says.
fn read_registry(bytes: &[u8], file: &Path) -> Result<TypeRegistry, String> {
    TypeRegistry::from_catalog_file(bytes)
        .map_err(|problem| format!("{} is not a catalog file: {problem}", file.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use fs_types::{BasicType, FieldDescription, TypeDescription};

    fn run_on(bytes: &[u8], name: &str) -> (Result<i32, String>, String) {
        let folder = std::env::current_dir()
            .unwrap()
            .join("target")
            .join("types-fields-test");
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join(name);
        std::fs::write(&file, bytes).unwrap();
        let mut out = Vec::new();
        let result = run_types_fields(&[file.display().to_string()], &mut out);
        (result, String::from_utf8(out).unwrap())
    }

    #[test]
    fn prints_the_fields_with_their_basic_word() {
        let mut registry = TypeRegistry::new();
        registry
            .add(
                TypeDescription::new("Mail", "fs-mail", "RFC 5322", "kind.mail")
                    .field(FieldDescription::new("address", BasicType::Email).label("mail.address"))
                    .field(
                        FieldDescription::new("password", BasicType::Secret).label("mail.password"),
                    ),
            )
            .unwrap();
        let (result, text) = run_on(&registry.catalog_file(), "mail.bin");
        assert_eq!(result, Ok(0));
        assert_eq!(text, "Mail\taddress:email\nMail\tpassword:secret\n");
    }

    #[test]
    fn an_empty_registry_prints_nothing() {
        let (result, text) = run_on(&TypeRegistry::new().catalog_file(), "empty.bin");
        assert_eq!(result, Ok(0));
        assert_eq!(text, "");
    }

    #[test]
    fn a_damaged_file_is_refused() {
        let (result, text) = run_on(b"not a catalog file", "bad.bin");
        assert!(result.is_err());
        assert_eq!(text, "");
    }
}
