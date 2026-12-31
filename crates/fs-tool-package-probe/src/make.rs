//! Pattern: Builder (the description of the package from the program file, checked once, then written by the rpm node).

use std::path::Path;

use fs_format_fsp::parse_program;
use fs_lib_package_spec::{PackageKind, PackageSpec, Req, ReqKind};
use semver::Op;

use crate::files::collect;

/// What was made: the file name, the bytes, the sha256 of the program file the check read.
pub struct Made {
    /// `<name>-<version>-<release>.<arch>.rpm`.
    pub file_name: String,
    /// The bytes of the rpm.
    pub bytes: Vec<u8>,
    /// The sha256 of program.toml, for the build log.
    pub program_sha256: String,
}

/// The lowest version a range names (`>= x` or `^x`, `~x`, `= x`), or none.
fn lower(range: &semver::VersionReq) -> Option<String> {
    range
        .comparators
        .iter()
        .find(|c| matches!(c.op, Op::GreaterEq | Op::Caret | Op::Tilde | Op::Exact))
        .map(|c| {
            format!(
                "{}.{}.{}",
                c.major,
                c.minor.unwrap_or(0),
                c.patch.unwrap_or(0)
            )
        })
}

/// Build the unsigned rpm of the program repo at `root`; `source_date` is the commit time.
///
/// # Errors
/// A text naming the file, the check or the node that refused.
pub fn package(root: &Path, source_date: u32) -> Result<Made, String> {
    let text = std::fs::read_to_string(root.join("program.toml"))
        .map_err(|e| format!("program.toml: {e}"))?;
    let program = parse_program(&text).map_err(|e| format!("program.toml: {e}"))?;
    let name = program.name().to_string();
    let package = format!("fs-{name}");
    let descriptions: Vec<String> = program
        .frontends()
        .iter()
        .map(|f| f.description.as_str().to_owned())
        .collect();
    let requires = program
        .modules()
        .iter()
        .map(|m| Req {
            name: format!("fs-module-{}", m.name),
            at_least: lower(&m.requires),
            kind: ReqKind::Requires,
        })
        .collect();
    let spec = PackageSpec {
        name: package.clone(),
        arch: "noarch".into(),
        version: program.version().to_string(),
        release: "1".into(),
        license: "MIT OR Apache-2.0".into(),
        summary: format!("The FreeSynergy program {name}"),
        description: format!("The program {name} of FreeSynergy: its description, frontends, texts and icons. It holds no code."),
        url: Some(format!("https://github.com/FreeSynergy-Net/{package}")),
        files: collect(root, &package, &name, &descriptions)?,
        links: Vec::new(),
        requires,
        provides: Vec::new(),
        obsoletes: Vec::new(),
        conflicts: Vec::new(),
        source_date,
        kind: PackageKind::Program,
        capability_prefixes: Vec::new(),
        extra_binaries: Vec::new(),
    };
    let checked = spec.checked().map_err(|e| format!("spec check: {e:?}"))?;
    let mut bytes = Vec::new();
    fs_format_rpm::write(&checked, &mut bytes)?;
    Ok(Made {
        file_name: fs_format_rpm::file_name(&checked),
        bytes,
        program_sha256: checked.program_sha256().unwrap_or_default(),
    })
}
