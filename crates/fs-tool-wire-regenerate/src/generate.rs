//! Read the config and run the compiler and the code generator for one contract crate.
//!
//! Pattern: Template method (read config, compile, generate) over a Value Object (`config::Config`).

#[path = "stage.rs"]
mod stage;

use std::path::{Path, PathBuf};

use capnp_compiler::CompileCommand;

use crate::config::{Config, Source};

/// What `run` did: the files it wrote, in schema order.
#[derive(Debug, PartialEq, Eq)]
pub struct Written {
    /// File names written to the output folder (`<name>_capnp.rs`).
    pub files: Vec<String>,
}

/// Read `capnp-gen.toml` at `config_path`.
///
/// # Errors
/// The file cannot be read, or is refused by [`Config::parse`].
pub fn read_config(config_path: &Path) -> Result<Config, String> {
    let text = std::fs::read_to_string(config_path)
        .map_err(|e| format!("{}: {e}", config_path.display()))?;
    Config::parse(&text)
}

/// Compile the schemas of `config` (paths relative to `base`) and write the generated files into `out` (default: the configured folder).
///
/// # Errors
/// A schema folder or file that is missing, a compile error of a schema, a failed write.
pub fn run(config: &Config, base: &Path, out: Option<&Path>) -> Result<Written, String> {
    let schema_dir = base.join(&config.schema_dir);
    let mut cmd = CompileCommand::new();
    cmd.src_prefix(&schema_dir);
    // Windows: the compilers reach one drive only; a folder on another drive is copied below the current directory for the run.
    let mut guards = Vec::new();
    for import in &config.imports {
        let dir: PathBuf = match &import.source {
            Source::Annotations => PathBuf::from(capnp_compiler::SCHEMA_DIR),
            Source::Dir(dir) => base.join(dir),
        };
        let reach =
            stage::reachable(&dir).map_err(|e| format!("import folder {}: {e}", dir.display()))?;
        cmd.import_path(reach.path());
        guards.push(reach);
    }
    for name in &config.schemas {
        let file = schema_dir.join(format!("{name}.capnp"));
        if !file.is_file() {
            return Err(format!("schema file {} is missing", file.display()));
        }
        cmd.file(file);
    }
    let request = cmd
        .run_bytes()
        .map_err(|e| format!("schema compilation failed: {e}"))?;
    let out_dir = out.map_or_else(|| base.join(&config.output_dir), Path::to_path_buf);
    std::fs::create_dir_all(&out_dir).map_err(|e| format!("{}: {e}", out_dir.display()))?;
    capnpc::codegen::CodeGenerationCommand::new()
        .output_directory(&out_dir)
        .crates_provide_map(config.provide_map())
        .run(&request[..])
        .map_err(|e| format!("code generation failed: {e}"))?;
    Ok(Written {
        files: config
            .schemas
            .iter()
            .map(|s| format!("{s}_capnp.rs"))
            .collect(),
    })
}
